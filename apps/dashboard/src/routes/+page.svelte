<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { apiFetch, store, type DashboardState, type NavPage } from "$lib/store";
  import WorkspaceAndContext from "$lib/views/WorkspaceAndContext.svelte";
  import InfraAndGovernance from "$lib/views/InfraAndGovernance.svelte";
  import SystemViews from "$lib/views/SystemViews.svelte";
  import {
    LayoutDashboard,
    MessageSquareCode,
    FolderKanban,
    Activity,
    Cpu,
    FileCode2,
    Brain,
    Package,
    GitBranch,
    Radio,
    Terminal,
    ShieldCheck,
    Settings,
    Rocket,
    BookOpen,
    Sun,
    Moon,
    RefreshCw,
  } from "lucide-svelte";

  let s = $state<DashboardState>(null as unknown as DashboardState);
  const unsub = store.subscribe((v) => {
    s = v;
  });

  let ws: WebSocket | null = null;

  const navItems: Array<{ id: NavPage; label: string; icon: typeof LayoutDashboard }> = [
    { id: "overview", label: "Overview", icon: LayoutDashboard },
    { id: "workspace", label: "Universal Workspace", icon: MessageSquareCode },
    { id: "sessions", label: "Session Explorer", icon: FolderKanban },
    { id: "timeline", label: "Live Timeline", icon: Activity },
    { id: "providers", label: "Provider Manager", icon: Cpu },
    { id: "context", label: "Context Inspector", icon: FileCode2 },
    { id: "memory", label: "Shared Memory", icon: Brain },
    { id: "artifacts", label: "Artifact Explorer", icon: Package },
    { id: "branches", label: "Branches & Checkpoints", icon: GitBranch },
    { id: "sync", label: "Sync Monitor", icon: Radio },
    { id: "devtools", label: "Developer Tools", icon: Terminal },
    { id: "security", label: "Security & Privacy", icon: ShieldCheck },
    { id: "settings", label: "Settings", icon: Settings },
    { id: "onboarding", label: "Onboarding", icon: Rocket },
    { id: "docs", label: "Documentation", icon: BookOpen },
  ];

  async function refreshAll() {
    try {
      const health = await apiFetch<DashboardState["health"]>(s.runtimeUrl, "", "/health");
      store.update((st) => ({ ...st, health, connected: true, error: null }));

      if (!s.authToken) return;

      const [sessRes, provRes, memRes, artRes, evRes, syncRes, transRes, auditRes] =
        await Promise.all([
          apiFetch<{ sessions: DashboardState["sessions"] }>(s.runtimeUrl, s.authToken, "/sessions"),
          apiFetch<{ providers: DashboardState["providers"] }>(s.runtimeUrl, s.authToken, "/providers"),
          apiFetch<{ memory: DashboardState["memory"] }>(s.runtimeUrl, s.authToken, "/memory"),
          apiFetch<{ artifacts: DashboardState["artifacts"]; total_disk_bytes: number }>(
            s.runtimeUrl,
            s.authToken,
            "/artifacts",
          ),
          apiFetch<{ events: DashboardState["recentEvents"] }>(
            s.runtimeUrl,
            s.authToken,
            "/events/recent?limit=100",
          ),
          apiFetch<Record<string, unknown>>(s.runtimeUrl, s.authToken, "/sync/status"),
          apiFetch<{ transfers: DashboardState["transfers"] }>(
            s.runtimeUrl,
            s.authToken,
            "/context/transfers",
          ),
          apiFetch<{ audit_logs: DashboardState["auditLogs"] }>(
            s.runtimeUrl,
            s.authToken,
            "/audit-logs",
          ),
        ]);

      let activeSid = s.activeSessionId;
      let activeBid = s.activeBranchId;
      if (!activeSid && sessRes.sessions.length > 0) {
        activeSid = sessRes.sessions[0].session_id;
        activeBid = sessRes.sessions[0].active_branch_id;
      }

      let messages: DashboardState["messages"] = [];
      let branches: DashboardState["branches"] = [];
      let checkpoints: DashboardState["checkpoints"] = [];
      if (activeSid) {
        const [msgR, brR, cpR] = await Promise.all([
          apiFetch<{ messages: DashboardState["messages"] }>(
            s.runtimeUrl,
            s.authToken,
            `/sessions/${activeSid}/messages${activeBid ? `?branch_id=${activeBid}` : ""}`,
          ),
          apiFetch<{ branches: DashboardState["branches"] }>(
            s.runtimeUrl,
            s.authToken,
            `/sessions/${activeSid}/branches`,
          ),
          apiFetch<{ checkpoints: DashboardState["checkpoints"] }>(
            s.runtimeUrl,
            s.authToken,
            `/sessions/${activeSid}/checkpoints`,
          ),
        ]);
        messages = msgR.messages;
        branches = brR.branches;
        checkpoints = cpR.checkpoints;
      }

      store.update((st) => ({
        ...st,
        sessions: sessRes.sessions,
        activeSessionId: activeSid,
        activeBranchId: activeBid,
        providers: provRes.providers,
        memory: memRes.memory,
        artifacts: artRes.artifacts,
        artifactDiskBytes: artRes.total_disk_bytes,
        recentEvents: evRes.events,
        syncStatus: syncRes,
        transfers: transRes.transfers,
        auditLogs: auditRes.audit_logs,
        messages,
        branches,
        checkpoints,
      }));
      connectWs();
    } catch (err) {
      store.update((st) => ({
        ...st,
        connected: false,
        error: err instanceof Error ? err.message : String(err),
      }));
    }
  }

  function connectWs() {
    if (!s.authToken || typeof WebSocket === "undefined") return;
    if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) return;
    const base = s.runtimeUrl.replace(/^http/, "ws");
    const params = new URLSearchParams({ token: s.authToken });
    if (s.activeSessionId) params.set("session_id", s.activeSessionId);
    ws = new WebSocket(`${base}/api/v1/ws?${params.toString()}`);
    ws.onopen = () => store.update((st) => ({ ...st, wsLive: true }));
    ws.onclose = () => {
      store.update((st) => ({ ...st, wsLive: false }));
      ws = null;
    };
    ws.onmessage = (ev) => {
      try {
        const frame = JSON.parse(String(ev.data));
        if (frame.type === "event") {
          if (frame.event?.event_type === "message.delta") {
            const delta = frame.event?.payload?.delta || "";
            store.update((st) => ({ ...st, streamingText: st.streamingText + delta }));
          } else {
            refreshAll();
          }
        }
      } catch {
        // ignore
      }
    };
  }

  function toggleTheme() {
    store.update((st) => {
      const next = !st.darkMode;
      if (typeof document !== "undefined") {
        document.documentElement.classList.toggle("dark", next);
      }
      return { ...st, darkMode: next };
    });
  }

  onMount(() => {
    refreshAll();
  });

  onDestroy(() => {
    unsub();
    if (ws) ws.close();
  });
