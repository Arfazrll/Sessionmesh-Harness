<script setup lang="ts">
import { ref, computed } from "vue";
import { RouterLink } from "vue-router";
import { ArrowRight, ArrowUpRight, ChevronDown } from "lucide-vue-next";
import HeroSyncDiagram from "@/components/diagrams/HeroSyncDiagram.vue";
import SharedSessionDemo from "@/components/sections/SharedSessionDemo.vue";
import ArchitectureDiagram from "@/components/diagrams/ArchitectureDiagram.vue";
import PrivacyFlowDiagram from "@/components/diagrams/PrivacyFlowDiagram.vue";
import DeveloperTerminal from "@/components/sections/DeveloperTerminal.vue";
import CopyButton from "@/components/ui/CopyButton.vue";
import StatusBadge from "@/components/ui/StatusBadge.vue";
import { siteConfig } from "@/config/site";
import {
  CAPABILITIES_INDEX,
  COMPATIBILITY_MATRIX,
  USP_EXAMPLES,
} from "@/data/content";

type UspTab = keyof typeof USP_EXAMPLES;
const activeUspTab = ref<UspTab>("message");
const activeUspExample = computed(() => USP_EXAMPLES[activeUspTab.value]);

const expandedCapability = ref<string>("01");

const workflowStages = [
  {
    num: "01",
    title: "Capture",
    body: "Observe authorized, visible conversation turns through resilient browser adapters or direct official provider APIs—never cookies or hidden system prompts.",
  },
  {
    num: "02",
    title: "Normalize",
    body: "Translate vendor-specific markup and API responses into versioned USP v1.0.0 envelopes with canonical SHA-256 hashes, provenance, and logical clocks.",
  },
  {
    num: "03",
    title: "Synchronize",
    body: "Commit acknowledged events transactionally in local SQLite WAL, then propagate updates across connected sidebars, dashboard views, CLI, and MCP agents.",
  },
  {
    num: "04",
    title: "Continue",
    body: "Compile only the permitted context for the destination provider, preview token estimates, obtain user approval, and resume work without starting over.",
  },
];
</script>

