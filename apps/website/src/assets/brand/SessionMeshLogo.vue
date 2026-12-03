<script setup lang="ts">
withDefaults(
  defineProps<{
    size?: number;
  }>(),
  {
    size: 24,
  },
);
</script>

<template>
  <svg
    :width="size"
    :height="size"
    viewBox="0 0 32 32"
    fill="none"
    aria-hidden="true"
    class="shrink-0"
  >
    <rect
      x="1"
      y="1"
      width="30"
      height="30"
      rx="5"
      fill="var(--bg-surface)"
      stroke="var(--border-subtle)"
      stroke-width="1.25"
    />
    <path
      d="M7 9.5H13L16 16L13 22.5H7"
      stroke="var(--accent-primary)"
      stroke-width="1.75"
      stroke-linecap="square"
      stroke-linejoin="miter"
    />
    <path
      d="M16 16H25"
      stroke="var(--text-primary)"
      stroke-width="1.75"
      stroke-linecap="square"
    />
    <circle cx="7" cy="9.5" r="2" fill="var(--text-primary)" />
    <circle cx="7" cy="22.5" r="2" fill="var(--text-primary)" />
    <circle cx="16" cy="16" r="2.25" fill="var(--accent-primary)" />
    <circle cx="25" cy="16" r="2" fill="var(--text-primary)" />
  </svg>
</template>
