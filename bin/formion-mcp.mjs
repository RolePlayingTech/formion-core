#!/usr/bin/env node
/**
 * formion-mcp — Compact stdio JSON-RPC 2.0 MCP server (4 tools, ~1,000 o200k tokens).
 * Powered by Formion's bundled pure-Rust WebAssembly engine (zero external dependencies).
 * Full parity with native `formion-mcp`: fused `eval(out=[...])`, batched `export(paths=[...])`,
 * named `view`, single-part `inspect(part=...)`, staleness tracking, and `--log`/`FORMION_MCP_LOG`.
 */

import { lstatSync, readFileSync, readlinkSync, realpathSync, statSync } from "node:fs";
import { appendFile, mkdir, open, stat, writeFile } from "node:fs/promises";
import { delimiter, dirname, extname, isAbsolute, join, parse, sep } from "node:path";
import { performance } from "node:perf_hooks";
import { loadFormion } from "../lib/index.mjs";
import { writeBlendFromGlbBytes } from "./blend-bridge.mjs";

const VERSION = JSON.parse(
  readFileSync(new URL("../package.json", import.meta.url), "utf-8")
).version;

function buildToolsSchema(specPipe) {
  return [
    {
      name: "eval",
      description: `Run Formion-Pipe (strict=true default auto-rolls back; auto-lints; out[] exports + inline PNG).\n${specPipe}`,
      inputSchema: {
        type: "object",
        properties: {
          code: { type: "string" },
          strict: { type: "boolean" },
          out: {
            type: "array",
            items: { type: "string" },
            description: "Export/render paths (.png returns inline).",
          },
          part: { type: "string" },
          scene: { type: "boolean", description: "All parts." },
          size: { type: "integer" },
          view: {
            type: "string",
            description: "quad|front|back|right|left|top|iso|wire|section|scale|anim[:clip][@t]",
          },
        },
        required: ["code"],
      },
    },
    {
      name: "inspect",
      description: "Scene invariants, single-part features, full lint/contacts, or topic spec.",
      inputSchema: {
        type: "object",
        properties: {
          topic: {
            type: "string",
            enum: ["deform", "curves", "uv", "normals", "remesh", "scene", "assert", "anim", "stdlib"],
            description: "Spec topic.",
          },
          part: { type: "string" },
          lint: { type: "boolean" },
        },
      },
    },
    {
      name: "tx",
      description: "CoW snapshot (eval strict=true already auto-rolls back errors).",
      inputSchema: {
        type: "object",
        properties: {
          action: { type: "string", enum: ["checkpoint", "rollback", "undo", "reset"] },
          tag: { type: "string" },
        },
        required: ["action"],
      },
    },
    {
      name: "export",
      description: "Export .glb/.step/.3mf/.stl/.obj/.svg/.blend/.png (PNGs return inline).",
      inputSchema: {
        type: "object",
        properties: {
          path: { type: "string" },
          paths: { type: "array", items: { type: "string" } },
          part: { type: "string" },
          scene: { type: "boolean", description: "All parts." },
          size: { type: "integer", description: "PNG px." },
          view: { type: "string", description: "quad|front|back|right|left|top|iso|wire|section|scale|anim[:clip][@t]" },
        },
      },
    },
  ];
}

function validateCliArgs(argv) {
  let i = argv[0] === "mcp" ? 1 : 0;
  while (i < argv.length) {
    const a = argv[i];
    if (a === "--root") {
      if (i + 1 >= argv.length) throw new Error("--root needs a folder");
      i += 2;
    } else if (a.startsWith("--root=")) {
      i += 1;
    } else if (a === "--log") {
      if (i + 1 >= argv.length || !argv[i + 1].trim()) throw new Error("--log needs a file path");
      i += 2;
    } else if (a.startsWith("--log=")) {
      if (!a.slice("--log=".length).trim()) throw new Error("--log needs a file path");
      i += 1;
    } else {
      throw new Error(`formion-mcp only accepts --root DIR and --log FILE (got '${a}')`);
    }
  }
}

