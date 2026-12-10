# Formion Core (`formion-core`)

Lightweight pure-Rust headless 3D polyhedral modeling and procedural animation engine built for AI agents — native CLI, universal WebAssembly library & CLI, minimal-schema MCP server, and opt-in HTTP, 3D printing, and CAD addons.

![Formion Core hero showcase](assets/readme_hero.png)

## Highlights

- **Pure-Rust `f64` polyhedral kernel (`sculta-core`)**: watertight-by-default CSG booleans (BVH-localized), semantic face/edge selectors, bevel, shell, subdivide, loft, sweep, revolve, gear, thread, `text3d`, deformers, LSCM UV unwrap, QEM decimation, Surface Nets remesh, vertex colors (`COLOR_0`), and pure-Rust studio/diagnostic/storyboard PNG & SVG rendering with zero GPU required.
- **Deterministic procedural rigid & kinematic animation (`sculta-core::anim`)**: named multi-track keyframe clips (`Translation`, `Rotation`, `Scale`), `Linear`/`Step`/`Smooth` interpolation, automatic multi-turn quaternion substepping with SLERP, hierarchical `group(...)` propagation, `anim_clear(...)` collision verification, standard core glTF 2.0 `"animations"` export (zero extensions), and multi-frame `view="anim"` storyboards.
- **Declarative modeling & spatial contracts (`sculta-lang`)**: `Sculta-Pipe` (`name = prim(...) | op(...)`), compact `Sculta-DSL`, persistent scalars, `def` macros, list comprehensions, transactional `assert` contracts (`clearance`, `grounded`, `connected`, `intersects`, `swing_clear`, `slide_clear`, `anim_clear`), lazy topic specs (`assert`, `anim`, `stdlib`, ...), and formal GBNF grammar ([grammar/sculta_pipe.gbnf](grammar/sculta_pipe.gbnf)).
- **Transactional strict mode & confinement**: copy-on-write `Arc<PolyMesh>` snapshots auto-roll back any script error, assertion failure, or manifold violation (`WT=ok NM=0 B=0`); opt-in fail-closed `--root` symlink/junction confinement and bounded asset/frame guards.
- **Multi-format export & import**: `.glb` (PBR + UVs + `COLOR_0` + glTF 2.0 `animations`), analytic B-Rep `.step`/`.stp`, `.3mf`, `.stl`, `.obj`, `.svg` engineering blueprints, `.png` previews (`quad|iso|wire|section|scale|anim`), and `.blend` (via optional local Blender CLI bridge).
- **Zero-dependency universal npm/WASM package**: runs in Node.js (`>=18`), Bun, Deno, Cloudflare Workers (`workerd`), Vercel/Netlify Edge, Fastly Compute, and browsers, with offline `doctor` self-check and full Native = WASM parity.

## Quickstart

### Zero-install CLI & MCP via npm (WASM)

```bash
# Check version and inspect the concise language spec
npx -y formion-core --version
npx -y formion-core spec

# Build a watertight part, render a 4-view PNG, draw an SVG blueprint, and export GLB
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

### MCP Server (`formion-mcp` / `sculta-mcp`)

Add to your MCP client config (`.mcp.json`, `.cursor/mcp.json`, Antigravity `mcp_config.json`, etc.):

```json
{
  "mcpServers": {
    "formion-core": {
      "command": "npx",
      "args": ["-y", "-p", "formion-core", "formion-mcp"]
    }
  }
}
```

Pass `"--root", "/path/to/workdir"` (or set `SCULTA_MCP_ROOT`) to confine all MCP file reads and exports to explicit directories.

### JavaScript / TypeScript / Edge API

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
const png = await renderPng(code, 512, { strict: true });
const svg = await drawSvg(code, { strict: true });
```

### Native Rust Build (requires Rust `>= 1.82`)

```bash
# Default core crates (sculta-core, sculta-lang, sculta-cli, sculta-mcp)
cargo build --release

# Opt-in crates
cargo build --profile static-release -p sculta-server
cargo build --release -p sculta-print
cargo build --release -p sculta-cad

# Rebuild WASM bundle (requires rustup target add wasm32-unknown-unknown)
npm run build:wasm
npm test
```

## Workspace Architecture (8 Crates)

| Tier | Crate | Role |
| --- | --- | --- |
| **Default core** | `crates/sculta-core` | Pure-Rust `f64` polyhedral kernel, BVH booleans, invariants, procedural animation, renderer, exporters/importers |
| **Default core** | `crates/sculta-lang` | `Sculta-Pipe` & `Sculta-DSL` parsers, transactional evaluator, spatial assertions, specs, GBNF grammar |
| **Default core** | `crates/sculta-cli` | Native `sculta` CLI (`eval`, `lint`, `render`, `draw`, `inspect`, `spec`, `doctor`) |
| **Default core** | `crates/sculta-mcp` | Native stdio JSON-RPC 2.0 MCP server (`eval`, `inspect`, `tx`, `export`) |
| **Opt-in** | `crates/sculta-wasm` | `wasm32-unknown-unknown` C-ABI module bundled into `wasm/sculta.wasm` |
| **Opt-in** | `crates/sculta-server` | Multi-threaded HTTP/1.1 microservice (`/health`, `/spec`, `/v1/eval`, `/v1/process`) |
| **Opt-in** | `crates/sculta-print` | 3D-printing DFM audit, orientation, heatmaps, and slicer-ready `.3mf`/`.step` export |
| **Opt-in** | `crates/sculta-cad` | STEP/NURBS import, CNC machinability DFM, ISO 286 fits, params, and surface probing |

## Documentation & Agent Entry Points

- [docs/README.md](docs/README.md) — Documentation hub (tutorials, how-to guides, references, architecture, benchmarks)
- [docs/development-harness.md](docs/development-harness.md) — Engineering budgets, fuzzing soaks, independent verifier, and measured benchmarks
- [docs/agent-setup.md](docs/agent-setup.md) — Interactive agent setup runbook
- [SKILL.md](SKILL.md) — Drop-in Agent Skill with verified recipes
- [AGENTS.md](AGENTS.md) — Compact agent workflow rules and CLI/MCP invocation guide
- [CLAUDE.md](CLAUDE.md) — Engineering principles and non-negotiable invariants
- [PROVENANCE.md](PROVENANCE.md) — GPL-3.0-or-later provenance and summary of independent Formion Core development
- [llms.txt](llms.txt) — Machine-readable cheat sheet and repository index
- [CONTRIBUTING.md](CONTRIBUTING.md) — Architectural budgets, dev commands, and PR guidelines
- [ROADMAP.md](ROADMAP.md) — Current capabilities, milestones, and companion boundaries

## License

Licensed under [GPL-3.0-or-later](LICENSE).
