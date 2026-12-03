import type { CompiledContext, EventEnvelope, Message, Session } from "@sessionmesh/protocol-types";
import { SessionMeshClient } from "@sessionmesh/sdk";
import { enqueueOfflineEvent, listOfflineEvents, removeOfflineEvent } from "../utils/offline-queue";

interface ExtensionSettings {
  runtimeUrl: string;
  authToken: string;
  activeSessionId: string | null;
  activeBranchId: string | null;
  syncEnabled: boolean;
}

const DEFAULT_SETTINGS: ExtensionSettings = {
  runtimeUrl: "http://127.0.0.1:4180",
  authToken: "",
  activeSessionId: null,
  activeBranchId: null,
  syncEnabled: true,
};

let ws: WebSocket | null = null;
let lastSeqPk = 0;
let reconnectDelayMs = 1000;
let wsConnected = false;

async function getSettings(): Promise<ExtensionSettings> {
  const stored = await browser.storage.local.get("sessionmesh_settings");
  return { ...DEFAULT_SETTINGS, ...((stored.sessionmesh_settings as Partial<ExtensionSettings>) ?? {}) };
}

async function saveSettings(patch: Partial<ExtensionSettings>): Promise<ExtensionSettings> {
  const next = { ...(await getSettings()), ...patch };
  await browser.storage.local.set({ sessionmesh_settings: next });
  return next;
}

async function getClient(): Promise<SessionMeshClient> {
  const s = await getSettings();
  return new SessionMeshClient({ baseUrl: s.runtimeUrl, token: s.authToken });
}

async function broadcastToTabs(payload: Record<string, unknown>): Promise<void> {
  const tabs = await browser.tabs.query({});
  for (const tab of tabs) {
    if (tab.id !== undefined) {
      browser.tabs.sendMessage(tab.id, payload).catch(() => {
        // Tab may not have content script loaded
      });
    }
  }
}

async function flushOfflineQueue(): Promise<number> {
  const queued = await listOfflineEvents();
  if (queued.length === 0) return 0;
  const client = await getClient();
  let flushed = 0;
  for (const ev of queued) {
    try {
      await client.ingestEvent(ev);
      await removeOfflineEvent(ev.event_id);
      flushed += 1;
    } catch {
      break; // Stop flushing if runtime is unreachable again
    }
  }
  return flushed;
}

async function ensureWebSocket(): Promise<void> {
  const settings = await getSettings();
  if (!settings.authToken || !settings.activeSessionId) return;
  if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) return;

  const client = new SessionMeshClient({
    baseUrl: settings.runtimeUrl,
    token: settings.authToken,
  });

  try {
    ws = client.connectWebSocket(settings.activeSessionId, lastSeqPk, (frame) => {
      if (frame.type === "event") {
        if (typeof frame.seq_pk === "number" && frame.seq_pk > lastSeqPk) {
          lastSeqPk = frame.seq_pk;
        }
        broadcastToTabs({ type: "sm:event", frame }).catch(() => {});
      }
    });
    ws.addEventListener("open", () => {
      wsConnected = true;
      reconnectDelayMs = 1000;
      flushOfflineQueue().catch(() => {});
      broadcastToTabs({ type: "sm:connection", connected: true }).catch(() => {});
    });
    ws.addEventListener("close", () => {
      wsConnected = false;
      ws = null;
      broadcastToTabs({ type: "sm:connection", connected: false }).catch(() => {});
      setTimeout(() => {
        ensureWebSocket().catch(() => {});
      }, reconnectDelayMs);
      reconnectDelayMs = Math.min(reconnectDelayMs * 2, 30000);
    });
    ws.addEventListener("error", () => {
      wsConnected = false;
    });
  } catch {
    wsConnected = false;
  }
}

export default defineBackground(() => {
  browser.runtime.onMessage.addListener((message: Record<string, unknown>, _sender, sendResponse) => {
    (async () => {
      const settings = await getSettings();
      const client = await getClient();

      switch (message?.type) {
        case "sm:get_state": {
          const queued = await listOfflineEvents();
          let sessions: Session[] = [];
          let messages: Message[] = [];
          let runtimeOnline = false;
          try {
            await client.health();
            runtimeOnline = true;
            if (settings.authToken) {
              sessions = await client.listSessions();
              if (settings.activeSessionId) {
                messages = await client.listMessages(settings.activeSessionId);
              }
            }
          } catch {
            runtimeOnline = false;
          }
          sendResponse({
            ok: true,
            settings,
            runtimeOnline,
            wsConnected,
            queuedCount: queued.length,
            sessions,
            messages,
          });
          return;
        }
        case "sm:save_settings": {
          const updated = await saveSettings((message.patch as Partial<ExtensionSettings>) ?? {});
          if (ws) {
            ws.close();
            ws = null;
          }
          lastSeqPk = 0;
          await ensureWebSocket();
          sendResponse({ ok: true, settings: updated });
          return;
        }
        case "sm:create_session": {
          const created = await client.createSession({
            title: String(message.title || "Browser Sync Session"),
            shared_instructions: String(message.instructions || ""),
          });
          await saveSettings({
            activeSessionId: created.session.session_id,
            activeBranchId: created.branch.branch_id,
          });
          await ensureWebSocket();
          sendResponse({ ok: true, ...created });
          return;
        }
        case "sm:ingest_event": {
          if (!settings.syncEnabled) {
            sendResponse({ ok: false, error: "Sync is paused" });
            return;
          }
          const ev = message.event as EventEnvelope;
          try {
            const ack = await client.ingestEvent(ev);
            sendResponse({ ok: true, ack });
          } catch (err) {
            await enqueueOfflineEvent(ev);
            sendResponse({
              ok: false,
              queued: true,
              error: err instanceof Error ? err.message : String(err),
            });
          }
          return;
        }
        case "sm:compile_context": {
          if (!settings.activeSessionId) {
            sendResponse({ ok: false, error: "No active session selected" });
            return;
          }
          const compiled: CompiledContext = await client.compileContext(settings.activeSessionId, {
            target_provider: String(message.targetProvider || "generic"),
            policy: (message.policy as "full") || "full",
            token_budget: Number(message.tokenBudget || 8192),
          });
          sendResponse({ ok: true, compiled });
          return;
        }
        default:
          sendResponse({ ok: false, error: "Unknown message type" });
      }
    })().catch((err) => {
      sendResponse({ ok: false, error: err instanceof Error ? err.message : String(err) });
    });
    return true; // Keep async channel open
  });

  ensureWebSocket().catch(() => {});
});
