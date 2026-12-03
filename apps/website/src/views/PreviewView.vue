<script setup lang="ts">
import { ref, computed, watch } from "vue";
import {
  Send,
  GitBranch,
  Pause,
  Play,
  RotateCcw,
  Download,
  ArrowRightLeft,
  Plus,
  Eye,
  EyeOff,
  Check,
  X,
} from "lucide-vue-next";
import { PREVIEW_PROVIDERS } from "@/data/content";
import type { ProviderId } from "@/types/sessionmesh";
import StatusBadge from "@/components/ui/StatusBadge.vue";
import CopyButton from "@/components/ui/CopyButton.vue";
import {
  buildExportArchiveJson,
  compileContextForProvider,
  createInitialPreviewState,
  createSession,
  estimateTokens,
  forkActiveSessionBranch,
  getActiveBranchMessages,
  getActiveSession,
  loadPreviewState,
  resolveHandoff,
  savePreviewState,
  sendSimulatedMessage,
  toggleMessageExclusion,
  toggleSyncPause,
} from "@/services/previewEngine";

const state = ref(loadPreviewState());
const promptText = ref("");
const newSessionTitle = ref("");
const newBranchName = ref("");
const handoffTarget = ref<ProviderId>("gemini");
const mobileTab = ref<"conversation" | "inspector" | "events">("conversation");
const statusAnnouncement = ref("");

watch(
  state,
  (val) => {
    savePreviewState(val);
  },
  { deep: true },
);

const activeSession = computed(() => getActiveSession(state.value));
const branchMessages = computed(() => getActiveBranchMessages(state.value));
const sharedMessagesCount = computed(
  () => branchMessages.value.filter((m) => !m.excludedFromSync).length,
);
const estimatedSessionTokens = computed(() =>
  branchMessages.value
    .filter((m) => !m.excludedFromSync)
    .reduce((acc, m) => acc + estimateTokens(m.content), 0),
);

function selectProvider(id: ProviderId) {
  state.value = { ...state.value, activeProvider: id };
  if (handoffTarget.value === id) {
    const alt = PREVIEW_PROVIDERS.find((p) => p.id !== id);
    if (alt) handoffTarget.value = alt.id;
  }
  statusAnnouncement.value = `Switched active provider view to ${id}.`;
}

function handleCreateSession() {
  if (!newSessionTitle.value.trim()) return;
  state.value = createSession(state.value, newSessionTitle.value);
  statusAnnouncement.value = `Created simulated session ${newSessionTitle.value}.`;
  newSessionTitle.value = "";
}

function handleSend() {
  if (!promptText.value.trim()) return;
  state.value = sendSimulatedMessage(state.value, promptText.value);
  promptText.value = "";
  statusAnnouncement.value = `Captured prompt and generated simulated ${state.value.activeProvider} response.`;
}

function handlePrepareHandoff() {
  const { nextState, pkg } = compileContextForProvider(state.value, handoffTarget.value);
  state.value = nextState;
  mobileTab.value = "inspector";
  statusAnnouncement.value = `Compiled ${pkg.includedCount} messages (~${pkg.estimatedTokens} est. tokens) for ${pkg.targetProvider}. Review and approve or cancel.`;
}

function handleApproveHandoff(approve: boolean) {
  state.value = resolveHandoff(state.value, approve);
  statusAnnouncement.value = approve
    ? `Handoff approved and prepared in ${state.value.activeProvider}.`
    : "Handoff cancelled.";
}

function handleTogglePause() {
  state.value = toggleSyncPause(state.value);
  statusAnnouncement.value = state.value.syncPaused
    ? "Synchronization paused; events are queuing locally."
    : "Synchronization resumed and queued events replayed.";
}

function handleFork() {
  state.value = forkActiveSessionBranch(state.value, newBranchName.value);
  newBranchName.value = "";
  statusAnnouncement.value = `Forked branch ${activeSession.value.branches.at(-1)?.name}.`;
}

function switchBranch(branchId: string) {
  state.value = {
    ...state.value,
    sessions: state.value.sessions.map((s) =>
      s.sessionId === activeSession.value.sessionId ? { ...s, activeBranchId: branchId } : s,
    ),
  };
}

function handleToggleExclude(msgId: string) {
  state.value = toggleMessageExclusion(state.value, msgId);
}

function handleReset() {
  state.value = createInitialPreviewState();
  statusAnnouncement.value = "Reset demonstration to initial universal session state.";
}

