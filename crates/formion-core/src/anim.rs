//! Deterministic pure-Rust rigid & kinematic procedural animation engine.
//!
//! - Zero external crates, zero GPU, bit-exact across native x86_64/ARM64 and WASM32.
//! - Uses shortest-path unit-quaternion SLERP (with automatic substepping for >45 deg / multi-turn
//!   spins such as 0..360 deg gears) and C1 smoothstep easing.
//! - Shares exact baked keyframe curves between CPU evaluation (`anim_clearance`, storyboard PNGs,
//!   static `--time` snapshots) and core glTF 2.0 `"animations"` export (zero extensions required).

use crate::instancing::Trs;
use crate::math::Vec3;
use crate::mesh::PolyMesh;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_ANIM_CLIPS: usize = 64;
pub const MAX_ANIM_TRACKS_PER_CLIP: usize = 256;
pub const MAX_ANIM_KEYFRAMES_PER_TRACK: usize = 2048;
pub const MAX_BAKED_SAMPLES_PER_TRACK: usize = 8192;
pub const MAX_TOTAL_ANIM_SAMPLES: usize = 65_536;
pub const MAX_ANIM_CLEARANCE_SAMPLES: usize = 512;

const SMOOTH_SUBSTEPS: usize = 8;
const MAX_ROT_STEP_DEG: f64 = 45.0;
const MIN_KEYFRAME_DT: f64 = 1e-4;

/// Keyframe interpolation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AnimInterp {
    #[default]
    Linear,
    Step,
    /// C1 smoothstep ease-in-out between consecutive keyframes.
    Smooth,
    /// Cubic ease-in (`u^3`): slow start, accelerating to target.
    EaseIn,
    /// Cubic ease-out (`1 - (1 - u)^3`): crisp launch, smooth deceleration into target.
    EaseOut,
}

impl AnimInterp {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "linear" | "lin" => Ok(Self::Linear),
            "step" | "hold" | "constant" => Ok(Self::Step),
            "smooth" | "ease" | "ease_in_out" | "ease-in-out" | "cubic" | "hermite" => Ok(Self::Smooth),
            "ease_in" | "ease-in" | "easein" | "in" => Ok(Self::EaseIn),
            "ease_out" | "ease-out" | "easeout" | "out" => Ok(Self::EaseOut),
            other => Err(format!(
                "unknown interpolation '{other}' (expected \"linear\", \"step\", \"smooth\", \"ease_in\", or \"ease_out\")"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Step => "step",
            Self::Smooth => "smooth",
            Self::EaseIn => "ease_in",
            Self::EaseOut => "ease_out",
        }
    }

    #[inline]
    pub fn uses_substeps(self) -> bool {
        matches!(self, Self::Smooth | Self::EaseIn | Self::EaseOut)
    }

    #[inline]
    pub fn peak_derivative(self) -> f64 {
        match self {
            Self::Linear | Self::Step => 1.0,
            Self::Smooth => 1.5,
            Self::EaseIn | Self::EaseOut => 3.0,
        }
    }

    #[inline]
    pub fn ease(self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::Step => if u < 1.0 { 0.0 } else { 1.0 },
            Self::Smooth => smoothstep(u),
            Self::EaseIn => u * u * u,
            Self::EaseOut => {
                let r = 1.0 - u;
                1.0 - r * r * r
            }
        }
    }
}

/// Offset applied to a mechanically coupled follower track (`anim_couple`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimCoupleOffset {
    /// Applied to the resolved driven axis (or dominant driver axis in vector mode).
    Scalar(f64),
    /// Explicit `(dx, dy, dz)` component-wise additive offset.
    Vec3([f64; 3]),
}

/// Animated transform channel targeting a named scene part or group node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AnimChannel {
    /// Delta translation `(dx, dy, dz)` in model units relative to the target's rest pivot/origin.
    Translation,
    /// Rotation `(rx, ry, rz)` in Euler XYZ degrees around the target's pivot.
    Rotation,
    /// Positive scale multiplier `(sx, sy, sz)` around the target's pivot.
    Scale,
}

impl AnimChannel {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "move" | "translate" | "translation" | "pos" => Ok(Self::Translation),
            "rot" | "rotate" | "rotation" => Ok(Self::Rotation),
            "scale" | "scl" => Ok(Self::Scale),
            other => Err(format!(
                "unknown animation channel '{other}' (expected \"move\", \"rot\", or \"scale\")"
            )),
        }
    }

    pub fn gltf_path(self) -> &'static str {
        match self {
            Self::Translation => "translation",
            Self::Rotation => "rotation",
            Self::Scale => "scale",
        }
    }
}

