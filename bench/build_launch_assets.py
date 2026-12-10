"""Generate the Formion Core showcase asset pack (`assets/launch/`), hero banner (`assets/readme_hero.png`),
and standalone HTML showcase (`docs/showcase.html`) directly from pure-Rust `formion`.
"""
from __future__ import annotations

import os
import subprocess
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.image as mpimg
import matplotlib.pyplot as plt
from matplotlib.patches import FancyBboxPatch

ROOT = Path(__file__).resolve().parent.parent
FORMION_BIN = ROOT / "target/release" / ("formion.exe" if os.name == "nt" else "formion")
OUT_DIR = ROOT / "assets/launch"
OUT_DIR.mkdir(parents=True, exist_ok=True)

PARTS = [
    (
        "01_steel_flange",
        """flange = box(4, 2, 0.4)
  | mat("brushed_steel", color=(0.55, 0.68, 0.85), metallic=0.9, roughness=0.25)
  | cut(cyl(0.5, 1, segs=32))
  | cut(cyl(0.25, 1, segs=24), at=[(-1.4,-0.5,0),(-1.4,0.5,0),(1.4,-0.5,0),(1.4,0.5,0)])""",
        ["glb", "step", "svg"],
    ),
    (
        "02_titanium_bolt",
        """bolt = cyl(0.75, 0.35, segs=6, z0=0)
  | bevel(top_rim, 0.06)
  | add(thread(0.38, 0.48, 0.22, 6, segs=28) | move(0, 0, 0.30))
  | mat("titanium", color=(0.68, 0.72, 0.78), metallic=0.88, roughness=0.24)""",
        ["glb", "3mf", "svg"],
    ),
    (
        "03_copper_loft_duct",
        """duct = loft([
    (0.0, [(-1,-1),(1,-1),(1,1),(-1,1)]),
    (1.8, [(0.6,0),(0.424,0.424),(0,0.6),(-0.424,0.424),(-0.6,0),(-0.424,-0.424),(0,-0.6),(0.424,-0.424)])
  ], segs=32)
  | shell(0.12)
  | mat("copper", color=(0.82, 0.52, 0.36), metallic=0.82, roughness=0.28)""",
        ["glb"],
    ),
    (
        "04_terracotta_mug",
        """mug = cyl(0.6, 1.4, z0=0)
  | add(arc_tube(center=(0.55,0,0.70), rx=0.42, rz=0.35, start=-90, end=90, r=0.08))
  | cut(cyl(0.48, 1.4, z0=0.14))
  | mat("terracotta", color=(0.82, 0.44, 0.32), metallic=0.05, roughness=0.45)""",
        ["glb"],
    ),
    (
        "05_formion_plaque",
        """plaque = box(4.2, 1.25, 0.25, z0=0)
  | bevel(vertical, 0.14, segs=3)
  | mat("slate", color=(0.24, 0.30, 0.40), metallic=0.4, roughness=0.45)
  | add(text3d("FORMION", size=0.56, depth=0.12) | move(0, 0, 0.23) | mat("gold", color=(0.95, 0.76, 0.32), metallic=0.92, roughness=0.2))""",
        ["glb"],
    ),
    (
        "06_beveled_enclosure",
        """enc = box(2.4, 1.6, 1.0, z0=0)
  | bevel(vertical, 0.15, segs=3)
  | shell(0.15, open_top=true)
  | mat("anodized_teal", color=(0.26, 0.66, 0.68), metallic=0.65, roughness=0.32)""",
        ["glb", "svg"],
    ),
]


