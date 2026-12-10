# Formion Core Roadmap

Current status (`v0.4.6`) and planned milestones for **Formion Core** (`formion-core`).

## Independent development direction

Formion will prioritize reliable agent-native procedural geometry and verified scene creation, not a general-purpose Blender replacement. CPU-only core, deterministic outputs, strict geometry, portability and a small MCP schema remain product constraints. The work below is planned, not shipped. The inherited capabilities and design blueprints follow for context.

| Priority | Deliverable | Acceptance evidence |
| --- | --- | --- |
| P0 | Establish provenance and baseline | Identify the exact imported upstream revision if recoverable; preserve notices; record upstream diff and reproducible baseline, with historical results clearly labeled. |
| P1 | Correctness and safety hardening | Panic-safe rollback, certificate trust boundary, explicit filesystem confinement policy, bounded execution/memory for untrusted HTTP, structured eval vs export outcomes; regression tests and parity across relevant surfaces. |
| P1 | Reproducible verification | CI on Linux/macOS/Windows as supported; actual packaged npm install smoke; full fuzz and Python E2E outside quick PR checks; external STEP validation; versioned performance and footprint budgets. |
| P2 | Autonomous modeling | Minimal typed spatial assertions, actionable diagnostics and a verified plan/model/inspect/revise loop; independently validated dimensions, clearances and assembly constraints. |
| P3 | First distinct Formion feature: procedural motion MVP | Optional deterministic transform/camera timeline, sampling and GLB animation or frame output; small documented demo and tests. No rigging, physics engine or mandatory GPU. |
| P4 | Public benchmark and demo | Fixed, versioned tasks; paired success/failure denominators; independent geometry oracle; compare relevant OpenSCAD/CadQuery/build123d/Manifold workflows with fair budgets; reproducible token, latency, memory and quality metrics. |
| P5 | Domain adapters | Game assets, terrain, technical/educational scenes and product visualization; only after validated demand and core stability. |

See [development harness](docs/development-harness.md) for executable gates and the initial engineering backlog. Priorities may be reordered using measured evidence, but do not build speculative infrastructure.

## Inherited baseline (`v0.4.6`)

- **Core polyhedral kernel (`sculta-core`)**:
  - Double-precision (`f64`) `PolyMesh`, semantic face/edge selectors, copy-on-write `Scene` transactions (`checkpoint`, `rollback`, `undo`, `reset`), and unit system (`um`, `mm`, `cm`, `m`, `in`, `ft`).
  - BVH-localized CSG booleans with exact CDT splitting, coplanar tie-breaking, perturbation retry, and incremental self-intersection & manifold certificates.
  - Modeling operators: `bevel`, `shell`, `solidify`, `subsurf`, `extrude`, `inset`, `deform` (`bend`/`twist`/`taper`/`curve`/`lattice`), `bezier`, `nurbs`, `sweep`, `loft`, `sheet`, `revolve`, `gear`, `thread`, `text3d`, `unwrap` (LSCM UVs), `vcolor` (`COLOR_0`), `decimate` (QEM), `remesh` (Surface Nets), `bisect`, `group`, `inst`, `pivot`.
  - Deterministic Layer A craftsmanship lint (`sculta lint` / `--critique`) and BVH pairwise assembly contact graph.
  - Pure-Rust software studio PNG renderer (`quad|front|back|right|left|top|iso` + explicit `--camera`) and dimensioned 3-view SVG blueprint drafter.
  - Exporters/importers: `.glb`, analytic B-Rep `.step`/`.stp`, `.3mf`, `.stl`, `.obj`, `.svg`, `.png`, plus `.blend` export bridge.
- **Runtime surfaces**:
  - Native CLI (`sculta`), stdio MCP server (`sculta-mcp`) with opt-in fail-closed `--root` confinement and 16 MiB frame guard.
  - Universal zero-dependency npm WASM package (`formion-core`: Node/Bun/Deno, Cloudflare Workers `workerd`, Edge, browsers) with `formion-core` / `formion-mcp` CLIs.
  - Opt-in HTTP/1.1 microservice (`sculta-server`) with `< 5 MB` `FROM scratch` `Dockerfile` and offline Python sandbox kit (`sandbox/sculta.py`).
- **Opt-in domain addons**:
  - `sculta-print` Tier 1: 3D-printing DFM audit, 18 printer profiles (FDM/SLA/SLS), auto-orientation, diagnostic heatmaps, multi-color `.3mf` export, and MCP tools.
  - `sculta-cad`: STEP AP203/AP214/AP242 import & inspection, rational NURBS surfacing, CNC machinability DFM, ISO 286 fits, metric fastener tables, parametric slider schemas, and spatial probing.
  - Cross-engine goal planner (`examples/goal-planner`, `examples/rigid-stack`).

## Inherited design blueprints (reassess against Formion priorities)

Detailed design blueprints live in [contribute/README.md](contribute/README.md):

1. **Core Craftsmanship & Agent Piloting** ([contribute/craftsmanship.md](contribute/craftsmanship.md))
   - Declarative spatial assertions (`assert clearance(...)`, `assert connected(...)`, `assert swing_clear(...)`, `assert slide_clear(...)`).
   - Lazy industrial-design macro stdlib (`inspect(topic="stdlib")`).
   - Diagnostic renderer modes (`section`, `wire`, `scale`) and `doctor` self-check command.
2. **3D Printing Addon Tier 2/3** ([contribute/sculta-print.md](contribute/sculta-print.md))
   - Multi-plate packing, expanded slicer/LAN printer integrations, and articulated print-in-place travel checks.
3. **Game Engine Addon (`sculta-ue`)** ([contribute/sculta-ue.md](contribute/sculta-ue.md))
   - `UCX_`/`UBX_` collision hulls, UV2 lightmap channels, LOD chains, and `.usda` export as an opt-in crate.
4. **Quad Retopology Feasibility** ([contribute/retopo.md](contribute/retopo.md))
   - Kept deferred / out-of-core unless deterministic quality and binary-size budgets are met.

## Companion-App Boundaries

Formion Core focuses on fast, deterministic, headless procedural solid/mesh modeling, strict manifold verification, CAD/slicer exports, engineering drawings, and lightweight studio previews.

Tasks intentionally left to Blender or dedicated companion engines (orchestrated via [examples/goal-planner/README.md](examples/goal-planner/README.md)):
- Opening/editing native `.blend` project files
- Character rigging, skinning, and advanced skeletal animation (`BoneDry` / Blender)
- Mesh conditioning, collider baking, and PBR texture map baking (`Hullyeah` / Blender)
- Organic digital sculpting and photorealistic path-traced rendering (`Jolteon` / Blender)

**CI policy:** GitHub Actions are paused. The verification roadmap refers to local or explicitly authorized compute; restoring hosted CI requires owner approval.
