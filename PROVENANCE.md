# Provenance & Licensing Notice

**Formion Core** (`formion-core`, maintained at `roleplayingtech/formion-core`) is an independently developed, lightweight, deterministic, zero-GPU procedural 3D modeling and animation engine designed primarily for AI agents.

## Upstream Foundation

Formion Core is derived from the **Sculta** (`v0.4.6`) pure-Rust polyhedral modeling engine and its associated crates (`sculta-core`, `sculta-lang`, `sculta-cli`, `sculta-mcp`, `sculta-wasm`, `sculta-server`, `sculta-print`, `sculta-cad`).

In accordance with **GNU General Public License v3.0 or later (GPL-3.0-or-later)** Sections 4 and 5:

1. **License Preservation (Section 5(b)–(c)):** The entire Formion Core work, including all inherited code and all new modules, remains licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE) for the full license text.
2. **Prominent Modification Notice (Section 5(a)):** Formion Core carries independent architectural, security, geometric, kinematic, animation, verification, and runtime modifications made on top of the inherited `v0.4.6` Sculta baseline starting in **December 2026**.
3. **Compatibility & Non-Misrepresentation:** Internal Rust crate names (`sculta-*`) and legacy CLI/MCP bin aliases (`sculta`, `sculta-mcp`) are retained for backwards compatibility with existing scripts, bindings, and downstream tools while Formion Core evolves independently as `formion-core` / `formion-mcp`. Issues in Formion Core should be reported to the Formion Core repository, not attributed to upstream Sculta authors.

## Summary of Independent Formion Core Development

Major independent workstreams tracked in this repository:

- **2026-12 — Security, Confinement & Parity Hardening:**
  - Hardened `--root` / `SCULTA_MCP_ROOT` symlink, Windows junction, and `..` traversal confinement across Rust (`sculta-core::fs_roots`, `Scene::resolve_import_path`) and JS (`bin/sculta-mcp.mjs`), including Windows case-insensitive/verbatim path handling, drive-relative rejection, unknown-flag fail-closed validation, and outside-root file-existence oracle elimination.
  - Closed untrusted asset import DoS/OOM (merged GLB vertex amplification, OBJ vertex cap, unbounded disk reads, STEP knot multiplicity cap) and post-transform non-finite matrix overflow / SSAO renderer slice-panic vectors across `sculta-core`, `sculta-cad`, `sculta-print`, and `sculta-server`.
  - Unified bounded 16 MiB MCP frame framing, lock-free tool execution, export path caps, and transactional panic isolation across `sculta-mcp`, `sculta-print --mcp`, and `sculta-cad --mcp`.
  - Hardened `sculta-server` HTTP/1.1 against Slowloris request-line/header trickling, `Content-Length` pre-allocation DoS, duplicate `Content-Length`, and `Transfer-Encoding` smuggling; secured Blender bridge temp directories and stdout/stderr pipe draining.
  - Closed Native-vs-WASM parity gaps (`load_scene`/`load_solid` preloading, comment-safe asset scanning, `tx checkpoint` revision parity, unsigned WASM pointer coercion, PNG `size` clamping, SVG title escaping/status, and Windows `.exe` benchmark resolution).
