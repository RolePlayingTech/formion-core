//! formion-lang: Parsers and transactional evaluators for Formion's modeling languages.
//!
//! - `pipeline` (`Formion-Pipe`, default): Declarative pipe notation
//!   (`name = prim(...) | op(...)`) with named keyword arguments and semantic selectors.
//! - `compact` (`Formion-DSL`): Positional line-oriented notation
//!   (`new f box 4 2 .4` / `sub f cyl .5 1 @ ...`).

pub mod compact;
pub mod pipeline;

use formion_core::{Observation, Scene, SceneError};
use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

/// Typed error returned by `eval_script_typed`, eliminating string-sniffing at CLI/server boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LangError {
    InvariantViolation {
        context: String,
        part: String,
        reason: String,
    },
    Message(String),
}

impl LangError {
    pub fn from_scene(context: impl Into<String>, err: SceneError) -> Self {
        let context = context.into();
        match err {
            SceneError::InvariantViolation { part, reason } => Self::InvariantViolation {
                context,
                part,
                reason,
            },
            other => Self::Message(format!("{context}: {other}")),
        }
    }

    pub fn is_invariant_violation(&self) -> bool {
        matches!(self, Self::InvariantViolation { .. })
    }
}

impl fmt::Display for LangError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvariantViolation {
                context,
                part,
                reason,
            } => write!(
                f,
                "{context}: invariant violation on '{part}': {reason} (auto-rolled back)"
            ),
            Self::Message(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for LangError {}

impl From<String> for LangError {
    fn from(s: String) -> Self {
        Self::Message(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Pipe,
    Compact,
}

impl Dialect {
    pub fn parse_name(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "pipe" | "formion-pipe" | "a" | "default" => Ok(Self::Pipe),
            "compact" | "dsl" | "formion-dsl" | "b" => Ok(Self::Compact),
            _ => Err(format!("unknown dialect '{s}' (use 'pipe' or 'compact')")),
        }
    }
}

/// Evaluate a script in the chosen dialect against a Scene, returning a compact Observation.
/// On any error, the Scene is automatically rolled back to its pre-eval state (transactional!).
pub fn eval_script(scene: &mut Scene, dialect: Dialect, src: &str) -> Result<Observation, String> {
    eval_script_typed(scene, dialect, src).map_err(|e| e.to_string())
}

/// Typed variant of [`eval_script`] returning [`LangError`] so callers can distinguish
/// strict invariant violations without substring sniffing.
pub fn eval_script_typed(
    scene: &mut Scene,
    dialect: Dialect,
    src: &str,
) -> Result<Observation, LangError> {
    eval_script_with_unit_typed(scene, dialect, src, None)
}

/// Apply an optional starting unit inside the same undo/rollback boundary as the script.
pub fn eval_script_with_unit(
    scene: &mut Scene,
    dialect: Dialect,
    src: &str,
    unit: Option<formion_core::Unit>,
) -> Result<Observation, String> {
    eval_script_with_unit_typed(scene, dialect, src, unit).map_err(|e| e.to_string())
}

/// Typed variant of [`eval_script_with_unit`] using `Scene::with_transaction`.
pub fn eval_script_with_unit_typed(
    scene: &mut Scene,
    dialect: Dialect,
    src: &str,
    unit: Option<formion_core::Unit>,
) -> Result<Observation, LangError> {
    #[cfg(not(target_arch = "wasm32"))]
    let t0 = Instant::now();
    let prev = scene.invariants_map();
    scene.with_transaction(|sc| {
        if let Some(unit) = unit {
            sc.unit = unit;
        }
        sc.take_notes();
        sc.take_warnings();
        match dialect {
            Dialect::Pipe => pipeline::eval_pipe_typed(sc, src),
            Dialect::Compact => compact::eval_compact(sc, src).map_err(|e| {
                if is_invariant_violation_err(&e) {
                    LangError::InvariantViolation {
                        context: String::new(),
                        part: String::new(),
                        reason: e,
                    }
                } else {
                    LangError::Message(e)
                }
            }),
        }
    })?;
    #[cfg(not(target_arch = "wasm32"))]
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    #[cfg(target_arch = "wasm32")]
    let ms = 0.0;
    Ok(scene.observe(ms, Some(&prev)))
}

/// Returns true when an `eval_script` error string originated from a strict manifold/invariant
/// violation (`SceneError::InvariantViolation`), so CLIs can exit with the documented code `3`.
pub fn is_invariant_violation_err(err: &str) -> bool {
    err.contains("invariant violation on '")
}

/// Formal GBNF grammar for zero-syntax-error constrained decoding (llama.cpp / XGrammar / vLLM).
pub const SPEC_PIPE_GBNF: &str = include_str!("../../../grammar/formion_pipe.gbnf");

/// Concise reference for Formion-Pipe (~485 o200k tokens).
/// Keeps core MCP tool schemas strictly under 800 tokens; advanced topics load on demand via `spec_topic`.
pub const SPEC_PIPE: &str = r#"Formion-Pipe (Z-up, watertight, default m; scalars persist):
name = expr | op (multi-line |; _tmp local; del("name"); def f(a=1)=expr; [e for i in range(n)] (a mesh list pipes as its union; add/cut/union([..])); math +-*/ sqrt sin cos tan asin acos atan atan2 abs pi; last exports; pass --scene (CLI) or scene=true (MCP) to export/render ALL parts).
Prims (at=(x,y,z)|[...], z0=Z, rot=(rx,ry,rz)):
box(sx,sy,sz) cyl(r,h,segs=32,axis=z) [6:k*60deg] cone(r0,r1,h,segs=32) sphere(r,segs=32,rings=) torus(R,r,segs=32,rings=) pipe(ro,ri,h)
revolve([(r,z),...],segs=32) extrude2d([(x,y),...],z0,z1,holes=) loft([(z,[(x,y),...]),...],t=0) sheet([[(x,y,z),...],...],t=0.02,closed=false) gear(z,m=,h=,bore=)
arc_tube(center=,rx=,rz=,start=-90,end=90,r=) tube([(x,y,z),...],r=) thread(r0,r1,pitch,turns) text3d("T",height=,depth=)
Ops (| or op(m,...); add/cut take at=):
add(b,at=) cut(b,at=) intersect(b) mirror(x|y|z) array(n,step) radial(n,r=,axis=z) shell(t,open_top=true) subsurf(levels=1,crease=false)
bevel(edges,w,segs=1) [vertical|top_rim|bottom_rim|outer_rim|sharp|all] extrude(faces,d) inset(faces,amt,depth=0) [top|bottom|sides|all]
move(x,y,z) rot(rx,ry,rz) scale(sx,sy,sz) align(x|y|z,min|center|max,val) on(base) align_z0(z)
mat(name,color=(r,g,b[,a]),metallic=0,roughness=0.5,alpha=1,emissive=(r,g,b),transmission=0,double_sided=false) color(r,g,b[,a]) smooth(angle=35) flat() group(path) inst(p,at=,rot=,group=) units("mm") [m|cm|mm|um|in|ft] clearance(a,b) section(part,z) features(part)
Topics (inspect): deform(solidify,deform) curves(bezier,nurbs,sweep) uv(unwrap,decimate,vcolor) remesh(remesh,bisect,load) scene(group,inst) assert(assert,grounded,connected,swing_clear,slide_clear) anim(anim,anim_couple,anim_clear) stdlib(macros)"#;

/// Compact 1-line usage signature for progressive-topic ops, attached inline on errors to save an `inspect(topic=...)` turn.
pub fn op_usage_hint(name: &str) -> Option<&'static str> {
    match name {
        "solidify" => Some("solidify(t, offset=-1.0, open_top=false)"),
        "deform" => Some("deform(\"bend\"|\"twist\"|\"taper\", axis=x|y|z, angle=45, factor=0.5, subdivs=0) | deform(\"curve\", path=[(x,y,z),...], axis=x|y|z) | deform(\"lattice\", corners=[8 pts])"),
        "bezier" => Some("bezier([(x,y,z),...], segs=24)"),
        "nurbs" | "bspline" => Some("nurbs([(x,y,z),...], degree=3, segs=32, weights=)"),
        "sweep" => Some("sweep(profile2d, path3d, scale_end=1.0, twist=0.0, closed=false)"),
        "unwrap" | "uv" => Some("unwrap(angle=45, margin=0.01)"),
        "vcolor" | "bake_color" => Some("vcolor(color=(r,g,b), low=, high=, axis=z, sun=(x,y,z), shadow=, ambient=0.35, steps=0, ao=0, faces=, multiply=false)"),
        "decimate" | "lod" => Some("decimate(ratio=0.5, faces=)"),
        "remesh" => Some("remesh(voxel_size=0.0)"),
        "bisect" => Some("bisect(normal=(0,0,1), offset=0.0, clear_inner=false)"),
        "load_scene" => Some("load_scene(\"path.glb\", yup=)"),
        "load_solid" => Some("load_solid(\"path.glb\", yup=)"),
        "load" | "import" => Some("load(\"path.glb|obj|stl\", yup=)"),
        "group" => Some("group(\"parent/child\") or group(\"parent/child\", [\"a\", \"b\"])"),
        "inst" | "instance" => Some("inst(proto, at=[(x,y,z),...], rot=[(rx,ry,rz),...], scale=, group=, name=)"),
        "grounded" => Some("grounded(part, z=0.0, tol=1e-4)"),
        "connected" => Some("connected([\"a\", \"b\"], tol=1e-4) or connected(tol=1e-4)"),
        "intersects" => Some("intersects(a, b)"),
        "section_loops" => Some("section_loops(part, z=0.0)"),
        "section_area" => Some("section_area(part, z=0.0)"),
        "volume" => Some("volume(part)"),
        "swing_clear" => Some("swing_clear(part, obstacle, origin=(0,0,0), axis=z, deg=90, steps=16, tol=0.0)"),
        "slide_clear" => Some("slide_clear(part, obstacle, dir=x, dist=10, steps=16, tol=0.0)"),
        "anim" => Some("anim(\"clip\", target, move=[(t,(dx,dy,dz)),...], rot=[(t,(rx,ry,rz)),...], scale=[(t,s|(sx,sy,sz)),...], interp=\"linear\"|\"step\"|\"smooth\"|\"ease_in\"|\"ease_out\")"),
        "anim_couple" => Some("anim_couple(\"clip\", follower, driver, ratio=-0.5, from=\"rot\"|\"move\", to=\"rot\"|\"move\", from_axis=z, axis=z, offset=(0,0,0))"),
        "anim_clear" => Some("anim_clear(\"clip\", [a, b], steps=16)"),
        _ => None,
    }
}

/// Progressive on-demand domain specs (loaded only when requested).
pub fn spec_topic(topic: &str) -> Result<&'static str, String> {
    match topic.trim().to_lowercase().as_str() {
        "deform" => Ok(
            "Formion-Pipe // Deform & Solidify:\n\
             - `solidify(t, offset=-1.0, open_top=false)` — true vertex-normal offset shell (safe on concave/curved shapes)\n\
             - `deform(\"bend\"|\"twist\"|\"taper\", axis=x|y|z, angle=45, factor=0.5, subdivs=0)` — auto-subdivides & deforms\n\
             - `deform(\"curve\", path=[(x,y,z),...], axis=x|y|z)` — parallel-transport curve warp (accepts `bezier()`/`nurbs()`)\n\
             - `deform(\"lattice\", corners=[8 Vec3 points in (x,y,z) bit order: 000,100,010,110,001,101,011,111])` — trilinear 3D FFD cage"
        ),
        "curves" => Ok(
            "Formion-Pipe // Curves & Sketch Holes:\n\
             - `bezier([(x,y,z),...], segs=24)` -> returns 3D path list for `tube()`, `sweep()`, `deform(\"curve\")`\n\
             - `nurbs([(x,y,z),...], degree=3, segs=32, weights=)` -> clamped Cox-de Boor NURBS 3D path\n\
             - `extrude2d(outer, z0, z1, holes=[[(x,y),...], ...])` -> watertight extrusion with inner holes (no booleans)\n\
             - `sweep(profile2d, path3d, scale_end=1.0, twist=0.0, closed=false)` -> tapered/twisted 3D rail sweep"
        ),
        "uv" | "normals" => Ok(
            "Formion-Pipe // Smooth Normals & LSCM UVs:\n\
             - `smooth(angle=35, weighted=true)` / `flat()` — auto-smooth & area/angle-weighted normals in GLB\n\
             - Bare `smooth(50)` or bare `flat()` (no part) changes the default for every part that never calls `smooth()`/`flat()`\n\
             - `unwrap(angle=45, margin=0.01)` — pure-Rust LSCM conformal UV unwrap + MaxRects atlas pack into [0,1]^2\n\
             - `vcolor(color=, low=, high=, axis=z, sun=, shadow=, ambient=0.35, steps=0, ao=0, faces=, multiply=false)` — bake per-corner vertex colors (gradients, directional/toon ramps, base/underside AO) exported as glTF 2.0 `COLOR_0`\n\
             - `decimate(ratio=0.5, faces=)` — Link-Condition QEM LOD reduction keeping WT=ok NM=0"
        ),
        "remesh" => Ok(
            "Formion-Pipe // Remesh, Bisect & Import:\n\
             - `remesh(voxel_size=0.0)` — Surface Nets voxel remesh (0 = auto diag/28; heals dirty/multi-shell meshes to watertight)\n\
             - `bisect(normal=(0,0,1), offset=0.0, clear_inner=false)` — exact watertight half-space plane cut + planar cap\n\
             - `load(\"path.glb|obj|stl\")` — import external 3D asset (or uploaded key in formion-server)\n\
             - `features(part)` — compile & cache compact CAD facts (planes, bores/bosses, symmetry, wall thickness)"
        ),
        "scene" => Ok(
            "Formion-Pipe // Multi-Object Scene Graph, Hierarchy & Instancing:\n\
             - `part = expr | group(\"pavilion/drum\")` or `group(\"pavilion/drum\", [\"a\", \"b\"])` — build nested glTF parent/child node hierarchies with zero booleans.\n\
             - `inst(proto, at=[(x,y,z),...], rot=[(rx,ry,rz),...], scale=..., group=\"pavilion/grille\", name=\"bar\")` — spawn lightweight instances sharing 1 `Arc<PolyMesh>` prototype (O(1) RAM, 1-line observe summary, shared glTF mesh).\n\
             - Automatic O(V) GLB deduplication also collapses identical/translated/rotated/scaled parts into 1 shared glTF mesh automatically.\n\
             - Engine-ready GLB nodes: bare `pivot(\"base\"|\"center\"|\"origin\")` sets every node's origin (geometry is stored relative to it; world placement unchanged); per part `| pivot(\"base\")` or a hinge point `| pivot((x,y,z))` (set last). A scene that uses pivots keeps one mesh per part (no deduplication).\n\
             - Pass `scene: true` to MCP `export` (or `--scene` in `formion eval` / `formion render` / `formion draw`) to export ALL named parts & instances together (`.glb`/`.blend` hierarchy, `.obj` `o <name>` groups, multi-`<object>` `.3mf`, multi-solid `.step`, combined `.stl`, and full-scene `.png`/`.svg` previews). Without `--scene`, only the last-modified part exports.\n\
             - Prefix temporary/helper meshes with `_` (e.g. `_bar = ...`) so they stay local and do not appear in `scene.parts` or `scene: true` exports; remove an existing named part or instance set with `del(\"name\")`."
        ),
        "assert" => Ok(
            "Formion-Pipe // Declarative Spatial Assertions & Kinematic Clearance Sweeps:\n\
             - `assert <bool_expr> [, \"msg\"]` or `assert(<bool_expr> [, \"msg\"])` — transactional contract; on failure reports exact observed/expected/delta + query notes and auto-rolls back the eval.\n\
             - Comparisons & boolean logic: `==`, `!=`, `<`, `<=`, `>`, `>=`, `and`, `or`, `not`.\n\
             - `grounded(part, z=0.0, tol=1e-4)` -> bool (checks `|bbox.min.z - z| <= tol`)\n\
             - `connected([\"a\",\"b\"]|[a,b], tol=1e-4)` or `connected(tol=1e-4)` -> bool (single connected contact component across active parts)\n\
             - `intersects(a, b)` -> bool (true only on volumetric interpenetration; false on flush mating contact)\n\
             - `clearance(a, b)` -> min surface distance (`0.0` if touching/intersecting)\n\
             - `section_loops(part, z=0.0)` / `section_area(part, z=0.0)` / `volume(part)` -> scalar cross-section & signed volume queries\n\
             - `swing_clear(part, obstacle, origin=(0,0,0), axis=z, deg=90, steps=16, tol=0.0)` -> min clearance across revolute sweep (`-1` on collision, `0` flush, `>0` clear; defaults `origin` to `part`'s `| pivot(...)` when set)\n\
             - `slide_clear(part, obstacle, dir=x, dist=10, steps=16, tol=0.0)` -> min clearance across prismatic slide sweep (`-1` on collision)"
        ),
        "anim" => Ok(
            "Formion-Pipe // Deterministic Rigid & Kinematic Procedural Animation:\n\
             - `anim(\"open\", lid, rot=[(0,(0,0,0)), (1.5,(110,0,0))], move=[...], scale=[...], interp=\"linear\"|\"step\"|\"smooth\"|\"ease_in\"|\"ease_out\")` -> returns clip duration (s).\n\
               * Target can be a named part identifier (`lid`, pivots around its `| pivot(...)`) or a hierarchical group path (`\"robot/arm\"`, moves all child parts/instances).\n\
               * Multiple `anim(\"open\", part2, ...)` calls compose synchronized tracks into the same clip; multi-turn spins (e.g. `0..360` deg) auto-subdivide cleanly for shortest-path glTF 2.0 SLERP.\n\
             - `anim_couple(\"drive\", gear_b, gear_a, ratio=-0.5, from=\"rot\", to=\"rot\"|\"move\", from_axis=z, axis=z, offset=(0,0,0))` -> derives a synchronized mechanical follower track from an existing driver track (gear ratios, bevel-gear axis remaps, double doors, rack-and-pinion).\n\
             - `anim_clear(\"open\", [a, b], steps=16)` -> min clearance across the entire clip (`0..duration` + exact keyframes; `-1` on volumetric collision, `0` flush, `>0` clear). Composes directly with `assert anim_clear(\"open\") >= 0.5`.\n\
             - Export animated glTF 2.0: `scene=true` (MCP) / `--scene` (CLI) writes core glTF 2.0 `\"animations\"` (zero extensions, Blender/Three.js/Godot/Unity ready).\n\
             - Headless visual storyboard PNG (zero GPU): render with `view=\"anim\"` (4-frame ISO filmstrip with shared swept camera), `view=\"anim:<clip>\"`, `view=\"anim:<clip>:front|wire|section[:x|y|z]\"`, or single frame `view=\"anim@0.75\"` / `view=\"anim:<clip>:section@0.75\"`."
        ),
        "stdlib" => Ok(
            "Formion-Pipe // Watertight Industrial-Design Macro Library (copy-paste `def` recipes, default mm):\n\
             - `def standoff(od=6, id=3.2, h=10, base_r=4.5, base_h=1.5) = cyl(od/2, h, z0=0) | add(cyl(base_r, base_h, z0=0)) | cut(cyl(id/2, h + 2, z0=-1))`\n\
             - `def counterbore(d_thru=3.4, d_head=6.4, head_depth=3.2, h=10) = cyl(d_thru/2, h + 2, z0=-1) | add(cyl(d_head/2, head_depth + 1.5, z0=h - head_depth))`  (cutter: `plate | cut(counterbore())`)\n\
             - `def gusset_rib(l=15, h=15, t=2.5) = extrude2d([(0,0), (l,0), (0,h)], -t/2, t/2) | rot(90, 0, 0)`\n\
             - `def snap_lip(w=40, d=25, h=2, wall=1.5) = box(w, d, h, z0=0) | cut(box(w - 2*wall, d - 2*wall, h + 2, z0=-1))`\n\
             - `def knuckle_hinge(r_out=4, r_pin=1.8, h=8, tab_l=10, tab_t=2.5) = cyl(r_out, h, z0=0) | add(box(tab_l, tab_t, h, at=(tab_l/2, 0, h/2))) | cut(cyl(r_pin, h + 2, z0=-1))`\n\
             - `def flanged_collar(r_flange=14, h_flange=3, r_hub=8, h_total=12, r_bore=4) = cyl(r_flange, h_flange, z0=0) | add(cyl(r_hub, h_total, z0=0)) | cut(cyl(r_bore, h_total + 2, z0=-1))`\n\
             - `def dovetail_rail(w_base=10, w_top=14, h=5, l=40) = extrude2d([(-w_base/2,0),(w_base/2,0),(w_top/2,h),(-w_top/2,h)], -l/2, l/2) | rot(90, 0, 0)`"
        ),
        other => Err(format!("unknown spec topic '{other}' (valid: deform, curves, uv, normals, remesh, scene, assert, anim, stdlib)")),
    }
}