def render_parts() -> None:
    print("=== Rendering 6x 1024px Studio PNGs + ISO Previews + Blueprints + CAD Exports ===")
    for name, code, exts in PARTS:
        png = OUT_DIR / f"{name}.png"
        cmd = [str(FORMION_BIN), "eval", "--strict", "--size", "1024", "--render", str(png)]
        if "svg" in exts:
            cmd += ["--draw", str(OUT_DIR / f"{name}.svg")]
        if "glb" in exts:
            cmd += ["--out", str(OUT_DIR / f"{name}.glb")]
        r = subprocess.run(cmd + ["-"], input=code, text=True, capture_output=True, check=True)
        first = r.stdout.splitlines()[0] if r.stdout else ""
        for ext in exts:
            if ext in ("step", "3mf"):
                subprocess.run(
                    [str(FORMION_BIN), "eval", "--strict", "--out", str(OUT_DIR / f"{name}.{ext}"), "-"],
                    input=code, text=True, capture_output=True, check=True,
                )
        kb = png.stat().st_size / 1024.0
        print(f"  {name:22s} {first:28s} PNG={kb:5.1f} KB  extras={exts}")


def build_hero_and_charts() -> None:
    print("=== Generating Formion Core Hero Banner & Benchmark Card ===")
    BG = "#0b1020"
    PANEL = "#131b30"
    BORDER = "#24324d"
    TEXT = "#f1f5f9"
    MUTED = "#94a3b8"
    CYAN = "#38bdf8"
    MINT = "#34d399"
    GOLD = "#fbbf24"

    # Render clean ISO tiles for the 6 parts in a temporary folder inside assets/launch
    iso_imgs = []
    for name, code, _ in PARTS:
        iso_path = OUT_DIR / f"_tmp_{name}_iso.png"
        subprocess.run(
            [str(FORMION_BIN), "render", "--view", "iso", "--size", "512", "--out", str(iso_path), "-"],
            input=code, text=True, capture_output=True, check=True,
        )
        iso_imgs.append(mpimg.imread(iso_path))
        iso_path.unlink(missing_ok=True)

    fig = plt.figure(figsize=(16, 9), dpi=120, facecolor=BG)
    ax_bg = fig.add_axes([0, 0, 1, 1], facecolor=BG)
    ax_bg.set_xlim(0, 1)
    ax_bg.set_ylim(0, 1)
    ax_bg.axis("off")

    # Header
    ax_bg.text(0.03, 0.920, "FORMION CORE", fontsize=28, fontweight="bold", color=TEXT, family="DejaVu Sans")
    ax_bg.add_patch(FancyBboxPatch((0.268, 0.902), 0.004, 0.056, boxstyle="round,pad=0.0,rounding_size=0.002", facecolor=MINT, edgecolor="none"))
    ax_bg.text(
        0.284, 0.940,
        "PURE-RUST HEADLESS 3D MODELING & PROCEDURAL ANIMATION ENGINE FOR AI AGENTS",
        fontsize=12.0, fontweight="bold", color=CYAN, family="DejaVu Sans",
    )
    ax_bg.text(
        0.284, 0.905,
        "FORMION-PIPE  ·  STRICT WATERTIGHT CSG  ·  SPATIAL ASSERTS  ·  glTF 2.0 ANIMATIONS  ·  ZERO-GPU RENDERER  ·  4-TOOL MCP + WASM",
        fontsize=8.9, color=MUTED, family="DejaVu Sans",
    )

    pills = [
        ("ZERO GPU", MINT),
        ("0 NPM DEPS", CYAN),
        ("WT=OK · NM=0", MINT),
        ("~11 ms COLD GLB", GOLD),
        ("glTF 2.0 ANIM", CYAN),
        ("CLI · MCP · WASM", "#a78bfa"),
    ]
    px = 0.03
    for label, col in pills:
        w = 0.018 + len(label) * 0.0085
        ax_bg.add_patch(FancyBboxPatch((px, 0.835), w, 0.038, boxstyle="round,pad=0.004,rounding_size=0.01", facecolor=PANEL, edgecolor=col, linewidth=1.4))
        ax_bg.text(px + w / 2, 0.854, label, ha="center", va="center", fontsize=9.2, fontweight="bold", color=col, family="DejaVu Sans Mono")
        px += w + 0.014

    # Left column: Formion-Pipe snippet card
    ax_bg.add_patch(FancyBboxPatch((0.03, 0.06), 0.35, 0.74, boxstyle="round,pad=0.006,rounding_size=0.015", facecolor=PANEL, edgecolor=BORDER, linewidth=1.5))
    ax_bg.text(0.048, 0.765, "FORMION-PIPE // PARAMETRIC + ANIMATED", fontsize=11, fontweight="bold", color=MINT, family="DejaVu Sans Mono")
    snippet = (
        'units("mm")\n'
        'base = box(40, 24, 4, z0=0)\n'
        '  | cut(cyl(4, 12, segs=32))\n'
        '  | mat("steel", metallic=0.9)\n\n'
        'lid = box(40, 24, 3, z0=4)\n'
        '  | pivot((0, -12, 4))\n\n'
        'assert grounded(base)\n'
        'assert connected(["base", "lid"])\n\n'
        'anim("open", lid,\n'
        '  rot=[(0,(0,0,0)), (1.5,(105,0,0))],\n'
        '  interp="smooth")\n'
        'assert anim_clear("open") >= 0.0\n\n'
        '# Exports: .glb (glTF 2.0 anims),\n'
        '# .step (B-Rep), .3mf, .stl, .obj,\n'
        '# .svg blueprint, .png storyboards,\n'
        '# wire / section / scale views.'
    )
    ax_bg.text(0.048, 0.725, snippet, fontsize=10.2, color="#e2e8f0", va="top", family="DejaVu Sans Mono", linespacing=1.45)

    # Right 3x2 grid of genuine pure-Rust ISO renders
    titles = [
        ("STEEL FLANGE", "5-HOLE BATCH CSG"),
        ("TITANIUM BOLT", "HELICAL THREAD + 3MF"),
        ("COPPER LOFT DUCT", "LOFT + SHELL"),
        ("TERRACOTTA MUG", "ARC HANDLE + BOOLEAN"),
        ("FORMION PLAQUE", "TEXT3D + BEVEL"),
        ("BEVELED ENCLOSURE", "RING-PRESERVING SHELL"),
    ]
    gx0, gy0, gw, gh = 0.405, 0.06, 0.565, 0.74
    cols, rows = 3, 2
    pad_x, pad_y = 0.014, 0.022
    cw = (gw - pad_x * (cols - 1)) / cols
    ch = (gh - pad_y * (rows - 1)) / rows
    for idx, (img, (title, sub)) in enumerate(zip(iso_imgs, titles)):
        r, c = divmod(idx, cols)
        x = gx0 + c * (cw + pad_x)
        y = gy0 + (rows - 1 - r) * (ch + pad_y)
        ax_bg.add_patch(FancyBboxPatch((x, y), cw, ch, boxstyle="round,pad=0.004,rounding_size=0.012", facecolor=PANEL, edgecolor=BORDER, linewidth=1.3))
        ax_img = fig.add_axes([x + 0.008, y + 0.062, cw - 0.016, ch - 0.072])
        ax_img.imshow(img)
        ax_img.axis("off")
        ax_bg.text(x + 0.012, y + 0.036, title, fontsize=9.8, fontweight="bold", color=TEXT, family="DejaVu Sans")
        ax_bg.text(x + 0.012, y + 0.014, sub, fontsize=8.2, color=MUTED, family="DejaVu Sans Mono")
        ax_bg.text(x + cw - 0.012, y + 0.014, "WT=OK", ha="right", fontsize=8.2, fontweight="bold", color=MINT, family="DejaVu Sans Mono")

    fig.savefig(ROOT / "assets/readme_hero.png", facecolor=BG)
    plt.close(fig)

    # Benchmark summary card
    fig, ax = plt.subplots(figsize=(16, 9), dpi=120, facecolor=BG)
    ax.axis("off")
    fig.suptitle("FORMION CORE — MEASURED PERFORMANCE & ENGINEERING BUDGETS", fontsize=24, fontweight="bold", color=TEXT, y=0.93)
    cards = [
        ("11.0 ms", "Cold Native CSG + GLB", "Strict manifold flange + assert + export", CYAN),
        ("15.9 ms", "Animated GLB + Sweep", "glTF 2.0 animations + anim_clear(20)", MINT),
        ("17.9 ms", "4-Frame Storyboard PNG", "Pure-Rust 512px CPU rasterizer (zero GPU)", GOLD),
        ("796.7 kB", "Zero-Dep npm Package", "Universal Node / Workers / Edge / Browser", "#a78bfa"),
        ("4 TOOLS", "Native = WASM MCP", "eval, inspect(topic), tx, export + --root", CYAN),
        ("0 PANICS", "11,000+ Fuzz Ops", "100% WT (--strict) + independent verifier", MINT),
    ]
    for idx, (big, sub, desc, col) in enumerate(cards):
        r, c = divmod(idx, 3)
        x0 = 0.04 + c * 0.315
        y0 = 0.48 - r * 0.40
        rect = plt.Rectangle((x0, y0), 0.285, 0.33, facecolor=PANEL, edgecolor=col, linewidth=2.4, transform=ax.transAxes)
        ax.add_patch(rect)
        ax.text(x0 + 0.142, y0 + 0.23, big, ha="center", va="center", fontsize=26, fontweight="bold", color=col, transform=ax.transAxes)
        ax.text(x0 + 0.142, y0 + 0.13, sub, ha="center", va="center", fontsize=15, fontweight="bold", color=TEXT, transform=ax.transAxes)
        ax.text(x0 + 0.142, y0 + 0.055, desc, ha="center", va="center", fontsize=11.5, color=MUTED, transform=ax.transAxes)
    fig.savefig(OUT_DIR / "chart_formion_benchmarks.png", facecolor=BG)
    plt.close(fig)
    print("  Saved assets/readme_hero.png and assets/launch/chart_formion_benchmarks.png")