function handleExportJson() {
  const json = buildExportArchiveJson(state.value);
  const blob = new Blob([json], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `${activeSession.value.title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.sessionmesh.json`;
  a.click();
  URL.revokeObjectURL(url);
  statusAnnouncement.value = "Exported demonstration session as JSON archive.";
}
</script>

<template>
  <div class="py-8 sm:py-10">
    <div class="editorial-container space-y-5">
      <!-- Transparent Simulation Notice -->
      <div
        class="flex flex-col gap-3 rounded-panel border border-status-warn/40 bg-surface px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
        role="note"
      >
        <div class="space-y-0.5">
          <div class="font-mono text-[11px] uppercase tracking-wider text-status-warn">
            Interactive Product Simulation
          </div>
          <p class="text-[13px] text-ink-secondary">
            Interactive product simulation. No external AI accounts or API keys are connected. All
            state stays local in your browser.
          </p>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-tech border border-border bg-base px-3 py-1.5 font-mono text-[12px] text-ink-secondary transition-colors hover:border-sage hover:text-ink"
            @click="handleTogglePause"
          >
            <Play v-if="state.syncPaused" class="h-3.5 w-3.5 text-status-ok" aria-hidden="true" />
            <Pause v-else class="h-3.5 w-3.5 text-status-warn" aria-hidden="true" />
            <span>{{ state.syncPaused ? "Resume sync" : "Pause sync" }}</span>
          </button>

          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-tech border border-border bg-base px-3 py-1.5 font-mono text-[12px] text-ink-secondary transition-colors hover:border-sage hover:text-ink"
            @click="handleExportJson"
          >
            <Download class="h-3.5 w-3.5" aria-hidden="true" />
            <span>Export JSON</span>
          </button>

          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-tech border border-border bg-base px-3 py-1.5 font-mono text-[12px] text-ink-secondary transition-colors hover:border-sage hover:text-ink"
            @click="handleReset"
          >
            <RotateCcw class="h-3.5 w-3.5" aria-hidden="true" />
            <span>Reset demo</span>
          </button>
        </div>
      </div>

      <!-- Screen reader live status region -->
      <div class="sr-only" role="status" aria-live="polite">{{ statusAnnouncement }}</div>

      <!-- Mobile Workspace View Switcher -->
      <div
        class="grid grid-cols-3 gap-1 rounded-panel border border-border bg-surface p-1 lg:hidden"
        role="tablist"
        aria-label="Preview panels"
      >
        <button
          type="button"
          role="tab"
          :aria-selected="mobileTab === 'conversation'"
          class="rounded-tech py-2 font-mono text-[11px]"
          :class="mobileTab === 'conversation' ? 'bg-elevated text-ink' : 'text-ink-muted'"
          @click="mobileTab = 'conversation'"
        >
          Workspace
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="mobileTab === 'inspector'"
          class="rounded-tech py-2 font-mono text-[11px]"
          :class="mobileTab === 'inspector' ? 'bg-elevated text-ink' : 'text-ink-muted'"
          @click="mobileTab = 'inspector'"
        >
          Context &amp; Meta
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="mobileTab === 'events'"
          class="rounded-tech py-2 font-mono text-[11px]"
          :class="mobileTab === 'events' ? 'bg-elevated text-ink' : 'text-ink-muted'"
          @click="mobileTab = 'events'"
        >
          Events ({{ state.events.length }})
        </button>
      </div>

      <!-- Main Preview Grid -->
      <div class="grid grid-cols-1 gap-4 lg:grid-cols-12">
        <!-- Left Sidebar: Sessions & Branches -->
        <aside
          class="space-y-4 rounded-preview border border-border bg-surface p-4 lg:col-span-3"
          aria-label="Universal Sessions and Branches"
        >
          <div class="flex items-center justify-between border-b border-border pb-2.5">
            <h1 class="font-mono text-[12px] font-medium uppercase tracking-wider text-ink">
              Sessions
            </h1>
            <StatusBadge :status="state.syncPaused ? 'queued_offline' : 'acknowledged'" />
          </div>

          <form class="flex gap-1.5" @submit.prevent="handleCreateSession">
            <label for="new-preview-session" class="sr-only">New simulated session title</label>
            <input
              id="new-preview-session"
              v-model="newSessionTitle"
              type="text"
              placeholder="New session title..."
              class="w-full rounded-tech border border-border bg-base px-2.5 py-1.5 text-[12px] text-ink placeholder:text-ink-muted"
            />
            <button
              type="submit"
              class="inline-flex shrink-0 items-center justify-center rounded-tech border border-border bg-elevated px-2.5 text-ink hover:border-sage"
              aria-label="Create simulated session"
            >
              <Plus class="h-4 w-4" aria-hidden="true" />
            </button>
          </form>

          <ul class="space-y-1.5">
            <li v-for="sess in state.sessions" :key="sess.sessionId">
              <button
                type="button"
                class="w-full rounded-tech border px-3 py-2 text-left transition-colors"
                :class="
                  sess.sessionId === state.activeSessionId
                    ? 'border-sage bg-elevated text-ink'
                    : 'border-transparent bg-base/60 text-ink-secondary hover:border-border'
                "
                @click="state = { ...state, activeSessionId: sess.sessionId, pendingHandoff: null }"
              >
                <div class="truncate text-[13px] font-medium">{{ sess.title }}</div>
                <div class="mt-0.5 font-mono text-[10px] text-ink-muted">
                  {{ sess.branches.length }} branch(es) · {{ sess.sessionId.slice(0, 12) }}
                </div>
              </button>
            </li>
          </ul>

          <!-- Branching Controls -->
          <div class="space-y-2.5 border-t border-border pt-4">
            <div class="flex items-center gap-1.5 font-mono text-[11px] uppercase tracking-wider text-ink-muted">
              <GitBranch class="h-3.5 w-3.5 text-sage" aria-hidden="true" />
              <span>Branches</span>
            </div>

            <div class="space-y-1">
              <button
                v-for="b in activeSession.branches"
                :key="b.branchId"
                type="button"
                class="flex w-full items-center justify-between rounded-tech border px-2.5 py-1.5 font-mono text-[11px]"
                :class="
                  b.branchId === activeSession.activeBranchId
                    ? 'border-sage bg-sage-surface text-ink'
                    : 'border-border bg-base text-ink-muted hover:text-ink'
                "
                @click="switchBranch(b.branchId)"
              >
                <span>{{ b.name }}</span>
                <span v-if="b.branchId === activeSession.activeBranchId">active</span>
              </button>
            </div>

            <form class="flex gap-1.5" @submit.prevent="handleFork">
              <label for="fork-branch-name" class="sr-only">New branch name</label>
              <input
                id="fork-branch-name"
                v-model="newBranchName"
                type="text"
                placeholder="Fork branch name..."
                class="w-full rounded-tech border border-border bg-base px-2.5 py-1.5 font-mono text-[11px] text-ink placeholder:text-ink-muted"
              />
              <button
                type="submit"
                class="shrink-0 rounded-tech border border-border bg-elevated px-2.5 font-mono text-[11px] text-ink hover:border-sage"
              >
                Fork
              </button>
            </form>
          </div>

          <!-- Queued Offline Events Notice -->
          <div
            v-if="state.queuedEvents.length > 0"
            class="rounded-tech border border-status-warn/40 bg-base p-3 font-mono text-[11px]"
          >
            <div class="text-status-warn">
              Offline Queue: {{ state.queuedEvents.length }} pending event(s)
            </div>
            <p class="mt-1 text-ink-muted">
              Resume synchronization to replay queued events with deduplication.
            </p>
          </div>
        </aside>

        <!-- Center Panel: Provider Tabs + Shared Conversation + Composer -->
        <section
          class="flex flex-col rounded-preview border border-border bg-surface lg:col-span-5"
          :class="mobileTab !== 'conversation' ? 'hidden lg:flex' : 'flex'"
          aria-label="Shared conversation workspace"
        >
          <!-- Provider Switcher Tabs -->
          <div
            class="flex flex-wrap items-center justify-between gap-2 border-b border-border p-3"
          >
            <div class="flex flex-wrap gap-1" role="tablist" aria-label="Select AI provider">
              <button
                v-for="p in PREVIEW_PROVIDERS"
                :key="p.id"
                type="button"
                role="tab"
                :aria-selected="state.activeProvider === p.id"
                class="rounded-tech border px-2.5 py-1.5 font-mono text-[12px] transition-colors"
                :class="
                  state.activeProvider === p.id
                    ? 'border-sage bg-elevated font-medium text-ink'
                    : 'border-border bg-base text-ink-muted hover:text-ink'
                "
                @click="selectProvider(p.id)"
              >
                {{ p.name }}
              </button>
            </div>
            <span class="font-mono text-[11px] text-ink-muted">
              clk:{{ state.logicalClock }}
            </span>
          </div>

          <!-- Handoff Action Strip -->
          <div
            class="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-base/60 px-3 py-2"
          >
            <div class="flex items-center gap-2 font-mono text-[11px] text-ink-secondary">
              <ArrowRightLeft class="h-3.5 w-3.5 text-sage" aria-hidden="true" />
              <label for="handoff-dest">Handoff to</label>
              <select
                id="handoff-dest"
                v-model="handoffTarget"
                class="rounded-tech border border-border bg-base px-2 py-1 font-mono text-[11px] text-ink"
              >
                <option v-for="p in PREVIEW_PROVIDERS" :key="p.id" :value="p.id">
                  {{ p.name }} ({{ p.adapterId }})
                </option>
              </select>
            </div>

            <button
              type="button"
              class="rounded-tech border border-sage bg-sage-surface px-3 py-1 font-mono text-[11px] font-medium text-ink transition-colors hover:bg-elevated"
              @click="handlePrepareHandoff"
            >
              Prepare context handoff
            </button>
          </div>

          <!-- Messages List -->
          <div class="flex-1 space-y-3 overflow-y-auto p-4" style="max-height: 460px">
            <div v-if="branchMessages.length === 0" class="py-10 text-center text-[13px] text-ink-muted">
              No messages in this session branch yet. Enter a prompt below to simulate capture.
            </div>

            <article
              v-for="msg in branchMessages"
              :key="msg.id"
              class="rounded-panel border p-3.5 text-[13px] leading-relaxed"
              :class="
                msg.excludedFromSync
                  ? 'border-dashed border-status-warn/50 bg-base/40 opacity-75'
                  : msg.role === 'user'
                    ? 'border-border bg-base'
                    : 'border-sage/35 bg-elevated/50'
              "
            >
              <div class="mb-1.5 flex flex-wrap items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-wider">
                <div class="flex items-center gap-2">
                  <span class="text-ink">{{ msg.role }}</span>
                  <span class="text-sage">{{ msg.providerId }}-web</span>
                  <span class="text-ink-muted">clk:{{ msg.logicalClock }}</span>
                  <span v-if="msg.excludedFromSync" class="text-status-warn">Excluded</span>
                </div>

                <button
                  type="button"
                  class="inline-flex items-center gap-1 rounded-tech border border-border bg-surface px-2 py-0.5 text-[10px] text-ink-muted hover:text-ink"
                  :aria-label="
                    msg.excludedFromSync
                      ? 'Include message in cross-provider sync'
                      : 'Exclude message from cross-provider sync'
                  "
                  @click="handleToggleExclude(msg.id)"
                >
                  <Eye v-if="msg.excludedFromSync" class="h-3 w-3" aria-hidden="true" />
                  <EyeOff v-else class="h-3 w-3" aria-hidden="true" />
                  <span>{{ msg.excludedFromSync ? "Include" : "Exclude" }}</span>
                </button>
              </div>
              <p class="whitespace-pre-wrap text-ink-secondary">{{ msg.content }}</p>
            </article>
          </div>

          <!-- Prompt Input -->
          <form class="border-t border-border p-3" @submit.prevent="handleSend">
            <label for="preview-prompt" class="sr-only">Enter simulated message</label>
            <div class="flex gap-2">
              <input
                id="preview-prompt"
                v-model="promptText"
                type="text"
                :placeholder="`Send a message in ${state.activeProvider} (simulated)...`"
                class="w-full rounded-tech border border-border bg-base px-3 py-2 text-[13px] text-ink placeholder:text-ink-muted"
              />
              <button
                type="submit"
                class="inline-flex shrink-0 items-center gap-1.5 rounded-tech bg-ink px-4 py-2 text-[13px] font-medium text-base transition-opacity hover:opacity-90"
              >
                <Send class="h-3.5 w-3.5" aria-hidden="true" />
                <span>Send</span>
              </button>
            </div>
          </form>
        </section>

        <!-- Right Panel: Context Inspector + Event Stream -->
        <aside class="space-y-4 lg:col-span-4">
          <!-- Context Inspector & Approval Card -->
          <div
            class="rounded-preview border border-border bg-surface p-4 space-y-3"
            :class="mobileTab === 'events' ? 'hidden lg:block' : 'block'"
          >
            <div class="flex items-center justify-between border-b border-border pb-2.5">
              <h2 class="font-mono text-[12px] font-medium uppercase tracking-wider text-ink">
                Context Inspector
              </h2>
              <span class="font-mono text-[11px] text-sage">
                ~{{ estimatedSessionTokens }} est. tok
              </span>
            </div>

            <!-- Metadata Summary -->
            <dl class="grid grid-cols-2 gap-2 rounded-tech border border-border bg-base p-3 font-mono text-[11px]">
              <div>
                <dt class="text-ink-muted">Shared Messages</dt>
                <dd class="text-ink">{{ sharedMessagesCount }} / {{ branchMessages.length }}</dd>
              </div>
              <div>
                <dt class="text-ink-muted">Active Provider</dt>
                <dd class="text-ink">{{ state.activeProvider }}-web</dd>
              </div>
              <div class="col-span-2">
                <dt class="text-ink-muted">Universal Session ID</dt>
                <dd class="truncate text-ink-secondary">{{ activeSession.sessionId }}</dd>
              </div>
            </dl>

            <!-- Pending User Consent Handoff Box -->
            <div
              v-if="state.pendingHandoff"
              class="space-y-2.5 rounded-panel border border-sage bg-elevated p-3"
              role="region"
              aria-label="Context handoff authorization"
            >
              <div class="flex items-center justify-between">
                <span class="font-mono text-[11px] uppercase tracking-wider text-sage">
                  Authorize Handoff → {{ state.pendingHandoff.targetProvider }}
                </span>
                <CopyButton :text="state.pendingHandoff.formattedPrompt" label="Copy" />
              </div>

              <div class="font-mono text-[11px] text-ink-secondary">
                Included: {{ state.pendingHandoff.includedCount }} · Excluded:
                {{ state.pendingHandoff.excludedCount }} · rev:{{ state.pendingHandoff.revisionHash }}
              </div>

              <pre
                class="max-h-36 overflow-auto rounded-tech border border-border bg-base p-2.5 font-mono text-[11px] text-ink-secondary whitespace-pre-wrap"
              >{{ state.pendingHandoff.formattedPrompt }}</pre>

              <div class="flex gap-2">
                <button
                  type="button"
                  class="inline-flex flex-1 items-center justify-center gap-1.5 rounded-tech bg-ink py-1.5 font-mono text-[11px] font-medium text-base"
                  @click="handleApproveHandoff(true)"
                >
                  <Check class="h-3.5 w-3.5" aria-hidden="true" />
                  Approve &amp; Switch
                </button>
                <button
                  type="button"
                  class="inline-flex items-center justify-center gap-1 rounded-tech border border-border bg-base px-3 py-1.5 font-mono text-[11px] text-ink-secondary hover:text-ink"
                  @click="handleApproveHandoff(false)"
                >
                  <X class="h-3.5 w-3.5" aria-hidden="true" />
                  Cancel
                </button>
              </div>
            </div>

            <div v-else class="text-[12px] leading-relaxed text-ink-muted">
              Click <strong>Prepare context handoff</strong> to compile eligible messages (skipping
              excluded messages), inspect the exact prompt-injection-delimited payload, and approve
              or cancel transfer.
            </div>
          </div>

          <!-- Live Normalized USP Event Stream -->
          <div
            class="rounded-preview border border-border bg-surface p-4"
            :class="mobileTab === 'inspector' ? 'hidden lg:block' : 'block'"
          >
            <div class="mb-3 flex items-center justify-between border-b border-border pb-2.5">
              <h2 class="font-mono text-[12px] font-medium uppercase tracking-wider text-ink">
                Synchronization Event Stream
              </h2>
              <span class="font-mono text-[11px] text-ink-muted">
                Local timing (ms)
              </span>
            </div>

            <div class="max-h-64 space-y-2 overflow-y-auto pr-1">
              <div
                v-for="ev in state.events"
                :key="ev.eventId"
                class="rounded-tech border border-border bg-base p-2.5 font-mono text-[11px]"
              >
                <div class="flex items-center justify-between gap-2">
                  <span class="text-sage">{{ ev.eventType }}</span>
                  <StatusBadge :status="ev.status" />
                </div>
                <div class="mt-1 text-ink-secondary">{{ ev.summary }}</div>
                <div class="mt-1 flex flex-wrap gap-x-2 text-[10px] text-ink-muted">
                  <span>seq:{{ ev.sequence }}</span>
                  <span>clk:{{ ev.logicalClock }}</span>
                  <span>{{ ev.sourceProvider }} → {{ ev.destination }}</span>
                  <span>{{ ev.durationMs }}ms (sim)</span>
                </div>
              </div>
            </div>
          </div>
        </aside>
      </div>
    </div>
  </div>
</template>
