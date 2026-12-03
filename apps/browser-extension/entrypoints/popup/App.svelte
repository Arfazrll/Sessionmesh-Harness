<script lang="ts">
  import { onMount } from "svelte";
  import type { Session } from "@sessionmesh/protocol-types";

  let runtimeUrl = $state("http://127.0.0.1:4180");
  let authToken = $state("");
  let activeSessionId = $state("");
  let syncEnabled = $state(true);
  let runtimeOnline = $state(false);
  let wsConnected = $state(false);
  let queuedCount = $state(0);
  let sessions = $state<Session[]>([]);
  let newSessionTitle = $state("");
  let status = $state("Loading...");

  function loadState() {
    browser.runtime.sendMessage({ type: "sm:get_state" }).then((resp: any) => {
      if (!resp?.ok) {
        status = resp?.error || "Unable to reach background worker";
        return;
      }
      runtimeUrl = resp.settings.runtimeUrl;
      authToken = resp.settings.authToken;
      activeSessionId = resp.settings.activeSessionId || "";
      syncEnabled = resp.settings.syncEnabled;
      runtimeOnline = resp.runtimeOnline;
      wsConnected = resp.wsConnected;
      queuedCount = resp.queuedCount;
      sessions = resp.sessions || [];
      status = runtimeOnline ? "Connected to local runtime" : "Local runtime offline";
    });
  }

  function saveConfig() {
    const selected = sessions.find((s) => s.session_id === activeSessionId);
    browser.runtime
      .sendMessage({
        type: "sm:save_settings",
        patch: {
          runtimeUrl,
          authToken,
          activeSessionId: activeSessionId || null,
          activeBranchId: selected?.active_branch_id || null,
          syncEnabled,
        },
      })
      .then(() => {
        status = "Saved settings";
        loadState();
      });
  }

  function createNewSession() {
    if (!newSessionTitle.trim()) return;
    browser.runtime
      .sendMessage({ type: "sm:create_session", title: newSessionTitle.trim() })
      .then((resp: any) => {
        if (resp?.ok) {
          newSessionTitle = "";
          status = "Session created & activated";
          loadState();
        } else {
          status = resp?.error || "Failed to create session";
        }
      });
  }

  onMount(loadState);
</script>

<main class="popup">
  <header class="hdr">
    <div>
      <h1>SessionMesh</h1>
      <p class="sub">One Session. Any AI. Everywhere.</p>
    </div>
    <span class="pill" class:ok={runtimeOnline}>{runtimeOnline ? "Online" : "Offline"}</span>
  </header>

  <section class="card">
    <label for="url">Local Runtime URL</label>
    <input id="url" bind:value={runtimeUrl} placeholder="http://127.0.0.1:4180" />

    <label for="tok">Bearer Auth Token</label>
    <input id="tok" type="password" bind:value={authToken} placeholder="sm_admin_..." />

    <label for="sess">Active Universal Session</label>
    <select id="sess" bind:value={activeSessionId}>
      <option value="">-- Select session --</option>
      {#each sessions as s}
        <option value={s.session_id}>{s.title}</option>
      {/each}
    </select>

    <label class="chk">
      <input type="checkbox" bind:checked={syncEnabled} />
      <span>Enable visible transcript capture</span>
    </label>

    <button class="btn primary" onclick={saveConfig}>Save & Connect</button>
  </section>

  <section class="card">
    <label for="new-title">Quick Create Universal Session</label>
    <div class="row">
      <input id="new-title" bind:value={newSessionTitle} placeholder="Architecture sync..." />
      <button class="btn" onclick={createNewSession}>Create</button>
    </div>
  </section>

  <footer class="foot">
    <span>WS: {wsConnected ? "Live" : "Idle"} · Offline Queue: {queuedCount}</span>
    <span>{status}</span>
  </footer>
</main>

<style>
  .popup { padding: 14px; display: flex; flex-direction: column; gap: 10px; font-size: 12px; }
  .hdr { display: flex; justify-content: space-between; align-items: center; }
  h1 { margin: 0; font-size: 15px; font-weight: 700; }
  .sub { margin: 2px 0 0; font-size: 11px; color: #a1a1aa; }
  .pill { font-size: 10px; padding: 3px 8px; border-radius: 99px; background: #3f1d1d; color: #fca5a5; font-weight: 600; }
  .pill.ok { background: #064e3b; color: #6ee7b7; }
  .card { background: #141418; border: 1px solid #27272a; border-radius: 8px; padding: 10px; display: flex; flex-direction: column; gap: 6px; }
  label { font-size: 11px; color: #a1a1aa; }
  input, select { background: #09090b; color: #f4f4f5; border: 1px solid #3f3f46; border-radius: 6px; padding: 6px 8px; font-size: 12px; }
  .chk { display: flex; align-items: center; gap: 6px; color: #e4e4e7; margin-top: 4px; }
  .row { display: flex; gap: 6px; }
  .row input { flex: 1; }
  .btn { background: #27272a; color: #f4f4f5; border: 1px solid #3f3f46; border-radius: 6px; padding: 7px 10px; cursor: pointer; font-weight: 600; }
  .btn.primary { background: #7c3aed; border-color: #7c3aed; color: #fff; margin-top: 4px; }
  .foot { display: flex; flex-direction: column; gap: 2px; font-size: 10px; color: #71717a; }
</style>
