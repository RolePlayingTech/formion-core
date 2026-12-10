# MCP, JS/TS/Edge, and HTTP API reference

Exact interface contracts verified against `roleplayingtech/formion-core` `v0.4.6` (`crates/formion-mcp/src/main.rs`, `bin/formion-mcp.mjs`, `lib/edge.mjs`, `lib/workerd.mjs`, `lib/index.mjs`, `lib/index.d.ts`, and `crates/formion-server/src/main.rs`).

## MCP stdio JSON-RPC 2.0 API

- **Executables**: native `formion-mcp` (`crates/formion-mcp`) or npm WASM `formion-mcp` / `formion-core mcp` (`bin/formion-mcp.mjs`).
- **Transport**: newline-delimited JSON-RPC 2.0 over stdin/stdout.
- **Frame limit** (native and WASM servers): a single request line larger than 16 MiB is rejected with JSON-RPC error `-32600`; the rest of the line is drained and the session stays usable.
- **Protocol version**: `"2024-11-05"`.
- **Server identity**: `{ "name": "formion-mcp", "version": "0.4.6" }`.
- **Supported methods**: `initialize`, `ping`, `tools/list`, `tools/call`.
- **Token budget**: Exactly 4 tools with progressive `inspect(topic=...)` disclosure (`1,085` `cl100k_base` tokens / `3,400` compact JSON chars across all four tool definitions, exact Native = WASM parity).
- **File-access roots (opt-in)**: start either server with `--root DIR` (repeatable) or `FORMION_MCP_ROOT=DIR[:DIR]` (semicolon-separated on Windows) to confine `eval.out`, `export.path`/`paths`, and `load()`/`import()` files to those folders. Symlinks (including dangling links) are resolved and `..` is collapsed before the check; a request with any path outside the roots is refused whole, before anything is written. Without a root the servers keep their unrestricted behaviour. Both native (`formion-mcp`, `formion-print --mcp`, `formion-cad --mcp`) and WASM (`formion-mcp` / `bin/formion-mcp.mjs`) exit 2 when a root is blank, a `--root` has no folder, or a root is not an existing folder. Recommended whenever an agent can be steered by untrusted content.
- **Same roots for `formion-print --mcp` and `formion-cad --mcp`**: both accept the same `--root DIR` / `FORMION_MCP_ROOT` and apply it to every file a tool reads or writes: `input` files, `out` and `heatmap_out`, and `load()`/`import()` inside scripts. Any argument after `--mcp` other than `--root` is a usage error (exit 2), so a typo cannot start an unrestricted server.

### MCP tools

| Tool | Arguments | Defaults / behavior |
| --- | --- | --- |
| `eval` | `{ code: string, strict?: boolean, out?: string[], part?: string, scene?: boolean, size?: integer, view?: string }` | `strict` defaults to `true`. Executes `Formion-Pipe` transactionally with auto-rollback on error, strict invariant failure, or failing `assert`. Scalar variables and animation clips persist across calls (and roll back with `tx`); `_`-prefixed mesh vars stay local. Embeds `SPEC_PIPE` in the tool description. `out` exports or renders the listed paths in the same call (`.png` also returns inline). `scene: true` includes all named parts; `size` and `view` (`quad\|front\|back\|right\|left\|top\|iso\|wire\|section[:x\|y\|z]\|scale\|anim[:clip[:cam]]\|anim@<t>`) apply to fused previews. |
| `inspect` | `{ topic?: "deform" \| "curves" \| "uv" \| "normals" \| "remesh" \| "scene" \| "assert" \| "anim" \| "stdlib", part?: string, lint?: boolean }` | With no `topic`, `part`, or `lint`, returns compact scene state, invariants, tags, and animation clip summaries. `part` returns that part's compiled features. `lint: true` runs Layer A craftsmanship checks and the pairwise contact graph. With `topic`, returns the domain specification for that topic. |
| `tx` | `{ action: "checkpoint" \| "rollback" \| "undo" \| "reset", tag?: string }` | `tag` defaults to `"default"`. Mutates or restores O(1) `Arc<PolyMesh>` scene snapshots (including scalar variables, `Scene.unit`, and animation clips). |
| `export` | `{ path?: string, paths?: string[], part?: string, scene?: boolean, size?: integer, view?: string }` | Writes `.glb` (with glTF 2.0 `animations`), `.step`, `.3mf`, `.stl`, `.obj`, `.svg`, `.blend` (via local Blender bridge), or `.png` (`size` defaults to `512`). Provide `path` and/or a non-empty `paths` array; omitting both returns `ERR: missing 'path' or non-empty 'paths'`. Named `view` selects the PNG camera, diagnostic mode (`wire`, `section[:x\|y\|z]`, `scale`), or animation storyboard (`anim[:clip[:cam]]`, `anim@<t>`). When `scene: true`, exports or renders all named parts together. |

## JavaScript / TypeScript / Edge WASM API (`formion-core`)

Zero runtime dependencies and zero top-level `node:*` imports.

### Package entry points (`package.json` `exports`)

