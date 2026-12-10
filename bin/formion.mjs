#!/usr/bin/env node
/**
 * formion CLI — cross-platform pure-WASM headless 3D polyhedral modeling engine.
 * Supports: eval, render, draw, spec, mcp, version, --help
 */

import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { readFile, writeFile } from "node:fs/promises";
import { extname } from "node:path";
import { loadFormion } from "../lib/index.mjs";
import { writeBlendFromGlbBytes } from "./blend-bridge.mjs";

const VERSION = JSON.parse(
  readFileSync(new URL("../package.json", import.meta.url), "utf-8")
).version;

function probeBlenderVersion() {
  const envBin = process.env.BLENDER_BIN?.trim();
  const candidates = envBin
    ? [envBin]
    : process.platform === "darwin"
      ? ["blender", "/Applications/Blender.app/Contents/MacOS/Blender"]
      : ["blender"];
  for (const bin of candidates) {
    const res = spawnSync(bin, ["--version"], {
      encoding: "utf-8",
      timeout: 3000,
      stdio: ["ignore", "pipe", "ignore"],
    });
    if (!res.error && res.status === 0 && typeof res.stdout === "string") {
      const firstLine = res.stdout.split(/\r?\n/, 1)[0]?.trim();
      if (firstLine) return firstLine;
    }
  }
  return null;
}

function isPng(bytes) {
  return (
    bytes instanceof Uint8Array &&
    bytes.length >= 8 &&
    bytes[0] === 0x89 &&
    bytes[1] === 0x50 &&
    bytes[2] === 0x4e &&
    bytes[3] === 0x47
  );
}

function printHelp() {
  process.stdout.write(
    `formion ${VERSION} (WASM) — pure-Rust headless 3D polyhedral modeling engine for AI agents\n\n` +
      `USAGE:\n` +
      `  formion eval [--scene] [--out FILE] [--render PNG] [--view VIEW] [--size 512] [--draw SVG] [--unit UNIT] [--strict|--no-strict] [--critique] [--raw-box] [--pivot origin|center|base] [--smooth DEG] [--json] [--dialect pipe|compact] [file|-]\n` +
      `  formion lint [--unit UNIT] [--strict|--no-strict] [--raw-box] [--json] [--dialect pipe|compact] [file|-]\n` +
      `  formion render [--scene] [--size 512] [--view VIEW] --out preview.png [file|-]\n` +
      `  formion draw [--scene] --out blueprint.svg [file|-]\n` +
      `  formion spec [--dialect pipe|compact] [--topic deform|curves|uv|normals|remesh|scene|assert|anim|stdlib] [--gbnf]\n` +
      `  formion doctor [--json]\n` +
      `  formion mcp\n` +
      `  formion version | --version | -V\n\n` +
      `KEY OPTIONS:\n` +
      `  --scene               Export/render/draw ALL named parts together\n` +
      `                        (default without --scene exports ONLY the last-modified part)\n` +
      `  --out, -o FILE        Export mesh (.glb, .obj, .stl, .3mf, .step, .blend)\n` +
      `  --render PNG          Render studio preview PNG (combine with --scene for full assembly)\n` +
      `  --view VIEW           Preview angle: quad|front|back|right|left|top|iso|wire|section|scale|anim[:clip][@t] (default: quad)\n` +
      `  --time SEC            Evaluate animated scene at timestamp SEC (for static export/render/draw)\n` +
      `  --clip NAME           Animation clip name to use with --time or --view anim\n` +
      `  --size PX             Preview PNG size in pixels (default: 512)\n` +
      `  --draw SVG            Emit 3-view orthographic blueprint SVG (combine with --scene for full assembly)\n` +
      `  --unit, -u UNIT       Model unit: m|cm|mm|um|in|ft (default: m)\n` +
      `  --strict/--no-strict  Enforce watertight manifold geometry (default: --strict)\n` +
      `  --critique            Run deterministic craftsmanship lint & assembly contact checks\n` +
      `  --json                Emit machine-readable JSON observation to stdout\n\n` +
      `EXAMPLES:\n` +
      `  formion eval --scene --out scene.glb --render preview.png scene.formion\n` +
      `  formion spec --topic deform   # also: curves, uv, normals, remesh, scene, assert, anim, stdlib\n\n` +
      `EXIT CODES:\n` +
      `  0  Success\n` +
      `  1  Script, I/O, or export error\n` +
      `  2  Invalid CLI usage or flag\n` +
      `  3  Strict manifold/invariant check failed\n`
  );
}

