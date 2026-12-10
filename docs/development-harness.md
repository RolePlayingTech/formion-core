# Formion Core Development & Verification Harness

This document defines the reproducible engineering gates, security checks, fuzzing soaks, independent geometric verification, and real benchmarks required before integrating changes into `main`.

## 1. Non-Negotiable Budgets

| Budget | Target | Verification |
| --- | --- | --- |
| Core npm runtime dependencies | `0` (`"dependencies": {}`, zero `node:*` in `lib/edge.mjs` / `lib/workerd.mjs`) | `npm test` |
| Core Rust dependencies (`sculta-core`) | `serde`, `serde_json`, `thiserror`, `smallvec` only (zero GPU, zero C/C++ FFI) | `Cargo.toml` / `Cargo.lock` |
| Strict manifoldness | `WT=ok`, `NM=0`, `NMV=0`, `B=0`, `NaN=0`, zero self-intersections under `--strict` | `cargo test --release` + fuzzers |
| Byte-identical determinism | Repeated sequential & multi-threaded replays produce identical bytes | `test_exports_are_byte_identical_across_runs_and_threads` |
| Core MCP surface | Exactly 4 tools (`eval`, `inspect`, `tx`, `export`), Native = WASM exact schema parity; specialized features behind `inspect(topic=...)` | `npm test` + token probe |
| Opt-in crate isolation | `sculta-wasm`, `sculta-server`, `sculta-print`, `sculta-cad` excluded from `default-members` and npm tarball | `npm pack --dry-run` + E2E isolation check |
| Zero hardcoded local paths | No personal user home paths in tracked files | `python3 scripts/check_local_paths.py` |

## 2. Standard Verification Gates

### Linux / macOS

```bash
# 1. Clippy with warnings denied across all targets & features
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# 2. Full release workspace test suite
cargo test --locked --release \
  -p sculta-core -p sculta-lang -p sculta-cli -p sculta-mcp \
  -p sculta-server -p sculta-print -p sculta-cad -p sculta-wasm \
  -- --skip test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans

# 3. Rebuild WASM bundle & run npm smoke + MCP security parity tests
npm run build:wasm
npm test
npm pack --dry-run

# 4. Hygiene & knowledge-base checks
python3 scripts/check_local_paths.py
python3 research/scripts/validate_kb.py
```

### Windows (PowerShell 5.1)

