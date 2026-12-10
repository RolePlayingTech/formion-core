# Formion Core Roadmap

Current status (`v0.4.6` crate line, independent Formion Core development) and planned milestones for **Formion Core** (`formion-core`).

## Shipped

- **Core polyhedral kernel (`formion-core`)**:
  - Double-precision (`f64`) `PolyMesh`, semantic face/edge selectors, copy-on-write `Scene` transactions (`checkpoint`, `rollback`, `undo`, `reset`), and unit system (`um`, `mm`, `cm`, `m`, `in`, `ft`).
  - BVH-localized CSG booleans with exact CDT splitting, coplanar tie-breaking, perturbation retry, and incremental self-intersection & manifold certificates.
  - Modeling operators: `bevel`, `shell`, `solidify`, `subsurf`, `extrude`, `inset`, `deform` (`bend`/`twist`/`taper`/`curve`/`lattice`), `bezier`, `nurbs`, `sweep`, `loft`, `sheet`, `revolve`, `gear`, `thread`, `text3d`, `unwrap` (LSCM UVs), `vcolor` (`COLOR_0`), `decimate` (QEM), `remesh` (Surface Nets), `bisect`, `group`, `inst`, `pivot`.
  - Deterministic Layer A craftsmanship lint (`formion lint` / `--critique`), BVH pairwise assembly contact graph, concave-safe exact clearance, and stateless kinematic sweeps (`swing_clearance`, `slide_clearance`, `check_connected`).
  - **Deterministic procedural rigid & kinematic animation engine (`formion-core::anim`)**: named multi-track keyframe clips (`Translation`, `Rotation`, `Scale`), `Linear`/`Step`/`Smooth`/`EaseIn`/`EaseOut` cubic motion curves, automatic multi-turn quaternion substepping with shortest-path SLERP and hemisphere alignment, pivot-relative motion, coupled kinematic ratio drivers (`anim_couple` for gear trains, bevel drives, opposite doors, and rack-and-pinion), hierarchical `group(...)` propagation, `anim_clear(...)` collision verification, and standard core glTF 2.0 `"animations"` export (zero extensions).
  - Pure-Rust software studio PNG renderer (`quad|front|back|right|left|top|iso`, explicit `--camera`, multi-frame animation storyboards `anim[:clip[:cam|wire|section[:x|y|z]]]` / `anim@<t>`, and per-part material-preserving diagnostic modes `wire`, `section[:x|y|z]`, `scale`) plus dimensioned 3-view SVG blueprint drafter.
  - Exporters/importers: `.glb` (PBR + UVs + `COLOR_0` + glTF 2.0 `animations`), analytic B-Rep `.step`/`.stp`, `.3mf`, `.stl`, `.obj`, `.svg`, `.png`, plus `.blend` export bridge.
- **Language & agent piloting (`formion-lang`)**:
  - `Formion-Pipe` and `Formion-DSL`, persistent scalars, `def` macros, list comprehensions, and synchronized GBNF grammar ([grammar/formion_pipe.gbnf](grammar/formion_pipe.gbnf)).
  - Declarative transactional `assert` contracts with comparison/logical operators (`==`, `!=`, `<`, `<=`, `>`, `>=`, `and`, `or`, `not`), `grounded`, `connected`, `intersects`, `section_loops`, `section_area`, `volume`, `swing_clear`, `slide_clear`, `anim`, `anim_couple`, and `anim_clear`.
  - Lazy on-demand topic specs (`deform`, `curves`, `uv`, `normals`, `remesh`, `scene`, `assert`, `anim`, `stdlib` industrial-design recipes).
- **Runtime surfaces & security hardening**:
  - Native CLI (`formion`, including offline `doctor [--json]` and `--time`/`--clip` pose export) and stdio MCP server (`formion-mcp`) with fail-closed `--root` / `FORMION_MCP_ROOT` symlink/junction confinement, bounded 16 MiB framing, and untrusted asset DoS/OOM caps.
  - Universal zero-dependency npm WASM package (`formion-core`: Node/Bun/Deno, Cloudflare Workers `workerd`, Edge, browsers) with `formion-core` / `formion-mcp` CLIs at full feature and security parity.
  - Opt-in HTTP/1.1 microservice (`formion-server`) hardened against Slowloris & HTTP smuggling (`< 5 MB` `FROM scratch` `Dockerfile`) and offline Python sandbox kit (`sandbox/formion.py`).
  - Independent pure-Python + NumPy verification and benchmark harness (`bench/verify_formion.py`) validating manifoldness, Euler characteristic, signed volume, glTF 2.0 animation schemas, and Native=WASM parity.
- **Opt-in domain addons**:
  - `formion-print` Tier 1: 3D-printing DFM audit, 18 printer profiles (FDM/SLA/SLS), auto-orientation, diagnostic heatmaps, multi-color `.3mf` export, and MCP tools.
  - `formion-cad`: STEP AP203/AP214/AP242 import & inspection, rational NURBS surfacing, CNC machinability DFM, ISO 286 fits, metric fastener tables, parametric slider schemas, and spatial probing.
  - Cross-engine goal planner (`examples/goal-planner`, `examples/rigid-stack`).

## Planned Milestones

Detailed design blueprints live in [contribute/README.md](contribute/README.md):

1. **Advanced Procedural Animation & Mechanism Verification**
   - Cam/four-bar/slider-crank linkage solvers and animated camera paths via `--camera` frame lists (building on shipped `anim_couple`, cubic `ease_in`/`ease_out`, and `anim:clip:section` cutaways).
   - Continuous swept-volume collision envelopes and contact-force/clearance timelines for articulated assemblies.
   - Expanded `inspect(topic="stdlib")` mechanical/architectural recipe library and versioned parametric fixtures.
2. **3D Printing Addon Tier 2/3** ([contribute/formion-print.md](contribute/formion-print.md))
   - Multi-plate packing, expanded slicer/LAN printer integrations, and articulated print-in-place travel checks using `anim_clear(...)`.
3. **Game Engine Addon (`formion-ue`)** ([contribute/formion-ue.md](contribute/formion-ue.md))
   - `UCX_`/`UBX_` collision hulls, UV2 lightmap channels, LOD chains, and `.usda` export as an opt-in crate.
4. **Quad Retopology Feasibility** ([contribute/retopo.md](contribute/retopo.md))
   - Kept deferred / out-of-core unless deterministic quality and binary-size budgets are met.

## Companion-App Boundaries

Formion Core focuses on fast, deterministic, headless procedural solid/mesh modeling, strict manifold verification, rigid/hierarchical/kinematic procedural animation (glTF 2.0 `animations` + zero-GPU storyboards), CAD/slicer exports, engineering drawings, and lightweight studio/diagnostic previews.

Tasks intentionally left to Blender or dedicated companion engines (orchestrated via [examples/goal-planner/README.md](examples/goal-planner/README.md)):
- Opening/editing native `.blend` project files
- Skeletal character rigging, vertex skinning (`JOINTS_0`/`WEIGHTS_0`), and organic character animation (`BoneDry` / Blender)
- Mesh conditioning, collider baking, and PBR texture map baking (`Hullyeah` / Blender)
- Organic digital sculpting and photorealistic path-traced rendering (`Jolteon` / Blender)

**CI policy:** GitHub Actions are paused and archived in `.github/workflows-disabled/`. The verification roadmap refers to local or explicitly authorized compute; restoring hosted CI requires owner approval.
