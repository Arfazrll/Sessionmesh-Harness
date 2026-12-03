<script setup lang="ts">
import { RouterLink } from "vue-router";
import { ArrowRight, ArrowUpRight } from "lucide-vue-next";
import { siteConfig } from "@/config/site";

const principles = [
  {
    num: "01",
    title: "AI sessions belong to users",
    body: "Your reasoning history, project constraints, and technical specifications should outlive any single model provider or web interface.",
  },
  {
    num: "02",
    title: "Local-first by default",
    body: "The primary store is a SQLite WAL database on your machine. No account registration, no mandatory cloud relay, and no telemetry.",
  },
  {
    num: "03",
    title: "Honest capability boundaries",
    body: "SessionMesh never pretends to read hidden model weights, KV caches, or private system prompts, and never bypasses provider authentication or auto-submits prompts without consent.",
  },
  {
    num: "04",
    title: "Open protocol over lock-in",
    body: "The Universal Session Protocol (USP v1.0.0) and .sessionmesh archive format are openly specified and Apache-2.0 licensed so any tool can interoperate.",
  },
];
</script>

<template>
  <div class="py-14 lg:py-20">
    <div class="editorial-container space-y-16">
      <header class="max-w-3xl space-y-5 border-b border-border pb-10">
        <div class="type-label">About SessionMesh</div>
        <h1 class="type-hero text-ink">Why a universal session layer matters.</h1>
        <p class="type-body text-[17px]">
          SessionMesh is an independent open-source software project created to solve a practical
          engineering problem: modern work spans multiple AI models, yet conversation context
          remains trapped inside isolated vendor platforms.
        </p>
      </header>

      <section class="grid grid-cols-1 gap-10 lg:grid-cols-12">
        <div class="lg:col-span-4">
          <div class="type-label">Project Philosophy</div>
          <h2 class="type-subsection mt-2 text-ink">Four founding commitments</h2>
        </div>

        <div class="divide-y divide-border border-y border-border lg:col-span-8">
          <div v-for="p in principles" :key="p.num" class="grid grid-cols-1 gap-3 py-6 sm:grid-cols-12">
            <div class="font-mono text-[12px] text-sage sm:col-span-2">{{ p.num }}</div>
            <div class="space-y-1.5 sm:col-span-10">
              <h3 class="text-[17px] font-medium text-ink">{{ p.title }}</h3>
              <p class="type-body">{{ p.body }}</p>
            </div>
          </div>
        </div>
      </section>

      <section class="grid grid-cols-1 gap-8 border-t border-border pt-12 lg:grid-cols-12">
        <div class="space-y-3 lg:col-span-7">
          <div class="type-label">Independent Open Source</div>
          <h2 class="type-subsection text-ink">Built in the open under Apache 2.0</h2>
          <p class="type-body">
            SessionMesh is not a proprietary SaaS wrapper and has no commercial affiliation with
            Anthropic, OpenAI, Google, or Microsoft. Contributions—especially resilient provider
            adapters, protocol validators, and security reviews—are welcome via pull requests.
          </p>
        </div>

        <div class="flex flex-wrap items-end gap-3 lg:col-span-5 lg:justify-end">
          <RouterLink
            to="/preview"
            class="inline-flex h-10 items-center gap-2 rounded-tech bg-ink px-4 text-[13px] font-medium text-base"
          >
            <span>Try the preview</span>
            <ArrowRight class="h-4 w-4" aria-hidden="true" />
          </RouterLink>
          <a
            :href="siteConfig.urls.github"
            target="_blank"
            rel="noopener noreferrer"
            class="inline-flex h-10 items-center gap-1.5 rounded-tech border border-border bg-surface px-4 text-[13px] text-ink-secondary hover:border-sage hover:text-ink"
          >
            <span>GitHub Repository</span>
            <ArrowUpRight class="h-4 w-4" aria-hidden="true" />
          </a>
        </div>
      </section>
    </div>
  </div>
</template>