| Import / Condition | Target | Behavior |
| --- | --- | --- |
| `"formion-core"` (`workerd`) | `lib/workerd.mjs` | Zero-boilerplate Cloudflare Workers entry; statically imports `../wasm/formion.wasm`. |
| `"formion-core"` (`edge-light`, `fastly`, `browser`) or `"formion-core/edge"` | `lib/edge.mjs` | Pure Web-standard loader (zero `node:*` references); accepts `WebAssembly.Module`, `Response`, `Uint8Array`, or URL. |
| `"formion-core"` (`node`, `default`) | `lib/index.mjs` | Universal entry with lazy local-file loader for Node.js (`>=18`), Bun, and Deno. |
| `"formion-core/wasm"` / `"formion-core/formion.wasm"` | `wasm/formion.wasm` | Prebuilt `wasm32-unknown-unknown` module (`lib/wasm.d.ts` typed as `WebAssembly.Module`). |

### Top-level functions

| Function | Signature | Return type |
| --- | --- | --- |
| `loadFormion` | `loadFormion(wasmSource?: WasmSource, opts?: LoadFormionOptions)` | `Promise<FormionEngine>` |
| `evalPipe` | `evalPipe(code: string, opts?: EvalOptions)` | `Promise<FormionObservation>` |
| `exportMesh` | `exportMesh(code: string, format?: "glb" \| "step" \| "stp" \| "3mf" \| "stl" \| "obj" \| "svg" \| "png", opts?: ExportOptions)` | `Promise<Uint8Array>` |
| `renderPng` | `renderPng(code: string, size?: number, opts?: ExportOptions)` | `Promise<Uint8Array>` |
| `drawSvg` | `drawSvg(code: string, opts?: ExportOptions)` | `Promise<string>` |
| `getSpec` | `getSpec(opts?: SpecOptions)` | `Promise<string>` |
| `getSpecTopic` | `getSpecTopic(topic: string, opts?: TopicOptions)` | `Promise<string>` |

### Exported TypeScript types (`lib/index.d.ts`)

- `WasmSource`: `WebAssembly.Module | WebAssembly.Instance | FormionEngine | ArrayBuffer | ArrayBufferView | Response | URL | string` (or a `Promise` resolving to any of those).
- `LoadFormionOptions`: `{ fresh?: boolean }` (`fresh: true` creates a new `WebAssembly.Instance` instead of reusing the cached engine).
- `SessionEvalOptions`: `{ dialect?: FormionDialect; strict?: boolean; unit?: FormionUnit | string }` (`strict` defaults to `true`, `dialect` defaults to `"pipe"`).
- `EvalOptions extends SessionEvalOptions`: adds `{ wasm?: WasmSource }`.
- `ExportOptions extends EvalOptions`: adds `{ part?: string; scene?: boolean; size?: number; view?: FormionRenderView | string; time?: number; clip?: string }`.
- `EngineSpecOptions`: `{ dialect?: FormionDialect; gbnf?: boolean }`; `SpecOptions extends EngineSpecOptions` adds `{ wasm?: WasmSource }`.
- `TopicOptions`: `{ wasm?: WasmSource }`.
- `FormionObservation`: `{ ok: boolean; elapsed_ms: number; parts: Record<string, FormionInvariants>; diff: string; warnings: string[]; text: string }`.
- `FormionInvariants`: `{ verts, edges, faces, tris, watertight, non_manifold_edges, non_manifold_verts, boundary_edges, euler, genus, consistent_winding, degenerate_faces, nan_verts, components, signed_volume, volume, surface_area, bbox_min, bbox_max, size, tags }`.

### `FormionEngine`, `FormionSession`, and isolate trap recovery

- `engine.spec(opts?: EngineSpecOptions): string`: returns the compiled language specification or GBNF grammar.
- `engine.specTopic(topic: string): string`: returns the domain specification for `"deform"`, `"curves"`, `"uv"` / `"normals"`, `"remesh"`, `"scene"`, `"assert"`, `"anim"`, or `"stdlib"`.
- `engine.createSession(): FormionSession`: allocates a stateful WASM scene session.
- `session.setUnit(unit: FormionUnit | string): string`: sets the session model unit (`m|cm|mm|um|in|ft`).
- `session.insertAsset(name: string, bytes: Uint8Array): string`: attaches an in-memory `.glb`/`.obj`/`.stl` asset for `load(name)` in WASM.
- `session.eval(code: string, opts?: SessionEvalOptions): FormionObservation`: evaluates code against the persistent scene.
- `session.poseAt(time: number, clip?: string): string`: evaluates the named (or first) animation clip at timestamp `time` in place on the session's parts.
- `session.inspect(): FormionObservation`: returns the current scene observation without mutating state.
- `session.inspectPart(part: string): string`: returns a single named part's invariants, tags, and sync status.
- `session.syncStatus(): FormionSyncStatus`: returns revision, render/export staleness, part count, and consumed helpers.
- `session.lint(opts?: { includeRawBox?: boolean }): FormionLintReport`: runs deterministic Layer A craftsmanship lint and pairwise contact graph.
- `session.tx(action: "checkpoint" | "rollback" | "undo" | "reset", tag?: string): string`: manages O(1) scene snapshots.
- `session.exportBytes(format, opts?: { part?: string; size?: number; view?: FormionRenderView | string }): Uint8Array`: exports a single part or visual render.
- `session.exportSceneBytes(format?: FormionExportFormat): Uint8Array`: exports all named parts (`.glb` default; also `.obj`, `.stl`, `.3mf`, `.step`, `.svg`, `.png`).
- `session.exportScenePngBytes(size?: number, view?: FormionView | string): Uint8Array`: renders a studio PNG preview of all named parts combined.
- `session.exportViewPngBytes(opts?): Uint8Array`: renders a named camera view PNG for a part or full scene (supports `markRendered: false` for deferred freshness tracking).
- `session.canMarkRendered(): boolean` / `session.markRendered(): void`: checks support and marks the current revision rendered after writing a PNG.
- `session.exportSceneSvg(): string`: renders a dimensioned 3-view SVG blueprint of all named parts combined.
- `session.invariants(part?: string): FormionInvariants`: returns structured invariants for the specified or last-modified part.
- `session.features(part?: string): FormionFeaturesResult`: compiles cached geometric facts (planes, bores/bosses, symmetry, wall thickness).
- `session.free(): void`: releases the WASM-allocated session handle.
- **Trap recovery:** If any WASM call throws `WebAssembly.RuntimeError` (e.g. out-of-memory), `FormionEngine` automatically evicts itself from internal caches so subsequent calls instantiate a clean `WebAssembly.Instance`.

