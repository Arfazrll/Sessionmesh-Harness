<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import ArchitectureDiagram from "@/components/diagrams/ArchitectureDiagram.vue";
import PrivacyFlowDiagram from "@/components/diagrams/PrivacyFlowDiagram.vue";

const chapters = [
  { id: "overview", num: "01", title: "System Overview" },
  { id: "boundaries", num: "02", title: "Synchronization Boundaries" },
  { id: "event-sourcing", num: "03", title: "Event-Driven Sync & SQLite WAL" },
  { id: "adapters", num: "04", title: "Browser & Official API Adapters" },
  { id: "context-compiler", num: "05", title: "Context Compiler & Prompt Security" },
  { id: "privacy", num: "06", title: "Privacy & Trust Model" },
  { id: "limitations", num: "07", title: "Known Technical Limitations" },
];

const activeChapter = ref("overview");
let observer: IntersectionObserver | null = null;

onMounted(() => {
  if (typeof IntersectionObserver === "undefined") return;
  observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          activeChapter.value = entry.target.id;
        }
      }
    },
    { rootMargin: "-20% 0px -65% 0px" },
  );
  for (const ch of chapters) {
    const el = document.getElementById(ch.id);
    if (el) observer.observe(el);
  }
});

onUnmounted(() => {
  observer?.disconnect();
});
</script>

