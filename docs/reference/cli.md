# CLI reference (native `formion` and npm `formion-core`)

Formion Core ships two command-line executables backed by the same `formion-lang` and `formion-core` crates (`v0.4.6`):

- `formion`: native Rust binary compiled from `crates/formion-cli/src/main.rs`.
- `formion-core` (bins `formion-core`, `formion`, and `formion-mcp` inside the `formion-core` npm package): Node.js (`>=18.0.0`) WebAssembly wrapper at `bin/formion.mjs` and `bin/formion-mcp.mjs`.

## Subcommands

| Subcommand | Native `formion` | WASM `formion-core` | Description |
| --- | --- | --- | --- |
| `eval` | Yes | Yes | Evaluate a script from a file path or stdin (`-` or omitted), print observation, and optionally export mesh, PNG, or SVG. |
| `lint` | Yes | Yes | Evaluate a script and run deterministic Layer A craftsmanship lint + pairwise assembly contact graph. |
| `render` | Yes | Yes | Evaluate a script and render a software PNG preview (`--out preview.png` required; pass `--scene` for all parts). |
| `draw` | Yes | Yes | Evaluate a script and generate a 3-view orthographic SVG blueprint (`--out blueprint.svg` required; pass `--scene` for all parts). |
| `inspect` | Yes | No | Inspect an existing `.glb`, `.obj`, or `.stl` mesh file and print invariants and extracted geometric features. |
| `spec` | Yes | Yes | Print the compiled `Formion-Pipe` or `Formion-DSL` specification, a progressive `--topic` spec, or the `--gbnf` grammar. |
| `doctor` | Yes | Yes | Offline self-check validating strict CSG, spatial `assert`, procedural `anim`, `anim_clear`, glTF 2.0 animation export, PNG rendering, and optional Blender bridge detection (`--json` supported). |
| `mcp` | Separate binary (`formion-mcp`) | Yes (`formion-core mcp` / `formion-mcp`) | Start the stdio JSON-RPC 2.0 MCP server. |
| `version` / `--version` / `-V` | Yes | Yes | Print the CLI version string (`formion 0.4.6`). |
| `help` / `--help` / `-h` | Yes | Yes | Print usage summary. |

## `eval` options

| Flag | Default | Native `formion` | WASM `formion-core` | Behavior |
| --- | --- | --- | --- | --- |
| `--dialect`, `-d <pipe\|compact>` | `pipe` | Yes | Yes | Select `Formion-Pipe` (`pipe`) or `Formion-DSL` (`compact`). |
| `--unit`, `-u <m\|cm\|mm\|um\|in\|ft>` | `m` | Yes | Yes | Set initial scene model unit before evaluating script. |
| `--strict` | Enabled | Yes | Yes | Enforce watertightness, zero non-manifold edges, finite vertices, and non-degenerate volume. |
| `--no-strict` | Disabled | Yes | Yes | Disable strict invariant rejection and exit code `3`. |
| `--critique` | Disabled | Yes | Yes | Append deterministic craftsmanship lint & assembly contact diagnostics. |
| `--json` | Disabled | Yes | Yes | Print full `Observation` JSON to stdout instead of compact text. |
| `--pivot <origin\|center\|base>` | `origin` | Yes | Yes | Default glTF node origin for every part (`.glb`/`.blend`): geometry is written relative to the pivot and the node is translated to it, so world placement is unchanged. `base` is the bottom centre engines expect. A script `pivot(...)` statement or `part \| pivot(...)` overrides it. A scene that uses pivots is exported without mesh deduplication. |
| `--smooth <deg>` | `35` | Yes | Yes | Auto-smooth angle for parts that never call `smooth()` / `flat()` (`0` = flat). A script `smooth(...)` / `flat()` statement overrides it. |
| `--scene` | Disabled | Yes | Yes | Export/render/draw ALL named parts together (`.glb`/`.blend` nodes, multi-object `.obj`/`.3mf`, multi-solid `.step`, combined `.stl`, and full-scene `.png`/`.svg`). Without `--scene`, only the last-modified part exports (a stderr `NOTE:` warns when `parts > 1`). |
| `--out`, `-o <path>` | None | Yes | Yes | Export mesh (`.glb` with glTF 2.0 `animations`, `.obj`, `.stl`, `.3mf`, `.step`, `.blend` via Blender bridge). |
| `--time <sec>` | None | Yes | Yes | Evaluate an animation clip at timestamp `<sec>` and bake the posed assembly into static mesh/blueprint exports. |
| `--clip <name>` | First clip | Yes | Yes | Select animation clip name for `--time` evaluation. |
| `--render <path.png>` | None | Yes | Yes | Render PNG preview alongside `eval`. |
| `--view <view>` | `quad` | Yes | Yes | Camera/diagnostic/storyboard view for `--render` / `render`: `quad`, `front`, `back`, `right`, `left`, `top`, `iso`, `wire`, `section`, `section:x\|y\|z`, `scale`, `anim`, `anim:<clip>[:<cam>]`, `anim@<t>`. |
| `--size <px>` | `512` | Yes | Yes | Output PNG dimension in pixels (`quad` renders 4-view preview at `size`). |
| `--draw <path.svg>` | None | Yes | Yes | Emit 3-view orthographic SVG engineering drawing. |
| `[file\|-]` | stdin | Yes | Yes | Script file path; reads stdin when omitted or `-`. |

