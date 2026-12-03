# SessionMesh Public Website (`apps/website`)

Public-facing product identity, technical documentation portal, and deterministic interactive preview for **SessionMesh** — built with Vue 3, TypeScript, Vite, Tailwind CSS, Vue Router, VueUse, and Lucide Vue Next.

## Local Development

```bash
pnpm --filter @sessionmesh/website dev
```

## Verification Gates

```bash
pnpm --filter @sessionmesh/website typecheck
pnpm --filter @sessionmesh/website lint
pnpm --filter @sessionmesh/website test
pnpm --filter @sessionmesh/website build
pnpm --filter @sessionmesh/website test:e2e
```

## Deployment (Static Hosting)
This application builds to a standalone static bundle (`apps/website/dist`) with zero backend requirement for the interactive browser simulation:
- **Vercel**: Uses [vercel.json](vercel.json) SPA rewrite rules. Set root directory to `apps/website`, build command `pnpm build`, output `dist`.
- **Cloudflare Pages / Netlify**: Uses `public/_redirects` (`/* /index.html 200`). Build command `pnpm build`, output `dist`.
- **GitHub Pages**: Deploy `apps/website/dist` with a `404.html` copy of `index.html` for client-side routing.

Configure public links via `.env` (see `.env.example`). Never place API secrets in `VITE_*` variables.
