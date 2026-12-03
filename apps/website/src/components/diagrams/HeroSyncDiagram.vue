<script setup lang="ts">
import { ref, computed } from "vue";

interface ProviderPulse {
  id: "claude" | "chatgpt" | "gemini";
  name: string;
  adapter: string;
  sampleEvent: string;
  sampleSnippet: string;
  y: number;
}

const providers: ProviderPulse[] = [
  {
    id: "claude",
    name: "Claude",
    adapter: "claude-web",
    sampleEvent: "message.completed",
    sampleSnippet: "Persist events in SQLite WAL with UNIQUE(session_id, idempotency_key).",
    y: 52,
  },
  {
    id: "chatgpt",
    name: "ChatGPT",
    adapter: "chatgpt-web",
    sampleEvent: "context.applied",
    sampleSnippet: "Prepared 4 normalized messages (rev:8f31a9c0) into editor without auto-submit.",
    y: 132,
  },
  {
    id: "gemini",
    name: "Gemini",
    adapter: "gemini-web",
    sampleEvent: "message.completed",
    sampleSnippet: "Suppress echo loops via origin_id, event_id, and prepared-context hashes.",
    y: 212,
  },
];

const activeProviderId = ref<"claude" | "chatgpt" | "gemini">("claude");
const eventCounter = ref(14);

const activeProvider = computed(
  () => providers.find((p) => p.id === activeProviderId.value) ?? providers[0],
);

function selectProvider(id: "claude" | "chatgpt" | "gemini") {
  activeProviderId.value = id;
  eventCounter.value += 1;
}
</script>

