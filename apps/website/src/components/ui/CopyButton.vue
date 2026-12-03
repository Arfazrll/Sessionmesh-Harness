<script setup lang="ts">
import { ref } from "vue";
import { Check, Copy } from "lucide-vue-next";

const props = withDefaults(
  defineProps<{
    text: string;
    label?: string;
  }>(),
  {
    label: "Copy",
  },
);

const copied = ref(false);

async function copy() {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(props.text);
    }
    copied.value = true;
    window.setTimeout(() => {
      copied.value = false;
    }, 1800);
  } catch {
    copied.value = false;
  }
}
</script>

<template>
  <button
    type="button"
    class="inline-flex items-center gap-1.5 rounded-tech border border-border bg-elevated px-2.5 py-1 font-mono text-[11px] text-ink-secondary transition-colors hover:border-sage hover:text-ink"
    :aria-label="copied ? 'Copied to clipboard' : `Copy ${label}`"
    @click="copy"
  >
    <Check v-if="copied" class="h-3.5 w-3.5 text-status-ok" aria-hidden="true" />
    <Copy v-else class="h-3.5 w-3.5" aria-hidden="true" />
    <span>{{ copied ? "Copied" : label }}</span>
  </button>
</template>
