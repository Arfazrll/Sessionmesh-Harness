export const siteConfig = {
  name: "SessionMesh",
  tagline: "One session. Any AI. Everywhere.",
  brandStatement: "Your context belongs to you.",
  license: "Apache-2.0",
  protocolVersion: "USP v1.0.0",
  projectStatus: "Active open-source alpha (v0.1.0)",
  urls: {
    site: import.meta.env.VITE_SITE_URL || "https://sessionmesh.dev",
    github: import.meta.env.VITE_GITHUB_URL || "https://github.com/Arfazrll/Sessionmesh-Harness",
    docs:
      import.meta.env.VITE_DOCS_URL ||
      "https://github.com/Arfazrll/Sessionmesh-Harness/tree/main/docs",
    releases:
      import.meta.env.VITE_RELEASES_URL ||
      "https://github.com/Arfazrll/Sessionmesh-Harness/releases",
  },
  nav: [
    { label: "Product", to: "/" },
    { label: "Architecture", to: "/architecture" },
    { label: "Developers", to: "/developers" },
    { label: "Roadmap", to: "/roadmap" },
    { label: "About", to: "/about" },
  ],
} as const;