## `formion-server` HTTP/1.1 API (opt-in crate)

Binary built with `cargo build --profile static-release -p formion-server` (excluded from `default-members`).

### Configuration

| CLI flag | Environment variable | Default | Constraints |
| --- | --- | --- | --- |
| `--bind`, `-b` | `FORMION_BIND` | `127.0.0.1:8080` (`Dockerfile` sets `0.0.0.0:8080`) | TCP `host:port` bind address. |
| `--workers`, `-w` | `FORMION_WORKERS` | `available_parallelism().clamp(1, 8)` | Clamped to `1..=64`. |

### Routes

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /health` | None | `200 OK` JSON: `{"status":"ok","version":"0.4.6","workers":N}` |
| `GET /spec` | Optional query `gbnf=1`, `dialect=compact`, or `topic=<name>` | `200 OK` `text/plain; charset=utf-8` |
| `POST /v1/eval` | JSON `{ code, strict?, dialect?, format?, scene?, view?, time?, clip?, size?, part?, unit?, assets? }` | `format="json"` (default) returns JSON (`ok`, `elapsed_ms`, `text`, `parts`, `diff`, `warnings`); `format="text"` returns `text/plain`; `glb` (with glTF 2.0 `animations` when `scene: true`), `obj`, `stl`, `3mf`, `step`/`stp`, `png` (supports `view`: `quad\|front\|back\|right\|left\|top\|iso\|wire\|section[:x\|y\|z]\|scale\|anim[:clip[:cam]]\|anim@<t>`, `size` clamped `128..=2048`), `svg` return binary + `X-Formion-*` headers. Optional `time` (for binary/render formats) evaluates a static posed frame; `clip` selects the clip for `time` or `format="png"` + `view="anim"`; `scene: true` cannot be combined with `part`. |
| `POST /v1/process` | JSON `{ asset_base64, input_format?, output_format?, view?, size?, yup?, scale?, center_z0?, decimate?, target_faces?, unit? }` | `scale` accepts a uniform number or `[sx, sy, sz]`; `target_faces` works with or without `decimate`; `png` output supports `view` (`quad\|front\|...\|wire\|section\|scale`) with `size` clamped `128..=2048`. Returns binary mesh/render (`output_format` defaults to `"glb"`) + `X-Formion-*` headers. |

### Binary response headers

- `X-Formion-Exec-Ms`: execution duration in milliseconds.
- `X-Formion-Watertight`: `true` or `false`.
- `X-Formion-NonManifold`: integer count of non-manifold edges.
- `X-Formion-Verts`: integer vertex count.
- `X-Formion-Faces`: integer face count.

### Hardcoded limits and error status codes

| Limit / guard | Value in `crates/formion-server/src/main.rs` | HTTP status on violation |
| --- | --- | --- |
| Host filesystem access | `scene.allow_fs_import = false` (assets via base64 only) | `422 Unprocessable Entity` |
| Max statements per request | `scene.max_statements = 1_024` | `422 Unprocessable Entity` |
| Max request body size | `MAX_BODY_BYTES = 16 MiB` (`16 * 1024 * 1024`) | `413 Payload Too Large` |
| Max header line / header count | `16 KiB` per line, `128` lines, `64` unique headers | `431 Request Header Fields Too Large` |
| Chunked request bodies | Rejected (`Content-Length` required) | `501 Not Implemented` |
| Worker queue capacity | `workers * 8` bounded `sync_channel` | `503 Service Unavailable` |
| Socket read/write timeouts | `15` seconds each | Connection closed |
| Worker panic recovery | `std::panic::catch_unwind` | `500 Internal Server Error` |
