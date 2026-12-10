# Contributing to Formion Core

Thank you for contributing to **Formion Core** (`formion-core`). Please keep changes focused, deterministic, and within the architectural budgets below.

Read [AGENTS.md](AGENTS.md) and the [development harness](docs/development-harness.md) before changing code. Preserve [upstream provenance](PROVENANCE.md).

## Architectural Budgets (Non-Negotiable)

1. **Zero external runtime dependencies for JS/WASM & minimal native footprint**
   - `package.json` must keep `"dependencies": {}`, zero top-level `node:*` imports in `lib/index.mjs`, and zero `node:*` references in `lib/edge.mjs` and `lib/workerd.mjs`.
   - Core Rust crates (`sculta-core`, `sculta-lang`, `sculta-cli`, `sculta-mcp`) stay lean and zero-GPU without heavy C++ geometry kernels or ML weights.
2. **Sub-800-token core MCP tool schema**
   - `sculta-mcp` exposes exactly four tools (`eval`, `inspect`, `tx`, `export`) within the `< 800` `o200k` token ceiling.
   - Niche operators belong in progressive `spec_topic(...)` disclosures (`deform`, `curves`, `uv`, `normals`, `remesh`, `scene`), not in the base tool prompt.
3. **Strict watertight manifoldness by default**
   - Every modeling operator and boolean path must preserve watertightness (`WT=ok`), zero non-manifold edges/vertices (`NM=0`), consistent winding, finite coordinates, and non-degenerate volume under `--strict`.
   - Never relax `--strict` to make tests pass.
4. **Opt-in crate isolation**
   - Specialized crates (`sculta-wasm`, `sculta-server`, `sculta-print`, `sculta-cad`) stay in `workspace.members` but **outside** `workspace.default-members` ; source crates stay outside npm package files, while the WASM bundle and its JS adapters are intentionally shipped. Other opt-in domains must not silently inflate the core or MCP schema.

## Prerequisites

- Rust toolchain `>= 1.82` with `clippy` (plus `rustup target add wasm32-unknown-unknown` and optional Binaryen `wasm-opt` for rebuilding `wasm/sculta.wasm`)
- Node.js `>= 18.0.0` (Node 22 recommended)
- Python `>= 3.10` for hygiene, knowledge-base, and E2E scripts

## Verification Checklist

Before opening a PR, run the applicable checks below and the additional change-specific gates in the harness. The fast CI command omits one long fuzz test; run that separately for geometry, parser or transaction changes.

```bash
# 1. Rust formatting, Clippy (warnings denied), and workspace tests
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --release \
  -p sculta-core -p sculta-lang -p sculta-cli -p sculta-mcp \
  -p sculta-server -p sculta-print -p sculta-cad -p sculta-wasm \
  -- --skip test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans

# 2. WASM build (when Rust code changed) & npm smoke tests
npm run build:wasm
npm test
npm pack --dry-run

# 3. Local-path guard & research KB check
python3 scripts/check_local_paths.py
python3 research/scripts/validate_kb.py
```

## Code Quality Rules

- Follow the workspace Clippy configuration in [Cargo.toml](Cargo.toml) and [clippy.toml](clippy.toml):
  - Avoid `.unwrap()` in non-test code; prefer `Result` propagation or `.expect("reason")`.
  - Every `unsafe` block requires a `// SAFETY:` comment explaining why invariants hold, with at most one unsafe op per block.
  - Prefer `#[expect(..., reason = "...")]` over bare `#[allow(...)]`.
- Keep native (`crates/sculta-cli`, `crates/sculta-mcp`) and WASM (`bin/sculta.mjs`, `bin/sculta-mcp.mjs`, `lib/edge.mjs`, `lib/index.d.ts`) behavior and security checks (including `--root` fail-closed confinement) in parity.
- For larger feature proposals or new opt-in addons, review the roadmap and blueprints, record the design decision and scope in the PR or issue, and justify the feature with a measured use case. Do not create redundant tracking issues solely for ceremony.

## License

All contributions are licensed under [GPL-3.0-or-later](LICENSE).

**CI policy:** GitHub Actions workflows are intentionally paused and archived in `.github/workflows-disabled/`. Run all applicable verification gates locally or on explicitly authorized compute; record actual results. Do not restore or enable hosted workflows without owner authorization. A missing CI run is not a passing test.