class UsageError extends Error {}

function usageErr(msg) {
  throw new UsageError(msg);
}

function requireVal(args, i, flag, hint) {
  if (i + 1 >= args.length) {
    usageErr(`${flag} requires ${hint}`);
  }
  return args[i + 1];
}

async function readStdin() {
  const chunks = [];
  for await (const chunk of process.stdin) {
    chunks.push(typeof chunk === "string" ? Buffer.from(chunk) : chunk);
  }
  return Buffer.concat(chunks).toString("utf-8");
}

async function main() {
  const args = process.argv.slice(2);
  if (args.length === 0 || args[0] === "-h" || args[0] === "--help" || args[0] === "help") {
    printHelp();
    return;
  }

  const cmd = args[0];
  if (cmd === "version" || cmd === "--version" || cmd === "-V") {
    process.stdout.write(`formion ${VERSION}\n`);
    return;
  }

  if (cmd === "mcp") {
    await import("./formion-mcp.mjs");
    return;
  }

  const engine = await loadFormion();

  if (cmd === "spec") {
    let dialect = "pipe";
    let gbnf = false;
    let topic = null;
    for (let i = 1; i < args.length; i++) {
      const a = args[i];
      if (a === "--dialect" || a === "-d") {
        dialect = requireVal(args, i++, a, "value (pipe|compact)");
      } else if (a === "--topic" || a === "-t") {
        topic = requireVal(args, i++, a, "value (deform|curves|uv|normals|remesh|scene|assert|anim|stdlib)");
      } else if (a === "--gbnf") {
        gbnf = true;
      } else if (a.startsWith("-")) {
        usageErr(`unknown flag '${a}' for 'formion spec'. Run 'formion --help'.`);
      } else if (topic === null) {
        topic = a;
      } else {
        usageErr(`unexpected argument '${a}' for 'formion spec'. Run 'formion --help'.`);
      }
    }
    try {
      const out = topic !== null ? engine.specTopic(topic) : engine.spec({ dialect, gbnf });
      process.stdout.write(out + "\n");
      return;
    } catch (err) {
      usageErr(err instanceof Error ? err.message : String(err));
    }
  }

  if (cmd === "doctor") {
    let asJson = false;
    for (let i = 1; i < args.length; i++) {
      if (args[i] === "--json") asJson = true;
      else if (args[i] === "-h" || args[i] === "--help") {
        process.stdout.write("USAGE: formion doctor [--json]\nRun an offline self-check of WASM CSG, assertions, animation, glTF 2.0, PNG rendering, and optional Blender bridge.\n");
        return;
      } else {
        usageErr(`unknown flag '${args[i]}' for 'formion doctor'`);
      }
    }
    const t0 = performance.now();
    const checks = {};
    let ok = true;
    const s = engine.createSession();
    try {
      const obs = s.eval(
        [
          'units("mm")',
          'base = box(30, 20, 4, z0=0) | cut(cyl(3, 12, segs=24))',
          'lid = box(30, 20, 3, z0=4) | pivot((0, -10, 4))',
          'assert grounded(base) and connected(["base", "lid"])',
          'anim("open", lid, rot=[(0, (0,0,0)), (1.0, (90,0,0))], interp="smooth")',
          'assert anim_clear("open", steps=8) >= 0.0',
        ].join("\n"),
        { dialect: "pipe", strict: true }
      );
      checks.csg_and_assert = Boolean(obs.ok);
      const glb = s.exportSceneBytes("glb");
      let gltfAnimOk = false;
      if (glb.length >= 24 && glb[0] === 0x67 && glb[1] === 0x6c && glb[2] === 0x54 && glb[3] === 0x46) {
        const jlen = new DataView(glb.buffer, glb.byteOffset, glb.byteLength).getUint32(12, true);
        if (20 + jlen <= glb.length) {
          const gltf = JSON.parse(Buffer.from(glb.subarray(20, 20 + jlen)).toString("utf-8"));
          gltfAnimOk = Array.isArray(gltf.animations) && gltf.animations.length === 1;
        }
      }
      checks.gltf_animation = gltfAnimOk;
      const pngAnim = s.exportViewPngBytes({ scene: true, size: 128, view: "anim" });
      const pngWire = s.exportViewPngBytes({ scene: true, size: 128, view: "wire" });
      const pngSection = s.exportViewPngBytes({ scene: true, size: 128, view: "section" });
      const pngScale = s.exportViewPngBytes({ scene: true, size: 128, view: "scale" });
      checks.png_render = isPng(pngAnim) && isPng(pngWire) && isPng(pngSection) && isPng(pngScale);
      ok = checks.csg_and_assert && checks.gltf_animation && checks.png_render;
    } catch (err) {
      ok = false;
      checks.error = err instanceof Error ? err.message : String(err);
    } finally {
      s.free();
    }
    const elapsedMs = Number((performance.now() - t0).toFixed(2));
    const blender = probeBlenderVersion() ?? "not_found";
    const report = { ok, runtime: "wasm", version: VERSION, elapsed_ms: elapsedMs, checks, blender };
    if (asJson) {
      process.stdout.write(JSON.stringify(report) + "\n");
    } else {
      process.stdout.write(
        `${ok ? "OK" : "ERR"} formion-core ${VERSION} (wasm) [${elapsedMs}ms] csg_assert=${checks.csg_and_assert} gltf_anim=${checks.gltf_animation} png=${checks.png_render} blender=${blender}\n`
      );
    }
    if (!ok) process.exitCode = 1;
    return;
  }

  if (cmd !== "eval" && cmd !== "lint" && cmd !== "render" && cmd !== "draw") {
    usageErr(`unknown subcommand '${cmd}'. Run 'formion --help'.`);
  }

  const isLintCmd = cmd === "lint";
  let dialect = "pipe";
  let unit = null;
  let strict = true;
  let critique = isLintCmd;
  let includeRawBox = false;
  let asJson = false;
  let exportScene = false;
  let pivot = null;
  let smoothDeg = null;
  let outPath = null;
  let renderPath = null;
  let drawPath = null;
  let renderSize = 512;
  let renderView = "quad";
  let animTime = null;
  let animClip = null;
  let inFile = null;

  for (let i = 1; i < args.length; i++) {
    const a = args[i];
    if (a === "--dialect" || a === "-d") {
      dialect = requireVal(args, i++, a, "value (pipe|compact)");
    } else if (a === "--unit" || a === "-u") {
      unit = requireVal(args, i++, a, "value (m|cm|mm|um|in|ft)");
    } else if (a === "--out" || a === "-o") {
      const p = requireVal(args, i++, a, "output path");
      if (cmd === "render") renderPath = p;
      else if (cmd === "draw") drawPath = p;
      else outPath = p;
    } else if (a === "--render") {
      renderPath = requireVal(args, i++, a, "PNG path");
    } else if (a === "--draw") {
      drawPath = requireVal(args, i++, a, "SVG path");
    } else if (a === "--size") {
      const raw = requireVal(args, i++, a, "positive pixel integer");
      const parsed = Number.parseInt(raw, 10);
      if (!Number.isFinite(parsed) || parsed <= 0 || String(parsed) !== raw.trim()) {
        usageErr(`invalid --size '${raw}': expected positive integer`);
      }
      renderSize = parsed;
    } else if (a === "--view") {
      renderView = requireVal(args, i++, a, "value (quad|front|back|right|left|top|iso|wire|section|scale|anim[:clip][@t])");
    } else if (a === "--time") {
      const raw = requireVal(args, i++, a, "seconds value");
      const parsed = Number(raw);
      if (raw.trim() === "" || !Number.isFinite(parsed) || parsed < 0) {
        usageErr(`invalid --time '${raw}': expected finite non-negative number`);
      }
      animTime = parsed;
    } else if (a === "--clip") {
      animClip = requireVal(args, i++, a, "animation clip name");
    } else if (a === "--strict") {
      strict = true;
    } else if (a === "--no-strict") {
      strict = false;
    } else if (a === "--critique") {
      critique = true;
    } else if (a === "--raw-box") {
      includeRawBox = true;
    } else if (a === "--json") {
      asJson = true;
    } else if (a === "--scene") {
      exportScene = true;
    } else if (a === "--pivot") {
      pivot = requireVal(args, i++, a, "value (origin|center|base)").trim().toLowerCase();
      if (!["origin", "world", "center", "centre", "base", "bottom"].includes(pivot)) {
        usageErr(`unknown pivot '${pivot}' (expected origin, center, base)`);
      }
    } else if (a === "--smooth") {
      const raw = requireVal(args, i++, a, "angle in degrees (e.g. 35; 0 = flat)");
      smoothDeg = Number(raw);
      if (raw.trim() === "" || !Number.isFinite(smoothDeg) || smoothDeg < 0) {
        usageErr(`--smooth requires an angle in degrees (e.g. 35; 0 = flat), got '${raw}'`);
      }
    } else if (a.startsWith("-") && a !== "-") {
      usageErr(`unknown flag '${a}'. Run 'formion --help'.`);
    } else if (inFile !== null) {
      usageErr(`unexpected extra input file '${a}' (only one script file is accepted)`);
    } else {
      inFile = a;
    }
  }

  if (cmd === "render" && !renderPath) {
    usageErr("'formion render' requires '--out preview.png'");
  }
  if (cmd === "draw" && !drawPath) {
    usageErr("'formion draw' requires '--out blueprint.svg'");
  }
  // The render path always gets PNG bytes and the draw path always gets SVG, whatever the file is called.
  const requireExt = (flag, p, ext) => {
    if (extname(p).toLowerCase() !== `.${ext}`) usageErr(`${flag} expects a .${ext} path (got '${p}')`);
  };
  if (renderPath) requireExt(cmd === "render" ? "--out" : "--render", renderPath, "png");
  if (drawPath) requireExt(cmd === "draw" ? "--out" : "--draw", drawPath, "svg");
  const viewLower = renderView.trim().toLowerCase();
  const isAnimView = viewLower === "anim" || viewLower.startsWith("anim:") || viewLower.startsWith("anim@");
  if (animTime !== null && isAnimView) {
    usageErr("--time cannot be combined with --view anim* (use --time with a static view like --view iso, or --view anim@SEC)");
  }
  if (animClip !== null && animTime === null) {
    if (viewLower === "anim" && renderPath) {
      renderView = `anim:${animClip}`;
    } else {
      usageErr("--clip requires --time SEC (or --view anim with --render)");
    }
  }

  let session;
  try {
    const src = !inFile || inFile === "-" ? await readStdin() : await readFile(inFile, "utf-8");
    session = engine.createSession();
    if (unit !== null) {
      try {
        session.setUnit(unit);
      } catch (err) {
        usageErr(err instanceof Error ? err.message : String(err));
      }
    }
    // --pivot / --smooth set scene export defaults; `pivot(...)` / `smooth(...)` in the script override them.
    const exportDefaults = [];
    if (pivot !== null) exportDefaults.push(`pivot("${pivot}")`);
    if (smoothDeg !== null) exportDefaults.push(smoothDeg > 0 ? `smooth(${Math.min(smoothDeg, 180)})` : "flat()");
    if (exportDefaults.length > 0) session.eval(exportDefaults.join("\n") + "\n", { dialect: "pipe", strict });
    const obs = session.eval(src, { dialect, strict });
    if (animTime !== null) {
      session.poseAt(animTime, animClip ?? "");
    }

    const partCount = Object.keys(obs.parts ?? {}).length;
    const instMatch = /\binsts=(\d+)/.exec(obs.text ?? "");
    const totalObjs = partCount + (instMatch ? Number.parseInt(instMatch[1], 10) : 0);
    const wroteAny = Boolean(outPath || renderPath || drawPath);
    if (!exportScene && wroteAny && totalObjs > 1) {
      process.stderr.write(
        `NOTE: scene has ${totalObjs} objects, but exported/rendered only the last part because --scene was not set. Pass --scene to export/render all ${totalObjs} objects together.\n`
      );
    }
    if (exportScene && wroteAny) {
      const helpers = session.syncStatus().consumed_helpers;
      if (Array.isArray(helpers) && helpers.length > 0) {
        process.stderr.write(
          `NOTE: --scene includes ${helpers.length} consumed helper part(s) [${helpers.join(", ")}]; prefix helpers with '_' or call del() to omit them from multi-part exports.\n`
        );
      }
    }

    if (outPath) {
      const ext = extname(outPath).replace(/^\./, "").toLowerCase();
      if (exportScene) {
        if (ext === "blend") {
          await writeBlendFromGlbBytes(session.exportSceneBytes("glb"), outPath);
        } else {
          await writeFile(outPath, session.exportSceneBytes(ext));
        }
      } else if (ext === "blend") {
        await writeBlendFromGlbBytes(session.exportBytes("glb"), outPath);
      } else {
        await writeFile(outPath, session.exportBytes(ext));
      }
    }
    if (renderPath) {
      const pngBytes = exportScene
        ? session.exportScenePngBytes(renderSize, renderView)
        : session.exportBytes("png", { size: renderSize, view: renderView });
      await writeFile(renderPath, pngBytes);
    }
    if (drawPath) {
      const svgData = exportScene ? session.exportSceneSvg() : session.exportBytes("svg");
      await writeFile(drawPath, svgData);
    }

    const lintRep = critique ? session.lint({ includeRawBox }) : null;
    if (isLintCmd) {
      if (asJson) {
        process.stdout.write(JSON.stringify(lintRep) + "\n");
      } else {
        process.stdout.write((lintRep.text ?? "") + "\n");
      }
    } else if (asJson) {
      const payload = lintRep ? { ...obs, lint: lintRep } : obs;
      process.stdout.write(JSON.stringify(payload) + "\n");
    } else {
      process.stdout.write(obs.text + "\n");
      for (const { severity, code, part, message } of lintRep?.findings ?? []) {
        process.stdout.write(`lint[${severity.toUpperCase()}|${code}]: ${part}: ${message}\n`);
      }
    }
    if (strict && !obs.ok) {
      process.exitCode = 3;
    }
  } catch (err) {
    if (err instanceof UsageError) throw err;
    const msg = err instanceof Error ? err.message : String(err);
    if (asJson) {
      process.stdout.write(JSON.stringify({ ok: false, error: msg }) + "\n");
    } else {
      process.stderr.write(`ERR: ${msg}\n`);
    }
    process.exitCode = session && strict && msg.includes("invariant violation on '") ? 3 : 1;
  } finally {
    session?.free();
  }
}

main().catch((err) => {
  process.stderr.write(`ERR: ${err instanceof Error ? err.message : String(err)}\n`);
  // Let Node finish closing the redirected streams, including on Windows.
  process.exitCode = err instanceof UsageError ? 2 : 1;
});
