<script setup lang="ts">
import { ref, computed } from "vue";
import { RotateCcw, ArrowRight, Check } from "lucide-vue-next";

interface StepItem {
  step: number;
  label: string;
  eventType: string;
  origin: string;
  note: string;
}

const steps: StepItem[] = [
  {
    step: 1,
    label: "Capture in Claude",
    eventType: "message.completed",
    origin: "claude-web",
    note: "Visible user prompt & assistant architecture proposal normalized into USP v1.0.0.",
  },
  {
    step: 2,
    label: "Compile for Gemini",
    eventType: "context.compiled",
    origin: "context-compiler",
    note: "Context package compiled (~142 est. tokens) with prompt-injection boundary tags.",
  },
  {
    step: 3,
    label: "Approve Handoff",
    eventType: "context.applied",
    origin: "user-consent",
    note: "User reviews preview and inserts context into Gemini prompt input (no auto-submit).",
  },
  {
    step: 4,
    label: "Gemini Responds",
    eventType: "message.completed",
    origin: "gemini-web",
    note: "Simulated Gemini critique joins the exact same universal session timeline.",
  },
  {
    step: 5,
    label: "Continue in ChatGPT",
    eventType: "context.compiled",
    origin: "chatgpt-web",
    note: "Combined Claude + Gemini history is ready for ChatGPT without manual copy-paste.",
  },
];

const currentStep = ref(1);

const activeStepMeta = computed(() => steps[currentStep.value - 1]);

function advance() {
  if (currentStep.value < steps.length) {
    currentStep.value += 1;
  }
}

function reset() {
  currentStep.value = 1;
}
</script>