When building on Windows without Windows SDK `.lib` files on `LIB` (or when Git's GNU `link.exe` shadows MSVC `link.exe`), use the `stable-x86_64-pc-windows-gnu` toolchain with Rust's bundled `rust-lld` linker:

```powershell
$env:RUSTFLAGS = "-C linker=rust-lld -C linker-flavor=ld.lld"
cargo +stable-x86_64-pc-windows-gnu clippy --locked --release --workspace --all-targets --all-features -- -D warnings
cargo +stable-x86_64-pc-windows-gnu test --locked --release `
  -p sculta-core -p sculta-lang -p sculta-cli -p sculta-mcp `
  -p sculta-server -p sculta-print -p sculta-cad -p sculta-wasm `
  -- --skip test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans
```

For rebuilding `wasm/sculta.wasm` on Windows with the GNU toolchain, point the host linker at Rust's bundled `rust-lld.exe` (keeping `RUSTFLAGS` unset so `scripts/build-wasm.mjs` supplies wasm32 flags cleanly):

```powershell
$sys = (rustc +stable-x86_64-pc-windows-gnu --print sysroot).Trim()
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$sys\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe"
npm run build:wasm
```

## 3. Fuzzing & Adversarial Soaks

Run extended fuzzing after modifying booleans, mesh operators, parsers, importers, or animation/kinematic kernels:

```bash
# 11,000+ unconstrained curved-tool modeling operations (0 panics, 0 NaNs)
cargo test --locked --release -p sculta-core --test fuzz_invariants \
  test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans -- --nocapture

# Extended seeded extreme-argument strict chains (increase SCULTA_FUZZ_CHAINS for deeper soaks)
SCULTA_FUZZ_CHAINS=1000 cargo test --locked --release -p sculta-core --test fuzz_invariants \
  test_seeded_extreme_argument_chains_end_valid_or_in_a_clean_error -- --nocapture

# Adversarial untrusted GLB/OBJ/STL parser fuzzing
cargo test --locked --release -p sculta-core --test fuzz_invariants \
  test_import_parsers_adversarial_fuzz_zero_panics_zero_nans -- --nocapture

# Language parser & macro/comprehension fuzzing
cargo test --locked --release -p sculta-lang --test fuzz_expressiveness -- --nocapture
```

## 4. Real Benchmarks & Independent Geometry Verification

### CSG Performance & Parity Benchmark

```bash
# Measure all 8 multi-hole / sequential boolean workloads (median in-process ms + WT/NM/genus/vol)
python3 bench/csg_bench.py --bin target/release/sculta --reps 5

# Compare against a baseline binary (verifies exact genus & volume parity to 1e-6)
python3 bench/csg_bench.py --bin target/release/sculta --baseline /path/to/baseline/sculta --reps 5
```

### Independent Geometry & Format Verification

`bench/verify_occt_step.py --suite` validates analytic B-Rep `.step` exports against OpenCASCADE in CI.
Local independent geometry verification (planned `bench/verify_formion.py`) will validate exported `.stl`, `.obj`, `.glb` (including glTF 2.0 animations), `.3mf`, `.step`, `.svg`, and `.png` files independently of `sculta-core`'s own invariant checker using pure Python + NumPy/SciPy (tetrahedral signed volume, half-edge manifoldness, Euler characteristic, Native-vs-WASM parity, and wall-clock latency).

## 5. Subagent Code Review & Integration Protocol

Before committing any significant feature or security fix:

1. Run an isolated read-only review subagent against the full `git diff` to check for security regressions, panic/overflow paths, geometric edge cases, Native/WASM drift, and unnecessary abstractions.
2. Address every verified finding from the review.
3. Re-run all relevant verification gates (Rust Clippy + release tests, WASM rebuild + `npm test`, local-path guard, KB check, benchmarks).
4. Update `ROADMAP.md`, `PROVENANCE.md`, and this harness whenever capabilities, budgets, or measured baselines change.
5. Commit cleanly on `main` only when all gates pass. Never publish external packages or deploy services without explicit authorization.

## 6. Baseline Measurements (2026-12-10, Windows x86_64)

Measured directly on this host (`rustc 1.100.1`, `node v22.14.0`, `python 3.12.3`) prior to Formion Iteration 1 changes:

| Workload / Artifact | Measured Value | Notes |
| --- | ---: | --- |
| `wasm/sculta.wasm` | 1,655,101 B (1.58 MiB) | Without `wasm-opt` (CI runs `wasm-opt -Oz`) |
| `target/release/sculta.exe` | 3,490,304 B | Windows x86_64 GNU + `rust-lld` |
| `target/release/sculta-mcp.exe` | 3,497,984 B | Windows x86_64 GNU + `rust-lld` |
| MCP `tools/list` (`cl100k_base`) | 1,025 tokens (3,215 chars) | Exact schema match between Native & WASM |
| CSG `mill_slots_bores` (1,688 F) | 13.7 ms | `WT=ok NM=0 B=0` |
| CSG `seq24_bosses_union` (3,140 F) | 17.9 ms | `WT=ok NM=0 B=0` |
| CSG `plate20_batch` (2,736 F) | 21.2 ms | `WT=ok NM=0 B=0` |
| CSG `seq30_holes` (4,192 F) | 36.7 ms | `WT=ok NM=0 B=0` |
| CSG `chain40_holes` (5,578 F) | 44.1 ms | `WT=ok NM=0 B=0` |
| CSG `bracket_agent` (3,266 F) | 53.7 ms | `WT=ok NM=0 B=0` |
| CSG `flange72_batch` (10,150 F) | 77.0 ms | `WT=ok NM=0 B=0` |
| CSG `plate100_batch` (13,330 F) | 96.5 ms | `WT=ok NM=0 B=0` |
