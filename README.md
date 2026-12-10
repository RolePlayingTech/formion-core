<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/formion-logo.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/formion-logo-light.svg">
  <img alt="Formion Core — Pure-Rust 3D &amp; Animation Engine for AI Agents" src="assets/brand/formion-logo.svg" width="520">
</picture>

<br/>

**Lightweight, deterministic, pure-Rust headless 3D polyhedral modeling &amp; procedural animation engine built for AI agents.**  
Native CLI · Zero-Dependency Universal WASM · Minimal 4-Tool MCP Server · Opt-In HTTP, 3D Printing &amp; CAD Addons

[![Pure Rust · Zero GPU](https://img.shields.io/badge/Rust-Pure%20CPU%20%C2%B7%20Zero%20GPU-0ea5e9?style=flat-square&logo=rust&logoColor=white)](docs/explanation/architecture.md)
[![npm dependencies: 0](https://img.shields.io/badge/npm%20deps-0%20runtime%20deps-10b981?style=flat-square&logo=npm&logoColor=white)](package.json)
[![MCP: 4 Tools](https://img.shields.io/badge/MCP-4%20Tools%20%C2%B7%20Native%20%3D%20WASM-38bdf8?style=flat-square)](docs/reference/apis.md)
[![glTF 2.0 Animations](https://img.shields.io/badge/glTF%202.0-Animations%20%2B%20Storyboards-f59e0b?style=flat-square)](docs/reference/language-and-formats.md)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-64748b?style=flat-square)](LICENSE)

</div>

<br/>

![Formion Core flagship showcase — Formion-Pipe, multi-part section cutaways, coupled gear storyboards, and watertight CAD exports](assets/readme_hero.png)

---

## Why Formion Core?

AI agents struggle with traditional 3D tools: headless GUI/C++ kernels take seconds to boot, fail silently with non-manifold meshes, require GPUs just to preview geometry, and bury LLMs under massive API surfaces. **Formion Core** solves all four problems in a single deterministic pure-Rust engine:

- **Watertight-by-default `f64` polyhedral kernel (`formion-core`)**: BVH-localized CSG booleans, semantic face/edge selectors, `bevel`, `shell`, `solidify`, `subsurf`, `loft`, `sweep`, `revolve`, `gear`, `thread`, `text3d`, `deform`, LSCM `unwrap`, QEM `decimate`, Surface Nets `remesh`, vertex colors (`COLOR_0`), and copy-on-write transactional rollback (`WT=ok NM=0 B=0`).
- **Deterministic procedural animation & coupled kinematics (`formion-core::anim`)**: named multi-track keyframe clips (`Translation`, `Rotation`, `Scale`), `linear`/`step`/`smooth`/`ease_in`/`ease_out` motion curves, automatic multi-turn quaternion substepping with SLERP, mechanical ratio drivers (`anim_couple` for gear trains, bevel drives, opposite doors, and rack-and-pinion actuators), hierarchical `group(...)` propagation, dynamic `anim_clear(...)` collision sweeps, and core glTF 2.0 `"animations"` export (zero extensions).
- **Zero-GPU studio, diagnostic & storyboard rendering**: pure-Rust CPU rasterizer renders studio quads (`quad|iso|front|...`), per-part material-preserving cross-section cutaways (`section[:x|y|z]`), topology wireframes (`wire`), calibrated physical rulers (`scale`), and 4-frame motion storyboards (`anim[:clip[:cam|wire|section[:x|y|z]]]`, `anim@<t>`) plus dimensioned 3-view `.svg` blueprints in **9–16 ms**.
- **Declarative spatial contracts (`formion-lang`)**: `Formion-Pipe` (`name = prim(...) | op(...)`), compact `Formion-DSL`, persistent scalars, `def` macros, list comprehensions, transactional `assert` contracts (`grounded`, `connected`, `intersects`, `clearance`, `swing_clear`, `slide_clear`, `anim_clear`), lazy on-demand topic specs (`inspect(topic=...)`), and a formal GBNF grammar ([grammar/formion_pipe.gbnf](grammar/formion_pipe.gbnf)).
- **Security & confinement built in**: fail-closed `--root` / `FORMION_MCP_ROOT` symlink/junction confinement, bounded 16 MiB RPC framing, strict finite/overflow checks across every exporter, and untrusted asset DoS/OOM caps.
- **Universal zero-dependency npm/WASM package**: runs identically across Native CLI/MCP, Node.js (`>=18`), Bun, Deno, Cloudflare Workers (`workerd`), Vercel/Netlify Edge, Fastly Compute, and browsers — verified end-to-end by offline `doctor` and `bench/verify_formion.py`.

---

## Procedural Animation, Coupled Kinematics & Zero-GPU Diagnostics

![Formion Core zero-GPU 4-frame coupled gear storyboard and diagnostic inspection views (section, wire, scale, anim_clear)](assets/readme_animation_cutaway.png)

Every image above is rendered directly by Formion Core's pure-Rust CPU rasterizer with **zero GPU** in under 16 ms. Model a meshing gear mechanism, couple its kinematics, verify zero collisions across the full motion sweep, render an internal cutaway or 4-frame storyboard, and export a standard animated `.glb` in one transactional script:

```bash
npx -y formion-core eval --strict --scene \
  --out gearbox.glb \
  --render gearbox_section.png --view section \
  --size 512 <<'EOF'
units("mm")
housing = box(102, 68, 26, z0=0)
  | bevel(vertical, 5.0, segs=3)
  | shell(3.0, open_top=false)
  | move(6, 0, 0)
  | mat("teal", color=(0.14, 0.54, 0.62), metallic=0.35, roughness=0.4)

pinion = gear(12, module=2.0, h=12, bore_r=4.0)
  | move(-18.0, 0, 13) | pivot((-18.0, 0, 13))
  | mat("brass", color=(0.92, 0.72, 0.24), metallic=0.85, roughness=0.25)

driven = gear(24, module=2.0, h=12, bore_r=5.5)
  | rot(0, 0, 7.5) | move(18.6, 0, 13) | pivot((18.6, 0, 13))
  | mat("steel", color=(0.56, 0.68, 0.82), metallic=0.88, roughness=0.28)

anim("drive", pinion, rot=[(0, (0, 0, 0)), (1.5, (0, 0, 180))], interp="ease_out")
anim_couple("drive", driven, pinion, ratio=-0.5)

assert grounded(housing)
assert anim_clear("drive", driven, housing) >= 1.0
EOF
```

Switch `--view` to `anim:drive` (4-frame ISO motion storyboard), `anim:drive:section` (4-frame animated cutaway!), `anim:drive:wire`, `wire`, or `scale`, or freeze any static frame with `--time 0.75 --clip drive`.

---

## Quickstart

### 1. Zero-Install CLI via npm (WASM)

```bash
# Run offline self-check (CSG, asserts, anim, glTF 2.0, PNG) and read concise spec
npx -y formion-core doctor --json
npx -y formion-core spec
npx -y formion-core spec --topic anim

# Build a watertight part, export GLB + 4-view PNG + 3-view SVG blueprint
npx -y formion-core eval --strict \
  --out flange.glb \
  --render flange.png \
  --draw flange.svg <<'EOF'
flange = box(4, 2, 0.4)
  | mat("steel", color=(0.55, 0.68, 0.85), metallic=0.9, roughness=0.25)
  | cut(cyl(0.5, 1.0))
  | cut(cyl(0.25, 1.0), at=[(-1.4,-0.5,0), (-1.4,0.5,0), (1.4,-0.5,0), (1.4,0.5,0)])
section(flange, 0.0)
EOF
```

### 2. MCP Server (`formion-mcp` — 4 Tools, Minimal Context)

Add to your MCP client config (`.mcp.json`, `.cursor/mcp.json`, Antigravity `mcp_config.json`, Claude Desktop, etc.):

```json
{
  "mcpServers": {
    "formion-core": {
      "command": "npx",
      "args": ["-y", "-p", "formion-core", "formion-mcp", "--root", "/path/to/workdir"]
    }
  }
}
```

Tools exposed: **`eval`** (transactional script + inline PNG/exports), **`inspect`** (invariants, part drill-down, lint + contact graph, lazy `topic` specs), **`tx`** (`checkpoint`/`rollback`/`undo`/`reset`), and **`export`** (`.glb`, `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, `.png`, `.blend`).

### 3. JavaScript / TypeScript / Edge / Browser API

```bash
npm install formion-core
```

```js
import { evalPipe, exportMesh, renderPng, drawSvg } from "formion-core";

const code = `
units("mm")
bracket = box(80, 40, 8) | cut(cyl(10, 20)) | bevel(vertical, 2.5)
`;

const obs = await evalPipe(code, { strict: true });
const glb = await exportMesh(code, "glb", { strict: true });
const png = await renderPng(code, 512, { strict: true, view: "section" });
const svg = await drawSvg(code, { strict: true });
// Animated assemblies also support { scene: true, time: 0.5, clip: "drive" }
```

### 4. Native Rust, HTTP Microservice & Python Sandbox

```bash
# Default core crates (formion-core, formion-lang, formion-cli, formion-mcp)
cargo build --release

# Opt-in crates (excluded from default-members and npm tarball)
cargo build --profile static-release -p formion-server   # Headless HTTP/1.1 API
cargo build --release -p formion-print                   # 3D-printing DFM, heatmaps & slicer 3MF
cargo build --release -p formion-cad                     # STEP/NURBS import, CNC DFM & ISO 286 fits

# Rebuild universal WASM bundle & run smoke + security tests
npm run build:wasm
npm test
```

For Python agents or air-gapped sandboxes, use [sandbox/formion.py](sandbox/formion.py) (`eval_pipe`, `export_mesh`, `render_png`, `draw_svg`, `spec`, `doctor`).

---

## Measured Performance & Independent Verification

![Formion Core measured cold-start performance and engineering budgets](assets/launch/chart_formion_benchmarks.png)

Reproduce all local verification gates and benchmarks offline with zero external services:

```bash
python3 bench/verify_formion.py     # Independent manifold/Euler/glTF 2.0/WASM parity + benchmarks
python3 tests/e2e/run_e2e.py        # 222-test 4-tier opaque-box E2E suite (0 failed, 0 skipped)
python3 bench/csg_parity.py --baseline target/release/formion --candidate target/release/formion
```

---

## Workspace Architecture (8 Crates)

| Tier | Crate | Role |
| --- | --- | --- |
| **Default core** | [`crates/formion-core`](crates/formion-core) | Pure-Rust `f64` polyhedral kernel, BVH booleans, invariants, procedural animation, CPU renderer, exporters/importers |
| **Default core** | [`crates/formion-lang`](crates/formion-lang) | `Formion-Pipe` & `Formion-DSL` parsers, transactional evaluator, spatial assertions, topic specs, GBNF grammar |
| **Default core** | [`crates/formion-cli`](crates/formion-cli) | Native `formion` CLI (`eval`, `lint`, `render`, `draw`, `inspect`, `spec`, `doctor`) |
| **Default core** | [`crates/formion-mcp`](crates/formion-mcp) | Native stdio JSON-RPC 2.0 MCP server (`eval`, `inspect`, `tx`, `export`, fail-closed `--root`) |
| **Opt-in** | [`crates/formion-wasm`](crates/formion-wasm) | `wasm32-unknown-unknown` C-ABI module bundled into `wasm/formion.wasm` |
| **Opt-in** | [`crates/formion-server`](crates/formion-server) | Multi-threaded HTTP/1.1 microservice (`/health`, `/spec`, `/v1/eval`, `/v1/process`) |
| **Opt-in** | [`crates/formion-print`](crates/formion-print) | 3D-printing DFM audit, 18 printer profiles, auto-orientation, heatmaps, and slicer-ready `.3mf`/`.step` |
| **Opt-in** | [`crates/formion-cad`](crates/formion-cad) | STEP AP203/214/242 & NURBS import, CNC machinability DFM, ISO 286 fits, params, and surface probing |

---

## Brand Identity & Documentation

- **Brand & Visual Assets:** [docs/brand.md](docs/brand.md) — Official **Formion Core** isometric emblem ([SVG](assets/brand/formion-mark.svg) / [PNG](assets/brand/formion-logo-mark.png)), dark/light lockups, and color tokens
- **Documentation Hub:** [docs/README.md](docs/README.md) — Tutorials, how-to guides, references, architecture, and [interactive HTML showcase](docs/showcase.html)
- **Engineering Harness:** [docs/development-harness.md](docs/development-harness.md) — Non-negotiable budgets, fuzzing soaks, independent verifier, and measured baselines
- **Agent Entry Points:** [SKILL.md](SKILL.md) · [AGENTS.md](AGENTS.md) · [docs/agent-setup.md](docs/agent-setup.md) · [llms.txt](llms.txt) · [CLAUDE.md](CLAUDE.md)
- **Governance & Roadmap:** [ROADMAP.md](ROADMAP.md) · [PROVENANCE.md](PROVENANCE.md) · [CONTRIBUTING.md](CONTRIBUTING.md)

## License

Licensed under [GPL-3.0-or-later](LICENSE).
