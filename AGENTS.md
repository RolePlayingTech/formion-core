# AGENTS.md — Formion Core Agent Guide

Instructions for AI coding agents using or contributing to **Formion Core** (`formion-core`).

## 1. Interfaces

- **MCP server (preferred for iterative modeling):**
  - WASM (zero-install): `npx -y -p formion-core formion-mcp`
  - Native binary: `target/release/formion-mcp`
  - Security: pass `--root <dir>` (repeatable) or `FORMION_MCP_ROOT=<dir>` when processing untrusted prompts; blank, bare, or invalid roots exit with code `2`.
  - Optional JSONL session log: `--log <path>` or `FORMION_MCP_LOG=<path>`.
- **CLI (single-shot pipelines):**
  - WASM: `npx -y formion-core ...` (binaries: `formion-core`, `formion`)
  - Native: `target/release/formion ...`
  - Exit codes: `0` success, `1` script/I/O/export error, `2` CLI usage error, `3` strict manifold/invariant failure.

## 2. Core Modeling Rules

1. **Keep `--strict` enabled (default).** Never bypass failed invariants with `--no-strict` to hide broken geometry. Strict `eval` auto-rolls back both geometry and scalar variables cleanly.
2. **Batch work into 1–2 `eval` calls.** Use persistent scalars, `def name(args) = expr` macros, and `[expr for i in range(n)]` list comprehensions.
3. **Declare physical units upfront.** Default unit is meters (`m`). For mechanical CAD or 3D printing, start with `units("mm")` (or pass `--unit mm`).
4. **Keep scenes clean.** Prefix helper/cutter meshes with `_` (e.g. `_hole = cyl(...)`) so they stay local and do not appear in multi-part exports. Remove obsolete parts with `del("name")`.
5. **Always pass `--scene` (CLI) or `scene: true` (MCP) for multi-part assemblies.** Without it, only the last-modified part is exported/rendered. Never boolean-union separate scene parts solely to preview or export them together.
6. **Use progressive topic specs on demand** instead of guessing advanced syntax:
   - CLI: `formion-core spec --topic <deform|curves|uv|normals|remesh|scene|assert|anim|stdlib>`
   - MCP: `inspect({ "topic": "deform" | "curves" | "uv" | "normals" | "remesh" | "scene" | "assert" | "anim" | "stdlib" })`
   - Constrained decoding grammar: `formion-core spec --gbnf` (source: [grammar/formion_pipe.gbnf](grammar/formion_pipe.gbnf)).
7. **Verify geometry, clearance, and motion programmatically before exporting.** Use `assert clearance(...)`, `assert connected(...)`, `assert grounded(...)`, `assert swing_clear(...)`, `assert slide_clear(...)`, and `assert anim_clear(...)` (loaded via `topic="assert"` / `topic="anim"`), inspect cutaways/scale with `view: "wire" | "section" | "scale"`, or preview animated assemblies with `view: "anim"` / `"anim:<clip>"` / `"anim@<t>"`.
8. **Run offline self-diagnostics with `doctor`.** Both `formion doctor --json` and `npx -y formion-core doctor --json` verify CSG, assertions, procedural animation, glTF 2.0 export, and PNG rendering in one call.

## 3. MCP Tools (4 tools)

| Tool | Purpose |
| --- | --- |
| `eval` | Run transactional `Formion-Pipe` (`strict: true` default), auto-lint, and optionally render/export via `out: [...]` (`.png` returned inline; supports `view`: `quad\|front\|back\|right\|left\|top\|iso\|wire\|section\|scale\|anim[:clip[:cam]]\|anim@<t>`). |
| `inspect` | Inspect scene invariants, drill into a single part (`part`), run full craftsmanship lint + contact graph (`lint: true`), or fetch a `topic` spec (`deform\|curves\|uv\|normals\|remesh\|scene\|assert\|anim\|stdlib`). |
| `tx` | O(1) copy-on-write state control: `checkpoint`, `rollback`, `undo`, `reset`. |
| `export` | Export `.glb` (with glTF 2.0 `animations`), `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, `.blend` (via local Blender bridge), or `.png` studio/diagnostic/storyboard previews (`paths: [...]`, `scene: true`, `view`, `size`). |

## 4. Verification When Editing This Repository

Run the checks relevant to your changes before finishing:

```bash
# JS / WASM / CLI / MCP smoke tests
npm test
npm pack --dry-run

# Rust lints & tests (requires Rust >= 1.82)
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --release -p formion-core -p formion-lang -p formion-cli -p formion-mcp -p formion-server -p formion-print -p formion-cad -p formion-wasm

# Independent geometry/glTF/parity verifier, hygiene & knowledge-base checks
python3 bench/verify_formion.py
python3 scripts/check_local_paths.py
python3 research/scripts/validate_kb.py
```

See [SKILL.md](SKILL.md), [llms.txt](llms.txt), [PROVENANCE.md](PROVENANCE.md), [docs/development-harness.md](docs/development-harness.md), [docs/agent-setup.md](docs/agent-setup.md), [docs/reference/apis.md](docs/reference/apis.md), and [CONTRIBUTING.md](CONTRIBUTING.md) for full details.

**CI policy:** GitHub Actions workflows are intentionally paused and archived in `.github/workflows-disabled/`. Run all applicable verification gates locally or on explicitly authorized compute; record actual results. Do not restore or enable hosted workflows without owner authorization. A missing CI run is not a passing test.
