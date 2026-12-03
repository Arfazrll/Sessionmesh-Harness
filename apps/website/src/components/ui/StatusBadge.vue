<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{
  status: string;
}>();

const normalized = computed(() => props.status.toLowerCase());

const labelMap: Record<string, string> = {
  implemented: "Implemented",
  completed: "Completed",
  experimental: "Experimental",
  in_progress: "In Progress",
  planned: "Planned",
  not_supported: "Not Supported",
  acknowledged: "Acknowledged",
  queued_offline: "Queued Offline",
  cancelled: "Cancelled",
};

const toneClass = computed(() => {
  switch (normalized.value) {
    case "implemented":
    case "completed":
    case "acknowledged":
      return "border-status-ok/40 text-status-ok";
    case "experimental":
    case "in_progress":
    case "queued_offline":
      return "border-status-warn/40 text-status-warn";
    case "not_supported":
    case "cancelled":
      return "border-status-err/40 text-status-err";
    default:
      return "border-border text-ink-muted";
  }
});
</script>

<template>
  <span
    class="inline-flex items-center gap-1.5 rounded-tech border bg-surface px-2 py-0.5 font-mono text-[11px] uppercase tracking-wider"
    :class="toneClass"
  >
    <span class="h-1.5 w-1.5 rounded-full bg-current" aria-hidden="true" />
    {{ labelMap[normalized] || status }}
  </span>
</template>