<template>
  <div class="rounded-preview border border-border bg-surface p-4 sm:p-5">
    <div class="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3">
      <div class="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
        USP v1.0.0 Live Topology (Interactive)
      </div>
      <div class="font-mono text-[11px] text-sage">
        clk:{{ eventCounter }} · local 127.0.0.1:4180
      </div>
    </div>

    <div class="w-full overflow-x-auto">
      <svg
        viewBox="0 0 600 264"
        class="h-auto w-full min-w-[300px]"
        role="img"
        aria-label="Synchronization topology connecting Claude, ChatGPT, and Gemini through the local SessionMesh runtime into a shared universal session"
      >
        <title>SessionMesh Synchronization Topology</title>
        <desc>
          Interactive diagram showing Claude, ChatGPT, and Gemini adapters streaming normalized USP
          events into the SessionMesh runtime and out to a shared universal session ledger.
        </desc>

        <!-- Structural grid lines -->
        <line x1="205" y1="16" x2="205" y2="248" stroke="var(--border-subtle)" stroke-dasharray="2 4" />
        <line x1="395" y1="16" x2="395" y2="248" stroke="var(--border-subtle)" stroke-dasharray="2 4" />

        <!-- Connection paths: Providers -> Runtime -->
        <g v-for="p in providers" :key="p.id">
          <path
            :d="`M 156 ${p.y} H 205 V 132 H 236`"
            fill="none"
            :stroke="activeProviderId === p.id ? 'var(--accent-primary)' : 'var(--border-subtle)'"
            :stroke-width="activeProviderId === p.id ? 2 : 1.25"
            :class="activeProviderId === p.id ? 'sm-path-flow' : ''"
          />
        </g>

        <!-- Connection path: Runtime -> Universal Session Output -->
        <path
          d="M 364 132 H 432"
          fill="none"
          stroke="var(--accent-primary)"
          stroke-width="2"
          class="sm-path-flow"
        />

        <!-- Provider Nodes (Clickable) -->
        <g
          v-for="p in providers"
          :key="`node-${p.id}`"
          class="cursor-pointer"
          role="button"
          tabindex="0"
          :aria-pressed="activeProviderId === p.id"
          :aria-label="`Inspect ${p.name} event path`"
          @click="selectProvider(p.id)"
          @keydown.enter.prevent="selectProvider(p.id)"
          @keydown.space.prevent="selectProvider(p.id)"
        >
          <rect
            x="14"
            :y="p.y - 24"
            width="142"
            height="48"
            rx="5"
            :fill="activeProviderId === p.id ? 'var(--bg-elevated)' : 'var(--bg-base)'"
            :stroke="activeProviderId === p.id ? 'var(--accent-primary)' : 'var(--border-subtle)'"
            :stroke-width="activeProviderId === p.id ? 1.5 : 1"
          />
          <circle
            cx="29"
            :cy="p.y"
            r="3.5"
            :fill="activeProviderId === p.id ? 'var(--sem-success)' : 'var(--text-muted)'"
          />
          <text
            x="42"
            :y="p.y - 3"
            fill="var(--text-primary)"
            font-family="IBM Plex Sans, sans-serif"
            font-size="13"
            font-weight="500"
          >
            {{ p.name }}
          </text>
          <text
            x="42"
            :y="p.y + 12"
            fill="var(--text-muted)"
            font-family="IBM Plex Mono, monospace"
            font-size="10"
          >
            {{ p.adapter }}
          </text>
        </g>

        <!-- Central SessionMesh Runtime -->
        <g>
          <rect
            x="236"
            y="84"
            width="128"
            height="96"
            rx="6"
            fill="var(--bg-elevated)"
            stroke="var(--accent-primary)"
            stroke-width="1.5"
          />
          <text
            x="300"
            y="112"
            text-anchor="middle"
            fill="var(--accent-primary)"
            font-family="IBM Plex Mono, monospace"
            font-size="9.5"
            letter-spacing="1.2"
          >
            LOCAL RUNTIME
          </text>
          <text
            x="300"
            y="134"
            text-anchor="middle"
            fill="var(--text-primary)"
            font-family="IBM Plex Sans, sans-serif"
            font-size="14"
            font-weight="600"
          >
            SessionMesh
          </text>
          <text
            x="300"
            y="153"
            text-anchor="middle"
            fill="var(--text-secondary)"
            font-family="IBM Plex Mono, monospace"
            font-size="10"
          >
            SQLite WAL + Bus
          </text>
          <text
            x="300"
            y="168"
            text-anchor="middle"
            fill="var(--text-muted)"
            font-family="IBM Plex Mono, monospace"
            font-size="9.5"
          >
            Context Compiler
          </text>
        </g>

        <!-- Shared Universal Session Output -->
        <g>
          <rect
            x="432"
            y="62"
            width="154"
            height="140"
            rx="6"
            fill="var(--bg-base)"
            stroke="var(--border-subtle)"
            stroke-width="1.25"
          />
          <text
            x="446"
            y="84"
            fill="var(--accent-primary)"
            font-family="IBM Plex Mono, monospace"
            font-size="9.5"
            letter-spacing="1"
          >
            SHARED SESSION
          </text>
          <line x1="446" y1="94" x2="572" y2="94" stroke="var(--border-subtle)" />
          <text
            x="446"
            y="114"
            fill="var(--text-primary)"
            font-family="IBM Plex Mono, monospace"
            font-size="10.5"
          >
            id: 019412a0...
          </text>
          <text
            x="446"
            y="134"
            fill="var(--text-secondary)"
            font-family="IBM Plex Mono, monospace"
            font-size="10"
          >
            branch: main
          </text>
          <text
            x="446"
            y="154"
            fill="var(--sem-success)"
            font-family="IBM Plex Mono, monospace"
            font-size="10"
          >
            {{ activeProvider.sampleEvent }}
          </text>
          <text
            x="446"
            y="174"
            fill="var(--text-muted)"
            font-family="IBM Plex Mono, monospace"
            font-size="9.5"
          >
            from: {{ activeProvider.adapter }}
          </text>
          <text
            x="446"
            y="190"
            fill="var(--text-muted)"
            font-family="IBM Plex Mono, monospace"
            font-size="9.5"
          >
            status: acknowledged
          </text>
        </g>
      </svg>
    </div>

    <div
      class="mt-3 flex flex-col gap-2 rounded-tech border border-border bg-base p-3 sm:flex-row sm:items-center sm:justify-between"
    >
      <div class="space-y-0.5">
        <div class="font-mono text-[11px] text-sage">
          {{ activeProvider.adapter }} → {{ activeProvider.sampleEvent }}
        </div>
        <p class="text-[13px] text-ink-secondary">
          {{ activeProvider.sampleSnippet }}
        </p>
      </div>
      <div class="flex shrink-0 gap-1.5">
        <button
          v-for="p in providers"
          :key="`btn-${p.id}`"
          type="button"
          class="rounded-tech border px-2.5 py-1 font-mono text-[11px] transition-colors"
          :class="
            activeProviderId === p.id
              ? 'border-sage bg-sage-surface text-ink'
              : 'border-border bg-surface text-ink-muted hover:text-ink'
          "
          @click="selectProvider(p.id)"
        >
          {{ p.name }}
        </button>
      </div>
    </div>
  </div>
</template>
