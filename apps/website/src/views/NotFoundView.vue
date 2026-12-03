<script setup lang="ts">
import { RouterLink } from "vue-router";
import { ArrowLeft } from "lucide-vue-next";
</script>

<template>
  <div class="py-24 lg:py-32">
    <div class="editorial-container max-w-2xl space-y-6">
      <div class="type-label">HTTP 404 · Route Not Found</div>
      <h1 class="type-hero text-ink">This session path does not exist.</h1>
      <p class="type-body">
        The requested route could not be resolved. Return to the SessionMesh overview or launch the
        interactive product preview.
      </p>
      <div class="flex flex-wrap gap-3 pt-2">
        <RouterLink
          to="/"
          class="inline-flex h-10 items-center gap-2 rounded-tech bg-ink px-4 text-[13px] font-medium text-base"
        >
          <ArrowLeft class="h-4 w-4" aria-hidden="true" />
          <span>Back to homepage</span>
        </RouterLink>
        <RouterLink
          to="/preview"
          class="inline-flex h-10 items-center rounded-tech border border-border bg-surface px-4 text-[13px] text-ink-secondary hover:border-sage hover:text-ink"
        >
          Open interactive preview
        </RouterLink>
      </div>
    </div>
  </div>
</template>