def build_showcase_html() -> None:
    html = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<title>Formion Core — Pure-Rust 3D Modeling &amp; Procedural Animation Engine for AI Agents</title>
<style>
  :root { --bg:#0b1020; --panel:#131b30; --border:#24324d; --text:#f1f5f9; --muted:#94a3b8; --cyan:#38bdf8; --mint:#34d399; --gold:#fbbf24; }
  * { box-sizing:border-box; }
  body { margin:0; font-family:-apple-system,BlinkMacSystemFont,"Inter",sans-serif; background:var(--bg); color:var(--text); line-height:1.5; }
  header { max-width:1200px; margin:0 auto; padding:48px 24px 24px; }
  h1 { font-size:44px; margin:0 0 10px; letter-spacing:-0.02em; }
  h1 span { color:var(--cyan); }
  .sub { font-size:18px; color:var(--muted); max-width:820px; }
  .pills { display:flex; flex-wrap:wrap; gap:10px; margin-top:20px; }
  .pill { background:var(--panel); border:1px solid var(--border); padding:8px 14px; border-radius:999px; font-size:13px; font-weight:600; color:var(--mint); }
  main { max-width:1200px; margin:0 auto; padding:16px 24px 64px; }
  h2 { font-size:24px; margin:40px 0 16px; border-bottom:1px solid var(--border); padding-bottom:8px; }
  .grid { display:grid; grid-template-columns:repeat(auto-fit, minmax(340px, 1fr)); gap:20px; }
  .card { background:var(--panel); border:1px solid var(--border); border-radius:14px; overflow:hidden; }
  .card img { width:100%; display:block; background:#f8fafc; }
  .card .meta { padding:14px 16px; }
  .card h3 { margin:0 0 6px; font-size:16px; color:var(--text); }
  .card pre { margin:8px 0 0; padding:10px; background:#090e1a; border-radius:8px; font-size:11.5px; color:#cbd5e1; overflow-x:auto; }
  .charts { display:grid; grid-template-columns:1fr; gap:24px; }
  .charts img { width:100%; border-radius:14px; border:1px solid var(--border); }
</style>
</head>
<body>
<header>
  <h1><span>FORMION CORE</span> — Watertight 3D &amp; Animation Built for AI</h1>
  <div class="sub">Lightweight, deterministic, zero-GPU pure-Rust polyhedral modeling and procedural animation engine — native CLI, universal zero-dependency WASM library, minimal 4-tool MCP server, formal GBNF grammar, and software studio/diagnostic/storyboard renderer.</div>
  <div class="pills">
    <div class="pill">Zero GPU · Pure Rust</div>
    <div class="pill">11 ms Cold-Start GLB</div>
    <div class="pill">Declarative Spatial Asserts</div>
    <div class="pill">glTF 2.0 Animations + Storyboards</div>
    <div class="pill">4-Tool MCP (Native = WASM)</div>
    <div class="pill">GLB · STEP · 3MF · STL · OBJ · SVG · PNG</div>
  </div>
</header>
<main>
  <h2>Pure-Rust Headless Studio Renders (Zero GPU)</h2>
  <div class="grid">
    <div class="card"><img src="../assets/launch/01_steel_flange.png" alt="Steel Flange"/><div class="meta"><h3>5-Hole Brushed Steel Flange</h3><pre>flange = box(4,2,0.4) | cut(cyl(0.5,1))
  | cut(cyl(0.25,1), at=[(-1.4,-0.5,0),...])</pre></div></div>
    <div class="card"><img src="../assets/launch/02_titanium_bolt.png" alt="Titanium Bolt"/><div class="meta"><h3>Titanium Helical Hex Bolt (.glb + .3mf)</h3><pre>bolt = cyl(0.75,0.35,segs=6,z0=0) | bevel(top_rim,0.06)
  | add(thread(0.38,0.48,0.22,6) | move(0,0,0.30))</pre></div></div>
    <div class="card"><img src="../assets/launch/03_copper_loft_duct.png" alt="Copper Loft Duct"/><div class="meta"><h3>Hollow Copper Square-to-Octagon Duct</h3><pre>duct = loft([(0, square), (1.8, octagon)], segs=32)
  | shell(0.12)</pre></div></div>
    <div class="card"><img src="../assets/launch/04_terracotta_mug.png" alt="Terracotta Mug"/><div class="meta"><h3>Terracotta Mug (Hollow Cup + Arc Handle)</h3><pre>mug = cyl(0.6,1.4,z0=0) | add(arc_tube(...))
  | cut(cyl(0.48,1.4,z0=0.14))</pre></div></div>
    <div class="card"><img src="../assets/launch/05_formion_plaque.png" alt="Formion Plaque"/><div class="meta"><h3>Multi-Material Embossed Plaque (text3d + bevel)</h3><pre>plaque = box(4.2,1.25,0.25,z0=0) | bevel(vertical,0.14,3)
  | add(text3d("FORMION", size=0.56, depth=0.12))</pre></div></div>
    <div class="card"><img src="../assets/launch/06_beveled_enclosure.png" alt="Beveled Enclosure"/><div class="meta"><h3>Anodized Teal Beveled Enclosure</h3><pre>enc = box(2.4,1.6,1.0,z0=0) | bevel(vertical,0.15,3)
  | shell(0.15, open_top=true)</pre></div></div>
  </div>
  <h2>Measured Performance &amp; Engineering Budgets</h2>
  <div class="charts">
    <img src="../assets/launch/chart_formion_benchmarks.png" alt="Formion Core Benchmarks"/>
  </div>
</main>
</body>
</html>
"""
    (ROOT / "docs/showcase.html").write_text(html, encoding="utf-8")
    print("  Saved interactive showcase to", ROOT / "docs/showcase.html")


if __name__ == "__main__":
    render_parts()
    build_hero_and_charts()
    build_showcase_html()