function parseRoots(argv, envRoot) {
  const raw = [];
  for (let i = argv[0] === "mcp" ? 1 : 0; i < argv.length; i++) {
    if (argv[i] === "--root") {
      if (i + 1 >= argv.length) {
        throw new Error("--root needs a folder");
      }
      raw.push(argv[++i]);
    } else if (argv[i].startsWith("--root=")) {
      raw.push(argv[i].slice("--root=".length));
    }
  }
  if (typeof envRoot === "string" && envRoot.length > 0) {
    raw.push(...envRoot.split(delimiter));
  }
  const dirs = [];
  for (const entry of raw) {
    const dir = entry.trim();
    if (!dir) {
      throw new Error("--root '' is not a folder");
    }
    let isDir = false;
    try {
      isDir = statSync(dir).isDirectory();
    } catch {
      isDir = false;
    }
    if (!isDir) {
      throw new Error(`--root '${dir}' is not a folder`);
    }
    const resolved = realPath(dir);
    if (resolved === null) {
      throw new Error(`--root '${dir}' cannot be resolved`);
    }
    dirs.push(resolved);
  }
  validateCliArgs(argv);
  return { limited: dirs.length > 0, dirs };
}

/** Most symlinks followed while resolving one path, as Linux's own limit. */
const MAX_LINK_HOPS = 40;

/**
 * Where `p` really points: symlinks (dangling ones too) resolved on the nearest existing
 * ancestor, then the missing tail appended. Returns null for a symlink loop, an unreadable
 * link, or a ".." after a missing folder: collapsing that on paper would skip any symlink
 * before it, so the caller refuses it rather than guess. Uses realpath(3), not Node's
 * JS realpath, which collapses ".." before looking at the disk.
 *
 * A path is checked, then opened again by name, so a symlink swapped inside a root between
 * the two can escape. Exploiting that needs a second writer inside the root.
 */
function splitPathParts(p) {
  const top = parse(p).root;
  const parts = p
    .slice(top.length)
    .split(sep === "\\" ? /[\\/]/ : "/")
    .filter((s) => s !== "" && s !== ".");
  return { top, parts };
}

function isWindowsNtNamespace(p) {
  return sep === "\\" && /^[\\/]\?\?[\\/]/.test(p);
}

function isUnsafeWindowsComponent(comp) {
  return sep === "\\" && (/[. ]$/.test(comp) || comp.includes(":"));
}

function realPath(p) {
  if (!p) return null;
  if (isWindowsNtNamespace(p)) return null;
  // A drive-relative path ("D:foo" on Windows) is relative to that drive's own folder, not ours.
  if (!isAbsolute(p) && parse(p).root !== "") return null;
  const abs = isAbsolute(p) ? p : process.cwd() + sep + p;
  const { top, parts } = splitPathParts(abs);
  if (!top) return null;
  let cur;
  try {
    cur = realpathSync.native(top);
  } catch {
    return null;
  }
  const queue = [...parts];
  let missing = false;
  let hops = 0;

  while (queue.length > 0) {
    const comp = queue.shift();
    if (comp === "..") {
      if (missing) return null;
      try {
        if (!statSync(cur).isDirectory()) return null;
      } catch {
        return null;
      }
      cur = dirname(cur);
      continue;
    }
    if (isUnsafeWindowsComponent(comp)) return null;
    if (missing) {
      cur = join(cur, comp);
      continue;
    }
    const cand = join(cur, comp);
    let isLink = false;
    try {
      isLink = lstatSync(cand).isSymbolicLink();
    } catch {
      // Does not exist yet (or unreadable).
    }
    if (isLink) {
      if (++hops > MAX_LINK_HOPS) return null;
      let target;
      try {
        target = readlinkSync(cand);
      } catch {
        return null;
      }
      if (isWindowsNtNamespace(target)) return null;
      if (!isAbsolute(target) && parse(target).root !== "") return null;
      const noDrive = sep === "\\" && /^[\\/](?![\\/])/.test(target);
      const { top: tTop, parts: tParts } = splitPathParts(target);
      if (isAbsolute(target)) {
        const base = noDrive ? parse(cur).root : tTop;
        try {
          cur = realpathSync.native(base);
        } catch {
          return null;
        }
      }
      queue.unshift(...tParts);
      continue;
    }
    try {
      cur = realpathSync.native(cand);
      continue;
    } catch {
      // Does not exist yet (or inaccessible).
    }
    try {
      lstatSync(cand);
      // Exists on disk yet realpath failed -> fail closed.
      return null;
    } catch (err) {
      if (err && err.code === "ENOENT") {
        cur = cand;
        missing = true;
      } else {
        // Non-ENOENT (EACCES, ENOTDIR, etc.) -> fail closed.
        return null;
      }
    }
  }
  return cur;
}