/// Single deterministic `(time_sec, [x, y, z])` keyframe.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnimKeyframe {
    pub time: f64,
    pub value: [f64; 3],
}

/// One animated channel bound to a named scene part or group path (e.g. `"lid"` or `"robot/arm"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimTrack {
    pub target: String,
    /// `true` when `target` addresses a hierarchical group node rather than a named part node.
    #[serde(default)]
    pub target_is_group: bool,
    pub channel: AnimChannel,
    pub interp: AnimInterp,
    pub keyframes: Vec<AnimKeyframe>,
}

/// Baked glTF-compatible curve values shared by CPU pose evaluation and glTF 2.0 serialization.
#[derive(Debug, Clone)]
pub enum BakedChannelValues {
    Vec3(Vec<[f64; 3]>),
    Quat(Vec<[f64; 4]>),
}

/// Baked animation track: strictly monotonic timestamps + values ready for LINEAR or STEP evaluation.
#[derive(Debug, Clone)]
pub struct BakedTrack {
    pub is_step: bool,
    pub times: Vec<f64>,
    pub values: BakedChannelValues,
}

#[inline]
fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

#[inline]
fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let om = 1.0 - t;
    [
        om * a[0] + t * b[0],
        om * a[1] + t * b[1],
        om * a[2] + t * b[2],
    ]
}

