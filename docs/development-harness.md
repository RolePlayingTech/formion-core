# Formion Core Development & Verification Harness

This document defines the reproducible engineering gates, security checks, fuzzing soaks, independent geometric verification, and real benchmarks required before integrating changes into `main`.

## 1. Non-Negotiable Budgets

| Budget | Target | Verification |
| --- | --- | --- |
| Core npm runtime dependencies | `0` (`"dependencies": {}`, zero `node:*` in `lib/edge.mjs` / `lib/workerd.mjs`) | `npm test` |
| Core Rust dependencies (`formion-core`) | `serde`, `serde_json`, `thiserror`, `smallvec` only (zero GPU, zero C/C++ FFI) | `Cargo.toml` / `Cargo.lock` |
| Strict manifoldness | `WT=ok`, `NM=0`, `NMV=0`, `B=0`, `NaN=0`, zero self-intersections under `--strict` | `cargo test --release` + fuzzers |
| Byte-identical determinism | Repeated sequential & multi-threaded replays produce identical bytes | `test_exports_are_byte_identical_across_runs_and_threads` |
| Core MCP surface | Exactly 4 tools (`eval`, `inspect`, `tx`, `export`), Native = WASM exact schema parity; specialized features behind `inspect(topic=...)` | `npm test` + token probe |
| Opt-in crate isolation | `formion-wasm`, `formion-server`, `formion-print`, `formion-cad` excluded from `default-members` and npm tarball | `npm pack --dry-run` + E2E isolation check |
| Zero hardcoded local paths | No personal user home paths in tracked files | `python3 scripts/check_local_paths.py` |

## 2. Standard Verification Gates

### Linux / macOS

```bash
# 1. Clippy with warnings denied across all targets & features
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# 2. Full release workspace test suite
cargo test --locked --release \
  -p formion-core -p formion-lang -p formion-cli -p formion-mcp \
  -p formion-server -p formion-print -p formion-cad -p formion-wasm \
  -- --skip test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans

# 3. Rebuild WASM bundle & run npm smoke + MCP security parity tests
npm run build:wasm
npm test
npm pack --dry-run

# 4. Independent geometry, glTF 2.0 animation & Native=WASM parity verification
python3 bench/verify_formion.py

# 5. Offline runtime self-checks (Native & WASM)
./target/release/formion doctor --json
node bin/formion.mjs doctor --json

# 6. Hygiene & knowledge-base checks
python3 scripts/check_local_paths.py
python3 research/scripts/validate_kb.py
```

### Windows (PowerShell 5.1)