</script>

<div class="flex h-screen overflow-hidden">
  <!-- Left Navigation Rail -->
  <aside
    class="flex w-56 shrink-0 flex-col border-r border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-950"
    aria-label="Primary Navigation"
  >
    <div class="flex items-center gap-2 border-b border-zinc-200 px-4 py-3 dark:border-zinc-800">
      <div class="h-6 w-6 rounded bg-violet-600 flex items-center justify-center font-mono text-xs font-bold text-white">
        SM
      </div>
      <div>
        <div class="font-display text-sm font-bold leading-none">SessionMesh</div>
        <div class="text-[10px] text-zinc-500">USP v1.0.0 Local Harness</div>
      </div>
    </div>

    <nav class="flex-1 overflow-y-auto p-2 space-y-0.5">
      {#each navItems as item}
        {@const Icon = item.icon}
        <button
          class="flex w-full items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left text-xs font-medium transition-colors cursor-pointer {s.activePage === item.id
            ? 'bg-violet-600/15 text-violet-600 dark:text-violet-400'
            : 'text-zinc-600 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:bg-zinc-900'}"
          onclick={() => store.update((st) => ({ ...st, activePage: item.id }))}
        >
          <Icon class="h-3.5 w-3.5 shrink-0" />
          <span class="truncate">{item.label}</span>
        </button>
      {/each}
    </nav>

    <div class="border-t border-zinc-200 p-3 text-[11px] dark:border-zinc-800">
      <div class="flex items-center justify-between">
        <span class="flex items-center gap-1.5">
          <span class="h-2 w-2 rounded-full {s.connected ? 'bg-emerald-500' : 'bg-red-500'}"></span>
          {s.connected ? "Runtime Online" : "Offline"}
        </span>
        <span class="font-mono text-[10px] text-zinc-500">{s.wsLive ? "WS Live" : "HTTP"}</span>
      </div>
    </div>
  </aside>

  <!-- Main Column -->
  <div class="flex flex-1 flex-col overflow-hidden">
    <header class="flex items-center justify-between gap-3 border-b border-zinc-200 bg-white px-4 py-2.5 dark:border-zinc-800 dark:bg-zinc-950">
      <div class="flex items-center gap-2">
        <label class="text-[11px] text-zinc-500" for="global-session-sel">Active Session</label>
        <select
          id="global-session-sel"
          class="input w-64"
          value={s.activeSessionId ?? ""}
          onchange={(e) => {
            const sid = (e.target as HTMLSelectElement).value || null;
            const found = s.sessions.find((x) => x.session_id === sid);
            store.update((st) => ({
              ...st,
              activeSessionId: sid,
              activeBranchId: found?.active_branch_id ?? null,
            }));
            refreshAll();
          }}
        >
          <option value="">-- No session selected --</option>
          {#each s.sessions as sess}
            <option value={sess.session_id}>{sess.title}</option>
          {/each}
        </select>
      </div>

      <div class="flex items-center gap-2">
        <button class="btn" onclick={refreshAll} aria-label="Refresh data">
          <RefreshCw class="h-3.5 w-3.5" />
        </button>
        <button class="btn" onclick={toggleTheme} aria-label="Toggle theme">
          {#if s.darkMode}
            <Sun class="h-3.5 w-3.5" />
          {:else}
            <Moon class="h-3.5 w-3.5" />
          {/if}
        </button>
      </div>
    </header>

    {#if s.error}
      <div class="border-b border-red-500/30 bg-red-500/10 px-4 py-2 text-xs text-red-400">
        {s.error}
      </div>
    {/if}

    <main class="flex-1 overflow-y-auto p-4">
      {#if s.activePage === "workspace" || s.activePage === "timeline" || s.activePage === "context"}
        <WorkspaceAndContext state={s} {refreshAll} />
      {:else if s.activePage === "providers" || s.activePage === "memory" || s.activePage === "artifacts" || s.activePage === "branches" || s.activePage === "sync"}
        <InfraAndGovernance state={s} {refreshAll} />
      {:else}
        <SystemViews state={s} {refreshAll} />
      {/if}
    </main>
  </div>
</div>
