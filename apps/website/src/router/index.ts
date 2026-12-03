import { createRouter, createWebHistory } from "vue-router";

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  scrollBehavior(to, _from, savedPosition) {
    if (savedPosition) return savedPosition;
    if (to.hash) return { el: to.hash, behavior: "smooth" };
    return { top: 0 };
  },
  routes: [
    {
      path: "/",
      name: "home",
      component: () => import("@/views/HomeView.vue"),
      meta: {
        title: "SessionMesh — Universal AI Session Infrastructure",
        description:
          "An open-source, local-first AI session synchronization harness designed to connect conversations, context, and workflows across multiple AI providers.",
      },
    },
    {
      path: "/preview",
      name: "preview",
      component: () => import("@/views/PreviewView.vue"),
      meta: {
        title: "Interactive Preview — SessionMesh",
        description:
          "Deterministic browser-based simulation of cross-provider session synchronization, context compilation, handoff approval, offline queuing, and branching.",
      },
    },
    {
      path: "/architecture",
      name: "architecture",
      component: () => import("@/views/ArchitectureView.vue"),
      meta: {
        title: "Architecture & USP v1.0.0 — SessionMesh",
        description:
          "Technical architecture of SessionMesh: Universal Session Protocol, SQLite WAL event sourcing, Context Compiler, adapter boundaries, and security model.",
      },
    },
    {
      path: "/developers",
      name: "developers",
      component: () => import("@/views/DevelopersView.vue"),
      meta: {
        title: "Developers & Integrations — SessionMesh",
        description:
          "Local setup, CLI commands, /api/v1 REST and WebSocket examples, MCP server setup for VS Code Copilot, Claude Code, Codex, and Gemini CLI, plus SDKs.",
      },
    },
    {
      path: "/about",
      name: "about",
      component: () => import("@/views/AboutView.vue"),
      meta: {
        title: "About & Philosophy — SessionMesh",
        description:
          "Why SessionMesh exists: local-first AI ownership, open-source interoperability, transparent provider boundaries, and portable user context.",
      },
    },
    {
      path: "/roadmap",
      name: "roadmap",
      component: () => import("@/views/RoadmapView.vue"),
      meta: {
        title: "Development Roadmap — SessionMesh",
        description:
          "Transparent development progress for SessionMesh Core, Universal Session Protocol, browser adapters, MCP tooling, and optional E2EE sync.",
      },
    },
    {
      path: "/:pathMatch(.*)*",
      name: "not-found",
      component: () => import("@/views/NotFoundView.vue"),
      meta: {
        title: "404 Not Found — SessionMesh",
        description: "The requested SessionMesh documentation or preview route does not exist.",
      },
    },
  ],
});

router.afterEach((to) => {
  const title = (to.meta.title as string) || "SessionMesh — Universal AI Session Infrastructure";
  const desc = (to.meta.description as string) || "";
  document.title = title;
  const metaDesc = document.querySelector('meta[name="description"]');
  if (metaDesc && desc) {
    metaDesc.setAttribute("content", desc);
  }
});

export default router;
