<script setup lang="ts">
import { ref, computed } from "vue";
import { Terminal } from "lucide-vue-next";
import { CLI_DEMO_COMMANDS } from "@/data/content";
import CopyButton from "@/components/ui/CopyButton.vue";

const activeIndex = ref(0);
const current = computed(() => CLI_DEMO_COMMANDS[activeIndex.value]);
</script>

<template>
  <div class="rounded-preview border border-border bg-surface">
    <div
      class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-2.5"
    >
      <div class="flex items-center gap-2 font-mono text-[11px] uppercase tracking-wider text-ink-muted">
        <Terminal class="h-3.5 w-3.5 text-sage" aria-hidden="true" />
        <span>Verified CLI Surface (Illustrative Output)</span>
      </div>
      <CopyButton :text="current.cmd" label="Copy command" />
    </div>

    <div class="grid grid-cols-1 lg:grid-cols-12">
      <div
        class="flex flex-row gap-1 overflow-x-auto border-b border-border p-2 lg:col-span-4 lg:flex-col lg:border-b-0 lg:border-r"
        role="tablist"
        aria-label="SessionMesh CLI command examples"
      >
        <button
          v-for="(item, idx) in CLI_DEMO_COMMANDS"
          :key="item.cmd"
          type="button"
          role="tab"
          :aria-selected="activeIndex === idx"
          class="shrink-0 rounded-tech px-3 py-2 text-left font-mono text-[12px] transition-colors"
          :class="
            activeIndex === idx
              ? 'bg-elevated text-ink'
              : 'text-ink-muted hover:bg-base hover:text-ink-secondary'
          "
          @click="activeIndex = idx"
        >
          $ {{ item.cmd.split(" ").slice(0, 3).join(" ") }}
        </button>
      </div>

      <div class="p-4 sm:p-5 lg:col-span-8">
        <p class="mb-3 text-[13px] text-ink-secondary">{{ current.description }}</p>
        <div class="overflow-x-auto rounded-tech border border-border bg-base p-4 font-mono text-[12px] leading-relaxed">
          <div class="mb-2 text-sage">$ {{ current.cmd }}</div>
          <pre class="m-0 whitespace-pre text-ink-secondary">{{ current.output }}</pre>
        </div>
      </div>
    </div>
  </div>
</template>