- **2026-12 — Geometry/Export Fixes, Declarative Spatial Assertions & Kinematic Clearance Sweeps:**
  - Fixed concave flush-contact false intersections in `sculta-core::spatial::clearance`, thin embedded part misclassification & `contact_eps` scaling in `classify_contact`, scale-relative `degenerate_faces` and closed hollow-solid `FLOATING_SHELL` false positives in `invariants`, duplicate-azimuth cylinder arc sweeps and BVH-accelerated symmetry & wall-thickness ray queries (`t_min = 0.0`) in `features`.
  - Fixed `Trs::transform_mesh` analytic surface preservation & negative-determinant winding, `Scene` default smoothing propagation to `inst(...)` prototypes, STEP AP214 assembly `ITEM_DEFINED_TRANSFORMATION` ISO 10303-43 `WR1` operand order, finite GLB bounds validation, `Frame::clip` vertex color interpolation, and flat-shading backface key-light clamping.
  - Added stateless kinematic clearance sweeps (`swing_clearance`, `slide_clearance`) and contact connectivity (`check_connected`) in `sculta-core::spatial`, exposed in `Sculta-Pipe` alongside transactional `assert` contracts with observed/expected/delta + note reporting, comparison (`==`, `!=`, `<`, `<=`, `>`, `>=`) and logical (`and`, `or`, `not`) operators, `grounded`, `connected`, `intersects`, `section_loops`, `section_area`, `volume`, `swing_clear`, `slide_clear`, and progressive `inspect(topic="assert")`.
  - Fixed 7 `Sculta-Pipe` parser bugs (`vcolor`/`pivot` consumed tracking, duplicate positional+keyword slot checks on `box` and query builtins, scene-default `flat`/`pivot`/`smooth` guards and mesh-list dispatch, `pending_group` scoping across calls/lists/comprehensions, reserved-name guards, CRLF `\\\r\n` continuations, multiline string line tracking, unary `+` validation) and synchronized `grammar/sculta_pipe.gbnf` with the parser.
- **2026-12 — Deterministic Procedural Rigid & Kinematic Animation Engine:**
  - Added pure-Rust `sculta-core::anim` (zero new dependencies) supporting named multi-track animation clips (`Translation`, `Rotation`, `Scale`) with `Linear`, `Step`, and `Smooth` (C1 smoothstep) interpolation, automatic multi-turn quaternion substepping (>45 deg/axis) with shortest-path SLERP and hemisphere alignment, pivot-relative motion, and hierarchical `group(...)` propagation.
  - Added core glTF 2.0 `"animations"` export (zero extensions, strict `f32` monotonic timestamps, `min`/`max` accessors, animation bufferViews omitting `target`, deterministic byte-identical output) in `sculta-core::export` and `Scene`.
  - Added headless zero-GPU multi-frame animation storyboard PNG rendering (`render_storyboard_png_bytes` with shared swept camera framing and full alphanumeric timestamp labels), accessible via `view="anim"`, `view="anim:<clip>[:<cam>]"`, and single-frame `view="anim@<t>"` across CLI, WASM, and MCP with zero extra MCP schema tools.
  - Exposed `anim(...)`, `anim_clear(...)`, transactional animation rollback/snapshots, progressive `inspect(topic="anim")`, and CLI `--time` / `--clip` static pose evaluation.
- **2026-12 — Diagnostic Rendering, Offline Self-Check (`doctor`), Stdlib Recipes & Independent Verifier:**
  - Added pure-Rust diagnostic PNG rendering modes (`wire`/`wireframe`, `section`/`cutaway`/`section:x|y|z`, and calibrated `scale`/`ruler` orthographic views with model-unit scale bar) in `sculta-core::render` and `Scene`, wired consistently across native CLI, WASM/JS, and MCP (`eval.view` / `export.view`).
  - Added offline `doctor [--json]` self-check subcommand to both native `sculta` and WASM `formion-core` CLIs (validating strict CSG, spatial `assert`, procedural `anim`, `anim_clear`, glTF 2.0 animation export, storyboard/diagnostic PNG rendering, and optional local Blender bridge detection).
  - Added lazy industrial-design parametric macro recipes via `inspect(topic="stdlib")` / `spec --topic stdlib` (`standoff`, `counterbore`, `gusset_rib`, `snap_lip`, `knuckle_hinge`, `flanged_collar`, `dovetail_rail`), verified verbatim under `--strict`.
  - Added randomized 100-clip animation/glTF/clearance fuzz tests (`crates/sculta-lang/tests/diagnostics_and_stdlib.rs`) and an independent Python + NumPy multi-format manifold, Euler, signed-volume, glTF 2.0 animation schema, Native=WASM parity, and real end-to-end benchmark verifier (`bench/verify_formion.py`).
