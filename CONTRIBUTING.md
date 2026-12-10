# Contributing to Formion Core

Thank you for contributing to **Formion Core** (`formion-core`). Please keep changes focused, deterministic, and within the architectural budgets below.

## Architectural Budgets (Non-Negotiable)

1. **Zero external runtime dependencies for JS/WASM & minimal native footprint**
   - `package.json` must keep `"dependencies": {}`, zero top-level `node:*` imports in `lib/index.mjs`, and zero `node:*` references in `lib/edge.mjs` and `lib/workerd.mjs`.
   - Core Rust crates (`formion-core`, `formion-lang`, `formion-cli`, `formion-mcp`) stay lean and zero-GPU without heavy C++ geometry kernels or ML weights.
2. **Sub-800-token core MCP tool schema**
   - `formion-mcp` exposes exactly four tools (`eval`, `inspect`, `tx`, `export`) within the `< 800` `o200k` token ceiling.
   - Niche operators belong in progressive `spec_topic(...)` disclosures (`deform`, `curves`, `uv`, `normals`, `remesh`, `scene`), not in the base tool prompt.
3. **Strict watertight manifoldness by default**
   - Every modeling operator and boolean path must preserve watertightness (`WT=ok`), zero non-manifold edges/vertices (`NM=0`), consistent winding, finite coordinates, and non-degenerate volume under `--strict`.
   - Never relax `--strict` to make tests pass.
4. **Opt-in crate isolation**
   - Specialized crates (`formion-wasm`, `formion-server`, `formion-print`, `formion-cad`) stay in `workspace.members` but **outside** `workspace.default-members` and **outside** `package.json` `"files"`, so core CLI/MCP/npm users pay zero extra bytes or tokens.

## Prerequisites

- Rust toolchain `>= 1.82` with `clippy` (plus `rustup target add wasm32-unknown-unknown` and optional Binaryen `wasm-opt` for rebuilding `wasm/formion.wasm`)
- Node.js `>= 18.0.0` (Node 22 recommended)
- Python `>= 3.10` for hygiene, knowledge-base, and E2E scripts

## Verification Checklist

Before opening a PR, run:

```bash
# 1. Rust formatting, Clippy (warnings denied), and workspace tests
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --release \
  -p formion-core -p formion-lang -p formion-cli -p formion-mcp \
  -p formion-server -p formion-print -p formion-cad -p formion-wasm \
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
- Keep native (`crates/formion-cli`, `crates/formion-mcp`) and WASM (`bin/formion.mjs`, `bin/formion-mcp.mjs`, `lib/edge.mjs`, `lib/index.d.ts`) behavior and security checks (including `--root` fail-closed confinement) in parity.
- For larger feature proposals or new opt-in addons, review the blueprints in [contribute/README.md](contribute/README.md) and open an issue first.

## License

All contributions are licensed under [GPL-3.0-or-later](LICENSE).

**CI policy:** GitHub Actions workflows are intentionally paused and archived in `.github/workflows-disabled/`. Run all applicable verification gates locally or on explicitly authorized compute; record actual results. Do not restore or enable hosted workflows without owner authorization. A missing CI run is not a passing test.
