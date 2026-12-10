# Formion Core (`formion-core`) Documentation

Formion Core (`v0.4.6`) is a lightweight, deterministic, pure-Rust headless 3D polyhedral modeling and procedural animation engine built for AI agents, edge runtimes, CI pipelines, and developers. It runs through a native CLI (`formion`), a zero-dependency universal npm WASM package (`formion-core` for Node.js, Cloudflare Workers, Edge, and browsers), an MCP stdio server (`formion-mcp`), an opt-in HTTP microservice (`formion-server`), opt-in 3D printing and CAD crates (`formion-print`, `formion-cad`), and an offline Python sandbox kit (`sandbox/formion.py`).

```mermaid
flowchart LR
  subgraph Callers
    A["AI Agent (MCP / CLI)"]
    B["JS / Edge / Browser App"]
    C["HTTP Client / Sandbox"]
  end
  subgraph Surfaces["Runtime Surfaces"]
    S1["formion-cli / formion-mcp"]
    S2["formion (WASM / workerd / edge)"]
    S3["formion-server (HTTP / scratch)"]
  end
  subgraph Core["Shared Pure-Rust Core"]
    L["formion-lang (Pipe / DSL / GBNF)"]
    K["formion-core (f64 PolyMesh + CoW + Invariants)"]
  end
  subgraph Outputs["Verified Artifacts"]
    O1["GLB / STEP / 3MF / STL / OBJ"]
    O2["4-View PNG / 3-View SVG"]
  end
  A --> S1
  A --> S2
  B --> S2
  C --> S3
  S1 --> L
  S2 --> L
  S3 --> L
  L --> K
  K --> O1
  K --> O2
```

## Choose a starting point

| If you want to... | Start here |
| --- | --- |
| Let a coding agent install and verify Formion for you | [Agent-driven setup runbook (`docs/agent-setup.md`)](agent-setup.md) |
| Build and verify your first 3D part from scratch | [Tutorial: Build your first watertight part](tutorials/first-part.md) |
| Connect Claude Code, Cursor, Codex, ChatGPT VM, or a local LLM | [How to connect AI agents (MCP, CLI, GBNF, and Sandboxes)](how-to/connect-ai-agents.md) |
| Embed `formion-core` in Node.js, Cloudflare Workers, Edge, or browsers | [How to embed formion-core in JS, Edge, and Browsers](how-to/embed-wasm-js.md) |
| Deploy to AWS, Cloudflare, Docker, `boat.dev`, or air-gapped VMs | [How to deploy Formion Core (HTTP, Docker, Cloud, and Sandboxes)](how-to/deploy-http-server.md) |
| Model in millimeters/inches or clean up existing meshes | [How to work with units and process existing meshes](how-to/units-and-mesh-processing.md) |
| Look up CLI flags, exit codes, and native vs WASM parity | [Reference: CLI (native `formion` and npm `formion-core`)](reference/cli.md) |
| Look up `Formion-Pipe`, `Formion-DSL`, spec topics, and formats | [Reference: Language, units, and formats](reference/language-and-formats.md) |
| Look up MCP tool schemas, JS/TS/Edge API, and HTTP endpoints | [Reference: MCP, JS/TS, and HTTP APIs](reference/apis.md) |
| Understand why Formion Core uses polyhedral invariants and strict budgets | [Explanation: Why Formion exists](explanation/why-formion.md) |
| Understand the 8-crate workspace and transactional kernel | [Explanation: Architecture](explanation/architecture.md) |
| Use the official Formion Core logo, dark/light lockups, and brand colors | [Brand identity & asset guidelines (`docs/brand.md`)](brand.md) |

## Agent entry points

These root files are packaged inside the `formion-core` npm tarball and tuned for coding agents:

- [`docs/agent-setup.md`](agent-setup.md): Self-contained interactive setup runbook for coding agents (with truncation guard and per-step checks).
- [`SKILL.md`](../SKILL.md): Drop-in agent skill with five smoke-tested `Formion-Pipe` recipes.
- [`AGENTS.md`](../AGENTS.md): Compact agent workflow rules and CLI/MCP invocation guide.
- [`llms.txt`](../llms.txt): Self-contained machine-readable language cheat sheet and repository index.
- [`grammar/formion_pipe.gbnf`](../grammar/formion_pipe.gbnf): Formal GBNF grammar for constrained local-LLM decoding.

## Contributor docs and blueprints

- [`CONTRIBUTING.md`](../CONTRIBUTING.md): Hard budgets for binary size, MCP tokens, strict manifoldness, and opt-in crates.
- [`ROADMAP.md`](../ROADMAP.md): Project roadmap and milestone status.
- [`contribute/README.md`](../contribute/README.md): Design blueprints for planned opt-in addons (`formion-print`, `formion-ue`, craftsmanship, retopology feasibility).

## Archived benchmark and engineering reports

Historical phase reports and verification records remain at their original paths:

- [Extended Benchmark Report (12 models across 10 labs)](EXTENDED_BENCHMARK_REPORT.md)
- [Independent Automated Verification Report](VERIFICATION_REPORT.md)
- [Phase 1.1: Blender 5.3 Architecture Audit](PHASE1_ARCHITECTURE_AUDIT.md)
- [Phase 1.2: Headless Blender Baseline Report](PHASE1_BASELINE_REPORT.md)
- [Phase 2.4: Command Language Ablation](PHASE2_LANGUAGE_ABLATION.md)
- [Autoresearch Hill-Climb Log](AUTORESEARCH_HILLCLIMB.md)
- [Interactive HTML Showcase (`docs/showcase.html`)](showcase.html)
