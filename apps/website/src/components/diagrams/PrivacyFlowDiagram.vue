<template>
  <div class="rounded-preview border border-border bg-surface p-4 sm:p-6">
    <div class="mb-3 flex items-center justify-between border-b border-border pb-2.5">
      <span class="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
        Local-First Trust Boundary & Controlled Outbound Transfer
      </span>
      <span class="font-mono text-[11px] text-sage">No Mandatory Cloud</span>
    </div>

    <div class="w-full overflow-x-auto">
      <svg
        viewBox="0 0 680 210"
        class="h-auto w-full min-w-[460px]"
        role="img"
        aria-label="Local trust boundary showing SQLite WAL and encrypted credential vault behind an explicit user approval gate before external AI provider transfer"
      >
        <title>SessionMesh Privacy and Ownership Data Flow</title>
        <!-- Local Machine Boundary -->
        <rect
          x="12"
          y="14"
          width="330"
          height="182"
          rx="6"
          fill="var(--bg-base)"
          stroke="var(--accent-primary)"
          stroke-dasharray="4 3"
          stroke-width="1.25"
        />
        <text
          x="26"
          y="34"
          fill="var(--accent-primary)"
          font-family="IBM Plex Mono, monospace"
          font-size="10"
          letter-spacing="1"
        >
          YOUR LOCAL MACHINE (127.0.0.1)
        </text>

        <rect x="26" y="48" width="140" height="58" rx="4" fill="var(--bg-surface)" stroke="var(--border-subtle)" />
        <text x="38" y="72" fill="var(--text-primary)" font-family="IBM Plex Sans, sans-serif" font-size="12.5" font-weight="500">
          SQLite WAL Store
        </text>
        <text x="38" y="90" fill="var(--text-muted)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          Events &amp; Memory
        </text>

        <rect x="26" y="122" width="140" height="58" rx="4" fill="var(--bg-surface)" stroke="var(--border-subtle)" />
        <text x="38" y="146" fill="var(--text-primary)" font-family="IBM Plex Sans, sans-serif" font-size="12.5" font-weight="500">
          Local Vault
        </text>
        <text x="38" y="164" fill="var(--text-muted)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          XChaCha20-Poly1305
        </text>

        <rect x="190" y="74" width="136" height="78" rx="4" fill="var(--bg-elevated)" stroke="var(--border-subtle)" />
        <text x="202" y="98" fill="var(--text-primary)" font-family="IBM Plex Sans, sans-serif" font-size="12.5" font-weight="500">
          Privacy Filter
        </text>
        <text x="202" y="116" fill="var(--text-secondary)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          Redacts secrets
        </text>
        <text x="202" y="132" fill="var(--text-secondary)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          Drops excluded msgs
        </text>

        <path d="M 166 77 H 190 M 166 151 H 178 V 126 H 190" stroke="var(--border-subtle)" fill="none" stroke-width="1.25" />

        <!-- Explicit User Approval Gate -->
        <rect x="378" y="64" width="112" height="96" rx="5" fill="var(--bg-elevated)" stroke="var(--accent-primary)" stroke-width="1.5" />
        <text x="434" y="94" text-anchor="middle" fill="var(--accent-primary)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          CONSENT GATE
        </text>
        <text x="434" y="115" text-anchor="middle" fill="var(--text-primary)" font-family="IBM Plex Sans, sans-serif" font-size="12" font-weight="500">
          User Reviews
        </text>
        <text x="434" y="132" text-anchor="middle" fill="var(--text-primary)" font-family="IBM Plex Sans, sans-serif" font-size="12" font-weight="500">
          &amp; Approves
        </text>
        <path d="M 326 112 H 378" stroke="var(--accent-primary)" stroke-width="1.5" />

        <!-- External Provider Destinations -->
        <path d="M 490 112 H 524" stroke="var(--border-subtle)" stroke-width="1.5" />
        <rect x="524" y="40" width="142" height="142" rx="5" fill="var(--bg-base)" stroke="var(--border-subtle)" />
        <text x="538" y="62" fill="var(--text-muted)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          DESTINATION AI
        </text>
        <text x="538" y="88" fill="var(--text-primary)" font-family="IBM Plex Sans, sans-serif" font-size="12.5">
          Selected Provider
        </text>
        <text x="538" y="108" fill="var(--text-secondary)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          Receives only
        </text>
        <text x="538" y="124" fill="var(--text-secondary)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          approved plaintext
        </text>
        <text x="538" y="140" fill="var(--text-secondary)" font-family="IBM Plex Mono, monospace" font-size="9.5">
          context package.
        </text>
        <text x="538" y="164" fill="var(--text-muted)" font-family="IBM Plex Mono, monospace" font-size="9">
          (or 100% local Ollama)
        </text>
      </svg>
    </div>
  </div>
</template>