// Opt-in file-access roots (`--root DIR`, repeatable, or `FORMION_MCP_ROOT=DIR[:DIR]`).
// Empty = unrestricted (previous behaviour). Fail closed (exit 2) on blank, bare, or invalid roots,
// matching native `formion-mcp`.
let ROOTS;
try {
  ROOTS = parseRoots(process.argv.slice(2), process.env.FORMION_MCP_ROOT);
} catch (err) {
  process.stderr.write(`ERR: ${err instanceof Error ? err.message : String(err)}\n`);
  process.exit(2);
}

const IS_WINDOWS = process.platform === "win32";

function assertInsideRoots(p, what) {
  if (!ROOTS.limited) return;
  const real = realPath(p);
  if (real !== null) {
    const realCmp = IS_WINDOWS ? real.toLowerCase() : real;
    const allowed = ROOTS.dirs.some((root) => {
      const rootCmp = IS_WINDOWS ? root.toLowerCase() : root;
      const prefix = rootCmp.endsWith(sep) ? rootCmp : rootCmp + sep;
      return realCmp === rootCmp || realCmp.startsWith(prefix);
    });
    if (allowed) return;
  }
  if (ROOTS.dirs.length === 0) throw new Error(`${what} '${p}' refused: no --root folder could be resolved`);
  throw new Error(`${what} '${p}' is outside the allowed --root folder(s): ${ROOTS.dirs.join(", ")}`);
}

function parseLogPath(argv, envLog) {
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--log" && i + 1 < argv.length) {
      const val = argv[i + 1].trim();
      if (val) return val;
    } else if (argv[i].startsWith("--log=")) {
      const val = argv[i].slice("--log=".length).trim();
      if (val) return val;
    }
  }
  const envVal = typeof envLog === "string" ? envLog.trim() : "";
  return envVal || null;
}

const MAX_EXPORT_PATHS = 32;

function collectEvalOutPaths(args) {
  if (args?.out == null) return [];
  if (typeof args.out === "string") {
    const s = args.out.trim();
    if (!s) throw new Error("'out' path must be non-empty");
    return [s];
  }
  if (!Array.isArray(args.out)) {
    throw new Error("'out' must be a path string or array of path strings");
  }
  const out = [];
  for (const item of args.out) {
    if (typeof item !== "string" || !item.trim()) {
      throw new Error("every entry in 'out' must be a non-empty string");
    }
    const s = item.trim();
    if (!out.includes(s)) {
      if (out.length >= MAX_EXPORT_PATHS) {
        throw new Error(`'out' exceeds maximum of ${MAX_EXPORT_PATHS} paths per call`);
      }
      out.push(s);
    }
  }
  return out;
}

function collectExportPaths(args) {
  const out = [];
  if (args?.path !== undefined) {
    if (typeof args.path !== "string" || !args.path.trim()) {
      throw new Error("'path' must be a non-empty string");
    }
    out.push(args.path.trim());
  }
  if (args?.paths !== undefined) {
    if (!Array.isArray(args.paths)) {
      throw new Error("'paths' must be an array of non-empty strings");
    }
    for (const item of args.paths) {
      if (typeof item !== "string" || !item.trim()) {
        throw new Error("every entry in 'paths' must be a non-empty string");
      }
      const s = item.trim();
      if (!out.includes(s)) {
        if (out.length >= MAX_EXPORT_PATHS) {
          throw new Error(`'paths' exceeds maximum of ${MAX_EXPORT_PATHS} paths per call`);
        }
        out.push(s);
      }
    }
  }
  if (out.length === 0) {
    throw new Error("missing 'path' or non-empty 'paths'");
  }
  return out;
}

