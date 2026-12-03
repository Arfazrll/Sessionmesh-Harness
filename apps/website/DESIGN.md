# DESIGN.md — SessionMesh Public Website Visual System

## 1. Creative Direction: Editorial Infrastructure Minimalism
SessionMesh is open-source AI session synchronization infrastructure—not a chatbot and not a generic SaaS landing page. The public website blends Swiss editorial grids, architectural drafting precision, restrained mineral tones, and functional technical visualizations.

### Design Principles
- **Clarity over ornament**: Every diagram, animation, and label explains system behavior (capture → normalize → synchronize → compile → handoff).
- **Typographic hierarchy first**: Structure emerges from scale, weight, tracking, negative space, and thin 1px structural rules—never from nested rounded cards or glowing borders.
- **Honest engineering voice**: Direct, concrete, international developer English. All simulated demonstrations are explicitly labeled as browser simulations. Implementation statuses match the actual repository.
- **Recognizable without the logo**: Warm ink/paper foundations paired with muted mineral sage accents, crisp 4–8px geometry, monospaced technical indices (`01`, `02`, `03`), and SVG path diagrams.

## 2. Color System (CSS Custom Properties)

### Dark Foundation (Default)
| Token | Hex | Role |
|---|---|---|
| `--bg-base` | `#10120F` | Primary ink canvas |
| `--bg-surface` | `#171A16` | Deep graphite panel / terminal surface |
| `--bg-elevated` | `#20241E` | Interactive elevated controls / active tabs |
| `--border-subtle` | `#343A31` | Structural hairlines and grid rules |
| `--text-primary` | `#F1F2EB` | High-contrast warm primary ink (16.4:1 on `#10120F`) |
| `--text-secondary` | `#B1B6AA` | Secondary editorial copy (8.9:1 on `#10120F`) |
| `--text-muted` | `#81887B` | Technical metadata, index numerals (5.1:1 on `#10120F`) |

### Light Foundation (User Toggleable)
| Token | Hex | Role |
|---|---|---|
| `--bg-base` | `#F7F7F2` | Warm paper canvas |
| `--bg-surface` | `#FCFCF8` | Elevated warm white panel |
| `--bg-elevated` | `#E7E9E0` | Stone interactive surface |
| `--border-subtle` | `#D6DAD0` | Hairline divider |
| `--text-primary` | `#161914` | Primary ink (16.5:1 on `#F7F7F2`) |
| `--text-secondary` | `#52594D` | Secondary copy (6.8:1 on `#F7F7F2`) |
| `--text-muted` | `#666E60` | Metadata & labels (4.8:1 on `#F7F7F2`) |

### Mineral Accent & Semantic Tokens
| Token | Dark Value | Light Value | Role |
|---|---|---|---|
| `--accent-primary` | `#A8B49A` | `#536349` | Muted sage / deep olive active state & SVG paths |
| `--accent-strong` | `#D9E1D0` | `#3B4833` | High-contrast accent emphasis |
| `--accent-surface` | `rgba(168,180,154,0.12)` | `rgba(83,99,73,0.10)` | Subtle active highlight |
| `--sem-success` | `#74A576` | `#2E6633` | Verified / synchronized status |
| `--sem-warning` | `#C79A52` | `#8F621E` | Experimental / paused status |
| `--sem-error` | `#C76B61` | `#9E3B32` | Actual error state |

## 3. Typography System (Self-Hosted WOFF2)
- **Primary Sans**: `IBM Plex Sans` (`@fontsource/ibm-plex-sans`, weights 400, 500, 600)
- **Technical Monospace**: `IBM Plex Mono` (`@fontsource/ibm-plex-mono`, weights 400, 500)
- **Hero H1**: `clamp(2.5rem, 5.2vw, 4.75rem)` (`40px–76px`), weight `500`, tracking `-0.03em`, line-height `1.04`, max 3 lines.
- **Section H2**: `clamp(1.875rem, 3.2vw, 3rem)` (`30px–48px`), weight `500`, tracking `-0.025em`, line-height `1.12`.
- **Body**: `1rem–1.0625rem` (`16px–17px`), line-height `1.65`, comfortable measure `56ch–66ch`.
- **Technical Labels**: `0.75rem` (`12px`), `IBM Plex Mono`, uppercase, tracking `0.08em`.

## 4. Grid, Spacing & Geometry
- Max content width: `1360px` (`85rem`), 12-col desktop grid (`24–32px` gutter, `64–96px` outer margin on xl), 8-col tablet, 4-col mobile (`20px` outer margin).
- Vertical section rhythm: `96px–136px` desktop, `64px–88px` mobile.
- Border radius: `4px` buttons/badges, `6px` technical panels, `8px` interactive previews. Never `24px–32px` pills.

## 5. Brand Mark
Original geometric SVG mark (`public/favicon.svg`, `src/assets/brand/SessionMeshLogo.vue`): three provider nodes converging onto a central horizontal universal session bus via clean 1.75px strokes—legible at 16px in pure monochrome, zero gradients.

## 6. Motion Principles
- **Purposeful only**: Animated SVG packet pulses along synchronization paths, crisp 160–220ms state transitions, subtle active panel reveals.
- **Accessibility**: Global `@media (prefers-reduced-motion: reduce)` disables path motion and transitions; every visualization remains 100% legible in its static state.

## 7. Anti-AI-Slop Checklist (Mandatory Gate)
- [x] Zero purple, blue, indigo, violet, cyan, or neon colors
- [x] Zero gradient-filled headings, glowing orbs, blobs, or glassmorphic cards
- [x] Zero emojis anywhere in UI, navigation, headings, or copy
- [x] Zero generic 3-column feature card grids or repetitive bento grids
- [x] Zero fake GitHub star counts, fake testimonials, fake partner logo strips, or fabricated live metrics
- [x] Every interactive control executes real behavior; all simulations clearly labeled
- [x] WCAG 2.2 AA contrast, visible focus rings, keyboard navigation, skip-to-content link, reduced-motion support
