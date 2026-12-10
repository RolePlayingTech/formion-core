# CLAUDE.md — Formion Core Engineering Instructions

This repository (**Formion Core**, `formion-core`) is an independently developed, lightweight, deterministic, zero-GPU procedural 3D modeling and animation engine built for AI agents on top of the GPL-3.0-or-later Sculta foundation (see [PROVENANCE.md](PROVENANCE.md)).

For CLI/MCP usage and modeling rules, follow [AGENTS.md](AGENTS.md). For contributor budgets and verification gates, follow [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/development-harness.md](docs/development-harness.md).

## Non-Negotiable Engineering Principles

1. **Zero bloat & minimal dependencies:**
   - Core Rust crates (`sculta-core`, `sculta-lang`, `sculta-cli`, `sculta-mcp`) keep only minimal pure-Rust dependencies (`serde`, `serde_json`, `thiserror`, `smallvec`) with **zero GPU** and **zero C/C++ kernels**.
   - `package.json` keeps `"dependencies": {}`, zero top-level `node:*` imports in `lib/index.mjs`, and zero `node:*` references in `lib/edge.mjs` and `lib/workerd.mjs`.
   - Opt-in crates (`sculta-wasm`, `sculta-server`, `sculta-print`, `sculta-cad`) stay out of Cargo `default-members` and npm `files`.
2. **Strict watertight manifoldness & determinism:**
   - Every modeling operator and boolean must preserve watertightness (`WT=ok`), zero non-manifold edges/vertices (`NM=0`, `NMV=0`), consistent outward winding, finite coordinates, and non-degenerate volume under `--strict`.
   - All exports (`.glb`, `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, `.png`) must remain deterministic and byte-identical across repeated runs and worker threads (`BTreeMap` / canonical ordering).
3. **Token-frugal MCP surface:**
   - Core `sculta-mcp` / `formion-mcp` exposes exactly 4 tools (`eval`, `inspect`, `tx`, `export`).
   - Advanced capabilities belong in progressive `inspect(topic=...)` disclosures so base prompt overhead stays tightly bounded.
4. **Native = WASM security & behavior parity:**
   - Any language, renderer, exporter, CLI flag, or `--root` confinement change must maintain parity between native Rust (`sculta`, `sculta-mcp`) and WASM/Node (`sculta-wasm`, `lib/`, `bin/sculta.mjs`, `bin/sculta-mcp.mjs`).
5. **No overengineering:**
   - Do not rewrite proven algorithms without measured necessity. Every significant change must pass all harness gates, regression tests, and independent review before committing.
6. **Release discipline:**
   - Never publish npm/crates/GitHub releases or deploy public services without explicit authorization.