<template>
  <div class="rounded-preview border border-border bg-surface">
    <!-- Simulation Notice & Manual Controls -->
    <div
      class="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 sm:px-5"
    >
      <div class="flex flex-wrap items-center gap-2.5">
        <span
          class="rounded-tech border border-status-warn/40 bg-base px-2 py-0.5 font-mono text-[11px] uppercase tracking-wider text-status-warn"
        >
          Simulated Demonstration
        </span>
        <span class="font-mono text-[12px] text-ink-muted">
          Step {{ currentStep }} of {{ steps.length }} — {{ activeStepMeta.label }}
        </span>
      </div>

      <div class="flex items-center gap-2">
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-tech border border-border bg-base px-3 py-1.5 font-mono text-[12px] text-ink-secondary transition-colors hover:border-sage hover:text-ink"
          @click="reset"
        >
          <RotateCcw class="h-3.5 w-3.5" aria-hidden="true" />
          Reset
        </button>
        <button
          type="button"
          :disabled="currentStep >= steps.length"
          class="inline-flex items-center gap-1.5 rounded-tech bg-ink px-3.5 py-1.5 font-mono text-[12px] font-medium text-base transition-opacity hover:opacity-90 disabled:opacity-40"
          @click="advance"
        >
          <span>{{ currentStep >= steps.length ? "Workflow complete" : "Next step" }}</span>
          <ArrowRight v-if="currentStep < steps.length" class="h-3.5 w-3.5" aria-hidden="true" />
          <Check v-else class="h-3.5 w-3.5" aria-hidden="true" />
        </button>
      </div>
    </div>

    <!-- Stepper Buttons -->
    <div
      class="grid grid-cols-2 border-b border-border sm:grid-cols-5"
      role="tablist"
      aria-label="Cross-provider handoff workflow steps"
    >
      <button
        v-for="s in steps"
        :key="s.step"
        type="button"
        role="tab"
        :aria-selected="currentStep === s.step"
        class="border-r border-border px-3 py-2.5 text-left transition-colors last:border-r-0"
        :class="
          currentStep === s.step
            ? 'bg-elevated text-ink'
            : currentStep > s.step
              ? 'bg-surface text-ink-secondary hover:bg-elevated/60'
              : 'bg-base/40 text-ink-muted hover:text-ink-secondary'
        "
        @click="currentStep = s.step"
      >
        <div class="font-mono text-[10px] text-sage">0{{ s.step }}</div>
        <div class="mt-0.5 truncate text-[12px] font-medium">{{ s.label }}</div>
      </button>
    </div>

    <!-- Three Connected Provider Panels -->
    <div class="grid grid-cols-1 divide-y divide-border lg:grid-cols-3 lg:divide-x lg:divide-y-0">
      <!-- Claude -->
      <div class="p-4 sm:p-5">
        <div class="mb-3 flex items-center justify-between">
          <span class="font-mono text-[12px] font-medium text-ink">Claude</span>
          <span class="font-mono text-[11px] text-status-ok">Captured</span>
        </div>
        <div class="space-y-2.5 text-[13px] leading-relaxed">
          <div class="rounded-tech border border-border bg-base p-3">
            <div class="mb-1 font-mono text-[10px] uppercase text-ink-muted">User</div>
            <p class="text-ink">
              Design a crash-safe local event store for syncing AI transcripts across browser tabs.
            </p>
          </div>
          <div class="rounded-tech border border-sage/40 bg-base p-3">
            <div class="mb-1 font-mono text-[10px] uppercase text-sage">
              Claude (Simulated Response)
            </div>
            <p class="text-ink-secondary">
              Use SQLite in WAL mode with an append-only events table, UNIQUE(session_id,
              idempotency_key), and logical clocks.
            </p>
          </div>
        </div>
      </div>

      <!-- Gemini -->
      <div class="p-4 sm:p-5">
        <div class="mb-3 flex items-center justify-between">
          <span class="font-mono text-[12px] font-medium text-ink">Gemini</span>
          <span
            class="font-mono text-[11px]"
            :class="currentStep >= 3 ? 'text-status-ok' : 'text-ink-muted'"
          >
            {{
              currentStep < 2
                ? "Waiting"
                : currentStep === 2
                  ? "Preview Ready"
                  : currentStep === 3
                    ? "Handoff Approved"
                    : "Synchronized"
            }}
          </span>
        </div>

        <div class="space-y-2.5 text-[13px] leading-relaxed">
          <div
            v-if="currentStep >= 2"
            class="rounded-tech border border-dashed border-sage/60 bg-sage-surface p-3"
          >
            <div class="mb-1 font-mono text-[10px] uppercase text-sage">
              {{
                currentStep === 2
                  ? "Pending User Approval (Not Sent)"
                  : "Compiled Context Prepared in Editor"
              }}
            </div>
            <p class="font-mono text-[11px] text-ink-secondary">
              [SessionMesh Handoff · 2 msgs from claude-web · ~142 est. tok]
            </p>
          </div>
          <div v-else class="rounded-tech border border-border bg-base/50 p-3 text-ink-muted">
            Advance to Step 02 to compile Claude's normalized transcript for Gemini.
          </div>

          <div v-if="currentStep >= 4" class="rounded-tech border border-sage/40 bg-base p-3">
            <div class="mb-1 font-mono text-[10px] uppercase text-sage">
              Gemini (Simulated Response)
            </div>
            <p class="text-ink-secondary">
              Add origin_id filtering and prepared-context hash suppression so browser tabs never
              re-ingest their own injected context.
            </p>
          </div>
        </div>
      </div>

      <!-- ChatGPT -->
      <div class="p-4 sm:p-5">
        <div class="mb-3 flex items-center justify-between">
          <span class="font-mono text-[12px] font-medium text-ink">ChatGPT</span>
          <span
            class="font-mono text-[11px]"
            :class="currentStep >= 5 ? 'text-status-ok' : 'text-ink-muted'"
          >
            {{ currentStep >= 5 ? "Ready to Continue" : "Listening via WS" }}
          </span>
        </div>

        <div class="space-y-2.5 text-[13px] leading-relaxed">
          <div v-if="currentStep >= 5" class="rounded-tech border border-sage/60 bg-base p-3">
            <div class="mb-1 font-mono text-[10px] uppercase text-sage">
              Combined Shared Context (Claude + Gemini)
            </div>
            <p class="text-ink-secondary">
              4 messages synchronized with source attribution. ChatGPT receives both the SQLite WAL
              design and loop-suppression rules without manual reconstruction.
            </p>
          </div>
          <div v-else class="rounded-tech border border-border bg-base/50 p-3 text-ink-muted">
            SessionMesh sidebar mirrors shared events in real time. Advance to Step 05 to continue
            in ChatGPT.
          </div>
        </div>
      </div>
    </div>

    <!-- Shared USP Event Footer Bar -->
    <div
      class="flex flex-col gap-1 border-t border-border bg-base px-4 py-3 font-mono text-[11px] sm:flex-row sm:items-center sm:justify-between sm:px-5"
    >
      <div class="text-sage">
        EVENT · {{ activeStepMeta.eventType }} · origin={{ activeStepMeta.origin }}
      </div>
      <div class="text-ink-secondary">{{ activeStepMeta.note }}</div>
    </div>
  </div>
</template>