<template>
  <div class="py-14 lg:py-20">
    <div class="editorial-container">
      <header class="mb-12 max-w-3xl space-y-4 border-b border-border pb-10">
        <div class="type-label">Architecture Specification · USP v1.0.0</div>
        <h1 class="type-hero text-ink">Engineered for local-first session durability.</h1>
        <p class="type-body">
          SessionMesh separates provider-specific integrations from a deterministic Rust core,
          persisting normalized events in SQLite WAL before broadcasting updates or compiling
          context packages.
        </p>
      </header>

      <div class="grid grid-cols-1 gap-12 lg:grid-cols-12">
        <!-- Sticky TOC -->
        <aside class="lg:col-span-3">
          <nav class="sticky top-24 space-y-1" aria-label="Architecture table of contents">
            <div class="mb-3 font-mono text-[11px] uppercase tracking-wider text-ink-muted">
              Chapters
            </div>
            <a
              v-for="ch in chapters"
              :key="ch.id"
              :href="`#${ch.id}`"
              class="flex items-baseline gap-2.5 rounded-tech px-2.5 py-1.5 text-[13px] transition-colors"
              :class="
                activeChapter === ch.id
                  ? 'bg-elevated font-medium text-ink'
                  : 'text-ink-muted hover:text-ink-secondary'
              "
            >
              <span class="font-mono text-[11px] text-sage">{{ ch.num }}</span>
              <span>{{ ch.title }}</span>
            </a>
          </nav>
        </aside>

        <!-- Technical Chapters -->
        <div class="space-y-16 lg:col-span-9">
          <section id="overview" class="scroll-mt-24 space-y-6">
            <div class="space-y-2">
              <div class="type-label">01 · System Overview</div>
              <h2 class="type-section text-ink">Layered Monorepo Architecture</h2>
              <p class="type-body max-w-3xl">
                The default local installation requires no PostgreSQL, Redis, Docker, or external
                cloud SaaS. A single Rust binary (<code class="font-mono text-ink">sessionmesh</code>)
                hosts the SQLite WAL database, content-addressable artifact store, encrypted vault,
                Axum HTTP/WS API, and MCP stdio server.
              </p>
            </div>
            <ArchitectureDiagram />
          </section>

          <section id="boundaries" class="scroll-mt-24 space-y-5 border-t border-border pt-12">
            <div class="type-label">02 · Honest Synchronization Boundaries</div>
            <h2 class="type-section text-ink">Four Distinct Synchronization Layers</h2>
            <p class="type-body max-w-3xl">
              SessionMesh explicitly avoids conflating overlay transcript display with native vendor
              conversation state or inaccessible model internals.
            </p>
            <div class="overflow-x-auto rounded-preview border border-border bg-surface">
              <table class="w-full min-w-[600px] border-collapse text-left text-[13px]">
                <thead>
                  <tr class="border-b border-border bg-base font-mono text-[11px] uppercase text-ink-muted">
                    <th class="px-4 py-3">Layer</th>
                    <th class="px-4 py-3">What Moves</th>
                    <th class="px-4 py-3">Mechanism</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-border">
                  <tr>
                    <td class="px-4 py-3 font-medium text-ink">Shared Transcript Sync</td>
                    <td class="px-4 py-3 text-ink-secondary">Normalized USP v1.0.0 events</td>
                    <td class="px-4 py-3 text-ink-secondary">SQLite WAL + authenticated WebSocket</td>
                  </tr>
                  <tr>
                    <td class="px-4 py-3 font-medium text-ink">Context Transfer</td>
                    <td class="px-4 py-3 text-ink-secondary">Compiled user-approved context package</td>
                    <td class="px-4 py-3 text-ink-secondary">Editor preparation (browser) or API payload</td>
                  </tr>
                  <tr>
                    <td class="px-4 py-3 font-medium text-ink">Native History Mutation</td>
                    <td class="px-4 py-3 text-ink-secondary">Provider-side server history</td>
                    <td class="px-4 py-3 text-ink-muted">Not attempted unless an official API supports it</td>
                  </tr>
                  <tr>
                    <td class="px-4 py-3 font-medium text-ink">Internal Model / KV State</td>
                    <td class="px-4 py-3 text-ink-secondary">Hidden reasoning or system prompts</td>
                    <td class="px-4 py-3 text-ink-muted">Inaccessible and never extracted</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </section>

          <section id="event-sourcing" class="scroll-mt-24 space-y-4 border-t border-border pt-12">
            <div class="type-label">03 · Event-Driven Sync &amp; Persistence</div>
            <h2 class="type-section text-ink">Effectively-Once Ingestion &amp; Recovery</h2>
            <p class="type-body max-w-3xl">
              Every state transition is written to the append-only <code class="font-mono text-ink">events</code>
              table inside a SQLite WAL transaction alongside materialized projections
              (<code class="font-mono text-ink">messages</code>, <code class="font-mono text-ink">message_versions</code>,
              <code class="font-mono text-ink">sync_cursors</code>). Ordering relies on
              <code class="font-mono text-ink">(logical_clock, sequence, event_id)</code> rather than
              wall-clock timestamps alone.
            </p>
            <p class="type-body max-w-3xl">
              Duplicate deliveries from retries or offline browser extension queues collapse cleanly
              via <code class="font-mono text-ink">UNIQUE(event_id)</code> and
              <code class="font-mono text-ink">UNIQUE(session_id, idempotency_key)</code>. Echo loops
              are suppressed using <code class="font-mono text-ink">origin_id</code>,
              <code class="font-mono text-ink">correlation_id</code>, and prepared-context hashes.
            </p>
          </section>

          <section id="adapters" class="scroll-mt-24 space-y-4 border-t border-border pt-12">
            <div class="type-label">04 · Provider Adapter System</div>
            <h2 class="type-section text-ink">Explicit Capability Negotiation</h2>
            <p class="type-body max-w-3xl">
              Browser adapters (Claude, ChatGPT, Gemini, Copilot) run inside a Manifest V3 WXT
              extension with Shadow DOM isolation and multi-selector fallback chains. Official API
              adapters (OpenAI, Anthropic, Google Gemini, GitHub Models) and local adapters (Ollama,
              OpenAI-compatible) implement the Rust <code class="font-mono text-ink">ProviderAdapter</code>
              trait with SSE/NDJSON streaming.
            </p>
          </section>

          <section id="context-compiler" class="scroll-mt-24 space-y-4 border-t border-border pt-12">
            <div class="type-label">05 · Context Compiler</div>
            <h2 class="type-section text-ink">Prompt-Injection-Hardened Compilation</h2>
            <p class="type-body max-w-3xl">
              The compiler enforces seven policies (<code class="font-mono text-ink">full</code>,
              <code class="font-mono text-ink">incremental</code>, <code class="font-mono text-ink">recent_messages</code>,
              <code class="font-mono text-ink">selective</code>, <code class="font-mono text-ink">relevant</code>,
              <code class="font-mono text-ink">summarized</code>, <code class="font-mono text-ink">custom</code>).
              Messages flagged <code class="font-mono text-ink">excluded_from_sync</code> are filtered
              before serialization. Historical assistant outputs from external providers are
              explicitly framed inside escaped transcript delimiters as contextual data—never
              elevated to trusted system instructions.
            </p>
          </section>

          <section id="privacy" class="scroll-mt-24 space-y-6 border-t border-border pt-12">
            <div class="space-y-2">
              <div class="type-label">06 · Privacy &amp; Security Boundaries</div>
              <h2 class="type-section text-ink">Local Control by Default</h2>
              <p class="type-body max-w-3xl">
                Local endpoints bind to <code class="font-mono text-ink">127.0.0.1:4180</code> with
                constant-time 256-bit Bearer auth, strict Origin allowlists, secret redaction, and
                an encrypted local XChaCha20-Poly1305 vault. Cross-device synchronization is strictly
                opt-in through the zero-knowledge <code class="font-mono text-ink">sessionmesh-relay</code>.
              </p>
            </div>
            <PrivacyFlowDiagram />
          </section>

          <section id="limitations" class="scroll-mt-24 space-y-4 border-t border-border pt-12">
            <div class="type-label">07 · Known Technical Limitations</div>
            <h2 class="type-section text-ink">Transparent Constraints</h2>
            <ul class="max-w-3xl space-y-3 text-[15px] leading-relaxed text-ink-secondary">
              <li class="border-l-2 border-border pl-4">
                Browser DOM selectors on third-party AI web apps can change without notice; adapters
                include fallback selector chains and health diagnostics.
              </li>
              <li class="border-l-2 border-border pl-4">
                Checkpoints restore SessionMesh-managed local branches non-destructively and do not
                roll back remote provider conversation history.
              </li>
              <li class="border-l-2 border-border pl-4">
                Plaintext context explicitly approved and submitted to an external AI provider is
                processed by that provider under its own privacy terms.
              </li>
              <li class="border-l-2 border-border pl-4">
                Automated CI validates browser adapters against deterministic HTML fixtures; live
                provider account testing requires user-owned credentials and browser sessions.
              </li>
            </ul>
          </section>
        </div>
      </div>
    </div>
  </div>
</template>
