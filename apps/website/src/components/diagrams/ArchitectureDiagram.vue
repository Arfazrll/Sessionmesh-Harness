<script setup lang="ts">
import { ref, computed } from "vue";
import { ARCHITECTURE_NODES } from "@/data/content";

const selectedId = ref<string>("usp");

const selectedNode = computed(
  () => ARCHITECTURE_NODES.find((n) => n.id === selectedId.value) ?? ARCHITECTURE_NODES[0],
);

const nodeLayout: Record<string, { x: number; y: number; w: number; h: number }> = {
  adapters: { x: 24, y: 36, w: 184, h: 58 },
  "dev-interfaces": { x: 24, y: 126, w: 184, h: 58 },
  usp: { x: 264, y: 36, w: 204, h: 58 },
  "event-bus": { x: 264, y: 126, w: 204, h: 58 },
  compiler: { x: 264, y: 216, w: 204, h: 58 },
  database: { x: 524, y: 36, w: 192, h: 58 },
  memory: { x: 524, y: 126, w: 192, h: 58 },
  artifacts: { x: 524, y: 216, w: 192, h: 58 },
};
</script>

<template>
  <div class="grid grid-cols-1 gap-6 lg:grid-cols-12">
    <!-- Interactive SVG Architecture Diagram -->
    <div class="rounded-preview border border-border bg-surface p-4 lg:col-span-8 sm:p-5">
      <div class="mb-3 flex items-center justify-between border-b border-border pb-2.5">
        <span class="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
          Select any subsystem node to inspect module boundaries
        </span>
        <span class="font-mono text-[11px] text-sage">8 Core Layers</span>
      </div>

      <div class="w-full overflow-x-auto">
        <svg
          viewBox="0 0 740 300"
          class="h-auto w-full min-w-[540px]"
          role="img"
          aria-label="SessionMesh layered system architecture diagram with 8 selectable subsystem nodes"
        >
          <title>SessionMesh System Architecture</title>
          <desc>
            Architecture connecting Provider Adapters and Developer Interfaces through the Universal
            Session Protocol, Event Bus, Context Compiler, Local SQLite WAL Database, Shared Memory,
            and Artifact Storage.
          </desc>

          <!-- Column Labels -->
          <text
            x="24"
            y="22"
            fill="var(--text-muted)"
            font-family="IBM Plex Mono, monospace"
            font-size="10"
            letter-spacing="1"
          >
            01 · BOUNDARIES
          </text>
          <text
            x="264"
            y="22"
            fill="var(--text-muted)"
            font-family="IBM Plex Mono, monospace"
            font-size="10"
            letter-spacing="1"
          >
            02 · HARNESS CORE
          </text>
          <text
            x="524"
            y="22"
            fill="var(--text-muted)"
            font-family="IBM Plex Mono, monospace"
            font-size="10"
            letter-spacing="1"
          >
            03 · PERSISTENCE
          </text>

          <!-- Structural connector lines -->
          <g stroke="var(--border-subtle)" stroke-width="1.25" fill="none">
            <path d="M 208 65 H 264" />
            <path d="M 208 155 H 264" />
            <path d="M 366 94 V 126" />
            <path d="M 366 184 V 216" />
            <path d="M 468 65 H 524" />
            <path d="M 468 155 H 524" />
            <path d="M 468 245 H 524" />
            <path d="M 496 65 V 245" />
          </g>

          <!-- Interactive Nodes -->
          <g
            v-for="node in ARCHITECTURE_NODES"
            :key="node.id"
            class="cursor-pointer"
            role="button"
            tabindex="0"
            :aria-pressed="selectedId === node.id"
            :aria-label="`Inspect ${node.label}`"
            @click="selectedId = node.id"
            @mouseenter="selectedId = node.id"
            @focus="selectedId = node.id"
            @keydown.enter.prevent="selectedId = node.id"
            @keydown.space.prevent="selectedId = node.id"
          >
            <rect
              :x="nodeLayout[node.id].x"
              :y="nodeLayout[node.id].y"
              :width="nodeLayout[node.id].w"
              :height="nodeLayout[node.id].h"
              rx="5"
              :fill="selectedId === node.id ? 'var(--bg-elevated)' : 'var(--bg-base)'"
              :stroke="selectedId === node.id ? 'var(--accent-primary)' : 'var(--border-subtle)'"
              :stroke-width="selectedId === node.id ? 1.75 : 1"
            />
            <text
              :x="nodeLayout[node.id].x + 12"
              :y="nodeLayout[node.id].y + 22"
              fill="var(--accent-primary)"
              font-family="IBM Plex Mono, monospace"
              font-size="9.5"
            >
              {{ node.index }} · {{ node.layer.toUpperCase() }}
            </text>
            <text
              :x="nodeLayout[node.id].x + 12"
              :y="nodeLayout[node.id].y + 42"
              fill="var(--text-primary)"
              font-family="IBM Plex Sans, sans-serif"
              font-size="13"
              font-weight="500"
            >
              {{ node.label }}
            </text>
          </g>
        </svg>
      </div>
    </div>

    <!-- Node Detail Inspector -->
    <div class="flex flex-col justify-between rounded-preview border border-border bg-surface p-5 lg:col-span-4">
      <div class="space-y-4">
        <div class="flex items-center justify-between border-b border-border pb-3">
          <span class="type-label">{{ selectedNode.index }} · {{ selectedNode.layer }}</span>
          <span class="font-mono text-[11px] text-ink-muted">{{ selectedNode.crateOrPackage }}</span>
        </div>

        <h3 class="type-subsection text-ink">{{ selectedNode.label }}</h3>
        <p class="text-[14px] leading-relaxed text-ink-secondary">
          {{ selectedNode.summary }}
        </p>

        <div class="space-y-2 border-t border-border pt-4">
          <div class="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
            Engineering Guarantees
          </div>
          <ul class="space-y-2 text-[13px] text-ink-secondary">
            <li v-for="g in selectedNode.guarantees" :key="g" class="flex items-start gap-2">
              <span class="mt-2 h-1 w-1 shrink-0 bg-sage" aria-hidden="true" />
              <span>{{ g }}</span>
            </li>
          </ul>
        </div>
      </div>

      <div class="mt-6 flex flex-wrap gap-1.5 border-t border-border pt-4">
        <button
          v-for="node in ARCHITECTURE_NODES"
          :key="`tab-${node.id}`"
          type="button"
          class="rounded-tech border px-2 py-1 font-mono text-[11px] transition-colors"
          :class="
            selectedId === node.id
              ? 'border-sage bg-sage-surface text-ink'
              : 'border-border bg-base text-ink-muted hover:text-ink'
          "
          @click="selectedId = node.id"
        >
          {{ node.index }}
        </button>
      </div>
    </div>
  </div>
</template>
