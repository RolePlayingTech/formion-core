# Formion Core Brand Identity & Asset Guidelines

Official visual identity for **Formion Core** (`formion-core`), built around precision isometric polyhedral geometry, watertight manifold verification, and deterministic pure-Rust engineering.

## 1. Logo System

All primary brand marks are mathematically exact orthographic 3D projections on a 30° isometric grid (`assets/brand/`):

| Asset | File | Intended Use |
| --- | --- | --- |
| **Primary Lockup (Dark Mode)** | [`assets/brand/formion-logo.svg`](../assets/brand/formion-logo.svg) | Dark backgrounds (`#080D1A`, `#0D1117`), GitHub dark theme, banners, slides |
| **Primary Lockup (Light Mode)** | [`assets/brand/formion-logo-light.svg`](../assets/brand/formion-logo-light.svg) | Light backgrounds (`#FFFFFF`, `#F8FAFC`), GitHub light theme, print docs |
| **Standalone Mark (Vector)** | [`assets/brand/formion-mark.svg`](../assets/brand/formion-mark.svg) | Favicons, square badges, documentation headers, watermark stamps |
| **Standalone Mark (512×512 PNG)** | [`assets/brand/formion-logo-mark.png`](../assets/brand/formion-logo-mark.png) | GitHub organization/repo avatars, social previews, package registries |

### Responsive GitHub Markdown Snippet

Use HTML `<picture>` so the lockup adapts automatically to the viewer's GitHub theme:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/formion-logo.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/formion-logo-light.svg">
  <img alt="Formion Core" src="assets/brand/formion-logo.svg" width="480">
</picture>
```

## 2. Color Palette

| Role | Name | Hex | Meaning |
| --- | --- | --- | --- |
| Primary Canvas | Obsidian Slate | `#080D1A` / `#0F172A` | Engineering studio backdrop |
| Primary Accent | Formion Cyan | `#38BDF8` / `#0284C7` | Deterministic polyhedral prism & primary highlight |
| Verification Accent | Manifold Emerald | `#34D399` / `#10B981` | Watertight `WT=ok NM=0` core & passing assertions |
| Kinematic Accent | Precision Amber | `#FBBF24` / `#F59E0B` | Animation timings, latency highlights & brass CAD accent |
| Neutral Ink (Dark UI) | Frost White / Muted Slate | `#F8FAFC` / `#94A3B8` | High-contrast display and monospace metadata |
| Renderer Canvas | Studio Paper | `#F5F7FB` | Pure-Rust zero-GPU studio & diagnostic PNG canvas |

## 3. Typography & Usage Rules

- **Wordmark:** `FORMION` (ExtraBold `800`, wide tracking) paired with `CORE` (Regular `400`, cyan-to-emerald gradient). Always leave clear spacing between `FORMION` and `CORE` — never fuse into one word.
- **Technical Metadata & Code:** Monospace (`JetBrains Mono`, `Consolas`, `ui-monospace`) for `Formion-Pipe` snippets, invariants (`WT=ok NM=0`), and measured latency numbers.
- **Clearspace:** Maintain at least `0.25×` mark width of unobstructed clearspace around the outer hexagon vertices (`#38BDF8` / `#10B981` datum nodes).
- **Authenticity:** All 3D model images, cutaways, wireframes, and animation storyboards in Formion Core marketing and documentation must be genuine renders produced directly by Formion Core itself — never fabricated or externally path-traced mockups presented as native output.
