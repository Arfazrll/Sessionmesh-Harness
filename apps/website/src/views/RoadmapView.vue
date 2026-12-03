<script setup lang="ts">
import { ref, computed } from "vue";
import { ROADMAP_ITEMS } from "@/data/content";
import StatusBadge from "@/components/ui/StatusBadge.vue";

type FilterStatus = "all" | "completed" | "experimental" | "in_progress" | "planned";
const activeFilter = ref<FilterStatus>("all");

const filters: Array<{ id: FilterStatus; label: string }> = [
  { id: "all", label: "All Milestones" },
  { id: "completed", label: "Completed" },
  { id: "experimental", label: "Experimental" },
  { id: "in_progress", label: "In Progress" },
  { id: "planned", label: "Planned" },
];

const visibleItems = computed(() =>
  activeFilter.value === "all"
    ? ROADMAP_ITEMS
    : ROADMAP_ITEMS.filter((item) => item.status === activeFilter.value),
);
</script>

<template>
  <div class="py-14 lg:py-20">
    <div class="editorial-container space-y-12">
      <header class="max-w-3xl space-y-4 border-b border-border pb-10">
        <div class="type-label">Development Roadmap</div>
        <h1 class="type-hero text-ink">Verified progress, no fabricated timelines.</h1>
        <p class="type-body">
          Every status below reflects the actual state of the SessionMesh repository. Milestones
          move from Planned or Experimental to Completed only after automated verification.
        </p>
      </header>

      <div class="flex flex-wrap gap-2" role="tablist" aria-label="Filter roadmap milestones">
        <button
          v-for="f in filters"
          :key="f.id"
          type="button"
          role="tab"
          :aria-selected="activeFilter === f.id"
          class="rounded-tech border px-3 py-1.5 font-mono text-[12px] transition-colors"
          :class="
            activeFilter === f.id
              ? 'border-sage bg-elevated text-ink'
              : 'border-border bg-surface text-ink-muted hover:text-ink'
          "
          @click="activeFilter = f.id"
        >
          {{ f.label }}
        </button>
      </div>

      <div class="divide-y divide-border border-y border-border">
        <article
          v-for="item in visibleItems"
          :key="item.index"
          class="grid grid-cols-1 gap-4 py-7 md:grid-cols-12 md:items-start"
        >
          <div class="font-mono text-[13px] text-sage md:col-span-1">{{ item.index }}</div>
          <div class="space-y-1.5 md:col-span-8">
            <h2 class="text-[18px] font-medium text-ink">{{ item.milestone }}</h2>
            <p class="type-body">{{ item.summary }}</p>
            <p class="font-mono text-[11px] text-ink-muted">Evidence: {{ item.evidence }}</p>
          </div>
          <div class="md:col-span-3 md:text-right">
            <StatusBadge :status="item.status" />
          </div>
        </article>
      </div>
    </div>
  </div>
</template>
