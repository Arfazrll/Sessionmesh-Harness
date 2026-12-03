import { describe, expect, it } from "vitest";
import {
  buildExportArchiveJson,
  compileContextForProvider,
  createInitialPreviewState,
  createSession,
  forkActiveSessionBranch,
  getActiveBranchMessages,
  resolveHandoff,
  sendSimulatedMessage,
  toggleMessageExclusion,
  toggleSyncPause,
} from "@/services/previewEngine";

describe("previewEngine deterministic simulation", () => {
  it("creates sessions, captures normalized messages, and maintains logical clock ordering", () => {
    let st = createInitialPreviewState();
    st = createSession(st, "Distributed Sync Test", "Use SQLite WAL");
    expect(st.sessions[0].title).toBe("Distributed Sync Test");

    st = sendSimulatedMessage(st, "How do we order concurrent events?");
    const msgs = getActiveBranchMessages(st);
    expect(msgs.length).toBe(2);
    expect(msgs[0].role).toBe("user");
    expect(msgs[1].role).toBe("assistant");
    expect(msgs[1].logicalClock).toBeGreaterThan(msgs[0].logicalClock);
    expect(msgs[1].content).toContain("[Simulated Claude Response]");
  });

  it("compiles context skipping excluded messages and supports handoff approve & cancel", () => {
    let st = createInitialPreviewState();
    const firstMsgId = getActiveBranchMessages(st)[0].id;
    st = toggleMessageExclusion(st, firstMsgId);

    const { nextState, pkg } = compileContextForProvider(st, "gemini");
    expect(pkg.includedCount).toBe(1);
    expect(pkg.excludedCount).toBe(1);
    expect(pkg.formattedPrompt).toContain("<sessionmesh_context_transcript>");

    // Cancel preserves activeProvider
    const cancelled = resolveHandoff(nextState, false);
    expect(cancelled.activeProvider).toBe("claude");
    expect(cancelled.events[0].status).toBe("cancelled");

    // Approve switches to destination provider
    const { nextState: compiled2 } = compileContextForProvider(cancelled, "gemini");
    const approved = resolveHandoff(compiled2, true);
    expect(approved.activeProvider).toBe("gemini");
    expect(approved.lastAppliedHandoff?.targetProvider).toBe("gemini");
  });

  it("queues events while paused and replays them upon resume", () => {
    let st = createInitialPreviewState();
    st = toggleSyncPause(st);
    expect(st.syncPaused).toBe(true);

    st = sendSimulatedMessage(st, "Offline captured turn");
    expect(st.queuedEvents.length).toBe(2);

    st = toggleSyncPause(st);
    expect(st.syncPaused).toBe(false);
    expect(st.queuedEvents.length).toBe(0);
    expect(st.events[0].eventType).toBe("sync.resumed");
  });

  it("forks branches non-destructively and exports valid JSON archive", () => {
    let st = createInitialPreviewState();
    const originalCount = getActiveBranchMessages(st).length;
    st = forkActiveSessionBranch(st, "gemini-branch");
    expect(st.sessions[0].branches.length).toBe(2);
    expect(getActiveBranchMessages(st).length).toBe(originalCount);

    const exported = JSON.parse(buildExportArchiveJson(st));
    expect(exported.manifest.format).toBe("sessionmesh-archive-v1");
    expect(exported.manifest.secrets_stripped).toBe(true);
    expect(exported.manifest.branch_count).toBe(2);
  });
});
