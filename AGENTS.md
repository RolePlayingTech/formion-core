# AGENTS.md — Formion Core Agent Guide

Instructions for AI coding agents using or contributing to **Formion Core** (`formion-core`).

## 0. Project mandate for coding agents

Formion is an independently developed, GPL-licensed, AI-native procedural 3D engine derived from [Sculta](https://github.com/wrong-nebula/sculta). It is not a clean-room implementation. Preserve upstream attribution, license, notices and compatibility where useful; never describe inherited algorithms as original Formion work.

Before implementation, read [development harness](docs/development-harness.md), [roadmap](ROADMAP.md), [contribution rules](CONTRIBUTING.md) and [provenance](PROVENANCE.md). The harness defines priorities, verification gates and completion evidence; these apply to every coding agent and subagent.

- Act autonomously within the requested scope: inspect, reproduce, implement, test, review and iterate. No approval is needed for routine reversible engineering decisions.
- Prefer small, proven changes over speculative frameworks, rewrites, extra crates, dependencies or features. Preserve CPU-only operation, deterministic behavior, strict geometry and the compact MCP interface.
- Establish a baseline; add a failing regression before fixing a bug when practical. Never weaken a test or strict mode to get a green result. Validate native and WASM/JS parity where relevant.
- Multiple agents must use separate worktrees/branches and isolated outputs. Do not kill unrelated processes, delete other worktrees, revert unfamiliar changes or overwrite another agent's work.
- Report actual results, failures, skipped gates, limitations and the exact tested commit. Never claim an unexecuted test passed. Do not publish a release or deploy an external service unless authorized.
- Work on the highest-priority incomplete roadmap item unless the user's task specifies otherwise; avoid launching all future modules at once.

## 1. Interfaces

- **MCP server (preferred for iterative modeling):**
  - WASM (zero-install): `npx -y -p formion-core formion-mcp` (published package, when available; alias: `sculta-mcp`)
  - Native binary: `target/release/sculta-mcp`
  - Security: always configure an explicit dedicated `--root <dir>` (repeatable) or `SCULTA_MCP_ROOT=<dir>` for agent sessions; without roots filesystem access is unrestricted. This is path confinement, not an OS sandbox. Invalid roots must fail closed; use OS isolation for untrusted workloads.
  - Optional JSONL session log: `--log <path>` or `SCULTA_MCP_LOG=<path>`.
- **CLI (single-shot pipelines):**
  - WASM: `npx -y formion-core ...` (aliases: `formion-core`, `sculta`)
  - Native: `target/release/sculta ...`
  - Exit codes: `0` success, `1` script/I/O/export error, `2` CLI usage error, `3` strict manifold/invariant failure.

## 2. Core Modeling Rules

1. **Keep `--strict` enabled (default).** Never bypass failed invariants with `--no-strict` to hide broken geometry. Strict `eval` auto-rolls back both geometry and scalar variables cleanly.
2. **Batch work into 1–2 `eval` calls.** Use persistent scalars, `def name(args) = expr` macros, and `[expr for i in range(n)]` list comprehensions.
3. **Declare physical units upfront.** Default unit is meters (`m`). For mechanical CAD or 3D printing, start with `units("mm")` (or pass `--unit mm`).
4. **Keep scenes clean.** Prefix helper/cutter meshes with `_` (e.g. `_hole = cyl(...)`) so they stay local and do not appear in multi-part exports. Remove obsolete parts with `del("name")`.
5. **Always pass `--scene` (CLI) or `scene: true` (MCP) for multi-part assemblies.** Without it, only the last-modified part is exported/rendered. Never boolean-union separate scene parts solely to preview or export them together.
6. **Use progressive topic specs on demand** instead of guessing advanced syntax:
   - CLI: `formion-core spec --topic <deform|curves|uv|normals|remesh|scene>`
   - MCP: `inspect({ "topic": "deform" | "curves" | "uv" | "normals" | "remesh" | "scene" })`
   - Constrained decoding grammar: `formion-core spec --gbnf` (source: [grammar/sculta_pipe.gbnf](grammar/sculta_pipe.gbnf)).

## 3. MCP Tools (4 tools)

| Tool | Purpose |
| --- | --- |
| `eval` | Run transactional `Sculta-Pipe` (`strict: true` default), auto-lint, and optionally render/export via `out: [...]` (`.png` returned inline). |
| `inspect` | Inspect scene invariants, drill into a single part (`part`), run full craftsmanship lint + contact graph (`lint: true`), or fetch a `topic` spec. |
| `tx` | Copy-on-write mesh snapshots (scene metadata and history have copying costs): `checkpoint`, `rollback`, `undo`, `reset`. |
| `export` | Export `.glb`, `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, `.blend` (via local Blender bridge), or `.png` previews (`paths: [...]`, `scene: true`, `view`, `size`). |

## 4. Verification When Editing This Repository

Run the checks relevant to your changes before finishing:

```bash
# JS / WASM / CLI / MCP smoke tests
npm run build:wasm # when Rust/ABI changes
npm test
npm pack --dry-run

# Rust lints & tests (requires Rust >= 1.82)
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --release -p sculta-core -p sculta-lang -p sculta-cli -p sculta-mcp -p sculta-server -p sculta-print -p sculta-cad -p sculta-wasm

# Hygiene & knowledge-base checks
python3 scripts/check_local_paths.py
python3 research/scripts/validate_kb.py
```

See [SKILL.md](SKILL.md), [llms.txt](llms.txt), [docs/agent-setup.md](docs/agent-setup.md), [docs/reference/apis.md](docs/reference/apis.md), and [CONTRIBUTING.md](CONTRIBUTING.md) for full details.

**CI policy:** GitHub Actions workflows are intentionally paused and archived in `.github/workflows-disabled/`. Run all applicable verification gates locally or on explicitly authorized compute; record actual results. Do not restore or enable hosted workflows without owner authorization. A missing CI run is not a passing test.
