/** @type {import('tailwindcss').Config} */
export default {
  darkMode: ["class", '[data-theme="dark"]'],
  content: ["./index.html", "./src/**/*.{vue,ts}"],
  theme: {
    extend: {
      fontFamily: {
        sans: ['"IBM Plex Sans"', "ui-sans-serif", "system-ui", "-apple-system", "sans-serif"],
        mono: ['"IBM Plex Mono"', "ui-monospace", "SFMono-Regular", "monospace"],
      },
      colors: {
        base: "var(--bg-base)",
        surface: "var(--bg-surface)",
        elevated: "var(--bg-elevated)",
        border: "var(--border-subtle)",
        ink: {
          DEFAULT: "var(--text-primary)",
          secondary: "var(--text-secondary)",
          muted: "var(--text-muted)",
        },
        sage: {
          DEFAULT: "var(--accent-primary)",
          strong: "var(--accent-strong)",
          surface: "var(--accent-surface)",
        },
        status: {
          ok: "var(--sem-success)",
          warn: "var(--sem-warning)",
          err: "var(--sem-error)",
        },
      },
      maxWidth: {
        editorial: "85rem",
      },
      borderRadius: {
        tech: "4px",
        panel: "6px",
        preview: "8px",
      },
    },
  },
  plugins: [],
};
