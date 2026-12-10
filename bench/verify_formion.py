#!/usr/bin/env python3
"""Independent pure-Python + NumPy verifier and benchmark suite for Formion Core.

Verifies exported geometry, manifoldness, signed volume, glTF 2.0 animation schema
compliance, Native-vs-WASM parity, and real wall-clock timings WITHOUT relying on
formion-core's internal invariant checker.
"""

from __future__ import annotations

import json
import math
import os
import struct
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
import zipfile
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
NATIVE_BIN = ROOT / "target" / "release" / ("formion.exe" if os.name == "nt" else "formion")
WASM_CLI = ["node", str(ROOT / "bin" / "formion.mjs")]


# ---------------------------------------------------------------------------
# Independent Mesh Readers & Topological / Volumetric Verifier
# ---------------------------------------------------------------------------

def read_stl_binary(path: Path) -> tuple[np.ndarray, np.ndarray]:
    data = path.read_bytes()
    if len(data) < 84:
        raise ValueError(f"STL too small: {len(data)} bytes")
    n_tris = struct.unpack_from("<I", data, 80)[0]
    expected = 84 + n_tris * 50
    if len(data) != expected:
        raise ValueError(f"STL byte size mismatch: {len(data)} != {expected}")
    raw_tris = np.empty((n_tris, 3, 3), dtype=np.float64)
    off = 84
    for i in range(n_tris):
        vals = struct.unpack_from("<12fH", data, off)
        raw_tris[i, 0] = vals[3:6]
        raw_tris[i, 1] = vals[6:9]
        raw_tris[i, 2] = vals[9:12]
        off += 50
    # Weld exact/quantized vertices independently to reconstruct topology
    flat = raw_tris.reshape(-1, 3)
    keys = np.round(flat * 1e6).astype(np.int64)
    _, inv = np.unique(keys, axis=0, return_inverse=True)
    # Recompute representative vertex positions from first occurrence
    n_verts = int(inv.max()) + 1 if len(inv) else 0
    verts = np.zeros((n_verts, 3), dtype=np.float64)
    verts[inv] = flat
    tris = inv.reshape(-1, 3)
    return verts, tris


def read_obj(path: Path) -> tuple[np.ndarray, np.ndarray]:
    verts = []
    tris = []
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        parts = line.split()
        if parts[0] == "v":
            verts.append([float(parts[1]), float(parts[2]), float(parts[3])])
        elif parts[0] == "f":
            idx = [int(tok.split("/")[0]) - 1 for tok in parts[1:]]
            for k in range(1, len(idx) - 1):
                tris.append([idx[0], idx[k], idx[k + 1]])
    return np.array(verts, dtype=np.float64), np.array(tris, dtype=np.int64)


def read_3mf_objects(path: Path) -> tuple[list[tuple[np.ndarray, np.ndarray]], str]:
    with zipfile.ZipFile(path, "r") as zf:
        xml_bytes = zf.read("3D/3dmodel.model")
    root = ET.fromstring(xml_bytes)
    unit = root.attrib.get("unit", "millimeter")
    objects = []
    for elem in root.iter():
        if elem.tag.endswith("mesh"):
            verts = []
            tris = []
            for v in elem.iter():
                if v.tag.endswith("vertex"):
                    verts.append([float(v.attrib["x"]), float(v.attrib["y"]), float(v.attrib["z"])])
            for t in elem.iter():
                if t.tag.endswith("triangle"):
                    tris.append([int(t.attrib["v1"]), int(t.attrib["v2"]), int(t.attrib["v3"])])
            objects.append((np.array(verts, dtype=np.float64), np.array(tris, dtype=np.int64)))
    return objects, unit


def read_3mf(path: Path) -> tuple[np.ndarray, np.ndarray, str]:
    objects, unit = read_3mf_objects(path)
    all_verts = []
    all_tris = []
    v_off = 0
    for v, t in objects:
        all_verts.append(v)
        all_tris.append(t + v_off)
        v_off += len(v)
    return np.vstack(all_verts), np.vstack(all_tris), unit


