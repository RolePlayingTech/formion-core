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
