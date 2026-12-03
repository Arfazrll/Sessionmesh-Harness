<script setup lang="ts">
import { RouterView } from "vue-router";
import SiteHeader from "@/components/navigation/SiteHeader.vue";
import SiteFooter from "@/components/layout/SiteFooter.vue";
import { useTheme } from "@/composables/useTheme";

useTheme();
</script>

<template>
  <div class="flex min-h-screen flex-col bg-base text-ink">
    <a href="#main-content" class="skip-link">Skip to main content</a>
    <SiteHeader />
    <main id="main-content" class="flex-1">
      <RouterView />
    </main>
    <SiteFooter />
  </div>
</template>