#[inline]
fn quat_dot(a: [f64; 4], b: [f64; 4]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

#[inline]
fn quat_normalize(q: [f64; 4]) -> [f64; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len <= 1e-18 || !len.is_finite() {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        let inv = 1.0 / len;
        [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
    }
}

/// Shortest-path unit quaternion spherical linear interpolation.
#[inline]
pub fn quat_slerp(q0: [f64; 4], mut q1: [f64; 4], u: f64) -> [f64; 4] {
    let mut dot = quat_dot(q0, q1);
    if dot < 0.0 {
        q1 = [-q1[0], -q1[1], -q1[2], -q1[3]];
        dot = -dot;
    }
    if dot > 0.9995 {
        return quat_normalize([
            q0[0] + (q1[0] - q0[0]) * u,
            q0[1] + (q1[1] - q0[1]) * u,
            q0[2] + (q1[2] - q0[2]) * u,
            q0[3] + (q1[3] - q0[3]) * u,
        ]);
    }
    let theta = dot.clamp(-1.0, 1.0).acos();
    let sin_t = theta.sin();
    if sin_t.abs() <= 1e-12 {
        return quat_normalize(q0);
    }
    let w0 = ((1.0 - u) * theta).sin() / sin_t;
    let w1 = (u * theta).sin() / sin_t;
    quat_normalize([
        q0[0] * w0 + q1[0] * w1,
        q0[1] * w0 + q1[1] * w1,
        q0[2] * w0 + q1[2] * w1,
        q0[3] * w0 + q1[3] * w1,
    ])
}

/// Convert Formion Euler XYZ degrees into a unit quaternion `[x, y, z, w]`.
#[inline]
pub fn euler_xyz_deg_to_quat(rot_deg: [f64; 3]) -> [f64; 4] {
    let trs = Trs::from_translation_rot_deg_scale(
        Vec3::ZERO,
        Vec3::new(rot_deg[0], rot_deg[1], rot_deg[2]),
        Vec3::new(1.0, 1.0, 1.0),
    );
    quat_normalize(trs.rotation)
}

impl AnimTrack {
    pub fn new(
        target: impl Into<String>,
        channel: AnimChannel,
        interp: AnimInterp,
        keyframes: Vec<AnimKeyframe>,
    ) -> Result<Self, String> {
        let target = target.into();
        if target.trim().is_empty() {
            return Err("animation target name must not be empty".into());
        }
        if keyframes.is_empty() {
            return Err(format!("animation track on '{target}' requires at least 1 keyframe"));
        }
        if keyframes.len() > MAX_ANIM_KEYFRAMES_PER_TRACK {
            return Err(format!(
                "animation track on '{target}' exceeds max keyframe limit ({MAX_ANIM_KEYFRAMES_PER_TRACK})"
            ));
        }
        let mut prev_t: Option<f64> = None;
        let mut clean_kfs = Vec::with_capacity(keyframes.len());
        for (i, mut kf) in keyframes.into_iter().enumerate() {
            if !kf.time.is_finite() || kf.time < 0.0 {
                return Err(format!(
                    "animation track on '{target}': keyframe {i} time must be finite and >= 0 (got {})",
                    kf.time
                ));
            }
            if kf.time == 0.0 {
                kf.time = 0.0;
            }
            if !kf.value.iter().all(|v| v.is_finite()) {
                return Err(format!(
                    "animation track on '{target}': keyframe {i} contains non-finite values"
                ));
            }
            if channel == AnimChannel::Scale && kf.value.iter().any(|&v| v <= 1e-6) {
                return Err(format!(
                    "animation track on '{target}': scale keyframe {i} must have positive components (got {:?})",
                    kf.value
                ));
            }
            if let Some(pt) = prev_t {
                if kf.time - pt < MIN_KEYFRAME_DT {
                    return Err(format!(
                        "animation track on '{target}': keyframe times must be strictly increasing by >= {MIN_KEYFRAME_DT}s (got {pt} then {})",
                        kf.time
                    ));
                }
            }
            prev_t = Some(kf.time);
            clean_kfs.push(kf);
        }
        let tr = Self {
            target,
            target_is_group: false,
            channel,
            interp,
            keyframes: clean_kfs,
        };
        if tr.estimated_baked_samples() > MAX_BAKED_SAMPLES_PER_TRACK {
            return Err(format!(
                "animation track on '{}' expands to {} baked samples (limit {MAX_BAKED_SAMPLES_PER_TRACK})",
                tr.target,
                tr.estimated_baked_samples()
            ));
        }
        Ok(tr)
    }

    pub fn estimated_baked_samples(&self) -> usize {
        let n = self.keyframes.len();
        if self.interp == AnimInterp::Step || n <= 1 {
            return n;
        }
        let mut total = 1usize;
        for seg in self.keyframes.windows(2) {
            let sub = match self.channel {
                AnimChannel::Translation | AnimChannel::Scale => {
                    if self.interp.uses_substeps() { SMOOTH_SUBSTEPS } else { 1 }
                }
                AnimChannel::Rotation => {
                    let (k0, k1) = (seg[0], seg[1]);
                    let max_delta = (k1.value[0] - k0.value[0])
                        .abs()
                        .max((k1.value[1] - k0.value[1]).abs())
                        .max((k1.value[2] - k0.value[2]).abs());
                    let rot_steps = ((max_delta * self.interp.peak_derivative()) / MAX_ROT_STEP_DEG)
                        .ceil()
                        .clamp(1.0, 128.0) as usize;
                    if self.interp.uses_substeps() {
                        rot_steps.max(SMOOTH_SUBSTEPS)
                    } else {
                        rot_steps
                    }
                }
            };
            total = total.saturating_add(sub);
        }
        total
    }

    pub fn duration(&self) -> f64 {
        self.keyframes.last().map(|k| k.time).unwrap_or(0.0)
    }

    /// Bake into strictly monotonic timestamps + values suitable for both CPU evaluation and glTF 2.0.
    /// - `Step` emits raw keyframes with `is_step = true` (glTF `"STEP"`).
    /// - Eased curves (`Smooth`, `EaseIn`, `EaseOut`) subdivide each segment with 8+ substeps (glTF `"LINEAR"`).
    /// - `Rotation` additionally subdivides segments scaled by peak angular velocity (`<= 45 deg/substep`)
    ///   so multi-turn spins (e.g. `0..360 deg`) animate cleanly under shortest-path quaternion SLERP.
    pub fn bake(&self) -> BakedTrack {
        let n = self.keyframes.len();
        if self.interp == AnimInterp::Step || n <= 1 {
            let times: Vec<f64> = self.keyframes.iter().map(|k| k.time).collect();
            let values = match self.channel {
                AnimChannel::Translation | AnimChannel::Scale => {
                    BakedChannelValues::Vec3(self.keyframes.iter().map(|k| k.value).collect())
                }
                AnimChannel::Rotation => {
                    let mut qs: Vec<[f64; 4]> = Vec::with_capacity(n);
                    for k in &self.keyframes {
                        let mut q = euler_xyz_deg_to_quat(k.value);
                        if let Some(&prev) = qs.last() {
                            if quat_dot(prev, q) < 0.0 {
                                q = [-q[0], -q[1], -q[2], -q[3]];
                            }
                        }
                        qs.push(q);
                    }
                    BakedChannelValues::Quat(qs)
                }
            };
            return BakedTrack {
                is_step: self.interp == AnimInterp::Step,
                times,
                values,
            };
        }

        let mut times = Vec::with_capacity(n * 2);
        match self.channel {
            AnimChannel::Translation | AnimChannel::Scale => {
                let mut vals = Vec::with_capacity(n * 2);
                times.push(self.keyframes[0].time);
                vals.push(self.keyframes[0].value);
                for seg in self.keyframes.windows(2) {
                    let (k0, k1) = (seg[0], seg[1]);
                    let substeps = if self.interp.uses_substeps() {
                        SMOOTH_SUBSTEPS
                    } else {
                        1
                    };
                    for s in 1..=substeps {
                        let u = (s as f64) / (substeps as f64);
                        let w = self.interp.ease(u);
                        times.push(k0.time + (k1.time - k0.time) * u);
                        vals.push(lerp3(k0.value, k1.value, w));
                    }
                }
                BakedTrack {
                    is_step: false,
                    times,
                    values: BakedChannelValues::Vec3(vals),
                }
            }
            AnimChannel::Rotation => {
                let mut qs = Vec::with_capacity(n * 4);
                times.push(self.keyframes[0].time);
                qs.push(euler_xyz_deg_to_quat(self.keyframes[0].value));
                for seg in self.keyframes.windows(2) {
                    let (k0, k1) = (seg[0], seg[1]);
                    let max_delta = (k1.value[0] - k0.value[0])
                        .abs()
                        .max((k1.value[1] - k0.value[1]).abs())
                        .max((k1.value[2] - k0.value[2]).abs());
                    let rot_steps = ((max_delta * self.interp.peak_derivative()) / MAX_ROT_STEP_DEG)
                        .ceil()
                        .clamp(1.0, 128.0) as usize;
                    let substeps = if self.interp.uses_substeps() {
                        rot_steps.max(SMOOTH_SUBSTEPS)
                    } else {
                        rot_steps
                    };
                    for s in 1..=substeps {
                        let u = (s as f64) / (substeps as f64);
                        let w = self.interp.ease(u);
                        let euler = lerp3(k0.value, k1.value, w);
                        let mut q = euler_xyz_deg_to_quat(euler);
                        if let Some(&prev) = qs.last() {
                            if quat_dot(prev, q) < 0.0 {
                                q = [-q[0], -q[1], -q[2], -q[3]];
                            }
                        }
                        times.push(k0.time + (k1.time - k0.time) * u);
                        qs.push(q);
                    }
                }
                BakedTrack {
                    is_step: false,
                    times,
                    values: BakedChannelValues::Quat(qs),
                }
            }
        }
    }
}

impl BakedTrack {
    fn sample_segment(&self, t: f64) -> (usize, usize, f64) {
        let n = self.times.len();
        if n <= 1 || t <= self.times[0] {
            return (0, 0, 0.0);
        }
        if t >= self.times[n - 1] {
            return (n - 1, n - 1, 0.0);
        }
        // Binary search for largest index `i` with `times[i] <= t`.
        let idx = self.times.partition_point(|&ti| ti <= t).saturating_sub(1);
        let next = (idx + 1).min(n - 1);
        if self.is_step || idx == next {
            (idx, idx, 0.0)
        } else {
            let dt = (self.times[next] - self.times[idx]).max(1e-12);
            let u = ((t - self.times[idx]) / dt).clamp(0.0, 1.0);
            (idx, next, u)
        }
    }

    pub fn eval_vec3(&self, t: f64) -> Option<[f64; 3]> {
        let BakedChannelValues::Vec3(ref vals) = self.values else {
            return None;
        };
        let (i0, i1, u) = self.sample_segment(t);
        if i0 == i1 {
            Some(vals[i0])
        } else {
            Some(lerp3(vals[i0], vals[i1], u))
        }
    }

    pub fn eval_quat(&self, t: f64) -> Option<[f64; 4]> {
        let BakedChannelValues::Quat(ref qs) = self.values else {
            return None;
        };
        let (i0, i1, u) = self.sample_segment(t);
        if i0 == i1 {
            Some(qs[i0])
        } else {
            Some(quat_slerp(qs[i0], qs[i1], u))
        }
    }
}

/// Named animation clip containing one or more channel tracks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimClip {
    pub name: String,
    pub tracks: Vec<AnimTrack>,
}

impl AnimClip {
    pub fn new(name: impl Into<String>) -> Result<Self, String> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err("animation clip name must not be empty".into());
        }
        Ok(Self {
            name,
            tracks: Vec::new(),
        })
    }

    /// Add or replace a track matching `(track.target, track.target_is_group, track.channel)`
    /// (guarantees glTF 2.0 uniqueness without colliding same-named parts and groups).
    pub fn upsert_track(&mut self, track: AnimTrack) -> Result<(), String> {
        if let Some(existing) = self.tracks.iter_mut().find(|t| {
            t.target == track.target
                && t.target_is_group == track.target_is_group
                && t.channel == track.channel
        }) {
            *existing = track;
            return Ok(());
        }
        if self.tracks.len() >= MAX_ANIM_TRACKS_PER_CLIP {
            return Err(format!(
                "animation clip '{}' exceeds max track limit ({MAX_ANIM_TRACKS_PER_CLIP})",
                self.name
            ));
        }
        self.tracks.push(track);
        Ok(())
    }

    /// Total duration of the clip in seconds (`max` keyframe time across all tracks).
    pub fn duration(&self) -> f64 {
        self.tracks
            .iter()
            .map(AnimTrack::duration)
            .fold(0.0, f64::max)
    }

    /// Collect distinct part target names and group target paths referenced by this clip.
    pub fn typed_targets(&self) -> (BTreeSet<&str>, BTreeSet<&str>) {
        let mut parts = BTreeSet::new();
        let mut groups = BTreeSet::new();
        for t in &self.tracks {
            if t.target_is_group {
                groups.insert(t.target.as_str());
            } else {
                parts.insert(t.target.as_str());
            }
        }
        (parts, groups)
    }

    /// Pre-bake all tracks once for fast repeated sampling (e.g. `anim_clearance` or storyboards).
    pub fn bake_all(&self) -> Vec<(&str, bool, AnimChannel, BakedTrack)> {
        self.tracks
            .iter()
            .map(|tr| (tr.target.as_str(), tr.target_is_group, tr.channel, tr.bake()))
            .collect()
    }
}