When building on Windows without Windows SDK `.lib` files on `LIB` (or when Git's GNU `link.exe` shadows MSVC `link.exe`), use the `stable-x86_64-pc-windows-gnu` toolchain with Rust's bundled `rust-lld` linker:

```powershell
$env:RUSTFLAGS = "-C linker=rust-lld -C linker-flavor=ld.lld"
cargo +stable-x86_64-pc-windows-gnu clippy --locked --release --workspace --all-targets --all-features -- -D warnings
cargo +stable-x86_64-pc-windows-gnu test --locked --release `
  -p formion-core -p formion-lang -p formion-cli -p formion-mcp `
  -p formion-server -p formion-print -p formion-cad -p formion-wasm `
  -- --skip test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans
```

For rebuilding `wasm/formion.wasm` on Windows with the GNU toolchain, point the host linker at Rust's bundled `rust-lld.exe` (keeping `RUSTFLAGS` unset so `scripts/build-wasm.mjs` supplies wasm32 flags cleanly):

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
cargo test --locked --release -p formion-core --test fuzz_invariants \
  test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans -- --nocapture

# Extended seeded extreme-argument strict chains (increase FORMION_FUZZ_CHAINS for deeper soaks)
FORMION_FUZZ_CHAINS=1000 cargo test --locked --release -p formion-core --test fuzz_invariants \
  test_seeded_extreme_argument_chains_end_valid_or_in_a_clean_error -- --nocapture

# Adversarial untrusted GLB/OBJ/STL parser fuzzing
cargo test --locked --release -p formion-core --test fuzz_invariants \
  test_import_parsers_adversarial_fuzz_zero_panics_zero_nans -- --nocapture

# Language parser & macro/comprehension fuzzing
cargo test --locked --release -p formion-lang --test fuzz_expressiveness -- --nocapture

# Procedural animation, glTF 2.0 schema, diagnostic views & stdlib fuzzing (100 random clips)
cargo test --locked --release -p formion-lang --test diagnostics_and_stdlib -- --nocapture
```

## 4. Real Benchmarks & Independent Geometry Verification

### Independent Multi-Format, glTF 2.0 & Parity Verifier (`bench/verify_formion.py`)

`bench/verify_formion.py` independently parses exported `.stl`, `.obj`, `.3mf`, `.step`, `.glb` (including core glTF 2.0 `"animations"`), and `.png` outputs using pure Python + NumPy — without relying on `formion-core`'s own invariant checker — and verifies:

- Half-edge manifoldness (`NM=0`, `B=0`), Euler characteristic (`chi = V - E + F`, genus `g`), and exact signed tetrahedral volume against analytical expectations.
- Strict glTF 2.0 animation compliance (monotonic non-negative `f32` timestamps with `min`/`max`, normalized hemisphere-aligned unit rotation quaternions, zero `target` on animation `bufferViews`, zero extensions).
- Native vs WASM parity across all formats, `doctor --json`, `--time` posed multi-object `.3mf` exports, storyboard PNGs (`view="anim"`), and diagnostic views (`wire`, `section`, `scale`).
- Cold-process end-to-end wall-clock latency benchmarks across CSG + `assert`, animated `anim_clear` + `.glb`, 4-frame storyboard `.png`, and `section` cutaway `.png`.

```bash
python3 bench/verify_formion.py
```

`bench/verify_occt_step.py --suite` additionally validates analytic B-Rep `.step` exports against OpenCASCADE in CI.

### CSG Performance & Parity Benchmark

```bash
# Measure all 8 multi-hole / sequential boolean workloads (median in-process ms + WT/NM/genus/vol)
python3 bench/csg_bench.py --bin target/release/formion --reps 5

# Compare against a baseline binary (verifies exact genus & volume parity to 1e-6)
python3 bench/csg_bench.py --bin target/release/formion --baseline /path/to/baseline/formion --reps 5
```

## 5. Subagent Code Review & Integration Protocol

Before committing any significant feature or security fix:

1. Run an isolated read-only review subagent against the full `git diff` to check for security regressions, panic/overflow paths, geometric edge cases, Native/WASM drift, and unnecessary abstractions.
2. Address every verified finding from the review.
3. Re-run all relevant verification gates (Rust Clippy + release tests, WASM rebuild + `npm test`, local-path guard, KB check, benchmarks).
4. Update `ROADMAP.md`, `PROVENANCE.md`, and this harness whenever capabilities, budgets, or measured baselines change.
5. Commit cleanly on `main` only when all gates pass. Never publish external packages or deploy services without explicit authorization.

## 6. Baseline & Current Measurements (2026-12-10, Windows x86_64)

Measured directly on this host (`rustc 1.100.1`, `node v22.14.0`, `python 3.12.3`) before Formion Iteration 1 (`Baseline`) and after Formion Iteration 4 (`Current`, including security confinement, spatial assertions + kinematic sweeps, procedural animation engine + glTF 2.0 animations + storyboard renderer, diagnostic `wire`/`section`/`scale` views, `doctor`, and `stdlib`):

| Workload / Artifact | Pre-Iter-1 Baseline | Current (Post-Hardening) | Notes |
| --- | ---: | ---: | --- |
| `wasm/formion.wasm` | 1,655,101 B (1,616.3 KiB) | 1,828,916 B (1,786.1 KiB) | Without `wasm-opt`; npm tarball = **804.6 kB** (37 files, 0 deps) |
| `target/release/formion.exe` | 3,490,304 B | 3,904,000 B | Windows x86_64 GNU + `rust-lld` |
| `target/release/formion-mcp.exe` | 3,497,984 B | 3,874,304 B | Windows x86_64 GNU + `rust-lld` |
| MCP `tools/list` (`cl100k_base`) | 1,025 tokens (3,215 chars) | 1,085 tokens (3,400 chars) | 4 tools only (+60 tokens total); exact Native = WASM JSON parity (`SPEC_PIPE` = 667 tokens) |
| `doctor --json` self-check | — | 2.5 ms (native) / 34.4 ms (WASM) | Core checks only (before Blender probe): CSG + `assert` + `anim` + `anim_clear` + glTF 2.0 + 4 PNG views |
| End-to-end CSG flange + `assert` + `.glb` | — | 8.1 ms median (min 7.4 ms) | Cold native process (`bench/verify_formion.py`, 5 runs) |
| End-to-end animated assembly + `anim_clear(20)` + `.glb` | — | 12.2 ms median (min 11.7 ms) | Cold native process (`bench/verify_formion.py`, 5 runs) |
| End-to-end 4-frame storyboard `.png` (512px) | — | 16.0 ms median (min 14.3 ms) | Pure-Rust CPU rasterizer, zero GPU |
| End-to-end `section` cutaway `.png` (512px) | — | 9.7 ms median (min 9.4 ms) | Per-part material-preserving cutaway, zero GPU |
| Full E2E + CSG parity suites | — | 222/222 E2E + 172/172 CSG | `tests/e2e/run_e2e.py` (0 skipped) & `bench/csg_parity.py` (including 141 stress-matrix scenes) |
| CSG `mill_slots_bores` (1,688 F) | 13.7 ms | 14.2 ms | `WT=ok NM=0 B=0` |
| CSG `seq24_bosses_union` (3,140 F) | 17.9 ms | 18.8 ms | `WT=ok NM=0 B=0` |
| CSG `plate20_batch` (2,736 F) | 21.2 ms | 21.7 ms | `WT=ok NM=0 B=0` |
| CSG `seq30_holes` (4,192 F) | 36.7 ms | 36.8 ms | `WT=ok NM=0 B=0` |
| CSG `chain40_holes` (5,578 F) | 44.1 ms | 46.5 ms | `WT=ok NM=0 B=0` |
| CSG `bracket_agent` (3,266 F) | 53.7 ms | 53.5 ms | `WT=ok NM=0 B=0` |
| CSG `flange72_batch` (10,150 F) | 77.0 ms | 78.0 ms | `WT=ok NM=0 B=0` |
| CSG `plate100_batch` (13,330 F) | 96.5 ms | 99.5 ms | `WT=ok NM=0 B=0` |
| Curved-tool fuzz soak (11,000 ops) | — | 1,224.3 ms (0.111 ms/op) | 0 panics, 0 NaNs; 98.3% WT mutating; 100% WT under strict rollback |
| Extreme-argument chains (`FORMION_FUZZ_CHAINS=500`) | — | 500 chains (slowest 0.56 s) | 0 panics, 0 NaNs |
| Animated clip + glTF 2.0 + clearance fuzz (100 clips) | — | 0.04 s | 0 panics, deterministic byte-identical `.glb` replay |

**CI policy:** GitHub Actions workflows are intentionally paused and archived in `.github/workflows-disabled/`. Run all applicable verification gates locally or on explicitly authorized compute; record actual results. Do not restore or enable hosted workflows without owner authorization. A missing CI run is not a passing test.