## `render`, `draw`, and `spec` options

### `render`

- Native: `formion render [--dialect pipe|compact] [--unit m|cm|mm|um|in|ft] [--scene] [--view VIEW] [--size 512] --out preview.png [file|-]`
- Native explicit camera: `formion render --camera frame.json --out preview.png scene.formion`.
  One file describes one frame, e.g.
  `{"eye":[3,-4,2],"target":[0,0,0],"up":[0,0,1],"width":800,"height":600,"ortho_height":4}`.
  Vectors use Formion scene units and axes (Z up). Supply exactly one vertical projection
  parameter: `ortho_height` in scene units or `fov_y_degrees` between 0 and 180.
  Each image dimension accepts 1 through 2048 pixels. The near plane is 0.0001 times
  the eye-to-target distance. These frames can be stored in a list for a camera path.
- WASM: `formion-core render [--dialect pipe|compact] [--unit m|cm|mm|um|in|ft] [--scene] [--view VIEW] [--size 512] --out preview.png [file|-]`

### `draw`

- Native: `formion draw [--dialect pipe|compact] [--unit m|cm|mm|um|in|ft] [--scene] --out blueprint.svg [file|-]`
- WASM: `formion-core draw [--dialect pipe|compact] [--unit m|cm|mm|um|in|ft] [--scene] --out blueprint.svg [file|-]`

### `spec`

- Both CLIs: `spec [--dialect pipe|compact] [--topic <deform|curves|uv|normals|remesh|scene|assert|anim|stdlib>] [--gbnf]` (also accepts topic as a positional argument, e.g. `formion spec anim`).

### `doctor`

- Both CLIs: `doctor [--json]` — runs an offline end-to-end self-check (strict CSG boolean, spatial `assert`, procedural `anim` + `anim_clear`, glTF 2.0 animation export, diagnostic/storyboard PNG rendering, and optional Blender binary probe) and exits `0` on pass.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Evaluation and all requested exports/renders succeeded. |
| `1` | Script syntax/evaluation error, export error, or file I/O error. |
| `2` | Invalid CLI argument, missing required flag value, or unknown subcommand. |
| `3` | Strict manifold/invariant check failed (`--strict` auto-rollback or `obs.ok == false`, e.g. `WT!=ok`, `NM>0`, self-intersection). |

## Environment variables

| Variable | Surface | Default | Effect |
| --- | --- | --- | --- |
| `BLENDER_BIN` | Native `formion`/`formion-mcp` and Node `formion-core`/`formion-mcp` | `blender` on `PATH` (or macOS `/Applications/Blender.app/Contents/MacOS/Blender`) | Path to local Blender binary invoked when exporting `.blend`. |
| `FORMION_MCP_ROOT` | Native `formion-mcp`, `formion-print --mcp`, `formion-cad --mcp`, Node `formion-mcp` | Unset (unrestricted) | `PATH`-separated list of allowed root folders for MCP file I/O (fails closed with exit `2` on invalid values). |
| `FORMION_MCP_LOG` | Native `formion-mcp` and Node `formion-mcp` | Unset | Optional JSONL session journal output path. |
| `FORMION_BIN` | `sandbox/formion.py` | Auto-discovered | Explicit path to static `formion` binary in air-gapped Python sandboxes. |

## Native vs WASM parity matrix

| Capability | Native `formion` | WASM `formion-core` | Notes |
| --- | --- | --- | --- |
| `Formion-Pipe` and `Formion-DSL` evaluation | Yes | Yes | Identical `formion-lang` and `formion-core` code. |
| In-script `units("mm")` declaration | Yes | Yes | Portable across every runtime surface. |
| CLI `--unit` / `-u` flag | Yes | Yes | Sets initial unit before evaluating the script. |
| CLI `--view` PNG views | Yes | Yes | Both CLIs support `quad`, `front`, `back`, `right`, `left`, `top`, `iso`, `wire`, `section[:x\|y\|z]`, `scale`, `anim[:clip[:cam]]`, `anim@<t>`. |
| CLI `--time` / `--clip` pose export | Yes | Yes | Evaluates animation clip at timestamp `<sec>` into static mesh/blueprint exports. |
| Offline `doctor [--json]` self-check | Yes | Yes | End-to-end CSG, assertion, animation, glTF 2.0, and PNG self-check. |
| `.glb`, `.step`, `.3mf`, `.stl`, `.obj`, `.png`, `.svg` | Yes | Yes | Identical exporters (including glTF 2.0 `animations`) and software rasterizer. |
| `.blend` stock-Blender bridge export | Yes | Yes (Node CLI/MCP) | Uses local Blender (`BLENDER_BIN` or `blender` on `PATH`). |
| Built-in `mcp` subcommand | Separate binary (`formion-mcp`) | Yes (`formion mcp`) | Native builds separate `formion` and `formion-mcp` binaries. |