function pngDimensions(bytes, fallback) {
  if (
    bytes instanceof Uint8Array &&
    bytes.length >= 24 &&
    bytes[0] === 0x89 &&
    bytes[1] === 0x50 &&
    bytes[2] === 0x4e &&
    bytes[3] === 0x47 &&
    bytes[12] === 0x49 &&
    bytes[13] === 0x48 &&
    bytes[14] === 0x44 &&
    bytes[15] === 0x52
  ) {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    return [view.getUint32(16, false), view.getUint32(20, false)];
  }
  return [fallback, fallback];
}

async function exportSinglePath(session, p, { part, isScene, size, view }) {
  const parent = dirname(p);
  if (parent && parent !== ".") {
    await mkdir(parent, { recursive: true });
  }
  const ext = extname(p).replace(/^\./, "").toLowerCase();
  if (isScene) {
    const partsCount = Object.keys(session.inspect().parts ?? {}).length;
    if (ext === "png") {
      const t0 = performance.now();
      const deferMark = typeof session.canMarkRendered === "function" && session.canMarkRendered();
      const bytes = session.exportViewPngBytes({ size, view, scene: true, markRendered: !deferMark });
      await writeFile(p, bytes);
      if (deferMark) session.markRendered();
      const [w, h] = pngDimensions(bytes, size);
      const ms = performance.now() - t0;
      return [
        `OK rendered ${w}x${h} scene ${view} preview '${p}' (parts=${partsCount}) [${ms.toFixed(2)}ms]`,
        bytes,
      ];
    }
    if (ext === "svg") {
      const t0 = performance.now();
      const svg = session.exportSceneSvg();
      await writeFile(p, svg, "utf-8");
      const ms = performance.now() - t0;
      return [
        `OK drew scene engineering blueprint '${p}' (parts=${partsCount}) [${ms.toFixed(2)}ms]`,
        null,
      ];
    }
    if (ext === "blend") {
      await writeBlendFromGlbBytes(session.exportSceneBytes("glb"), p);
      const byteLen = (await stat(p)).size;
      return [`OK exported multi-node scene '${p}' (${byteLen} bytes, parts=${partsCount})`, null];
    }
    const bytes = session.exportSceneBytes(ext);
    await writeFile(p, bytes);
    return [`OK exported multi-node scene '${p}' (${bytes.length} bytes, parts=${partsCount})`, null];
  }

  const t0 = performance.now();
  if (ext === "png") {
    const deferMark = typeof session.canMarkRendered === "function" && session.canMarkRendered();
    const bytes = session.exportViewPngBytes({ part, size, view, scene: false, markRendered: !deferMark });
    await writeFile(p, bytes);
    if (deferMark) session.markRendered();
    const [w, h] = pngDimensions(bytes, size);
    const ms = performance.now() - t0;
    return [`OK rendered ${w}x${h} ${view} preview '${p}' [${ms.toFixed(2)}ms]`, bytes];
  }
  if (ext === "blend") {
    await writeBlendFromGlbBytes(session.exportBytes("glb", { part }), p);
  } else {
    const writtenBytes = session.exportBytes(ext, { part, size });
    await writeFile(p, writtenBytes);
  }
  const ms = performance.now() - t0;
  if (ext === "svg") {
    return [`OK drew engineering blueprint '${p}' [${ms.toFixed(2)}ms]`, null];
  }
  const inv = session.invariants(part);
  const volume = Number(inv.volume);
  const absVol = Math.abs(volume);
  const volumeText =
    volume !== 0 && absVol < 0.001
      ? volume.toExponential(2)
      : volume !== 0 && absVol < 0.01
        ? volume.toFixed(5)
        : volume.toFixed(3);
  return [
    `OK exported '${p}' V=${inv.verts} F=${inv.faces} WT=${inv.watertight ? "ok" : "BAD"} NM=${inv.non_manifold_edges} vol=${volumeText}`,
    null,
  ];
}