/// Concise reference and EBNF for Formion-DSL (compact positional notation).
pub const SPEC_COMPACT: &str = r#"Formion-DSL (Z-up, default meters, watertight 3D line DSL; last modified part exports):
EBNF:
  stmt := 'new' ID prim | ('add'|'sub'|'int') ID (ID|prim) ['@' x y z (',' x y z)*] | mod | tx
  prim := 'box' sx sy sz [opts] | 'cyl' r h [segs] [ax] [opts] | 'cone' r0 r1 h [segs] [ax] [opts]
        | 'sph' r [opts] | 'tor' R r [opts] | 'rev' segs r0,z0 r1,z1 ...
        | 'arc' cx cy cz rx rz a0 a1 r [segs] | 'tube' r x0,y0,z0 ... | 'ext2' z0 z1 x0,y0 ...
  opts := ('@' x y z | 'z0' z | 'ax' x|y|z | 'rot' rx ry rz)*
  mod  := 'bev' ID vertical|top_rim|bottom_rim|outer_rim|sharp|all w [segs]
        | 'shl' ID t [open|closed] | 'ext' ID top|bottom|sides d | 'ins' ID top|bottom a [d]
        | 'subdiv' ID n | 'mov'|'rot'|'scl' ID a b c | 'z0' ID z | 'mir' ID x|y|z
  tx   := 'ckpt' ID | 'rb' ID | 'undo' | 'units' m|cm|mm|um|in|ft
