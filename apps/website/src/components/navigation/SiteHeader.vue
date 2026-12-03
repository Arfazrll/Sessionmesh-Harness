<script setup lang="ts">
import { ref, watch, onMounted, onUnmounted } from "vue";
import { RouterLink, useRoute } from "vue-router";
import { useWindowScroll } from "@vueuse/core";
import { Menu, X, Sun, Moon, ArrowUpRight } from "lucide-vue-next";
import SessionMeshLogo from "@/assets/brand/SessionMeshLogo.vue";
import { siteConfig } from "@/config/site";
import { useTheme } from "@/composables/useTheme";

const route = useRoute();
const { y } = useWindowScroll();
const { theme, toggleTheme } = useTheme();
const mobileOpen = ref(false);

watch(
  () => route.fullPath,
  () => {
    mobileOpen.value = false;
  },
);

function onKeydown(e: KeyboardEvent) {
  if (e.key === "Escape" && mobileOpen.value) {
    mobileOpen.value = false;
  }
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onUnmounted(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <header
    class="sticky top-0 z-40 h-[68px] transition-colors duration-200"
    :class="y > 8 ? 'border-b border-border bg-base/95' : 'border-b border-transparent bg-base'"
  >
    <div class="editorial-container flex h-full items-center justify-between gap-4">
      <RouterLink
        to="/"
        class="inline-flex items-center gap-2.5 text-ink no-underline"
        aria-label="SessionMesh Home"
      >
        <SessionMeshLogo :size="26" />
        <span class="text-[15px] font-semibold tracking-tight">{{ siteConfig.name }}</span>
      </RouterLink>

      <nav class="hidden items-center gap-6 lg:flex" aria-label="Primary navigation">
        <RouterLink
          v-for="item in siteConfig.nav"
          :key="item.to"
          :to="item.to"
          class="whitespace-nowrap text-[14px] transition-colors"
          :class="
            route.path === item.to
              ? 'font-medium text-ink underline decoration-sage decoration-2 underline-offset-[10px]'
              : 'text-ink-secondary hover:text-ink'
          "
        >
          {{ item.label }}
        </RouterLink>
      </nav>

      <div class="hidden items-center gap-2.5 lg:flex">
        <button
          type="button"
          class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-tech border border-border bg-surface text-ink-secondary transition-colors hover:border-sage hover:text-ink"
          :aria-label="theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'"
          @click="toggleTheme"
        >
          <Sun v-if="theme === 'dark'" class="h-4 w-4" aria-hidden="true" />
          <Moon v-else class="h-4 w-4" aria-hidden="true" />
        </button>

        <a
          :href="siteConfig.urls.github"
          target="_blank"
          rel="noopener noreferrer"
          class="inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-tech border border-border bg-surface px-3 text-[13px] font-medium text-ink-secondary transition-colors hover:border-sage hover:text-ink"
        >
          <span>GitHub</span>
          <ArrowUpRight class="h-3.5 w-3.5" aria-hidden="true" />
        </a>

        <RouterLink
          to="/preview"
          class="inline-flex h-8 shrink-0 items-center whitespace-nowrap rounded-tech bg-ink px-3.5 text-[13px] font-medium text-base transition-opacity hover:opacity-90"
        >
          Try preview
        </RouterLink>
      </div>

      <div class="flex items-center gap-2 lg:hidden">
        <button
          type="button"
          class="inline-flex h-10 w-10 items-center justify-center rounded-tech border border-border bg-surface text-ink-secondary"
          :aria-label="theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'"
          @click="toggleTheme"
        >
          <Sun v-if="theme === 'dark'" class="h-4 w-4" aria-hidden="true" />
          <Moon v-else class="h-4 w-4" aria-hidden="true" />
        </button>

        <button
          type="button"
          class="inline-flex h-10 w-10 items-center justify-center rounded-tech border border-border bg-surface text-ink"
          :aria-expanded="mobileOpen"
          aria-controls="mobile-nav-panel"
          :aria-label="mobileOpen ? 'Close navigation menu' : 'Open navigation menu'"
          @click="mobileOpen = !mobileOpen"
        >
          <X v-if="mobileOpen" class="h-5 w-5" aria-hidden="true" />
          <Menu v-else class="h-5 w-5" aria-hidden="true" />
        </button>
      </div>
    </div>

    <div
      v-if="mobileOpen"
      id="mobile-nav-panel"
      class="border-b border-border bg-base lg:hidden"
      role="region"
      aria-label="Mobile navigation"
    >
      <div class="editorial-container flex flex-col gap-1 py-4">
        <RouterLink
          v-for="item in siteConfig.nav"
          :key="item.to"
          :to="item.to"
          class="rounded-tech px-3 py-2.5 text-[15px] transition-colors"
          :class="
            route.path === item.to
              ? 'bg-elevated font-medium text-ink'
              : 'text-ink-secondary hover:bg-surface hover:text-ink'
          "
        >
          {{ item.label }}
        </RouterLink>
        <div class="mt-3 flex flex-col gap-2 border-t border-border pt-3">
          <RouterLink
            to="/preview"
            class="inline-flex h-10 items-center justify-center rounded-tech bg-ink px-4 text-[14px] font-medium text-base"
          >
            Try interactive preview
          </RouterLink>
          <a
            :href="siteConfig.urls.github"
            target="_blank"
            rel="noopener noreferrer"
            class="inline-flex h-10 items-center justify-center gap-1.5 rounded-tech border border-border bg-surface px-4 text-[14px] text-ink-secondary"
          >
            <span>Explore on GitHub</span>
            <ArrowUpRight class="h-4 w-4" aria-hidden="true" />
          </a>
        </div>
      </div>
    </div>
  </header>
</template>
