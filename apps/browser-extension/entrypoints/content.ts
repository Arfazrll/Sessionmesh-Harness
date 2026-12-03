import { createChatGptAdapter } from "@sessionmesh/adapter-chatgpt";
import { createClaudeAdapter } from "@sessionmesh/adapter-claude";
import { createCopilotAdapter } from "@sessionmesh/adapter-copilot";
import { createGeminiAdapter } from "@sessionmesh/adapter-gemini";
import type { CompiledContext, Message, Session } from "@sessionmesh/protocol-types";
import type { BrowserProviderAdapter } from "@sessionmesh/provider-adapter-sdk";

function selectAdapter(url: string): BrowserProviderAdapter | null {
  const candidates = [
    createChatGptAdapter(),
    createClaudeAdapter(),
    createGeminiAdapter(),
    createCopilotAdapter(),
  ];
  return candidates.find((a) => a.matchesUrl(url)) ?? null;
}

function escapeHtml(text: string): string {
  const div = document.createElement("div");
  div.textContent = text;
  return div.innerHTML;
}

export default defineContentScript({
  matches: [
    "https://chatgpt.com/*",
    "https://claude.ai/*",
    "https://gemini.google.com/*",
    "https://copilot.microsoft.com/*",
    "https://github.com/copilot*",
    "http://127.0.0.1/*",
    "http://localhost/*",
  ],
  runAt: "document_idle",
  main() {
    const adapter = selectAdapter(window.location.href);
    if (!adapter) return;

    const originId = `ext:${adapter.config.providerId}:${Math.random().toString(36).slice(2, 8)}`;
    let activeSessionId: string | null = null;
    let activeBranchId: string | null = null;
    let syncEnabled = true;
    let runtimeOnline = false;
    let queuedCount = 0;
    let sessions: Session[] = [];
    let messages: Message[] = [];
    let previewContext: CompiledContext | null = null;
    let sidebarOpen = true;
    let logicalClock = 1;
    let statusMessage = "Initializing SessionMesh...";

    // Shadow DOM isolated sidebar container (prevents CSS bleed and never masquerades as native UI)
    const host = document.createElement("div");
    host.id = "sessionmesh-sidebar-host";
    host.setAttribute("data-sessionmesh-overlay", "true");
    document.body.appendChild(host);
    const shadow = host.attachShadow({ mode: "open" });

    const render = () => {
      const health = adapter.diagnose(document);
      const tokenEst = messages.reduce((acc, m) => acc + Math.ceil(m.plain_text.length / 4), 0);
      const budgetPct = Math.min(100, Math.round((tokenEst / 8192) * 100));

      shadow.innerHTML = `
        <style>
          :host { all: initial; font-family: "DM Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
          .toggle-pill {
            position: fixed; right: 16px; bottom: 16px; z-index: 2147483647;
            background: #18181b; color: #fafafa; border: 1px solid #3f3f46;
            border-radius: 999px; padding: 8px 14px; font-size: 12px; font-weight: 600;
            cursor: pointer; display: flex; align-items: center; gap: 8px;
            box-shadow: 0 4px 16px rgba(0,0,0,0.22);
          }
          .dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
          .dot.online { background: #10b981; }
          .dot.offline { background: #ef4444; }
          .panel {
            position: fixed; top: 12px; right: 12px; bottom: 60px; width: 340px; z-index: 2147483646;
            background: #09090b; color: #f4f4f5; border: 1px solid #27272a; border-radius: 10px;
            display: ${sidebarOpen ? "flex" : "none"}; flex-direction: column; overflow: hidden;
            box-shadow: 0 12px 32px rgba(0,0,0,0.38);
          }
          .header {
            padding: 12px 14px; border-bottom: 1px solid #27272a; background: #111114;
            display: flex; justify-content: space-between; align-items: center;
          }
          .brand { font-weight: 700; font-size: 13px; letter-spacing: -0.01em; display: flex; align-items: center; gap: 6px; }
          .badge {
            font-size: 10px; padding: 2px 6px; border-radius: 4px; background: #27272a; color: #a1a1aa;
            text-transform: uppercase; letter-spacing: 0.04em;
          }
          .section { padding: 10px 14px; border-bottom: 1px solid #27272a; }
          .row { display: flex; gap: 6px; align-items: center; justify-content: space-between; }
          select, button {
            font-family: inherit; font-size: 12px; border-radius: 6px;
          }
          select {
            width: 100%; background: #18181b; color: #f4f4f5; border: 1px solid #3f3f46; padding: 6px 8px;
          }
          .btn {
            background: #27272a; color: #f4f4f5; border: 1px solid #3f3f46; padding: 6px 10px; cursor: pointer; font-weight: 500;
          }
          .btn:hover { background: #3f3f46; }
          .btn.primary { background: #7c3aed; border-color: #7c3aed; color: #fff; }
          .btn.primary:hover { background: #6d28d9; }
          .timeline {
            flex: 1; overflow-y: auto; padding: 10px 14px; display: flex; flex-direction: column; gap: 8px;
          }
          .msg {
            background: #141418; border: 1px solid #27272a; border-radius: 8px; padding: 8px 10px; font-size: 12px; line-height: 1.45;
          }
          .msg-meta {
            display: flex; justify-content: space-between; font-size: 10px; color: #a1a1aa; margin-bottom: 4px;
          }
          .msg-body { white-space: pre-wrap; word-break: break-word; color: #e4e4e7; }
          .notice {
            font-size: 11px; color: #a1a1aa; background: #18181b; padding: 6px 8px; border-radius: 6px; border: 1px solid #27272a;
          }
          .budget-bar { height: 5px; background: #27272a; border-radius: 99px; overflow: hidden; margin-top: 4px; }
          .budget-fill { height: 100%; background: #0891b2; width: ${budgetPct}%; }
          .preview-box {
            background: #111114; border: 1px solid #7c3aed; border-radius: 8px; padding: 10px; margin-top: 8px; font-size: 11px;
          }
          .preview-text {
            max-height: 140px; overflow-y: auto; white-space: pre-wrap; background: #09090b;
            padding: 8px; border-radius: 6px; margin: 6px 0; color: #d4d4d8; border: 1px solid #27272a;
          }
        </style>
        <button class="toggle-pill" id="sm-toggle" aria-label="Toggle SessionMesh Sidebar">
          <span class="dot ${runtimeOnline ? "online" : "offline"}"></span>
          SessionMesh · ${escapeHtml(adapter.config.displayName)}
        </button>
        <aside class="panel" role="complementary" aria-label="SessionMesh Shared Session Overlay">
          <div class="header">
            <div class="brand">
              <span class="dot ${runtimeOnline ? "online" : "offline"}"></span>
              SessionMesh
              <span class="badge">Shared Overlay</span>
            </div>
            <button class="btn" id="sm-sync-toggle">${syncEnabled ? "Pause Sync" : "Resume Sync"}</button>
          </div>

          <div class="section">
            <div class="row" style="margin-bottom:6px">
              <span style="font-size:11px;color:#a1a1aa">Universal Session</span>
              <span class="badge">${escapeHtml(adapter.config.providerId)}</span>
            </div>
            <select id="sm-session-select" aria-label="Active Universal Session">
              <option value="">-- Select universal session --</option>
              ${sessions
                .map(
                  (s) =>
                    `<option value="${escapeHtml(s.session_id)}" ${s.session_id === activeSessionId ? "selected" : ""}>${escapeHtml(s.title)}</option>`,
                )
                .join("")}
            </select>
            <div class="row" style="margin-top:8px">
              <button class="btn primary" id="sm-prepare-ctx">Prepare Handoff Context</button>
              <button class="btn" id="sm-capture-now">Capture Now</button>
            </div>
            <div style="margin-top:8px">
              <div class="row" style="font-size:10px;color:#a1a1aa">
                <span>Est. Context Budget: ${tokenEst} / 8192 tok</span>
                <span>Queued Offline: ${queuedCount}</span>
              </div>
              <div class="budget-bar"><div class="budget-fill"></div></div>
            </div>
            ${
              previewContext
                ? `<div class="preview-box">
                    <div class="row">
                      <strong>Authorize Context Transfer</strong>
                      <span class="badge">~${previewContext.estimated_tokens} tok</span>
                    </div>
                    <div style="color:#a1a1aa;margin-top:4px">
                      Included: ${previewContext.included_messages.length} · Excluded: ${previewContext.excluded_message_ids.length} · Never auto-submits.
                    </div>
                    <div class="preview-text">${escapeHtml(previewContext.formatted_prompt)}</div>
                    <div class="row">
                      <button class="btn primary" id="sm-confirm-prepare">Insert into Editor</button>
                      <button class="btn" id="sm-cancel-preview">Cancel</button>
                    </div>
                  </div>`
                : ""
            }
          </div>

          <div class="timeline" id="sm-timeline">
            ${
              messages.length === 0
                ? `<div class="notice">No shared messages captured yet. Messages displayed here belong to SessionMesh Shared Context (not native provider history).</div>`
                : messages
                    .map(
                      (m) => `
                      <div class="msg">
                        <div class="msg-meta">
                          <span><strong>${escapeHtml(m.role.toUpperCase())}</strong> · ${escapeHtml(m.provider_id)}</span>
                          <span>#${m.logical_clock}</span>
                        </div>
                        <div class="msg-body">${escapeHtml(m.plain_text)}</div>
                      </div>`,
                    )
                    .join("")
            }
          </div>

          <div class="section" style="border-bottom:none;font-size:10px;color:#71717a">
            ${escapeHtml(statusMessage)} · Adapter: ${health.healthy ? "Healthy" : "Waiting for DOM"}
          </div>
        </aside>
      `;

      shadow.getElementById("sm-toggle")?.addEventListener("click", () => {
        sidebarOpen = !sidebarOpen;
        render();
      });
      shadow.getElementById("sm-sync-toggle")?.addEventListener("click", () => {
        syncEnabled = !syncEnabled;
        browser.runtime.sendMessage({ type: "sm:save_settings", patch: { syncEnabled } }).then(() => {
          statusMessage = syncEnabled ? "Sync active" : "Sync paused by user";
          render();
        });
      });
      shadow.getElementById("sm-session-select")?.addEventListener("change", (e) => {
        const sid = (e.target as HTMLSelectElement).value || null;
        const found = sessions.find((s) => s.session_id === sid);
        activeSessionId = sid;
        activeBranchId = found?.active_branch_id ?? null;
        browser.runtime
          .sendMessage({
            type: "sm:save_settings",
            patch: { activeSessionId, activeBranchId },
          })
          .then(() => refreshState());
      });
      shadow.getElementById("sm-capture-now")?.addEventListener("click", () => {
        scanAndSync();
      });
      shadow.getElementById("sm-prepare-ctx")?.addEventListener("click", () => {
        statusMessage = "Compiling context preview...";
        render();
        browser.runtime
          .sendMessage({
            type: "sm:compile_context",
            targetProvider: adapter.config.providerId,
            policy: "full",
            tokenBudget: 8192,
          })
          .then((resp: { ok?: boolean; compiled?: CompiledContext; error?: string } | undefined) => {
            if (resp?.ok && resp.compiled) {
              previewContext = resp.compiled;
              statusMessage = "Review context preview and confirm to insert into editor";
            } else {
              statusMessage = resp?.error || "Failed to compile context";
            }
            render();
          });
      });
      shadow.getElementById("sm-confirm-prepare")?.addEventListener("click", () => {
        if (!previewContext) return;
        const res = adapter.prepareContextInEditor(document, previewContext.formatted_prompt);
        statusMessage = res.ok
          ? "Prepared context in prompt editor (not submitted — review and press Send)."
          : res.reason || "Could not insert into editor.";
        previewContext = null;
        render();
      });
      shadow.getElementById("sm-cancel-preview")?.addEventListener("click", () => {
        previewContext = null;
        statusMessage = "Context transfer cancelled";
        render();
      });
    };

    const refreshState = () => {
      browser.runtime
        .sendMessage({ type: "sm:get_state" })
        .then(
          (
            resp:
              | {
                  ok?: boolean;
                  runtimeOnline?: boolean;
                  queuedCount?: number;
                  settings?: {
                    syncEnabled?: boolean;
                    activeSessionId?: string | null;
                    activeBranchId?: string | null;
                  };
                  sessions?: Session[];
                  messages?: Message[];
                }
              | undefined,
          ) => {
            if (!resp?.ok) {
              runtimeOnline = false;
              statusMessage = "Local SessionMesh runtime unreachable";
              render();
              return;
            }
            runtimeOnline = Boolean(resp.runtimeOnline);
            queuedCount = resp.queuedCount ?? 0;
            syncEnabled = Boolean(resp.settings?.syncEnabled ?? true);
            activeSessionId = resp.settings?.activeSessionId ?? null;
            activeBranchId = resp.settings?.activeBranchId ?? null;
            sessions = resp.sessions ?? [];
            messages = resp.messages ?? [];
            statusMessage = runtimeOnline
              ? "Connected to local runtime"
              : "Offline (queuing locally)";
            render();
          },
        )
        .catch(() => {
          runtimeOnline = false;
          render();
        });
    };

    const scanAndSync = () => {
      if (!syncEnabled || !activeSessionId || !activeBranchId) return;
      const events = adapter.collectNewEvents(
        document,
        window.location.href,
        activeSessionId,
        activeBranchId,
        originId,
        logicalClock,
      );
      for (const ev of events) {
        logicalClock = Math.max(logicalClock + 1, ev.logical_clock);
        browser.runtime
          .sendMessage({ type: "sm:ingest_event", event: ev })
          .then((resp: { ok?: boolean; queued?: boolean } | undefined) => {
            if (resp?.queued) {
              queuedCount += 1;
              statusMessage = "Offline: event queued in IndexedDB";
              render();
            } else if (resp?.ok) {
              refreshState();
            }
          });
      }
    };

    // Debounced MutationObserver to minimize main-thread impact during streaming
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;
    const observer = new MutationObserver(() => {
      if (debounceTimer) clearTimeout(debounceTimer);
      debounceTimer = setTimeout(() => scanAndSync(), 600);
    });
    observer.observe(document.body, { childList: true, subtree: true, characterData: true });

    // SPA navigation detection
    let lastHref = window.location.href;
    setInterval(() => {
      if (window.location.href !== lastHref) {
        lastHref = window.location.href;
        scanAndSync();
      }
    }, 1500);

    // Live updates from background service worker WebSocket
    browser.runtime.onMessage.addListener((msg: { type?: string }) => {
      if (msg?.type === "sm:event" || msg?.type === "sm:connection") {
        refreshState();
      }
    });

    refreshState();
  },
});
