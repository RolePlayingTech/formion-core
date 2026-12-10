# Formion engineering harness

Canonical development workflow for human contributors and autonomous coding agents. Read with AGENTS.md. This is a working contract, not evidence that every planned gate already exists in CI.

## Product boundaries

Build an independent, GPL-compliant derivative of Sculta focused on verified, deterministic procedural 3D for agents. Keep the CPU-only Rust kernel, small deployable artifacts, zero JS runtime dependencies, strict solid checks, compact four-tool MCP schema (target below 800 o200k tokens) and optional domain adapters. Do not require GPU, external services or proprietary tools for the core. No speculative ECS, plugin frameworks, microservices, generalized scene graphs or crate proliferation without a real measured requirement. Prefer existing abstractions and a minimal vertical slice. Keep experimental motion, terrain and game tooling optional until proven useful.

## Autonomous workflow

1. Inspect git status, current branch, active work, roadmap and relevant tests. Record exact base SHA, platform, Rust/Node/Python versions and baseline test results. Confirm source provenance before any broad rename.
2. Select the smallest high-impact task. Define acceptance criteria and failure cases. Reproduce suspected defects; distinguish confirmed bugs from hypotheses. Work in a dedicated branch/worktree, isolated temporary paths and build outputs. Coordinate ownership before parallel editing. Never use broad process-kill commands, delete other sessions' files, force push or discard unrelated changes.
3. Implement minimally. Preserve error semantics, strict-mode guarantees, CLI/MCP/WASM/HTTP parity, physical units, deterministic ordering and compatibility. Use typed errors and explicit resource budgets. Add targeted tests; include invalid input and boundary conditions.
4. Run relevant targeted tests then the full applicable gates below. Independently review diff and tests with a separate agent or a fresh context; specifically challenge geometry correctness, security, regressions, API compatibility, and accidental complexity. Fix findings and rerun. Perform a second verification pass using a clean worktree/build or independent oracle where practical. Do not stop at one green test.
5. Update docs, specs, types, examples, compatibility notes and roadmap only where behavior changes. Commit coherent increments. If authorized to integrate, merge only when applicable mandatory gates and review pass. Never publish npm, tag releases, deploy externally or change licensing without explicit authorization.
6. Deliver a concise evidence report: tested SHA, changed files, behavior before/after, commands with exit status and test counts, benchmark environment, review findings/fixes, skips and reasons, residual risks and next priority. Do not invent results or claim full coverage from a smoke test.

## Initial engineering backlog (verify before implementation)

- Panic safety: scene transaction rollback on unwind; MCP catches panics outside transaction. Test a mutation followed by injected panic and verify geometry, units, scalars, revision/history. On WASM traps, invalidate sessions safely; do not claim panic recovery where panic=abort.
- Certificate trust: audit public add_certificates/set_part_certified and cross-crate call sites. Make unchecked certificates inaccessible to ordinary callers or use proof-bearing internal API. Test invalid geometry cannot pass strict validation using supplied flags. Preserve performance through measured comparisons.
- Filesystem security: audit native and JS root defaults, argument parsing, logging, exports, Blender bridge, and symlink races. Prefer explicit root or no filesystem access in agent/server configurations; provide deliberate compatibility migration. OS sandbox is needed for hostile concurrent writers. Test invalid roots, traversal, symlinks, and reset behavior on supported platforms.
- Resource limits: HTTP read timeouts are not execution deadlines. Add or validate CPU/wall time, aggregate memory/geometry/output limits, cancellation and isolation; test bounded failure and recovery under concurrent requests. Keep public service behind suitable authentication/rate limits; do not claim production multitenancy from current checks.
- Transactions: distinguish modeling commit from export errors; report revision and partial outputs with structured results without breaking legacy clients. Measure snapshot/history memory and latency with many parts; optimize only demonstrated bottlenecks.
- Packaging and CI: verify actual installed tarball from a clean directory, Rust MSRV, macOS/Windows parity, stale WASM risks and release contents. Add full fuzz/E2E execution as separate slower gates; do not hide failures.
- Original differentiator after hardening: declarative spatial checks and a minimal procedural transform/camera timeline. Validate through a small end-to-end user story; defer skeletal animation, physics, GPU renderer and large editor.

## Verification matrix

Run from the repository root in an isolated worktree. Commands use existing crate names until migration.

**Baseline / native:**
```sh
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --release --workspace -- --skip test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans
python3 scripts/check_local_paths.py
```
For changed Rust files, check formatting against the existing style; do not reformat unrelated legacy code. For parser, geometry, transaction or security changes run the full relevant suite, including:
```sh
cargo test --locked --release -p sculta-core --test fuzz_invariants test_10000_fuzzed_modeling_operations_zero_crashes_zero_nans -- --exact
```

**JS/WASM/packaging:**
```sh
npm run build:wasm
npm test
npm pack --dry-run
```
For ABI or packaging changes verify a real tarball install in a clean temporary directory, CLI/MCP initialization, strict eval/export, errors, TypeScript declarations and actual supported runtime targets. Test source-built WASM; don't rely on the committed binary alone.

**Independent geometry / domain changes:**
```sh
cargo build --locked --release -p sculta-cli
uv run --python 3.12 --with cadquery-ocp python bench/verify_occt_step.py --suite
```
Use bench/README.md and tests/e2e/run_e2e.py for the applicable independent checks. Inspect runner requirements and options before invoking. For CSG changes compare baseline/candidate topology, volume, bounds, deterministic GLB, and performance using existing CSG parity and benchmark scripts. Validate DFM with external references where available; watertightness alone does not establish manufacturability. Record failed, unavailable and skipped checks; missing critical evidence blocks release claims.

**Benchmark protocol:** pin SHA, tools and workload versions, hardware and settings; use equal task sets, prompt information, iteration/token budgets and independent success criteria. Report all attempts (including timeouts and API errors), paired denominators, raw logs, peak memory, artifact sizes, latency distribution and quality. Keep archived Sculta data distinct from Formion reruns. No unsubstantiated performance promises.

## Gates and non-goals

Do not relax strict checks, bypass tests, hide failures, silently increase tolerances or remove security guarantees to make metrics look better. Do not claim exact analytic CAD where export falls back to faceted geometry. Changes that alter public APIs require a compatibility plan and parity tests. If an applicable gate cannot run, explain the blocker and mark it unverified rather than treating it as passing. For critical failures, fix or leave the work unmerged with a precise report. No unrelated refactor, blanket rename or dependency upgrade unless it is required by the task.

**CI policy:** GitHub Actions workflows are intentionally paused and archived in `.github/workflows-disabled/`. Run all applicable verification gates locally or on explicitly authorized compute; record actual results. Do not restore or enable hosted workflows without owner authorization. A missing CI run is not a passing test.
