#!/usr/bin/env node
/**
 * Cross-platform WASM builder for formion-core (Linux, macOS, Windows).
 * Compiles `crates/sculta-wasm` for `wasm32-unknown-unknown`, copies the output
 * to `wasm/sculta.wasm`, and optimizes with `wasm-opt` when available on PATH.
 */

import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const outDir = join(ROOT, "wasm");
const outFile = join(outDir, "sculta.wasm");
const builtFile = join(ROOT, "target", "wasm32-unknown-unknown", "wasm-release", "sculta_wasm.wasm");

const home = process.env.HOME || process.env.USERPROFILE || homedir();
const extraFlags = `--remap-path-prefix=${home}=/home -C target-feature=+simd128`;
const rustflags = process.env.RUSTFLAGS ? `${process.env.RUSTFLAGS} ${extraFlags}` : extraFlags;

const build = spawnSync(
  "cargo",
  ["build", "--locked", "--profile", "wasm-release", "--target", "wasm32-unknown-unknown", "-p", "sculta-wasm"],
  {
    cwd: ROOT,
    env: { ...process.env, RUSTFLAGS: rustflags },
    stdio: "inherit",
  }
);
if (build.error) {
  process.stderr.write(`ERR: failed to spawn cargo: ${build.error.message}\n`);
  process.exit(1);
}
if (build.status !== 0) {
  process.exit(build.status ?? 1);
}

mkdirSync(outDir, { recursive: true });
copyFileSync(builtFile, outFile);

const optCheck = spawnSync("wasm-opt", ["--version"], { stdio: "ignore" });
if (!optCheck.error && optCheck.status === 0) {
  const opt = spawnSync(
    "wasm-opt",
    [
      "-Oz",
      "--enable-simd",
      "--enable-bulk-memory",
      "--enable-sign-ext",
      "--enable-mutable-globals",
      "--enable-nontrapping-float-to-int",
      outFile,
      "-o",
      outFile,
    ],
    { cwd: ROOT, stdio: "inherit" }
  );
  if (opt.status !== 0) {
    process.stderr.write("WARN: wasm-opt failed; keeping unoptimized wasm/sculta.wasm\n");
  }
}

const bytes = statSync(outFile).size;
process.stdout.write(`Built wasm/sculta.wasm (${(bytes / 1024).toFixed(1)} KiB)\n`);
