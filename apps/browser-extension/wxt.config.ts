import { defineConfig } from "wxt";

export default defineConfig({
  modules: ["@wxt-dev/module-svelte"],
  manifest: {
    name: "SessionMesh — Universal AI Session Sync",
    short_name: "SessionMesh",
    description:
      "Local-first universal AI session synchronization sidebar for ChatGPT, Claude, Google Gemini, and Copilot.",
    version: "0.1.0",
    permissions: ["storage"],
    host_permissions: [
      "https://chatgpt.com/*",
      "https://claude.ai/*",
      "https://gemini.google.com/*",
      "https://copilot.microsoft.com/*",
      "https://github.com/copilot*",
      "http://127.0.0.1:4180/*",
      "http://localhost:4180/*",
    ],
  },
});