<template>
  <div>
    <!-- SECTION 01: ASYMMETRIC HERO -->
    <section class="drafting-bg py-14 sm:py-20 lg:py-24">
      <div class="editorial-container">
        <div class="grid grid-cols-1 items-start gap-12 lg:grid-cols-12 lg:gap-10">
          <div class="space-y-6 lg:col-span-5 lg:pt-3">
            <div class="type-label">Open-Source AI Infrastructure</div>

            <h1 class="type-hero text-ink">
              Your context belongs to you.
            </h1>

            <p class="type-body max-w-[46ch]">
              Start a conversation in one AI. Continue it in another. SessionMesh brings fragmented
              AI sessions into one continuous, provider-independent workflow.
            </p>

            <div class="flex flex-wrap items-center gap-3 pt-1">
              <RouterLink
                to="/preview"
                class="inline-flex h-11 items-center gap-2 rounded-tech bg-ink px-5 text-[14px] font-medium text-base transition-opacity hover:opacity-90"
              >
                <span>Explore the preview</span>
                <ArrowRight class="h-4 w-4" aria-hidden="true" />
              </RouterLink>

              <a
                :href="siteConfig.urls.github"
                target="_blank"
                rel="noopener noreferrer"
                class="inline-flex h-11 items-center gap-1.5 rounded-tech border border-border bg-surface px-5 text-[14px] font-medium text-ink-secondary transition-colors hover:border-sage hover:text-ink"
              >
                <span>View on GitHub</span>
                <ArrowUpRight class="h-4 w-4" aria-hidden="true" />
              </a>
            </div>

            <ul
              class="flex flex-wrap items-center gap-x-4 gap-y-1.5 border-t border-border pt-5 font-mono text-[12px] text-ink-muted"
            >
              <li class="whitespace-nowrap">Local-first</li>
              <li class="whitespace-nowrap">Provider-independent</li>
              <li class="whitespace-nowrap">Apache 2.0</li>
            </ul>
          </div>

          <div class="lg:col-span-7">
            <HeroSyncDiagram />
          </div>
        </div>
      </div>
    </section>

    <!-- SECTION 02: THE PROBLEM — FRAGMENTED INTELLIGENCE -->
    <section class="section-band">
      <div class="editorial-container">
        <div class="grid grid-cols-1 gap-10 lg:grid-cols-12 lg:gap-12">
          <div class="space-y-5 lg:col-span-5">
            <div class="type-label">01 · The Problem</div>
            <h2 class="type-section text-ink">
              Different models. Disconnected conversations.
            </h2>
            <p class="type-body">
              Engineers rarely use a single AI platform. You might draft a system design in Claude,
              cross-check edge cases in Gemini, verify code in ChatGPT or Copilot, and run private
              experiments on local Ollama.
            </p>
            <p class="type-body">
              Every platform traps its conversation history, constraints, and uploaded files inside
              an isolated silo—forcing manual copy-paste, repeated instructions, and lost context.
            </p>
            <p class="border-l-2 border-sage pl-4 text-[16px] font-medium text-ink">
              Switching models should not mean starting over.
            </p>
          </div>

          <div class="lg:col-span-7">
            <div class="rounded-preview border border-border bg-surface">
              <div
                class="flex items-center justify-between border-b border-border px-4 py-2.5 font-mono text-[11px] uppercase tracking-wider text-ink-muted"
              >
                <span>Without SessionMesh · Three Isolated Context Silos</span>
                <span class="text-status-warn">Manual Re-Prompting Required</span>
              </div>

              <div class="divide-y divide-border">
                <div class="grid grid-cols-1 gap-2 p-4 sm:grid-cols-12 sm:items-baseline">
                  <div class="font-mono text-[12px] text-ink sm:col-span-3">Claude Tab</div>
                  <div class="text-[13px] text-ink-secondary sm:col-span-6">
                    Holds original architecture constraints, SQLite WAL choice, and schema trade-offs.
                  </div>
                  <div class="font-mono text-[11px] text-ink-muted sm:col-span-3 sm:text-right">
                    No export to Gemini
                  </div>
                </div>

                <div class="grid grid-cols-1 gap-2 p-4 sm:grid-cols-12 sm:items-baseline">
                  <div class="font-mono text-[12px] text-ink sm:col-span-3">Gemini Tab</div>
                  <div class="text-[13px] text-ink-secondary sm:col-span-6">
                    Starts blank. User must summarize earlier decisions and paste fragments manually.
                  </div>
                  <div class="font-mono text-[11px] text-ink-muted sm:col-span-3 sm:text-right">
                    Context drift begins
                  </div>
                </div>

                <div class="grid grid-cols-1 gap-2 p-4 sm:grid-cols-12 sm:items-baseline">
                  <div class="font-mono text-[12px] text-ink sm:col-span-3">ChatGPT / IDE</div>
                  <div class="text-[13px] text-ink-secondary sm:col-span-6">
                    Unaware of Claude's schema or Gemini's failure analysis unless reconstructed again.
                  </div>
                  <div class="font-mono text-[11px] text-ink-muted sm:col-span-3 sm:text-right">
                    Fragmented audit trail
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- SECTION 03: THE SOLUTION — ONE SHARED SESSION -->
    <section class="section-band bg-surface/40">
      <div class="editorial-container space-y-8">
        <div class="grid grid-cols-1 gap-6 lg:grid-cols-12 lg:items-end">
          <div class="space-y-3 lg:col-span-7">
            <div class="type-label">02 · The Solution</div>
            <h2 class="type-section text-ink">
              One conversation, across the models you choose.
            </h2>
          </div>
          <div class="lg:col-span-5 lg:text-right">
            <RouterLink
              to="/preview"
              class="inline-flex items-center gap-1.5 font-mono text-[13px] text-sage transition-colors hover:text-ink"
            >
              <span>Open full interactive sandbox</span>
              <ArrowRight class="h-4 w-4" aria-hidden="true" />
            </RouterLink>
          </div>
        </div>

        <SharedSessionDemo />
      </div>
    </section>

    <!-- SECTION 04: HOW IT WORKS (EDITORIAL NUMBERED SEQUENCE) -->
    <section class="section-band">
      <div class="editorial-container">
        <div class="mb-10 max-w-2xl space-y-3">
          <div class="type-label">03 · Workflow Mechanics</div>
          <h2 class="type-section text-ink">Four explicit stages. No hidden magic.</h2>
        </div>

        <div class="divide-y divide-border border-y border-border">
          <div
            v-for="stage in workflowStages"
            :key="stage.num"
            class="grid grid-cols-1 gap-4 py-7 md:grid-cols-12 md:items-baseline"
          >
            <div class="font-mono text-[14px] text-sage md:col-span-2">{{ stage.num }}</div>
            <h3 class="type-subsection text-ink md:col-span-3">{{ stage.title }}</h3>
            <p class="type-body md:col-span-7">{{ stage.body }}</p>
          </div>
        </div>
      </div>
    </section>

    <!-- SECTION 05: INTEROPERABILITY COMPATIBILITY MATRIX -->
    <section class="section-band bg-surface/40">
      <div class="editorial-container space-y-8">
        <div class="max-w-3xl space-y-3">
          <div class="type-label">04 · Interoperability</div>
          <h2 class="type-section text-ink">Built for a multi-model ecosystem.</h2>
          <p class="type-body">
            Every provider adapter declares explicit capability boundaries. SessionMesh distinguishes
            implemented local/API integrations, fixture-verified experimental browser adapters, and
            capabilities that are intentionally not supported.
          </p>
        </div>

        <div class="overflow-x-auto rounded-preview border border-border bg-surface">
          <table class="w-full min-w-[720px] border-collapse text-left text-[13px]">
            <thead>
              <tr class="border-b border-border bg-base font-mono text-[11px] uppercase tracking-wider text-ink-muted">
                <th class="px-4 py-3 font-medium">Target</th>
                <th class="px-4 py-3 font-medium">Surface</th>
                <th class="px-4 py-3 font-medium">Status</th>
                <th class="px-4 py-3 font-medium">Capture Boundary</th>
                <th class="px-4 py-3 font-medium">Context Handoff</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-border">
              <tr v-for="row in COMPATIBILITY_MATRIX" :key="row.target" class="align-top">
                <td class="px-4 py-3.5">
                  <div class="font-medium text-ink">{{ row.target }}</div>
                  <div class="mt-0.5 text-[12px] text-ink-muted">{{ row.notes }}</div>
                </td>
                <td class="px-4 py-3.5 font-mono text-[12px] text-ink-secondary">
                  {{ row.category }}
                </td>
                <td class="px-4 py-3.5">
                  <StatusBadge :status="row.status" />
                </td>
                <td class="px-4 py-3.5 text-ink-secondary">{{ row.capture }}</td>
                <td class="px-4 py-3.5 text-ink-secondary">{{ row.contextHandoff }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </section>

    <!-- SECTION 06: ARCHITECTURE OVERVIEW -->
    <section class="section-band">
      <div class="editorial-container space-y-8">
        <div class="grid grid-cols-1 gap-6 lg:grid-cols-12 lg:items-end">
          <div class="space-y-3 lg:col-span-8">
            <div class="type-label">05 · System Architecture</div>
            <h2 class="type-section text-ink">Infrastructure, not another chatbot.</h2>
            <p class="type-body max-w-2xl">
              A single local-first Rust runtime coordinates event persistence, context compilation,
              shared memory, content-addressable artifacts, and authenticated API/WebSocket streams.
            </p>
          </div>
          <div class="lg:col-span-4 lg:text-right">
            <RouterLink
              to="/architecture"
              class="inline-flex items-center gap-1.5 font-mono text-[13px] text-sage transition-colors hover:text-ink"
            >
              <span>Read full architecture specification</span>
              <ArrowRight class="h-4 w-4" aria-hidden="true" />
            </RouterLink>
          </div>
        </div>

        <ArchitectureDiagram />
      </div>
    </section>

    <!-- SECTION 07: UNIVERSAL SESSION PROTOCOL (USP) -->
    <section class="section-band bg-surface/40">
      <div class="editorial-container">
        <div class="grid grid-cols-1 gap-10 lg:grid-cols-12">
          <div class="space-y-4 lg:col-span-5">
            <div class="type-label">06 · Universal Session Protocol</div>
            <h2 class="type-section text-ink">A common language for AI sessions.</h2>
            <p class="type-body">
              USP v1.0.0 is SessionMesh's open, versioned project specification defining canonical
              event envelopes, message content blocks, branch ancestry, and deterministic ordering
              independent of any AI vendor.
            </p>
            <p class="text-[13px] leading-relaxed text-ink-muted">
              Note: USP is a SessionMesh project specification published with machine-readable JSON
              Schemas in <code class="font-mono text-ink-secondary">protocol/schemas/</code>, not an
              external standards-body RFC.
            </p>
          </div>

          <div class="lg:col-span-7">
            <div class="rounded-preview border border-border bg-surface">
              <div
                class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2.5"
              >
                <div class="flex flex-wrap gap-1" role="tablist" aria-label="USP Event Types">
                  <button
                    v-for="(example, key) in USP_EXAMPLES"
                    :key="key"
                    type="button"
                    role="tab"
                    :aria-selected="activeUspTab === key"
                    class="rounded-tech px-2.5 py-1 font-mono text-[11px] transition-colors"
                    :class="
                      activeUspTab === key
                        ? 'bg-elevated text-ink'
                        : 'text-ink-muted hover:text-ink-secondary'
                    "
                    @click="activeUspTab = key as UspTab"
                  >
                    {{ example.label }}
                  </button>
                </div>
                <CopyButton :text="activeUspExample.code" label="Copy JSON" />
              </div>

              <div class="overflow-x-auto bg-base p-4">
                <pre class="m-0 font-mono text-[12px] leading-relaxed text-ink-secondary">{{
                  activeUspExample.code
                }}</pre>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- SECTION 08: EDITORIAL CAPABILITY INDEX -->
    <section class="section-band">
      <div class="editorial-container space-y-8">
        <div class="max-w-2xl space-y-3">
          <div class="type-label">07 · Capabilities</div>
          <h2 class="type-section text-ink">Built for durable, portable workflows.</h2>
        </div>

        <div class="divide-y divide-border border-y border-border">
          <div v-for="cap in CAPABILITIES_INDEX" :key="cap.index">
            <button
              type="button"
              class="grid w-full grid-cols-1 gap-3 py-5 text-left transition-colors hover:bg-surface/60 md:grid-cols-12 md:items-center"
              :aria-expanded="expandedCapability === cap.index"
              @click="expandedCapability = expandedCapability === cap.index ? '' : cap.index"
            >
              <span class="font-mono text-[12px] text-sage md:col-span-1">{{ cap.index }}</span>
              <span class="text-[16px] font-medium text-ink md:col-span-4">{{ cap.title }}</span>
              <span class="text-[14px] text-ink-secondary md:col-span-4">{{ cap.description }}</span>
              <span class="flex items-center justify-between gap-2 md:col-span-3 md:justify-end">
                <StatusBadge :status="cap.status" />
                <ChevronDown
                  class="h-4 w-4 text-ink-muted transition-transform duration-200"
                  :class="expandedCapability === cap.index ? 'rotate-180 text-ink' : ''"
                  aria-hidden="true"
                />
              </span>
            </button>

            <div
              v-if="expandedCapability === cap.index"
              class="grid grid-cols-1 border-t border-border/60 bg-surface/70 px-4 py-4 md:grid-cols-12"
            >
              <div class="font-mono text-[11px] uppercase tracking-wider text-ink-muted md:col-span-2">
                {{ cap.group }}
              </div>
              <p class="text-[14px] leading-relaxed text-ink-secondary md:col-span-10">
                {{ cap.detail }}
              </p>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- SECTION 09: PRIVACY & OWNERSHIP -->
    <section class="section-band bg-surface/40">
      <div class="editorial-container space-y-8">
        <div class="grid grid-cols-1 gap-10 lg:grid-cols-12 lg:items-start">
          <div class="space-y-4 lg:col-span-5">
            <div class="type-label">08 · Privacy & Ownership</div>
            <h2 class="type-section text-ink">Your sessions. Your infrastructure.</h2>
            <p class="type-body">
              SessionMesh runs locally on <code class="font-mono text-ink">127.0.0.1</code> with
              SQLite WAL, scoped bearer authentication, strict origin allowlists, and a local
              XChaCha20-Poly1305 credential vault—without requiring a cloud account or telemetry.
            </p>
            <ul class="space-y-2.5 text-[14px] text-ink-secondary">
              <li class="flex items-start gap-2.5">
                <span class="mt-2 h-1.5 w-1.5 shrink-0 bg-sage" aria-hidden="true" />
                <span>Exclude individual messages or disconnect providers at any time.</span>
              </li>
              <li class="flex items-start gap-2.5">
                <span class="mt-2 h-1.5 w-1.5 shrink-0 bg-sage" aria-hidden="true" />
                <span>
                  Export complete <code class="font-mono text-ink">.sessionmesh</code> archives with
                  automatic secret redaction.
                </span>
              </li>
              <li class="flex items-start gap-2.5">
                <span class="mt-2 h-1.5 w-1.5 shrink-0 bg-sage" aria-hidden="true" />
                <span>
                  Transparent boundary: any plaintext context you explicitly approve and send to an
                  external AI provider is processed by that provider under its own terms.
                </span>
              </li>
            </ul>
          </div>

          <div class="lg:col-span-7">
            <PrivacyFlowDiagram />
          </div>
        </div>
      </div>
    </section>

    <!-- SECTION 10: DEVELOPER EXPERIENCE -->
    <section class="section-band">
      <div class="editorial-container space-y-8">
        <div class="grid grid-cols-1 gap-6 lg:grid-cols-12 lg:items-end">
          <div class="space-y-3 lg:col-span-8">
            <div class="type-label">09 · Developer Experience</div>
            <h2 class="type-section text-ink">Built to be integrated.</h2>
            <p class="type-body max-w-2xl">
              Operate SessionMesh through its native CLI, versioned
              <code class="font-mono text-ink">/api/v1</code> REST and WebSocket interfaces, scoped
              MCP stdio server for coding agents, TypeScript SDK, or Python SDK.
            </p>
          </div>
          <div class="lg:col-span-4 lg:text-right">
            <RouterLink
              to="/developers"
              class="inline-flex items-center gap-1.5 font-mono text-[13px] text-sage transition-colors hover:text-ink"
            >
              <span>Developer integration guide</span>
              <ArrowRight class="h-4 w-4" aria-hidden="true" />
            </RouterLink>
          </div>
        </div>

        <DeveloperTerminal />
      </div>
    </section>

    <!-- SECTION 11: OPEN-SOURCE MISSION -->
    <section class="section-band bg-surface/40">
      <div class="editorial-container">
        <div class="grid grid-cols-1 gap-10 lg:grid-cols-12">
          <div class="space-y-4 lg:col-span-7">
            <div class="type-label">10 · Open-Source Mission</div>
            <h2 class="type-section text-ink">AI interoperability should be open.</h2>
            <p class="type-body max-w-2xl">
              Conversation history is becoming core engineering memory. Keeping it locked inside
              single-vendor web silos slows down developers and researchers. SessionMesh is
              licensed under Apache 2.0 so anyone can inspect the protocol, self-host optional sync,
              and contribute adapters for new models and tools.
            </p>
          </div>

          <div class="flex flex-col justify-end gap-2.5 lg:col-span-5">
            <a
              :href="siteConfig.urls.github"
              target="_blank"
              rel="noopener noreferrer"
              class="flex items-center justify-between rounded-tech border border-border bg-base px-4 py-3 text-[14px] text-ink transition-colors hover:border-sage"
            >
              <span>Explore the GitHub repository</span>
              <ArrowUpRight class="h-4 w-4 text-sage" aria-hidden="true" />
            </a>
            <RouterLink
              to="/architecture"
              class="flex items-center justify-between rounded-tech border border-border bg-base px-4 py-3 text-[14px] text-ink transition-colors hover:border-sage"
            >
              <span>Read the architecture &amp; USP protocol</span>
              <ArrowRight class="h-4 w-4 text-sage" aria-hidden="true" />
            </RouterLink>
            <RouterLink
              to="/developers"
              class="flex items-center justify-between rounded-tech border border-border bg-base px-4 py-3 text-[14px] text-ink transition-colors hover:border-sage"
            >
              <span>Contribute a provider adapter</span>
              <ArrowRight class="h-4 w-4 text-sage" aria-hidden="true" />
            </RouterLink>
            <RouterLink
              to="/roadmap"
              class="flex items-center justify-between rounded-tech border border-border bg-base px-4 py-3 text-[14px] text-ink transition-colors hover:border-sage"
            >
              <span>Follow the development roadmap</span>
              <ArrowRight class="h-4 w-4 text-sage" aria-hidden="true" />
            </RouterLink>
          </div>
        </div>
      </div>
    </section>

    <!-- SECTION 12: FINAL CALL TO ACTION -->
    <section class="section-band">
      <div class="editorial-container">
        <div class="grid grid-cols-1 gap-8 lg:grid-cols-12 lg:items-end">
          <div class="space-y-4 lg:col-span-8">
            <div class="type-label">SessionMesh · Apache 2.0</div>
            <h2 class="type-hero text-ink">One session. Any AI. Everywhere.</h2>
            <p class="type-body max-w-xl">
              A shared session layer for a world that uses more than one model.
            </p>
          </div>
          <div class="flex flex-wrap gap-3 lg:col-span-4 lg:justify-end">
            <RouterLink
              to="/preview"
              class="inline-flex h-11 items-center gap-2 rounded-tech bg-ink px-5 text-[14px] font-medium text-base transition-opacity hover:opacity-90"
            >
              <span>Try the interactive preview</span>
              <ArrowRight class="h-4 w-4" aria-hidden="true" />
            </RouterLink>
            <a
              :href="siteConfig.urls.github"
              target="_blank"
              rel="noopener noreferrer"
              class="inline-flex h-11 items-center gap-1.5 rounded-tech border border-border bg-surface px-5 text-[14px] font-medium text-ink-secondary transition-colors hover:border-sage hover:text-ink"
            >
              <span>Explore the project</span>
              <ArrowUpRight class="h-4 w-4" aria-hidden="true" />
            </a>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>