Notes: centered unless `@ x y z` or `z0 z`. `cyl` 6 segs vertices at k*60deg. `rev` auto-closes to r=0. `arc` is XZ ellipse (deg)."#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unknown_kwargs_and_clamp_warnings() {
        let mut s = Scene::new();
        s.strict_manifold = true;
        // Unknown kwarg rejected
        let err = eval_script(&mut s, Dialect::Pipe, "p = box(1, 1, 1, foo=3)").unwrap_err();
        assert!(err.contains("unknown keyword argument 'foo'"), "err={err}");

        // Typo triggers "did you mean" suggestion
        let err2 = eval_script(&mut s, Dialect::Pipe, "p = box(1, 1, 1, widht=2)").unwrap_err();
        assert!(err2.contains("did you mean 'width'"), "err2={err2}");

        let err3 = eval_script(&mut s, Dialect::Pipe, "p = box(1, 1, 1) | bevel(vertical, 0.1, wdth=0.2)").unwrap_err();
        assert!(err3.contains("did you mean 'width'"), "err3={err3}");

        // Clamped segs emits WARN without failing valid geometry
        let obs = eval_script(
            &mut s,
            Dialect::Pipe,
            "p = loft([(0, [(-1,-1),(1,-1),(1,1),(-1,1)]), (2, [(-0.5,-0.5),(0.5,-0.5),(0.5,0.5),(-0.5,0.5)])], segs=200)",
        )
        .unwrap();
        assert!(obs.ok);
        assert!(
            obs.warnings.iter().any(|w| w.contains("loft: segs=200 clamped to 128")),
            "expected clamp warning, got {:?}",
            obs.warnings
        );
        assert!(obs.text.contains("WARN:"));
    }

    #[test]
    fn test_units_statement_sets_scene_unit_and_exports() {
        for (dialect, script) in [
            (Dialect::Pipe, "units(\"mm\")\ncase = box(100, 50, 20)"),
            (Dialect::Pipe, "case = box(100, 50, 20)\nunits(unit=\"MM\")"),
            (Dialect::Compact, "units mm\nnew case box 100 50 20"),
        ] {
            let mut s = Scene::new();
            s.strict_manifold = true;
            let obs = eval_script(&mut s, dialect, script).unwrap();
            assert_eq!(s.unit, formion_core::Unit::Millimeter, "script: {script}");
            assert!(obs.text.contains("unit=mm"), "obs={}", obs.text);
            let mesh = s.merged_mesh(None).unwrap();
            let step = String::from_utf8(s.export_mesh_bytes(&mesh, "step").unwrap()).unwrap();
            assert!(step.contains("SI_UNIT(.MILLI.,.METRE.)"));
            let zip = s.export_mesh_bytes(&mesh, "3mf").unwrap();
            assert!(String::from_utf8_lossy(&zip).contains("<model unit=\"millimeter\""));
        }
    }

    #[test]
    fn test_units_default_and_errors_roll_back() {
        let mut s = Scene::new();
        let obs = eval_script(&mut s, Dialect::Pipe, "p = box(1, 1, 1)").unwrap();
        assert_eq!(s.unit, formion_core::Unit::Meter);
        assert!(!obs.text.contains("unit="), "default metre scenes omit the unit= suffix");

        let err = eval_script(&mut s, Dialect::Pipe, "units(\"parsec\")").unwrap_err();
        assert!(err.contains("unknown unit 'parsec'"), "err={err}");
        assert!(eval_script(&mut s, Dialect::Pipe, "units()").is_err());
        assert!(eval_script(&mut s, Dialect::Compact, "units").is_err());

        // A later failure in the same script undoes the unit change too.
        assert!(eval_script(&mut s, Dialect::Pipe, "units(\"in\")\nq = box(1, 1, nope=2)").is_err());
        assert_eq!(s.unit, formion_core::Unit::Meter);
    }

    #[test]
    fn test_fallback_bevel_segs_warning() {
        let mut s = Scene::new();
        s.strict_manifold = true;
        let obs = eval_script(&mut s, Dialect::Pipe, "a = box(2, 2, 2) | bevel(all, 0.3, segs=4)").unwrap();
        assert!(obs.ok);
        assert!(
            obs.warnings.iter().any(|w| w.contains("fell back to 1-segment chamfer")),
            "expected fallback warning, got {:?}",
            obs.warnings
        );
    }

    #[test]
    fn test_deform_curve_positional_axis() {
        let mut s = Scene::new();
        s.strict_manifold = true;
        let obs = eval_script(
            &mut s,
            Dialect::Pipe,
            "p = box(2, 0.4, 0.4) | deform(\"curve\", [(0,0,0), (1,0.3,0), (2,0,0)], \"x\")",
        )
        .unwrap();
        assert!(obs.ok, "{}", obs.text);
        let p = s.get_part("p").unwrap();
        let bb = p.aabb();
        assert!(bb.max.y > 0.35, "expected X-axis curve warp to displace in Y, got bbox={bb:?}");
    }

    #[test]
    fn test_features_query_in_pipe() {
        let mut s = Scene::new();
        s.strict_manifold = true;
        let obs = eval_script(
            &mut s,
            Dialect::Pipe,
            "units(\"mm\")\n\
             plate = box(40, 20, 4) | cut(cyl(5, 10))\n\
             n = features(plate)\n",
        )
        .unwrap();
        assert!(obs.ok, "{}", obs.text);
        assert!(obs.text.contains("features(plate):"), "{}", obs.text);
        assert!(obs.text.contains("planes(6):"), "{}", obs.text);
        assert!(obs.text.contains("cylinders(1):"), "{}", obs.text);
        assert!(obs.text.contains("bore axis=+z r=5.000"), "{}", obs.text);
        assert!(obs.text.contains("unit=mm"), "{}", obs.text);
        assert_eq!(s.get_scalar("n"), Some(7.0));
    }

    #[test]
    fn test_topic_usage_hints_on_error_and_spec_discovery() {
        for op in ["solidify", "deform", "bezier", "nurbs", "sweep", "unwrap", "decimate", "remesh", "bisect", "load"] {
            assert!(SPEC_PIPE.contains(op), "SPEC_PIPE should advertise topic op '{op}'");
        }
        let mut s = Scene::new();
        s.strict_manifold = true;

        let e_solidify = eval_script(&mut s, Dialect::Pipe, "a = box(1,1,1) | solidify()").unwrap_err();
        assert!(e_solidify.contains("(usage: solidify(t, offset=-1.0, open_top=false))"), "{e_solidify}");

        let e_deform = eval_script(&mut s, Dialect::Pipe, "a = box(1,1,1) | deform()").unwrap_err();
        assert!(e_deform.contains("(usage: deform("), "{e_deform}");

        let e_sweep = eval_script(&mut s, Dialect::Pipe, "a = sweep()").unwrap_err();
        assert!(e_sweep.contains("(usage: sweep(profile2d, path3d"), "{e_sweep}");

        let e_bisect = eval_script(&mut s, Dialect::Pipe, "a = box(1,1,1) | bisect(normal=123)").unwrap_err();
        assert!(e_bisect.contains("(usage: bisect(normal=(0,0,1), offset=0.0, clear_inner=false))"), "{e_bisect}");

        let e_load = eval_script(&mut s, Dialect::Pipe, "a = load()").unwrap_err();
        assert!(e_load.contains("(usage: load(\"path.glb|obj|stl\", yup=))"), "{e_load}");
    }
}