/// Evaluated per-target delta transforms separated cleanly into part targets and group targets.
pub struct EvaluatedDeltas<'a> {
    pub parts: BTreeMap<&'a str, Trs>,
    pub groups: BTreeMap<&'a str, Trs>,
}

/// Evaluate pre-baked tracks at time `t` into separate part and group delta maps.
pub fn evaluate_baked_at<'a>(
    baked: &[(&'a str, bool, AnimChannel, BakedTrack)],
    t: f64,
) -> EvaluatedDeltas<'a> {
    let mut parts: BTreeMap<&'a str, Trs> = BTreeMap::new();
    let mut groups: BTreeMap<&'a str, Trs> = BTreeMap::new();
    for (target, is_group, channel, tr) in baked {
        let map = if *is_group { &mut groups } else { &mut parts };
        let entry = map.entry(*target).or_insert(Trs::IDENTITY);
        match channel {
            AnimChannel::Translation => {
                if let Some(v) = tr.eval_vec3(t) {
                    entry.translation = v;
                }
            }
            AnimChannel::Rotation => {
                if let Some(q) = tr.eval_quat(t) {
                    entry.rotation = q;
                }
            }
            AnimChannel::Scale => {
                if let Some(s) = tr.eval_vec3(t) {
                    entry.scale = s;
                }
            }
        }
    }
    EvaluatedDeltas { parts, groups }
}