def parse_glb(path: Path) -> tuple[dict[str, Any], bytes]:
    data = path.read_bytes()
    if len(data) < 28 or data[:4] != b"glTF":
        raise ValueError("Invalid GLB magic")
    version, total_len = struct.unpack_from("<II", data, 4)
    if version != 2 or total_len != len(data):
        raise ValueError(f"GLB header mismatch: version={version}, len={total_len} vs {len(data)}")
    json_len, json_type = struct.unpack_from("<II", data, 12)
    if json_type != 0x4E4F534A or (json_len % 4) != 0 or 20 + json_len > len(data):
        raise ValueError("Invalid GLB JSON chunk")
    gltf = json.loads(data[20 : 20 + json_len].decode("utf-8"))
    bin_off = 20 + json_len
    if bin_off + 8 > len(data):
        raise ValueError("Truncated GLB BIN chunk header")
    bin_len, bin_type = struct.unpack_from("<II", data, bin_off)
    if bin_type != 0x004E4942 or (bin_len % 4) != 0 or bin_off + 8 + bin_len != len(data):
        raise ValueError("Invalid or truncated GLB BIN chunk")
    bin_chunk = data[bin_off + 8 : bin_off + 8 + bin_len]
    return gltf, bin_chunk


def read_accessor(gltf: dict[str, Any], bin_chunk: bytes, acc_idx: int) -> np.ndarray:
    acc = gltf["accessors"][acc_idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    byte_off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    count = acc["count"]
    ctype = acc["componentType"]
    dtype_map = {5126: "<f4", 5123: "<u2", 5125: "<u4"}
    if ctype not in dtype_map:
        raise ValueError(f"Unsupported componentType {ctype}")
    comps = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    arr = np.frombuffer(bin_chunk, dtype=dtype_map[ctype], count=count * comps, offset=byte_off)
    return arr.reshape((count, comps)) if comps > 1 else arr


def verify_manifold_mesh(verts: np.ndarray, tris: np.ndarray, label: str) -> dict[str, Any]:
    if len(verts) == 0 or len(tris) == 0:
        raise AssertionError(f"{label}: empty mesh")
    if not np.all(np.isfinite(verts)):
        raise AssertionError(f"{label}: non-finite vertex coordinates")

    # Weld identical positions independently (handles GLB split-normal vertices)
    keys = np.round(verts * 1e5).astype(np.int64)
    _, inv = np.unique(keys, axis=0, return_inverse=True)
    w_tris = inv[tris]

    # Drop zero-area degenerate edges after welding if none expected
    directed = Counter()
    undirected = Counter()
    for a, b, c in w_tris:
        if a == b or b == c or c == a:
            raise AssertionError(f"{label}: degenerate welded triangle {(a, b, c)}")
        for u, v in ((a, b), (b, c), (c, a)):
            directed[(int(u), int(v))] += 1
            undirected[(min(int(u), int(v)), max(int(u), int(v)))] += 1

    boundary = 0
    non_manifold = 0
    consistent_winding = True
    for (u, v), cnt in directed.items():
        if cnt != 1:
            non_manifold += 1
            consistent_winding = False
        twin = directed.get((v, u), 0)
        if twin == 0:
            boundary += 1
        elif twin != 1:
            non_manifold += 1

    # Independent exact tetrahedral signed volume: V = (1/6) * sum(v0 . (v1 x v2))
    v0 = verts[tris[:, 0]]
    v1 = verts[tris[:, 1]]
    v2 = verts[tris[:, 2]]
    signed_vol = float(np.sum(np.einsum("ij,ij->i", v0, np.cross(v1, v2))) / 6.0)

    # Connected components & Euler characteristic
    n_wverts = int(inv.max()) + 1
    adj: dict[int, list[int]] = defaultdict(list)
    for u, v in undirected:
        adj[u].append(v)
        adj[v].append(u)
    visited = set()
    components = 0
    for vid in range(n_wverts):
        if vid not in visited and vid in adj:
            components += 1
            stack = [vid]
            visited.add(vid)
            while stack:
                cur = stack.pop()
                for nxt in adj[cur]:
                    if nxt not in visited:
                        visited.add(nxt)
                        stack.append(nxt)
    euler = len(visited) - len(undirected) + len(w_tris)

    assert boundary == 0, f"{label}: {boundary} boundary edges (not watertight)"
    assert non_manifold == 0, f"{label}: {non_manifold} non-manifold edges"
    assert consistent_winding, f"{label}: inconsistent triangle winding"
    assert signed_vol > 0.0, f"{label}: non-positive signed volume {signed_vol}"
    return {
        "verts": len(visited),
        "tris": len(w_tris),
        "volume": signed_vol,
        "components": components,
        "euler": euler,
    }


def verify_gltf2_and_animations(path: Path, expect_anims: int = 1) -> dict[str, Any]:
    gltf, bin_chunk = parse_glb(path)
    assert gltf["asset"]["version"] == "2.0", "glTF asset.version must be 2.0"
    assert "extensionsRequired" not in gltf, f"unexpected extensionsRequired: {gltf.get('extensionsRequired')}"

    bviews = gltf["bufferViews"]
    for idx, bv in enumerate(bviews):
        off = bv.get("byteOffset", 0)
        blen = bv["byteLength"]
        assert off % 4 == 0, f"bufferView {idx} byteOffset {off} not 4-byte aligned"
        assert off + blen <= len(bin_chunk), f"bufferView {idx} exceeds BIN chunk"

    # Independently verify every mesh primitive is watertight & finite
    total_vol_m3 = 0.0
    for mi, mesh in enumerate(gltf.get("meshes", [])):
        m_verts = []
        m_tris = []
        v_off = 0
        for prim in mesh["primitives"]:
            pos = read_accessor(gltf, bin_chunk, prim["attributes"]["POSITION"]).astype(np.float64)
            idx = read_accessor(gltf, bin_chunk, prim["indices"]).astype(np.int64).reshape(-1, 3)
            m_verts.append(pos)
            m_tris.append(idx + v_off)
            v_off += len(pos)
        info = verify_manifold_mesh(np.vstack(m_verts), np.vstack(m_tris), f"{path.name}:mesh[{mi}]")
        total_vol_m3 += info["volume"]

    # Strict independent glTF 2.0 animation validation
    anims = gltf.get("animations", [])
    assert len(anims) == expect_anims, f"expected {expect_anims} animation(s), got {len(anims)}"
    nodes = gltf.get("nodes", [])
    total_channels = 0
    for ai, anim in enumerate(anims):
        seen_targets = set()
        samplers = anim["samplers"]
        for ch in anim["channels"]:
            total_channels += 1
            s_idx = ch["sampler"]
            assert 0 <= s_idx < len(samplers), f"invalid sampler index {s_idx}"
            target = ch["target"]
            n_idx = target["node"]
            path_name = target["path"]
            assert 0 <= n_idx < len(nodes), f"invalid target node {n_idx}"
            assert path_name in ("translation", "rotation", "scale"), f"invalid path {path_name}"
            key = (n_idx, path_name)
            assert key not in seen_targets, f"duplicate glTF channel target {key} in anim {ai}"
            seen_targets.add(key)

            samp = samplers[s_idx]
            interp = samp.get("interpolation", "LINEAR")
            assert interp in ("LINEAR", "STEP", "CUBICSPLINE")
            in_acc = gltf["accessors"][samp["input"]]
            out_acc = gltf["accessors"][samp["output"]]
            assert in_acc["componentType"] == 5126 and in_acc["type"] == "SCALAR"
            assert out_acc["componentType"] == 5126, "animation output accessor must be FLOAT (5126)"
            assert "min" in in_acc and "max" in in_acc, "glTF 2.0 requires min/max on animation input accessor"
            assert "target" not in bviews[in_acc["bufferView"]], "animation input bufferView must omit target"
            assert "target" not in bviews[out_acc["bufferView"]], "animation output bufferView must omit target"

            times = read_accessor(gltf, bin_chunk, samp["input"])
            assert np.all(np.isfinite(times)) and np.all(times >= 0.0), "timestamps must be finite >= 0"
            if len(times) > 1:
                assert np.all(np.diff(times) > 0.0), "timestamps must be strictly increasing"
            assert abs(float(times[0]) - float(in_acc["min"][0])) < 1e-6
            assert abs(float(times[-1]) - float(in_acc["max"][0])) < 1e-6

            vals = read_accessor(gltf, bin_chunk, samp["output"])
            assert np.all(np.isfinite(vals)), "animation output contains non-finite values"
            expected_out = 3 * len(times) if interp == "CUBICSPLINE" else len(times)
            assert len(vals) == expected_out, "input/output sample count mismatch"
            if path_name == "rotation":
                assert out_acc["type"] == "VEC4"
                norms = np.linalg.norm(vals.astype(np.float64), axis=1)
                assert np.all(np.abs(norms - 1.0) < 1e-5), f"non-unit quaternions: {norms}"
                if len(vals) > 1:
                    dots = np.sum(vals[:-1].astype(np.float64) * vals[1:].astype(np.float64), axis=1)
                    assert np.all(dots >= 0.0), f"hemisphere flip in glTF quaternions: min dot={dots.min()}"
            else:
                assert out_acc["type"] == "VEC3"
                if path_name == "scale":
                    assert np.all(vals > 0.0), "scale channel must be positive"

    return {
        "meshes": len(gltf.get("meshes", [])),
        "nodes": len(nodes),
        "animations": len(anims),
        "channels": total_channels,
        "total_vol_m3": total_vol_m3,
    }


def run_cli(cmd: list[str], stdin_text: str | None = None) -> subprocess.CompletedProcess[str]:
    proc = subprocess.run(
        cmd,
        input=stdin_text,
        text=True,
        capture_output=True,
        cwd=str(ROOT),
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"Command failed (rc={proc.returncode}): {' '.join(cmd)}\nSTDOUT:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"
        )
    return proc


def main() -> None:
    if not NATIVE_BIN.exists():
        raise FileNotFoundError(
            f"Native binary missing at {NATIVE_BIN}. Build with `cargo build --release -p formion-cli` first."
        )

    print("=== Formion Core Independent Verification & Benchmark Suite ===")
    with tempfile.TemporaryDirectory(prefix="formion_verify_") as td:
        tmp = Path(td)

        # 1. Offline `doctor --json` Native & WASM parity (including exact JSON schema parity)
        nat_doc = json.loads(run_cli([str(NATIVE_BIN), "doctor", "--json"]).stdout)
        wasm_doc = json.loads(run_cli(WASM_CLI + ["doctor", "--json"]).stdout)
        assert nat_doc["ok"] and wasm_doc["ok"], (nat_doc, wasm_doc)
        assert set(nat_doc.keys()) == set(wasm_doc.keys()), (nat_doc.keys(), wasm_doc.keys())
        assert set(nat_doc["checks"].keys()) == set(wasm_doc["checks"].keys()), (nat_doc["checks"], wasm_doc["checks"])
        assert "blender" in nat_doc and "blender" in wasm_doc, (nat_doc, wasm_doc)
        print(
            f"[PASS] doctor parity: native={nat_doc['elapsed_ms']}ms, wasm={wasm_doc['elapsed_ms']}ms"
        )

        # 2. Multi-format independent geometry & volume verification (STL, OBJ, 3MF, STEP, GLB)
        # Plate 40x20x6 mm with r=5 mm through-bore (64 segs): exact vol ~ 40*20*6 - pi*25*6 = 4328.76 mm^3
        cad_script = """
units("mm")
plate = box(40, 20, 6, z0=0) | cut(cyl(5, 12, segs=64))
assert grounded(plate) and section_loops(plate, z=3) == 2
"""
        expected_vol_mm3 = 40.0 * 20.0 * 6.0 - (64 * 0.5 * 25.0 * math.sin(2.0 * math.pi / 64.0)) * 6.0
        for ext in ("stl", "obj", "3mf", "step", "glb"):
            nat_out = tmp / f"plate_native.{ext}"
            wasm_out = tmp / f"plate_wasm.{ext}"
            run_cli([str(NATIVE_BIN), "eval", "--out", str(nat_out)], cad_script)
            run_cli(WASM_CLI + ["eval", "--out", str(wasm_out)], cad_script)
            if ext == "stl":
                vn, tn = read_stl_binary(nat_out)
                vw, tw = read_stl_binary(wasm_out)
                rn = verify_manifold_mesh(vn, tn, "native.stl")
                rw = verify_manifold_mesh(vw, tw, "wasm.stl")
                assert abs(rn["volume"] - expected_vol_mm3) / expected_vol_mm3 < 1e-4, rn
                assert abs(rn["volume"] - rw["volume"]) < 1e-3, (rn, rw)
                assert rn["euler"] == 0, f"plate with 1 through-hole (genus 1) must have Euler V-E+F=0, got {rn['euler']}"
            elif ext == "obj":
                vn, tn = read_obj(nat_out)
                vw, tw = read_obj(wasm_out)
                rn = verify_manifold_mesh(vn, tn, "native.obj")
                rw = verify_manifold_mesh(vw, tw, "wasm.obj")
                assert abs(rn["volume"] - expected_vol_mm3) / expected_vol_mm3 < 1e-4
                assert abs(rn["volume"] - rw["volume"]) < 1e-3
                assert rn["euler"] == 0 and rw["euler"] == 0, (rn, rw)
            elif ext == "3mf":
                vn, tn, unit_n = read_3mf(nat_out)
                vw, tw, unit_w = read_3mf(wasm_out)
                assert unit_n == "millimeter" and unit_w == "millimeter"
                rn = verify_manifold_mesh(vn, tn, "native.3mf")
                rw = verify_manifold_mesh(vw, tw, "wasm.3mf")
                assert abs(rn["volume"] - expected_vol_mm3) / expected_vol_mm3 < 1e-4
                assert abs(rn["volume"] - rw["volume"]) < 1e-3
                assert rn["euler"] == 0 and rw["euler"] == 0, (rn, rw)
            elif ext == "step":
                sn = nat_out.read_text(encoding="utf-8")
                sw = wasm_out.read_text(encoding="utf-8")
                assert "ISO-10303-21;" in sn and "SI_UNIT(.MILLI.,.METRE.)" in sn and "CYLINDRICAL_SURFACE" in sn
                assert sn == sw, "Native and WASM STEP output must be byte-identical"
            elif ext == "glb":
                info_n = verify_gltf2_and_animations(nat_out, expect_anims=0)
                info_w = verify_gltf2_and_animations(wasm_out, expect_anims=0)
                assert abs(info_n["total_vol_m3"] * 1e9 - expected_vol_mm3) / expected_vol_mm3 < 1e-3
                assert abs(info_n["total_vol_m3"] - info_w["total_vol_m3"]) < 1e-11
        print(
            f"[PASS] Independent multi-format manifold + Euler (g=1, chi=0) + volume ({expected_vol_mm3:.2f} mm^3) + Native=WASM parity (STL/OBJ/3MF/STEP/GLB)"
        )

        # 3. Animated assembly glTF 2.0 + storyboard PNG + `--time` pose export parity (Native vs WASM)
        anim_script = """
units("mm")
base = box(40, 24, 4, z0=0)
lid = box(40, 24, 3, z0=4) | pivot((0, -12, 4))
gear = gear(16, m=1.5, h=4, bore=3) | move(55, 0, 2) | pivot((55, 0, 2))
anim("demo", lid, rot=[(0, (0, 0, 0)), (1.5, (105, 0, 0))], interp="smooth")
anim("demo", gear, rot=[(0, (0, 0, 0)), (1.5, (0, 0, 360))], interp="linear")
assert grounded(base) and anim_clear("demo", steps=20) >= 0.0
"""
        nat_glb = tmp / "anim_native.glb"
        wasm_glb = tmp / "anim_wasm.glb"
        nat_sb = tmp / "anim_native.png"
        wasm_sb = tmp / "anim_wasm.png"
        run_cli([str(NATIVE_BIN), "eval", "--scene", "--out", str(nat_glb), "--render", str(nat_sb), "--view", "anim", "--size", "256"], anim_script)
        run_cli(WASM_CLI + ["eval", "--scene", "--out", str(wasm_glb), "--render", str(wasm_sb), "--view", "anim", "--size", "256"], anim_script)

        gltf_n = verify_gltf2_and_animations(nat_glb, expect_anims=1)
        gltf_w = verify_gltf2_and_animations(wasm_glb, expect_anims=1)
        assert gltf_n["channels"] == 2 and gltf_w["channels"] == 2
        assert nat_sb.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        assert wasm_sb.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        # Verify `--time` posed multi-object 3MF (per-part manifoldness + volume parity) at t=0.75s
        nat_t = tmp / "posed_native.3mf"
        wasm_t = tmp / "posed_wasm.3mf"
        run_cli([str(NATIVE_BIN), "eval", "--scene", "--time", "0.75", "--out", str(nat_t)], anim_script)
        run_cli(WASM_CLI + ["eval", "--scene", "--time", "0.75", "--out", str(wasm_t)], anim_script)
        objs_n, unit_tn = read_3mf_objects(nat_t)
        objs_w, unit_tw = read_3mf_objects(wasm_t)
        assert unit_tn == "millimeter" and unit_tw == "millimeter"
        assert len(objs_n) == 3 and len(objs_w) == 3
        vol_tn = sum(verify_manifold_mesh(v, t, f"native_t0.75:obj{i}")["volume"] for i, (v, t) in enumerate(objs_n))
        vol_tw = sum(verify_manifold_mesh(v, t, f"wasm_t0.75:obj{i}")["volume"] for i, (v, t) in enumerate(objs_w))
        assert abs(vol_tn - vol_tw) < 1e-1, (vol_tn, vol_tw)
        print(
            f"[PASS] Independent glTF 2.0 animation validator (2 channels, unit hemisphere-aligned quats, strict f32 times, 0 extensions) + storyboard PNG + --time Native=WASM parity"
        )

        # 4. Diagnostic renderer views (`wire`, `section`, `section:x`, `section:y`, `scale`) visual & Native=WASM parity
        iso_ref = tmp / "diag_n_iso.png"
        run_cli([str(NATIVE_BIN), "render", "--scene", "--view", "iso", "--size", "256", "--out", str(iso_ref)], cad_script)
        iso_bytes = iso_ref.read_bytes()
        for v in ("wire", "section", "section:x", "section:y", "scale"):
            safe = v.replace(":", "_")
            pn = tmp / f"diag_n_{safe}.png"
            pw = tmp / f"diag_w_{safe}.png"
            run_cli([str(NATIVE_BIN), "render", "--scene", "--view", v, "--size", "256", "--out", str(pn)], cad_script)
            run_cli(WASM_CLI + ["render", "--scene", "--view", v, "--size", "256", "--out", str(pw)], cad_script)
            bn, bw = pn.read_bytes(), pw.read_bytes()
            assert bn.startswith(b"\x89PNG\r\n\x1a\n") and bw.startswith(b"\x89PNG\r\n\x1a\n")
            assert bn != iso_bytes, f"diagnostic view '{v}' must differ from iso"
            assert abs(len(bn) - len(bw)) / max(len(bn), 1) < 0.05, f"native vs wasm PNG drift on {v}: {len(bn)} vs {len(bw)}"
        print("[PASS] Diagnostic renderer views (`wire`, `section[:x|y]`, `scale`) visual & Native=WASM parity verified")

        # 5. Real end-to-end wall-clock benchmarks (5 runs each, median)
        def bench(label: str, cmd: list[str], script: str, runs: int = 5) -> float:
            samples = []
            for _ in range(runs):
                t0 = time.perf_counter()
                run_cli(cmd, script)
                samples.append((time.perf_counter() - t0) * 1000.0)
            samples.sort()
            med = samples[len(samples) // 2]
            print(f"  BENCH {label:<42s}: median={med:6.1f} ms (min={samples[0]:.1f} ms)")
            return med

        print("\n=== Real End-to-End Benchmarks (Native CLI cold process + engine) ===")
        bench("CSG holed flange + assert + GLB", [str(NATIVE_BIN), "eval", "--out", str(tmp / "b1.glb")], cad_script)
        bench("Animated assembly + anim_clear(20) + GLB", [str(NATIVE_BIN), "eval", "--scene", "--out", str(tmp / "b2.glb")], anim_script)
        bench("Animated assembly + 4-frame storyboard PNG", [str(NATIVE_BIN), "render", "--scene", "--view", "anim", "--size", "512", "--out", str(tmp / "b3.png")], anim_script)
        bench("Diagnostic section cutaway PNG (512px)", [str(NATIVE_BIN), "render", "--scene", "--view", "section", "--size", "512", "--out", str(tmp / "b4.png")], cad_script)
        print("\nALL INDEPENDENT CHECKS PASSED.")


if __name__ == "__main__":
    main()