function multiPartSingleExportNote(session, part, isScene) {
  if (isScene || part) return null;
  const sync = session.syncStatus();
  const count = Number(sync.parts ?? 0);
  if (count <= 1) return null;
  const last = sync.last_part || "last";
  return `NOTE: exported last part '${last}' only (parts=${count}); pass scene=true for all parts`;
}

function consumedHelperExportNote(session, isScene) {
  if (!isScene) return null;
  const helpers = session.syncStatus().consumed_helpers;
  if (!Array.isArray(helpers) || helpers.length === 0) return null;
  return `note: scene includes ${helpers.length} consumed helper(s) [${helpers.join(", ")}]; prefix with '_' or del() to omit`;
}

const MAX_IMPORT_BYTES = 32 * 1024 * 1024;

function stripHashComments(code) {
  let out = "";
  let quote = null;
  for (let i = 0; i < code.length; i += 1) {
    const ch = code[i];
    if (quote !== null) {
      out += ch;
      if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'") {
      quote = ch;
      out += ch;
      continue;
    }
    if (ch === "#") {
      while (i < code.length && code[i] !== "\n") i += 1;
      if (i < code.length) out += "\n";
      continue;
    }
    out += ch;
  }
  return out;
}

async function readRegularFileBounded(path, maxBytes) {
  const info = await stat(path);
  if (!info.isFile()) {
    throw new Error(`asset '${path}' is not a regular file`);
  }
  if (info.size > maxBytes) {
    throw new Error(`asset '${path}' exceeds max import size (${maxBytes} bytes)`);
  }
  const fh = await open(path, "r");
  try {
    const chunks = [];
    let total = 0;
    const buf = Buffer.allocUnsafe(Math.min(Math.max(info.size, 4096), 256 * 1024));
    for (;;) {
      const { bytesRead } = await fh.read(buf, 0, buf.length, null);
      if (bytesRead === 0) break;
      total += bytesRead;
      if (total > maxBytes) {
        throw new Error(`asset '${path}' exceeds max import size (${maxBytes} bytes)`);
      }
      chunks.push(Buffer.from(buf.subarray(0, bytesRead)));
    }
    return Buffer.concat(chunks, total);
  } finally {
    await fh.close();
  }
}

