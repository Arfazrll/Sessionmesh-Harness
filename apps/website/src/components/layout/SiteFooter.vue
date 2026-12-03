<script setup lang="ts">
import { RouterLink } from "vue-router";
import { ArrowUpRight } from "lucide-vue-next";
import SessionMeshLogo from "@/assets/brand/SessionMeshLogo.vue";
import { siteConfig } from "@/config/site";
</script>

<template>
  <footer class="border-t border-border bg-surface">
    <div class="editorial-container py-14 lg:py-16">
      <div class="grid grid-cols-1 gap-10 md:grid-cols-12">
        <div class="md:col-span-5 space-y-4">
          <div class="flex items-center gap-2.5">
            <SessionMeshLogo :size="24" />
            <span class="text-[15px] font-semibold tracking-tight text-ink">
              {{ siteConfig.name }}
            </span>
          </div>
          <p class="max-w-sm text-[14px] leading-relaxed text-ink-secondary">
            Open-source, local-first AI session synchronization harness implementing the Universal
            Session Protocol ({{ siteConfig.protocolVersion }}). Built in Rust, TypeScript, and
            SQLite WAL.
          </p>
          <div class="flex flex-wrap gap-3 font-mono text-[11px] text-ink-muted">
            <span>License: {{ siteConfig.license }}</span>
            <span>/</span>
            <span>Status: {{ siteConfig.projectStatus }}</span>
          </div>
        </div>

        <div class="md:col-span-2 space-y-2.5">
          <div class="type-label">Product</div>
          <ul class="space-y-2 text-[14px] text-ink-secondary">
            <li><RouterLink to="/" class="hover:text-ink">Overview</RouterLink></li>
            <li><RouterLink to="/preview" class="hover:text-ink">Interactive Preview</RouterLink></li>
            <li><RouterLink to="/roadmap" class="hover:text-ink">Roadmap</RouterLink></li>
            <li><RouterLink to="/about" class="hover:text-ink">About & Philosophy</RouterLink></li>
          </ul>
        </div>

        <div class="md:col-span-2 space-y-2.5">
          <div class="type-label">Engineering</div>
          <ul class="space-y-2 text-[14px] text-ink-secondary">
            <li><RouterLink to="/architecture" class="hover:text-ink">Architecture</RouterLink></li>
            <li><RouterLink to="/developers" class="hover:text-ink">Developers</RouterLink></li>
            <li>
              <a
                :href="siteConfig.urls.docs"
                target="_blank"
                rel="noopener noreferrer"
                class="inline-flex items-center gap-1 hover:text-ink"
              >
                Repository Docs <ArrowUpRight class="h-3 w-3" aria-hidden="true" />
              </a>
            </li>
          </ul>
        </div>

        <div class="md:col-span-3 space-y-2.5">
          <div class="type-label">Open Source & Privacy</div>
          <ul class="space-y-2 text-[14px] text-ink-secondary">
            <li>
              <a
                :href="siteConfig.urls.github"
                target="_blank"
                rel="noopener noreferrer"
                class="inline-flex items-center gap-1 hover:text-ink"
              >
                GitHub Repository <ArrowUpRight class="h-3 w-3" aria-hidden="true" />
              </a>
            </li>
            <li class="text-[13px] leading-relaxed text-ink-muted">
              This website collects no analytics, stores preview state locally in your browser, and
              transmits no user prompts to external servers.
            </li>
          </ul>
        </div>
      </div>

      <div
        class="mt-12 flex flex-col gap-3 border-t border-border pt-6 text-[12px] leading-relaxed text-ink-muted md:flex-row md:items-center md:justify-between"
      >
        <p>
          SessionMesh is an independent open-source project licensed under Apache 2.0. It is not
          affiliated with, endorsed by, or sponsored by Anthropic, OpenAI, Google, or Microsoft.
        </p>
        <p class="shrink-0 font-mono">One session. Any AI. Everywhere.</p>
      </div>
    </div>
  </footer>
</template>