/// Return ancestor group prefixes from innermost to outermost (e.g. `"a/b/c"` -> `["a/b/c", "a/b", "a"]`).
pub fn ancestor_group_paths(group_path: &str) -> Vec<String> {
    let segs: Vec<&str> = group_path
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut out = Vec::with_capacity(segs.len());
    for len in (1..=segs.len()).rev() {
        out.push(segs[..len].join("/"));
    }
    out
}

/// Apply an animated part's local delta TRS around `pivot`, followed by any animated ancestor group
/// transforms (innermost to outermost) — matching glTF 2.0's hierarchical matrix stack identically.
pub fn apply_pose_to_mesh(
    mesh: &PolyMesh,
    pivot: Vec3,
    part_delta: Option<Trs>,
    ancestor_deltas: &[Trs],
) -> PolyMesh {
    let has_part = part_delta.is_some_and(|d| !d.is_identity());
    let has_anc = ancestor_deltas.iter().any(|d| !d.is_identity());
    if !has_part && !has_anc {
        return mesh.clone();
    }
    let mut cur = mesh.clone();
    if let Some(delta) = part_delta {
        if !delta.is_identity() {
            // Shift into pivot-local space, apply scale/rot, then shift back to `pivot + delta.translation`.
            let moved_pivot = pivot.x.abs() > 1e-12 || pivot.y.abs() > 1e-12 || pivot.z.abs() > 1e-12;
            if moved_pivot {
                cur.translate(-pivot);
            }
            let local_trs = Trs {
                translation: [
                    pivot.x + delta.translation[0],
                    pivot.y + delta.translation[1],
                    pivot.z + delta.translation[2],
                ],
                rotation: delta.rotation,
                scale: delta.scale,
            };
            cur = local_trs.transform_mesh(&cur);
        }
    }
    for &anc in ancestor_deltas {
        if !anc.is_identity() {
            cur = anc.transform_mesh(&cur);
        }
    }
    cur
}