async function preloadLocalAssets(session, code) {
  const cleaned = stripHashComments(code);
  const re = /\b(?:load_scene|load_solid|load|import)\s*\(\s*(?:(?:path|file)\s*=\s*)?["']([^"']+)["']/g;
  const seen = new Set();
  for (const m of cleaned.matchAll(re)) {
    const key = m[1].trim();
    if (!key || seen.has(key)) continue;
    seen.add(key);
    assertInsideRoots(key, "load() path");
    try {
      const bytes = await readRegularFileBounded(key, MAX_IMPORT_BYTES);
      session.insertAsset(key, bytes);
    } catch (err) {
      if (
        err instanceof Error &&
        (err.message.includes("exceeds max import size") ||
          err.message.includes("is not a regular file"))
      ) {
        throw err;
      }
      // Let Formion's own load() report missing/invalid files cleanly
    }
  }
}

async function handleToolCall(engine, session, name, args) {
  try {
    if (name === "eval") {
      if (typeof args?.code !== "string") {
        return [true, "ERR: missing 'code' string", []];
      }
      const outPaths = collectEvalOutPaths(args);
      for (const p of outPaths) assertInsideRoots(p, "output path");
      const strict = args.strict == null ? true : Boolean(args.strict);
      await preloadLocalAssets(session, args.code);
      const obs = session.eval(args.code, { strict });
      const lines = [obs.text];
      const critique = session.lint().critique;
      if (typeof critique === "string" && critique.length > 0) {
        lines.push(critique);
      }
      if (outPaths.length === 0) {
        return [false, lines.join("\n"), []];
      }
      const part = typeof args.part === "string" ? args.part.trim() : "";
      const isScene = args.scene === true;
      const size = Number.isInteger(args.size) && args.size >= 0 ? args.size : 512;
      const view =
        typeof args.view === "string" && args.view.trim().length > 0 ? args.view.trim() : "quad";
      const pngs = [];
      for (const p of outPaths) {
        try {
          const [msg, pngBytes] = await exportSinglePath(session, p, { part, isScene, size, view });
          lines.push(msg);
          if (pngBytes) pngs.push(pngBytes);
        } catch (exportErr) {
          const detail = exportErr instanceof Error ? exportErr.message : String(exportErr);
          const rev = session.syncStatus().rev;
          lines.push(`ERR: export '${p}' failed after eval succeeded (scene at r${rev}): ${detail}`);
          return [true, lines.join("\n"), []];
        }
      }
      const note = multiPartSingleExportNote(session, part, isScene);
      if (note) lines.push(note);
      const helperNote = consumedHelperExportNote(session, isScene);
      if (helperNote) lines.push(helperNote);
      return [false, lines.join("\n"), pngs];
    }
    if (name === "inspect") {
      if (typeof args?.topic === "string" && args.topic.trim().length > 0) {
        return [false, engine.specTopic(args.topic), []];
      }
      if (args?.lint === true) {
        return [false, session.lint().text, []];
      }
      if (typeof args?.part === "string" && args.part.trim().length > 0) {
        const partName = args.part.trim();
        const obsText = session.inspectPart(partName);
        const featText = session.features(partName).text;
        return [false, `${obsText}\n${featText}`, []];
      }
      const obs = session.inspect();
      return [false, obs.text, []];
    }
    if (name === "tx") {
      const action = typeof args?.action === "string" ? args.action : "";
      const tag = typeof args?.tag === "string" ? args.tag : "";
      const msg = session.tx(action, tag);
      return [false, msg, []];
    }
    if (name === "export") {
      const paths = collectExportPaths(args);
      for (const p of paths) assertInsideRoots(p, "output path");
      const part = typeof args.part === "string" ? args.part.trim() : "";
      const isScene = args.scene === true;
      const size = Number.isInteger(args.size) && args.size >= 0 ? args.size : 512;
      const view =
        typeof args.view === "string" && args.view.trim().length > 0 ? args.view.trim() : "quad";
      const lines = [];
      const pngs = [];
      for (const p of paths) {
        const [msg, pngBytes] = await exportSinglePath(session, p, { part, isScene, size, view });
        lines.push(msg);
        if (pngBytes) pngs.push(pngBytes);
      }
      const note = multiPartSingleExportNote(session, part, isScene);
      if (note) lines.push(note);
      const helperNote = consumedHelperExportNote(session, isScene);
      if (helperNote) lines.push(helperNote);
      return [false, lines.join("\n"), pngs];
    }
    return [true, `ERR: unknown tool '${name}' (valid: eval, inspect, tx, export)`, []];
  } catch (err) {
    return [true, `ERR: ${err instanceof Error ? err.message : String(err)}`, []];
  }
}

async function appendJournal(logPath, recSeq, tool, args, session, isError, text, pngs, ms) {
  try {
    const parent = dirname(logPath);
    if (parent && parent !== ".") {
      await mkdir(parent, { recursive: true });
    }
    let sync = { rev: 0, stale_render: false, stale_export: false };
    try {
      sync = session.syncStatus();
    } catch {
      // Ignore if session trapped
    }
    const entry = {
      rec: `r${recSeq}`,
      tool,
      rev: sync.rev,
      ms: Math.round(ms * 100) / 100,
      ok: !isError,
      stale_render: sync.stale_render,
      stale_export: sync.stale_export,
      images: isError ? 0 : pngs.length,
      args,
      summary: String(text || "").split("\n")[0] || "",
      text,
    };
    await appendFile(logPath, JSON.stringify(entry) + "\n", "utf-8");
  } catch {
    // Non-fatal journal write failure
  }
}

const MAX_FRAME_BYTES = 16 * 1024 * 1024; // matches native formion-mcp & formion-server

async function* readFrames(stream, maxBytes) {
  const chunks = [];
  let bufferedBytes = 0;
  let tooLong = false;

  for await (const rawChunk of stream) {
    const buf = typeof rawChunk === "string" ? Buffer.from(rawChunk, "utf-8") : rawChunk;
    let offset = 0;
    while (offset < buf.length) {
      const nl = buf.indexOf(0x0a, offset);
      const end = nl === -1 ? buf.length : nl + 1;
      const slice = buf.subarray(offset, end);
      if (!tooLong) {
        if (bufferedBytes + slice.length > maxBytes) {
          tooLong = true;
          chunks.length = 0;
          bufferedBytes = 0;
        } else {
          chunks.push(slice);
          bufferedBytes += slice.length;
        }
      }
      offset = end;
      if (nl !== -1) {
        if (tooLong) {
          yield { tooLong: true, line: "" };
        } else {
          yield { tooLong: false, line: Buffer.concat(chunks, bufferedBytes).toString("utf-8") };
        }
        chunks.length = 0;
        bufferedBytes = 0;
        tooLong = false;
      }
    }
  }
  if (tooLong) {
    yield { tooLong: true, line: "" };
  } else if (bufferedBytes > 0) {
    yield { tooLong: false, line: Buffer.concat(chunks, bufferedBytes).toString("utf-8") };
  }
}

async function runServer() {
  const logPath = parseLogPath(process.argv.slice(2), process.env.FORMION_MCP_LOG);
  let engine = await loadFormion();
  const specPipe = engine.spec({ dialect: "pipe", gbnf: false });
  const tools = buildToolsSchema(specPipe);
  let session = engine.createSession();
  let recSeq = 0;

  const send = (obj) => process.stdout.write(JSON.stringify(obj) + "\n");

  for await (const frame of readFrames(process.stdin, MAX_FRAME_BYTES)) {
    if (frame.tooLong) {
      send({
        jsonrpc: "2.0",
        id: null,
        error: {
          code: -32600,
          message: `request exceeds ${MAX_FRAME_BYTES}-byte frame limit`,
        },
      });
      continue;
    }
    const trimmed = frame.line.trim();
    if (!trimmed) continue;

    let req;
    try {
      req = JSON.parse(trimmed);
    } catch (err) {
      send({
        jsonrpc: "2.0",
        id: null,
        error: { code: -32700, message: `parse error: ${err.message}` },
      });
      continue;
    }

    if (!req || typeof req !== "object" || Array.isArray(req)) continue;
    if (req.id === undefined) continue;
    const { id, method } = req;

    if (method === "initialize") {
      send({
        jsonrpc: "2.0",
        id,
        result: {
          protocolVersion: "2024-11-05",
          capabilities: { tools: {} },
          serverInfo: { name: "formion-mcp", version: VERSION },
        },
      });
    } else if (method === "ping") {
      send({ jsonrpc: "2.0", id, result: {} });
    } else if (method === "tools/list") {
      send({ jsonrpc: "2.0", id, result: { tools } });
    } else if (method === "tools/call") {
      const name = req.params?.name ?? "";
      const args = req.params?.arguments ?? {};
      recSeq += 1;
      const t0 = performance.now();
      const [isError, text, pngs] = await handleToolCall(engine, session, name, args);
      if (engine._trapped) {
        engine = await loadFormion(undefined, { fresh: true });
        session = engine.createSession();
      }
      if (logPath) {
        await appendJournal(
          logPath,
          recSeq,
          name,
          args,
          session,
          isError,
          text,
          pngs,
          performance.now() - t0
        );
      }
      const content = [{ type: "text", text }];
      if (!isError && Array.isArray(pngs)) {
        for (const pngBytes of pngs) {
          if (pngBytes instanceof Uint8Array && pngBytes.length > 0) {
            content.push({
              type: "image",
              data: Buffer.from(pngBytes).toString("base64"),
              mimeType: "image/png",
            });
          }
        }
      }
      send({
        jsonrpc: "2.0",
        id,
        result: {
          content,
          isError,
        },
      });
    } else {
      send({
        jsonrpc: "2.0",
        id,
        error: { code: -32601, message: `method not found: ${method}` },
      });
    }
  }
  session.free();
}

runServer().catch((err) => {
  process.stderr.write(`ERR: ${err instanceof Error ? err.message : String(err)}\n`);
  process.exit(1);
});
