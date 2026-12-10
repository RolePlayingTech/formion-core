# How to connect AI agents (MCP, CLI, GBNF, and Sandboxes)

Use this guide to connect an AI coding agent, cloud VM, or local LLM to Formion over MCP, shell CLI, grammar-constrained decoding, or an air-gapped sandbox zip.

## Option A: Connect via MCP (recommended for interactive agents)

Formion exposes a stdio JSON-RPC 2.0 MCP server (`protocolVersion: "2024-11-05"`) with four tools (`eval`, `inspect`, `tx`, `export`) totaling `721` `o200k` tokens.

### Zero-install setup with npm (`formion-mcp`)

Add the following entry to your MCP client configuration (`.mcp.json` for Claude Code, `.cursor/mcp.json` for Cursor, Antigravity `mcp_config.json`, or Codex MCP config):

```json
{
  "mcpServers": {
    "formion-core": {
      "command": "npx",
      "args": ["-y", "-p", "formion-core", "formion-mcp"]
    }
  }
}
```

### Native Rust binary setup (`formion-mcp`)

If you built the native workspace (`cargo build --release`), point the client at `target/release/formion-mcp` for lower startup latency (both native `formion-mcp` and npm `formion-mcp` support `.blend` export whenever Blender is installed locally):

```json
{
  "mcpServers": {
    "formion-core": {
      "command": "/absolute/path/to/formion-core/target/release/formion-mcp"
    }
  }
}
```

### Verify the MCP server over stdio

Send an `initialize` and `tools/list` request to confirm the server responds with all four tools:

```bash
printf '%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  | npx -y -p formion-core formion-mcp
```

Expected result: two JSON-RPC response lines where `id: 2` lists `eval`, `inspect`, `tx`, and `export`.

## Token-efficient agent sessions (batching, checkpoints, and progressive topic specs)

1. **Batch complete parts or assemblies into 1–2 `eval` calls** with `{"code": "...", "strict": true}`. Scalar variables persist across MCP `eval` calls (and roll back with `tx`), `def name(p1, p2=default) = expr` and `[expr for i in range(n)]` avoid repetitive code, `_`-prefixed mesh variables (`_tmp = ...`) stay local without polluting `scene.parts`, and `del("name")` removes obsolete parts. If any statement fails or violates watertightness (`WT!=ok`, `NM>0`, `NaN`, or degenerate volume), Formion automatically rolls back both geometry and scalars.
2. **Use checkpoints selectively.** Because `eval` already auto-rolls back on error, only call `tx` with `{"action": "checkpoint", "tag": "base"}` before genuinely exploratory edits you may want to discard even if they succeed. Revert with `{"action": "rollback", "tag": "base"}` or step back one evaluation with `{"action": "undo"}`.
3. **Load specialized operators on demand** without bloating the base system prompt by calling `inspect` with a `topic` argument:
   - `{"topic": "deform"}`: `solidify`, `deform("bend"|"twist"|"taper"|"curve"|"lattice")`.
   - `{"topic": "curves"}`: `bezier`, `nurbs`, `extrude2d(..., holes=...)`, `sweep`.
   - `{"topic": "uv"}` (alias `"normals"`): `smooth`, `flat`, `unwrap`, `decimate`.
   - `{"topic": "remesh"}`: `remesh`, `bisect`, `load`.
   - `{"topic": "scene"}`: multi-part scene export & rendering (`export(..., scene: true)` for `.glb`, `.blend`, `.png`, and `.svg`), `_tmp` locals, and `del("name")`.
4. **Preview once and export:** Call `export` with `{"path": "preview.png", "scene": true, "size": 512}` (or `{"path": "blueprint.svg", "scene": true}`) to visually verify all named scene parts together with their materials — no dummy boolean-merged assembly needed — then export the final asset (`{"path": "model.glb"}`, `{"path": "model.blend"}`, or `{"path": "scene.glb", "scene": true}`).

## Option B: Drive Formion from a shell-capable agent or VM (`boat.dev`, E2B, Modal)

Agents with terminal access (Claude Code, Codex, `boat.dev`, E2B, Modal, Daytona) can use the drop-in [`SKILL.md`](../../SKILL.md) file directly with no MCP configuration:

1. Copy [`SKILL.md`](../../SKILL.md) into your agent's skill directory (or keep it at the repository root).
2. Instruct the agent to fetch the compiled language reference once with `npx formion-core spec` (or `formion spec` natively) and run every script through `eval --strict`.
3. Inspect the exit code in automation: `0` means valid geometry, `3` means strict invariant failure (`WT!=ok` or `NM>0`).

## Option C: Air-gapped / no-network sandboxes (ChatGPT VM & Custom GPTs)

In offline containers without outbound internet (such as ChatGPT Code Interpreter), upload `formion-sandbox-linux-x86_64.zip` from GitHub Releases (contains static `musl` `formion`, zero-dep [`sandbox/formion.py`](../../sandbox/formion.py), and `SKILL.md`):

```python
import sys, zipfile
zipfile.ZipFile("/mnt/data/formion-sandbox-linux-x86_64.zip").extractall("/tmp/formion_kit")
sys.path.insert(0, "/tmp/formion_kit")
import formion

print(formion.eval_pipe(
    "flange = box(4, 2, 0.4) | cut(cyl(0.5, 1))",
    out="/mnt/data/flange.glb",
    render="/mnt/data/flange.png",
))
```

`sandbox/formion.py` automatically copies the binary out of `noexec` mounts (such as `/mnt/data`) to `/tmp/formion` with `chmod 0755`.

## Option D: Constrain local LLMs with the GBNF grammar

For `llama.cpp`, `vLLM`, or `XGrammar`, export the embedded `Formion-Pipe` grammar directly from the CLI:

```bash
npx formion-core spec --gbnf > formion_pipe.gbnf
```

Pass `formion_pipe.gbnf` to your local sampler (for example `--grammar-file formion_pipe.gbnf` in `llama-cli` / `llama-server`) so the model emits syntactically valid `Formion-Pipe` statements on every generation.

## Related references

- [Reference: MCP, JS/TS, and HTTP APIs](../reference/apis.md)
- [Reference: Language, units, and formats](../reference/language-and-formats.md)