/// Result of dynamic multi-part collision clearance checking across an entire animation clip.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimClearanceReport {
    /// `true` iff no sampled pose across the clip had volumetric interpenetration.
    pub clear: bool,
    /// Minimum surface clearance across all sampled times and pairs (`-1.0` on volumetric collision).
    pub min_clearance: f64,
    /// Timestamp (seconds) where the collision or closest approach occurred.
    pub worst_time: f64,
    /// Names of the colliding or closest part pair.
    pub worst_pair: (String, String),
    /// Midpoint witness coordinates at `worst_time`.
    pub witness_point: [f64; 3],
    /// Number of discrete timestamps evaluated (always includes endpoints & exact keyframes).
    pub steps_evaluated: usize,
}

impl AnimClearanceReport {
    pub fn summary(&self, clip: &str) -> String {
        if !self.clear {
            format!(
                "anim_clear(\"{clip}\"): COLLISION between '{}' and '{}' at t={:.3}s hit=[{:.3},{:.3},{:.3}] (steps={})",
                self.worst_pair.0,
                self.worst_pair.1,
                self.worst_time,
                self.witness_point[0],
                self.witness_point[1],
                self.witness_point[2],
                self.steps_evaluated
            )
        } else if self.worst_pair.0.is_empty() {
            format!(
                "anim_clear(\"{clip}\"): CLEAR (no moving pairs to check, steps={})",
                self.steps_evaluated
            )
        } else {
            format!(
                "anim_clear(\"{clip}\"): CLEAR min_dist={:.4} between '{}' and '{}' at t={:.3}s (steps={})",
                self.min_clearance,
                self.worst_pair.0,
                self.worst_pair.1,
                self.worst_time,
                self.steps_evaluated
            )
        }
    }
}

/// Build sorted, deduplicated sample timestamps covering `[0, duration]` in `steps` intervals plus
/// exact keyframe timestamps in `clip`, capped at [`MAX_ANIM_CLEARANCE_SAMPLES`] for bounded CPU.
pub fn sample_clip_times(clip: &AnimClip, steps: usize) -> Vec<f64> {
    let dur = clip.duration();
    if dur <= 1e-12 {
        return vec![0.0];
    }
    let n = steps.clamp(2, 256);
    let mut times = Vec::with_capacity(n + 16);
    for i in 0..=n {
        times.push(dur * (i as f64) / (n as f64));
    }
    let kf_budget = MAX_ANIM_CLEARANCE_SAMPLES.saturating_sub(n + 1);
    let mut kf_times: Vec<f64> = Vec::new();
    for tr in &clip.tracks {
        for kf in &tr.keyframes {
            kf_times.push(kf.time);
        }
    }
    kf_times.sort_by(|a, b| a.total_cmp(b));
    let mut unique_kf: Vec<f64> = Vec::with_capacity(kf_times.len().min(MAX_ANIM_CLEARANCE_SAMPLES));
    for t in kf_times {
        if unique_kf.last().is_none_or(|&prev| (t - prev).abs() > 1e-7) {
            unique_kf.push(t);
        }
    }
    if unique_kf.len() <= kf_budget {
        times.extend(unique_kf);
    } else if let Some(stride) = unique_kf.len().checked_add(kf_budget.saturating_sub(1)).and_then(|v| v.checked_div(kf_budget)) {
        for &t in unique_kf.iter().step_by(stride.max(1)).take(kf_budget) {
            times.push(t);
        }
    }
    times.sort_by(|a, b| a.total_cmp(b));
    let mut unique: Vec<f64> = Vec::with_capacity(times.len());
    for t in times {
        if unique.last().is_none_or(|&prev| (t - prev).abs() > 1e-7) {
            unique.push(t);
        }
    }
    unique
}
