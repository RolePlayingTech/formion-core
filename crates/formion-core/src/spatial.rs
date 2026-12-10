//! Spatial constraint & geometric inspection queries for LLM agents:
//! - `clearance(a, b)`: exact 3D minimum surface distance + collision/overlap detection
//! - `section_z(mesh, z)`: exact 2D horizontal cross-section area, perimeter, loop count, and bounds
//! - `align_mesh` & `place_on_mesh`: relational placement eliminating manual offset arithmetic.

use crate::bvh4::Bvh4;
use crate::math::{Aabb, Vec3};
use crate::mesh::PolyMesh;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearanceReport {
    pub min_distance: f64,
    pub intersecting: bool,
    #[serde(default)]
    pub flush_contact: bool,
    pub closest_a: [f64; 3],
    pub closest_b: [f64; 3],
    pub aabb_gap: [f64; 3],
}

impl ClearanceReport {
    pub fn summary(&self, a_name: &str, b_name: &str) -> String {
        if self.intersecting {
            format!(
                "clearance({a_name}, {b_name}): INTERSECTING (min_dist=0.0000, aabb_gap=[{:.3},{:.3},{:.3}])",
                self.aabb_gap[0], self.aabb_gap[1], self.aabb_gap[2]
            )
        } else if self.flush_contact {
            format!(
                "clearance({a_name}, {b_name}): CONTACT (min_dist=0.0000, aabb_gap=[{:.3},{:.3},{:.3}])",
                self.aabb_gap[0], self.aabb_gap[1], self.aabb_gap[2]
            )
        } else {
            format!(
                "clearance({a_name}, {b_name}): CLEAR min_dist={:.4} closest_a=[{:.3},{:.3},{:.3}] closest_b=[{:.3},{:.3},{:.3}]",
                self.min_distance,
                self.closest_a[0], self.closest_a[1], self.closest_a[2],
                self.closest_b[0], self.closest_b[1], self.closest_b[2],
            )
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionReport {
    pub z: f64,
    pub area: f64,
    pub perimeter: f64,
    pub loops: usize,
    pub bbox_min: [f64; 2],
    pub bbox_max: [f64; 2],
    pub size: [f64; 2],
}

impl SectionReport {
    pub fn summary(&self, name: &str) -> String {
        format!(
            "section({name}, z={:.3}): loops={} area={:.4} perim={:.4} xy=[{:.3},{:.3}]..[{:.3},{:.3}] size=[{:.3},{:.3}]",
            self.z,
            self.loops,
            self.area,
            self.perimeter,
            self.bbox_min[0], self.bbox_min[1],
            self.bbox_max[0], self.bbox_max[1],
            self.size[0], self.size[1],
        )
    }
}

struct FastTri {
    v: [Vec3; 3],
    aabb: Aabb,
}

fn mesh_tris(m: &PolyMesh) -> Vec<FastTri> {
    let mut out = Vec::with_capacity(m.faces.len() * 2);
    for fi in 0..m.faces.len() {
        for [a, b, c] in m.triangulate_face(fi) {
            let va = m.verts[a];
            let vb = m.verts[b];
            let vc = m.verts[c];
            out.push(FastTri {
                v: [va, vb, vc],
                aabb: Aabb {
                    min: va.min(vb).min(vc),
                    max: va.max(vb).max(vc),
                },
            });
        }
    }
    out
}

#[inline]
fn aabb_dist_sq(a: &Aabb, b: &Aabb) -> f64 {
    let dx = (a.min.x - b.max.x).max(b.min.x - a.max.x).max(0.0);
    let dy = (a.min.y - b.max.y).max(b.min.y - a.max.y).max(0.0);
    let dz = (a.min.z - b.max.z).max(b.min.z - a.max.z).max(0.0);
    dx * dx + dy * dy + dz * dz
}

/// Closest point on triangle `(a, b, c)` to point `p` (Ericson, Real-Time Collision Detection).
#[inline]
pub(crate) fn closest_pt_on_tri(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    a + ab * v + ac * w
}

/// Closest pair of points between segments `(p1, q1)` and `(p2, q2)`.
#[inline]
fn closest_pts_seg_seg(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (Vec3, Vec3) {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.len_sq();
    let e = d2.len_sq();
    let f = d2.dot(r);
    let (s, t) = if a <= 1e-14 && e <= 1e-14 {
        (0.0, 0.0)
    } else if a <= 1e-14 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= 1e-14 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s = if denom.abs() > 1e-14 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    (p1 + d1 * s, p2 + d2 * t)
}

/// A transverse segment can pierce the interior of a face with every vertex
/// and edge pair still a positive distance apart. Coplanar contact is already
/// covered by the vertex/face and edge/edge distance tests below.
fn piercing_point(edges: &[Vec3; 3], face: &[Vec3; 3]) -> Option<Vec3> {
    let normal = (face[1] - face[0]).cross(face[2] - face[0]);
    let heights = edges.map(|p| (p - face[0]).dot(normal));
    for i in 0..3 {
        let j = (i + 1) % 3;
        let (a, b) = (heights[i], heights[j]);
        if a == b || a.min(b) > 0.0 || a.max(b) < 0.0 {
            continue;
        }
        let p = edges[i].lerp(edges[j], a / (a - b));
        let inside = (0..3).all(|k| {
            let edge = face[(k + 1) % 3] - face[k];
            edge.cross(p - face[k]).dot(normal) >= 0.0
        });
        if inside {
            return Some(p);
        }
    }
    None
}

#[inline]
fn tri_tri_closest(t1: &[Vec3; 3], t2: &[Vec3; 3]) -> (f64, Vec3, Vec3) {
    let mut best_d2 = f64::INFINITY;
    let mut best_a = t1[0];
    let mut best_b = t2[0];

    // Vertex-to-triangle checks (6)
    for &p in t1 {
        let q = closest_pt_on_tri(p, t2[0], t2[1], t2[2]);
        let d2 = (p - q).len_sq();
        if d2 < best_d2 {
            best_d2 = d2;
            best_a = p;
            best_b = q;
        }
    }
    for &q in t2 {
        let p = closest_pt_on_tri(q, t1[0], t1[1], t1[2]);
        let d2 = (p - q).len_sq();
        if d2 < best_d2 {
            best_d2 = d2;
            best_a = p;
            best_b = q;
        }
    }
    // Edge-to-edge checks (9)
    for i in 0..3 {
        let a0 = t1[i];
        let a1 = t1[(i + 1) % 3];
        for j in 0..3 {
            let b0 = t2[j];
            let b1 = t2[(j + 1) % 3];
            let (p, q) = closest_pts_seg_seg(a0, a1, b0, b1);
            let d2 = (p - q).len_sq();
            if d2 < best_d2 {
                best_d2 = d2;
                best_a = p;
                best_b = q;
            }
        }
    }
    (best_d2, best_a, best_b)
}

fn point_inside_tris(tris: &[FastTri], p: Vec3) -> bool {
    point_inside_triangles(tris.iter().map(|t| t.v), p)
}

pub(crate) fn point_inside_triangles(tris: impl Iterator<Item = [Vec3; 3]>, p: Vec3) -> bool {
    let mut sum = 0.0;
    for [a, b, c] in tris {
        let (a, b, c) = (a - p, b - p, c - p);
        let la = a.len();
        let lb = b.len();
        let lc = c.len();
        let det = a.dot(b.cross(c));
        let denom = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
        sum += 2.0 * det.atan2(denom);
    }
    (sum / (4.0 * PI)).abs() > 0.5
}

/// Compact 4-wide SIMD AABB-BVH for O(log N) closest-surface, point-distance, and overlap queries.
struct SpatialBvh(Bvh4);

impl SpatialBvh {
    fn build(tris: &[FastTri]) -> Self {
        Self(Bvh4::build(
            tris.len(),
            |i| tris[i].aabb,
            |i| tris[i].aabb.min + tris[i].aabb.max,
        ))
    }

    /// Branch-and-bound closest triangle search against `ta`, updating `best` in place.
    /// Returns `true` if exact contact (`d2 == 0.0`) is found.
    fn closest_to_tri(&self, tris_b: &[FastTri], ta: &FastTri, best: &mut (f64, Vec3, Vec3)) -> bool {
        let mut best_d2 = best.0;
        self.0.traverse_closest(&ta.aabb, &mut best_d2, false, |leaf, cur_best_d2| {
            for &bi in leaf {
                let tb = &tris_b[bi as usize];
                let lb = aabb_dist_sq(&ta.aabb, &tb.aabb);
                if lb >= *cur_best_d2 {
                    continue;
                }
                if lb == 0.0 {
                    if let Some(p) =
                        piercing_point(&ta.v, &tb.v).or_else(|| piercing_point(&tb.v, &ta.v))
                    {
                        *best = (0.0, p, p);
                        *cur_best_d2 = 0.0;
                        return true;
                    }
                }
                let cand = tri_tri_closest(&ta.v, &tb.v);
                if cand.0 < *cur_best_d2 {
                    *best = cand;
                    *cur_best_d2 = cand.0;
                    if *cur_best_d2 == 0.0 {
                        return true;
                    }
                }
            }
            false
        })
    }

    fn query_overlap(&self, q: &Aabb, out: &mut Vec<u32>) {
        self.0.query_aabb(q, 0.0, out);
    }

    /// Returns `true` if point `p` is within `<= max_d2` squared distance of any triangle in `tris`.
    fn point_within_dist_sq(&self, tris: &[FastTri], p: Vec3, max_d2: f64) -> bool {
        let pbb = Aabb { min: p, max: p };
        let mut limit = max_d2;
        self.0.traverse_closest(&pbb, &mut limit, true, |leaf, _| {
            for &ti in leaf {
                let t = &tris[ti as usize];
                if aabb_dist_sq(&pbb, &t.aabb) > max_d2 {
                    continue;
                }
                let q = closest_pt_on_tri(p, t.v[0], t.v[1], t.v[2]);
                if (p - q).len_sq() <= max_d2 {
                    return true;
                }
            }
            false
        })
    }
}

fn closest_surfaces_with_bvh(
    a: &[FastTri],
    b: &[FastTri],
    bvh_b: Option<&SpatialBvh>,
    bounds_b: &Aabb,
) -> (f64, Vec3, Vec3) {
    if a.is_empty() || b.is_empty() {
        return (f64::INFINITY, Vec3::ZERO, Vec3::ZERO);
    }
    if let Some(bvh) = bvh_b {
        // Order triangles of `a` by lower-bound distance to `bounds_b` so the tightest bound is found immediately.
        let mut order: Vec<(f64, u32)> = Vec::with_capacity(a.len());
        for (i, ta) in a.iter().enumerate() {
            order.push((aabb_dist_sq(&ta.aabb, bounds_b), i as u32));
        }
        order.sort_unstable_by(|x, y| x.0.total_cmp(&y.0));
        let mut best = (f64::INFINITY, Vec3::ZERO, Vec3::ZERO);
        for &(lb, ai) in &order {
            if lb >= best.0 {
                break;
            }
            if bvh.closest_to_tri(b, &a[ai as usize], &mut best) {
                return best;
            }
        }
        return best;
    }
    let mut best = (f64::INFINITY, Vec3::ZERO, Vec3::ZERO);
    for ta in a {
        if aabb_dist_sq(&ta.aabb, bounds_b) >= best.0 {
            continue;
        }
        for tb in b {
            let lower_bound = aabb_dist_sq(&ta.aabb, &tb.aabb);
            if lower_bound >= best.0 {
                continue;
            }
            if lower_bound == 0.0 {
                if let Some(p) = piercing_point(&ta.v, &tb.v).or_else(|| piercing_point(&tb.v, &ta.v)) {
                    return (0.0, p, p);
                }
            }
            let candidate = tri_tri_closest(&ta.v, &tb.v);
            if candidate.0 < best.0 {
                best = candidate;
                if best.0 == 0.0 {
                    return best;
                }
            }
        }
    }
    best
}

/// With disjoint surfaces, containment is constant on each connected component.
/// Sample each used component once, including smaller islands after the first.
fn has_contained_component(mesh: &PolyMesh, other: &[FastTri], bounds: &Aabb) -> bool {
    use crate::invariants::{dsu_find, dsu_union};
    let mut parents: Vec<u32> = (0..mesh.verts.len() as u32).collect();
    for face in &mesh.faces {
        for pair in face.verts.windows(2) {
            dsu_union(&mut parents, pair[0] as u32, pair[1] as u32);
        }
    }
    let mut checked = vec![false; parents.len()];
    for face in &mesh.faces {
        let Some(&vertex) = face.verts.first() else { continue };
        let id = dsu_find(&mut parents, vertex as u32) as usize;
        if !std::mem::replace(&mut checked[id], true) {
            let p = mesh.verts[vertex];
            if bounds.overlaps(&Aabb { min: p, max: p }, 0.0) && point_inside_tris(other, p) {
                return true;
            }
        }
    }
    false
}

/// Minimum surface distance with flush-contact vs. volumetric-intersection detection,
/// consistent with `classify_pair_contact` (`lint`).
pub fn clearance(a: &PolyMesh, b: &PolyMesh) -> ClearanceReport {
    let bba = a.aabb();
    let bbb = b.aabb();
    let gap = [
        (bba.min.x - bbb.max.x).max(bbb.min.x - bba.max.x),
        (bba.min.y - bbb.max.y).max(bbb.min.y - bba.max.y),
        (bba.min.z - bbb.max.z).max(bbb.min.z - bba.max.z),
    ];
    let tris_a = mesh_tris(a);
    let tris_b = mesh_tris(b);
    let bvh_b = if tris_b.len() > 24 && tris_a.len() > 8 {
        Some(SpatialBvh::build(&tris_b))
    } else {
        None
    };
    let (d2, pa, pb) = closest_surfaces_with_bvh(&tris_a, &tris_b, bvh_b.as_ref(), &bbb);
    let scale = bba.size().len().max(bbb.size().len()).max(1e-12);
    let contact_eps = 1e-12 * scale;
    let contact_eps2 = contact_eps * contact_eps;
    let touching = d2 < contact_eps2;
    let ov_x = bba.max.x.min(bbb.max.x) - bba.min.x.max(bbb.min.x);
    let ov_y = bba.max.y.min(bbb.max.y) - bba.min.y.max(bbb.min.y);
    let ov_z = bba.max.z.min(bbb.max.z) - bba.min.z.max(bbb.min.z);
    let sa = bba.size();
    let sb = bbb.size();
    let min_span = [sa.x, sa.y, sa.z, sb.x, sb.y, sb.z]
        .into_iter()
        .filter(|&v| v > 1e-12)
        .fold(scale, f64::min);
    let flush_eps = (1e-4 * min_span).min(1e-4 * scale);
    let aabb_strictly_overlaps = ov_x > flush_eps && ov_y > flush_eps && ov_z > flush_eps;

    let (intersecting, flush_contact) = if !touching {
        // With disjoint surfaces, winding containment is exact (no boundary-vertex ambiguity)
        // and catches fully-embedded thin parts regardless of outer-housing scale.
        let contained = d2.is_finite()
            && bba.overlaps(&bbb, 0.0)
            && (has_contained_component(a, &tris_b, &bbb)
                || has_contained_component(b, &tris_a, &bba));
        (contained, false)
    } else if !aabb_strictly_overlaps {
        // AABBs overlap by <= flush_eps along at least one axis: flush mating contact.
        (false, true)
    } else {
        let bvh_b_ref = bvh_b.unwrap_or_else(|| SpatialBvh::build(&tris_b));
        let bvh_a = SpatialBvh::build(&tris_a);
        if has_deep_penetration(&tris_a, &tris_b, &bvh_a, &bvh_b_ref, &bba, &bbb, min_span) {
            (true, false)
        } else {
            (false, true)
        }
    };

    ClearanceReport {
        min_distance: if intersecting || flush_contact { 0.0 } else { d2.sqrt() },
        intersecting,
        flush_contact,
        closest_a: pa.to_array(),
        closest_b: pb.to_array(),
        aabb_gap: gap,
    }
}

/// Pairwise assembly contact classification for Layer A deterministic critique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContactKind {
    Intersecting,
    FlushContact,
    NearGap,
    Disjoint,
}

impl ContactKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Intersecting => "INTERSECTING",
            Self::FlushContact => "CONTACT",
            Self::NearGap => "NEAR_GAP",
            Self::Disjoint => "DISJOINT",
        }
    }
}

/// Pairwise contact entry between two named parts in a scene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartContact {
    pub a: String,
    pub b: String,
    pub kind: ContactKind,
    pub min_distance: f64,
}

/// Returns an inward-side witness point along an edge of `edges` if that edge strictly pierces
/// the interior of `face` (rejecting coplanar or boundary-edge grazes such as a flush pin in a bore).
fn strict_piercing_witness(edges: &[Vec3; 3], face: &[Vec3; 3], eps: f64, nudge: f64) -> Option<Vec3> {
    let normal = (face[1] - face[0]).cross(face[2] - face[0]);
    let nlen = normal.len();
    if nlen < 1e-14 {
        return None;
    }
    let n_hat = normal * (1.0 / nlen);
    let heights = edges.map(|p| (p - face[0]).dot(n_hat));
    for i in 0..3 {
        let j = (i + 1) % 3;
        let (a, b) = (heights[i], heights[j]);
        if a.min(b) > -eps || a.max(b) < eps {
            continue;
        }
        let p = edges[i].lerp(edges[j], a / (a - b));
        let strictly_inside = (0..3).all(|k| {
            let e = face[(k + 1) % 3] - face[k];
            let elen = e.len();
            elen > 1e-14 && e.cross(p - face[k]).dot(n_hat) > eps * elen
        });
        if strictly_inside {
            // Step from `p` along the piercing segment into the inward (-n_hat) half-space of `face`.
            let inward_end = if a < 0.0 { edges[i] } else { edges[j] };
            let dir = inward_end - p;
            let dlen = dir.len();
            if dlen > 1e-12 {
                let step = nudge.min(0.5 * dlen);
                return Some(p + dir * (step / dlen));
            }
        }
    }
    None
}

fn has_deep_penetration(
    tris_a: &[FastTri],
    tris_b: &[FastTri],
    bvh_a: &SpatialBvh,
    bvh_b: &SpatialBvh,
    bba: &Aabb,
    bbb: &Aabb,
    min_span: f64,
) -> bool {
    let eps = (1e-4 * min_span).max(1e-9);
    let nudge = (2e-4 * min_span).max(1e-7).min(0.25 * min_span);
    let min_clear_sq = (eps * 0.25) * (eps * 0.25);
    let is_strictly_inside = |p: Vec3, dst: &[FastTri], dst_bvh: &SpatialBvh, dst_bb: &Aabb| -> bool {
        if !dst_bb.overlaps(&Aabb { min: p, max: p }, 0.0) || !point_inside_tris(dst, p) {
            return false;
        }
        !dst_bvh.point_within_dist_sq(dst, p, min_clear_sq)
    };

    // 1. BVH-accelerated overlap: only test triangle pairs whose AABBs actually touch.
    let mut cands: Vec<u32> = Vec::with_capacity(32);
    for ta in tris_a {
        if aabb_dist_sq(&ta.aabb, bbb) > 0.0 {
            continue;
        }
        bvh_b.query_overlap(&ta.aabb, &mut cands);
        for &bi in &cands {
            let tb = &tris_b[bi as usize];
            if aabb_dist_sq(&ta.aabb, &tb.aabb) > 0.0 {
                continue;
            }
            if let Some(q) = strict_piercing_witness(&ta.v, &tb.v, eps, nudge) {
                if is_strictly_inside(q, tris_b, bvh_b, bbb) {
                    return true;
                }
            }
            if let Some(q) = strict_piercing_witness(&tb.v, &ta.v, eps, nudge) {
                if is_strictly_inside(q, tris_a, bvh_a, bba) {
                    return true;
                }
            }
        }
    }
    // 2. Check whether any inward-nudged face centroid of `src` lies strictly inside BOTH `src`
    // and `dst` (catches full containment while preventing thin-shim overshoot into a flush neighbor).
    let check_centroids = |src: &[FastTri],
                           src_bvh: &SpatialBvh,
                           src_bb: &Aabb,
                           dst: &[FastTri],
                           dst_bvh: &SpatialBvh,
                           dst_bb: &Aabb|
     -> bool {
        for t in src {
            if aabb_dist_sq(&t.aabb, dst_bb) > 0.0 {
                continue;
            }
            let c = (t.v[0] + t.v[1] + t.v[2]) * (1.0 / 3.0);
            let n = (t.v[1] - t.v[0]).cross(t.v[2] - t.v[0]);
            let nl = n.len();
            if nl < 1e-14 {
                continue;
            }
            let p_in = c - n * (nudge / nl);
            if is_strictly_inside(p_in, dst, dst_bvh, dst_bb)
                && is_strictly_inside(p_in, src, src_bvh, src_bb)
            {
                return true;
            }
        }
        false
    };
    check_centroids(tris_a, bvh_a, bba, tris_b, bvh_b, bbb)
        || check_centroids(tris_b, bvh_b, bbb, tris_a, bvh_a, bba)
}

/// Classify pairwise contact between `a` and `b` using scale-invariant grazing ratio
/// (`0 < min_dist < grazing_ratio * pair_diag`, or an absolute `abs_tolerance` in model units)
/// and deep-penetration vs flush-contact disambiguation.
pub fn classify_contact(
    a: &PolyMesh,
    b: &PolyMesh,
    grazing_ratio: f64,
    abs_tolerance: Option<f64>,
) -> (ContactKind, f64) {
    let bba = a.aabb();
    let bbb = b.aabb();
    if !bba.is_valid() || !bbb.is_valid() {
        return (ContactKind::Disjoint, f64::INFINITY);
    }
    let mut union_bb = bba;
    union_bb.include(bbb.min);
    union_bb.include(bbb.max);
    let scale = union_bb.size().len().max(1e-9);
    let grazing_max = abs_tolerance.map_or((grazing_ratio * scale).max(1e-12), |t| t.max(1e-12));

    // Fast AABB lower bound reject
    let bb_d2 = aabb_dist_sq(&bba, &bbb);
    if bb_d2 > grazing_max * grazing_max {
        return (ContactKind::Disjoint, bb_d2.sqrt());
    }

    // Build triangles and BVH once and reuse across clearance + deep-penetration checks
    let tris_a = mesh_tris(a);
    let tris_b = mesh_tris(b);
    let bvh_b = if tris_b.len() > 24 && tris_a.len() > 8 {
        Some(SpatialBvh::build(&tris_b))
    } else {
        None
    };
    let (d2, _, _) = closest_surfaces_with_bvh(&tris_a, &tris_b, bvh_b.as_ref(), &bbb);
    let cscale = bba.size().len().max(bbb.size().len()).max(1e-12);
    let contact_eps = (1e-5 * cscale).min(1e-5).min(grazing_max * 0.25);
    let touching = d2 < contact_eps * contact_eps;

    if !touching {
        if d2.is_finite()
            && bba.overlaps(&bbb, 0.0)
            && (has_contained_component(a, &tris_b, &bbb)
                || has_contained_component(b, &tris_a, &bba))
        {
            return (ContactKind::Intersecting, 0.0);
        }
        let min_dist = d2.sqrt();
        if min_dist > 0.0 && min_dist < grazing_max {
            return (ContactKind::NearGap, min_dist);
        }
        return (ContactKind::Disjoint, min_dist);
    }

    // Disambiguate flush mating contact vs volumetric interpenetration:
    // use the smaller part's minimum axis extent so thin embedded plates are not misclassified.
    let ov_x = bba.max.x.min(bbb.max.x) - bba.min.x.max(bbb.min.x);
    let ov_y = bba.max.y.min(bbb.max.y) - bba.min.y.max(bbb.min.y);
    let ov_z = bba.max.z.min(bbb.max.z) - bba.min.z.max(bbb.min.z);
    let sa = bba.size();
    let sb = bbb.size();
    let min_span = [sa.x, sa.y, sa.z, sb.x, sb.y, sb.z]
        .into_iter()
        .filter(|&v| v > 1e-12)
        .fold(scale, f64::min);
    let flush_eps = (1e-4 * min_span).min(1e-4 * scale);
    if ov_x <= flush_eps || ov_y <= flush_eps || ov_z <= flush_eps {
        return (ContactKind::FlushContact, 0.0);
    }

    let bvh_b_ref = bvh_b.unwrap_or_else(|| SpatialBvh::build(&tris_b));
    let bvh_a = SpatialBvh::build(&tris_a);
    if has_deep_penetration(&tris_a, &tris_b, &bvh_a, &bvh_b_ref, &bba, &bbb, scale) {
        (ContactKind::Intersecting, 0.0)
    } else {
        (ContactKind::FlushContact, 0.0)
    }
}

/// Result of a stateless kinematic clearance sweep (`swing_clearance` or `slide_clearance`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SweepClearanceReport {
    /// `true` iff no sampled pose along the motion path has volumetric interpenetration.
    pub clear: bool,
    /// Minimum surface clearance across all sampled poses (`0.0` for flush contact, `< 0.0` on volumetric collision).
    pub min_clearance: f64,
    /// Motion parameter (degrees for swing, model units for slide) where the minimum/collision occurred.
    pub worst_param: f64,
    /// Witness point (midpoint of closest surface pair) at `worst_param`.
    pub witness_point: [f64; 3],
    /// Number of discrete poses evaluated (always includes exact endpoints and overtravel when `tol > 0`).
    pub steps_evaluated: usize,
}

impl SweepClearanceReport {
    pub fn summary(&self, kind: &str, part: &str, obstacle: &str, unit_label: &str) -> String {
        if !self.clear {
            format!(
                "{kind}({part}, {obstacle}): COLLISION at {:.2}{unit_label} hit=[{:.3},{:.3},{:.3}] (steps={})",
                self.worst_param,
                self.witness_point[0],
                self.witness_point[1],
                self.witness_point[2],
                self.steps_evaluated
            )
        } else {
            format!(
                "{kind}({part}, {obstacle}): CLEAR min_dist={:.4} at {:.2}{unit_label} (steps={})",
                self.min_clearance, self.worst_param, self.steps_evaluated
            )
        }
    }
}

/// Rotate point `p` around axis `(origin, unit_axis)` by `angle_rad` (Rodrigues' formula).
#[inline]
pub fn rotate_around_axis(p: Vec3, origin: Vec3, unit_axis: Vec3, angle_rad: f64) -> Vec3 {
    let v = p - origin;
    let (s, c) = angle_rad.sin_cos();
    let k_dot_v = unit_axis.dot(v);
    let k_cross_v = unit_axis.cross(v);
    origin + v * c + k_cross_v * s + unit_axis * (k_dot_v * (1.0 - c))
}

fn sample_sweep_params(target: f64, steps: usize, tol: f64) -> Vec<f64> {
    let n = steps.clamp(2, 256);
    let mut params = Vec::with_capacity(n + 2);
    for i in 0..=n {
        let t = (i as f64) / (n as f64);
        params.push(target * t);
    }
    if tol > 0.0 {
        let sign = if target < 0.0 { -1.0 } else { 1.0 };
        params.push(target + sign * tol);
    }
    params
}

/// Evaluate exact clearance of a pre-transformed pose against a pre-built obstacle BVH.
fn clearance_against_prepared(
    pose: &PolyMesh,
    obstacle: &PolyMesh,
    tris_b: &[FastTri],
    bvh_b: Option<&SpatialBvh>,
    bbb: &Aabb,
) -> ClearanceReport {
    let bba = pose.aabb();
    let gap = [
        (bba.min.x - bbb.max.x).max(bbb.min.x - bba.max.x),
        (bba.min.y - bbb.max.y).max(bbb.min.y - bba.max.y),
        (bba.min.z - bbb.max.z).max(bbb.min.z - bba.max.z),
    ];
    let tris_a = mesh_tris(pose);
    let (d2, pa, pb) = closest_surfaces_with_bvh(&tris_a, tris_b, bvh_b, bbb);
    let scale = bba.size().len().max(bbb.size().len()).max(1e-12);
    let contact_eps = 1e-12 * scale;
    let touching = d2 < contact_eps * contact_eps;
    let ov_x = bba.max.x.min(bbb.max.x) - bba.min.x.max(bbb.min.x);
    let ov_y = bba.max.y.min(bbb.max.y) - bba.min.y.max(bbb.min.y);
    let ov_z = bba.max.z.min(bbb.max.z) - bba.min.z.max(bbb.min.z);
    let sa = bba.size();
    let sb = bbb.size();
    let min_span = [sa.x, sa.y, sa.z, sb.x, sb.y, sb.z]
        .into_iter()
        .filter(|&v| v > 1e-12)
        .fold(scale, f64::min);
    let flush_eps = (1e-4 * min_span).min(1e-4 * scale);
    let aabb_strictly_overlaps = ov_x > flush_eps && ov_y > flush_eps && ov_z > flush_eps;

    let (intersecting, flush_contact) = if !touching {
        let contained = d2.is_finite()
            && bba.overlaps(bbb, 0.0)
            && (has_contained_component(pose, tris_b, bbb)
                || has_contained_component(obstacle, &tris_a, &bba));
        (contained, false)
    } else if !aabb_strictly_overlaps {
        (false, true)
    } else {
        let owned_bvh;
        let bvh_b_ref = match bvh_b {
            Some(b) => b,
            None => {
                owned_bvh = SpatialBvh::build(tris_b);
                &owned_bvh
            }
        };
        let bvh_a = SpatialBvh::build(&tris_a);
        if has_deep_penetration(&tris_a, tris_b, &bvh_a, bvh_b_ref, &bba, bbb, min_span) {
            (true, false)
        } else {
            (false, true)
        }
    };

    ClearanceReport {
        min_distance: if intersecting || flush_contact { 0.0 } else { d2.sqrt() },
        intersecting,
        flush_contact,
        closest_a: pa.to_array(),
        closest_b: pb.to_array(),
        aabb_gap: gap,
    }
}

/// Stateless revolute articulation clearance sweep: rotates `part` around `(origin, axis)` from
fn safe_unit_vec(v: Vec3) -> Option<Vec3> {
    if !v.is_finite() {
        return None;
    }
    let m = v.x.abs().max(v.y.abs()).max(v.z.abs());
    if !m.is_finite() || m <= 1e-18 {
        return None;
    }
    let scaled = Vec3::new(v.x / m, v.y / m, v.z / m);
    let len = scaled.len();
    if !len.is_finite() || len <= 1e-18 {
        return None;
    }
    let u = scaled * (1.0 / len);
    if u.is_finite() && u.len_sq() > 0.5 {
        Some(u)
    } else {
        None
    }
}

fn safe_vec_norm(v: Vec3) -> f64 {
    if !v.is_finite() {
        return f64::INFINITY;
    }
    let m = v.x.abs().max(v.y.abs()).max(v.z.abs());
    if m == 0.0 {
        return 0.0;
    }
    let scaled = Vec3::new(v.x / m, v.y / m, v.z / m);
    scaled.len() * m
}

/// Stateless revolute articulation clearance sweep: rotates `part` around `(origin, axis)` from
/// `0` to `deg` (plus overtravel `tol` degrees when `tol > 0`), always evaluating exact endpoints.
pub fn swing_clearance(
    part: &PolyMesh,
    obstacle: &PolyMesh,
    origin: Vec3,
    axis: Vec3,
    deg: f64,
    steps: usize,
    tol: f64,
) -> Result<SweepClearanceReport, String> {
    let Some(unit_axis) = safe_unit_vec(axis) else {
        return Err("swing_clear requires finite origin and non-zero axis".into());
    };
    if !origin.is_finite() {
        return Err("swing_clear requires finite origin and non-zero axis".into());
    }
    if !deg.is_finite() || !tol.is_finite() || tol < 0.0 {
        return Err("swing_clear requires finite deg and non-negative tol".into());
    }
    if part.faces.is_empty() || obstacle.faces.is_empty() {
        return Err("swing_clear requires non-empty meshes".into());
    }
    if !part.verts.iter().all(|v| v.is_finite()) || !obstacle.verts.iter().all(|v| v.is_finite()) {
        return Err("swing_clear requires meshes with finite vertices".into());
    }
    let tris_b = mesh_tris(obstacle);
    if tris_b.is_empty() || mesh_tris(part).is_empty() {
        return Err("swing_clear requires meshes with valid triangles".into());
    }
    let bbb = obstacle.aabb();
    let bvh_b = if tris_b.len() > 24 {
        Some(SpatialBvh::build(&tris_b))
    } else {
        None
    };

    let raw_span = safe_vec_norm(part.aabb().size());
    if !raw_span.is_finite() {
        return Err("swing_clear part bounding box overflowed finite range".into());
    }
    let part_span = raw_span.max(1e-12);
    let origin_mag = safe_vec_norm(origin);
    if !origin_mag.is_finite() || !(1e12 * part_span).is_finite() || origin_mag > 1e12 * part_span {
        return Err("swing_clear origin magnitude exceeds double-precision range relative to part size".into());
    }
    let params = sample_sweep_params(deg, steps, tol);
    let mut pose = part.clone();
    let mut min_clear = f64::INFINITY;
    let mut worst_param = 0.0;
    let mut witness = [0.0; 3];

    for (idx, &ang_deg) in params.iter().enumerate() {
        let rad = ang_deg.to_radians();
        for (dst, &src) in pose.verts.iter_mut().zip(&part.verts) {
            let p = rotate_around_axis(src, origin, unit_axis, rad);
            if !p.is_finite() {
                return Err(format!(
                    "swing_clear pose overflowed to non-finite coordinates at {ang_deg:.2}deg"
                ));
            }
            *dst = p;
        }
        let rep = clearance_against_prepared(&pose, obstacle, &tris_b, bvh_b.as_ref(), &bbb);
        let mid = [
            0.5 * (rep.closest_a[0] + rep.closest_b[0]),
            0.5 * (rep.closest_a[1] + rep.closest_b[1]),
            0.5 * (rep.closest_a[2] + rep.closest_b[2]),
        ];
        if rep.intersecting {
            return Ok(SweepClearanceReport {
                clear: false,
                min_clearance: -1.0,
                worst_param: ang_deg,
                witness_point: mid,
                steps_evaluated: idx + 1,
            });
        }
        if rep.min_distance < min_clear {
            min_clear = rep.min_distance;
            worst_param = ang_deg;
            witness = mid;
        }
    }

    Ok(SweepClearanceReport {
        clear: true,
        min_clearance: min_clear,
        worst_param,
        witness_point: witness,
        steps_evaluated: params.len(),
    })
}

/// Stateless prismatic articulation clearance sweep: translates `part` along `dir` from
/// `0` to `dist` (plus overtravel `tol` when `tol > 0`), always evaluating exact endpoints.
pub fn slide_clearance(
    part: &PolyMesh,
    obstacle: &PolyMesh,
    dir: Vec3,
    dist: f64,
    steps: usize,
    tol: f64,
) -> Result<SweepClearanceReport, String> {
    let Some(unit_dir) = safe_unit_vec(dir) else {
        return Err("slide_clear requires finite non-zero direction".into());
    };
    if !dist.is_finite() || !tol.is_finite() || tol < 0.0 {
        return Err("slide_clear requires finite dist and non-negative tol".into());
    }
    if part.faces.is_empty() || obstacle.faces.is_empty() {
        return Err("slide_clear requires non-empty meshes".into());
    }
    if !part.verts.iter().all(|v| v.is_finite()) || !obstacle.verts.iter().all(|v| v.is_finite()) {
        return Err("slide_clear requires meshes with finite vertices".into());
    }
    let tris_b = mesh_tris(obstacle);
    if tris_b.is_empty() || mesh_tris(part).is_empty() {
        return Err("slide_clear requires meshes with valid triangles".into());
    }
    let bbb = obstacle.aabb();
    let bvh_b = if tris_b.len() > 24 {
        Some(SpatialBvh::build(&tris_b))
    } else {
        None
    };

    let raw_span = safe_vec_norm(part.aabb().size());
    if !raw_span.is_finite() {
        return Err("slide_clear part bounding box overflowed finite range".into());
    }
    let part_span = raw_span.max(1e-12);
    let travel = dist.abs() + tol;
    if !travel.is_finite() || !(1e12 * part_span).is_finite() || travel > 1e12 * part_span {
        return Err("slide_clear travel distance exceeds double-precision range relative to part size".into());
    }
    let params = sample_sweep_params(dist, steps, tol);
    let mut pose = part.clone();
    let mut min_clear = f64::INFINITY;
    let mut worst_param = 0.0;
    let mut witness = [0.0; 3];

    for (idx, &d) in params.iter().enumerate() {
        let delta = unit_dir * d;
        for (dst, &src) in pose.verts.iter_mut().zip(&part.verts) {
            let p = src + delta;
            if !p.is_finite() {
                return Err(format!(
                    "slide_clear pose overflowed to non-finite coordinates at distance {d:.3}"
                ));
            }
            *dst = p;
        }
        let rep = clearance_against_prepared(&pose, obstacle, &tris_b, bvh_b.as_ref(), &bbb);
        let mid = [
            0.5 * (rep.closest_a[0] + rep.closest_b[0]),
            0.5 * (rep.closest_a[1] + rep.closest_b[1]),
            0.5 * (rep.closest_a[2] + rep.closest_b[2]),
        ];
        if rep.intersecting {
            return Ok(SweepClearanceReport {
                clear: false,
                min_clearance: -1.0,
                worst_param: d,
                witness_point: mid,
                steps_evaluated: idx + 1,
            });
        }
        if rep.min_distance < min_clear {
            min_clear = rep.min_distance;
            worst_param = d;
            witness = mid;
        }
    }

    Ok(SweepClearanceReport {
        clear: true,
        min_clearance: min_clear,
        worst_param,
        witness_point: witness,
        steps_evaluated: params.len(),
    })
}

/// Check whether a set of named meshes forms a single connected contact graph
/// (edges connect parts with `FlushContact`, `Intersecting`, or gap `<= tol`).
/// Returns `(is_connected, groups)` where `groups` lists the connected components of part names.
pub fn check_connected(parts: &[(&str, &PolyMesh)], tol: f64) -> (bool, Vec<Vec<String>>) {
    let n = parts.len();
    if n <= 1 {
        let groups = if n == 0 {
            Vec::new()
        } else {
            vec![vec![parts[0].0.to_string()]]
        };
        return (true, groups);
    }
    let bounds: Vec<Aabb> = parts.iter().map(|(_, m)| m.aabb()).collect();
    let tol = tol.max(0.0);
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in 0..n {
        if !bounds[i].is_valid() {
            continue;
        }
        for j in (i + 1)..n {
            if !bounds[j].is_valid() || !bounds[i].overlaps(&bounds[j], tol + 1e-6) {
                continue;
            }
            let rep = clearance(parts[i].1, parts[j].1);
            if rep.intersecting || rep.flush_contact || rep.min_distance <= tol {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
    }
    let mut visited = vec![false; n];
    let mut groups: Vec<Vec<String>> = Vec::new();
    for start in 0..n {
        if visited[start] {
            continue;
        }
        let mut comp = Vec::new();
        let mut stack = vec![start];
        visited[start] = true;
        while let Some(u) = stack.pop() {
            comp.push(parts[u].0.to_string());
            for &v in &adj[u] {
                if !visited[v] {
                    visited[v] = true;
                    stack.push(v);
                }
            }
        }
        comp.sort();
        groups.push(comp);
    }
    (groups.len() <= 1, groups)
}

/// Exact 2D horizontal cross-section query at elevation `Z = z`.
pub fn section_z(mesh: &PolyMesh, z: f64) -> SectionReport {
    // Use exact half-open [z, +inf) vertex classification so horizontal faces at exact z
    // do not double-count cross-section edges.
    let mesh_bb = mesh.aabb();
    let mesh_scale = if mesh_bb.is_valid() {
        (mesh_bb.max.x - mesh_bb.min.x)
            .hypot(mesh_bb.max.y - mesh_bb.min.y)
            .max(1e-12)
    } else {
        1.0
    };
    let min_seg_len = (mesh_scale * 1e-9).max(f64::EPSILON * 1e3);
    let mut segs: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for fi in 0..mesh.faces.len() {
        for [ia, ib, ic] in mesh.triangulate_face(fi) {
            let v = [mesh.verts[ia], mesh.verts[ib], mesh.verts[ic]];
            let d = [v[0].z - z, v[1].z - z, v[2].z - z];
            // Strictly above (>= 0) vs strictly below (< 0)
            let above = [d[0] >= 0.0, d[1] >= 0.0, d[2] >= 0.0];
            let cnt = above.iter().filter(|&&b| b).count();
            if cnt == 0 || cnt == 3 {
                continue;
            }
            let mut pts: [(f64, f64); 2] = [(0.0, 0.0); 2];
            let mut k = 0;
            for i in 0..3 {
                let j = (i + 1) % 3;
                if above[i] != above[j] {
                    let t = d[i] / (d[i] - d[j]);
                    let p = v[i].lerp(v[j], t);
                    if k < 2 {
                        pts[k] = (p.x, p.y);
                        k += 1;
                    }
                }
            }
            if k == 2 {
                let len = (pts[1].0 - pts[0].0).hypot(pts[1].1 - pts[0].1);
                if len > min_seg_len {
                    // Orient segment so interior of solid is to the LEFT (CCW outer, CW hole)
                    let n = (v[1] - v[0]).cross(v[2] - v[0]);
                    let seg_dx = pts[1].0 - pts[0].0;
                    let seg_dy = pts[1].1 - pts[0].1;
                    // Outward 2D normal of CCW segment (dx, dy) is (dy, -dx)
                    let oriented = if seg_dy * n.x - seg_dx * n.y >= 0.0 {
                        (pts[0], pts[1])
                    } else {
                        (pts[1], pts[0])
                    };
                    for &(x, y) in &[oriented.0, oriented.1] {
                        min_x = min_x.min(x);
                        min_y = min_y.min(y);
                        max_x = max_x.max(x);
                        max_y = max_y.max(y);
                    }
                    segs.push(oriented);
                }
            }
        }
    }

    if segs.is_empty() {
        return SectionReport {
            z,
            area: 0.0,
            perimeter: 0.0,
            loops: 0,
            bbox_min: [0.0, 0.0],
            bbox_max: [0.0, 0.0],
            size: [0.0, 0.0],
        };
    }

    let mut area2 = 0.0f64;
    let mut perimeter = 0.0f64;
    for &(a, b) in &segs {
        area2 += a.0 * b.1 - b.0 * a.1;
        perimeter += (b.0 - a.0).hypot(b.1 - a.1);
    }

    // Count connected closed loops via endpoint adjacency
    let diag = (max_x - min_x).hypot(max_y - min_y).max(mesh_scale);
    let min_len = segs
        .iter()
        .map(|&(a, b)| (b.0 - a.0).hypot(b.1 - a.1))
        .fold(f64::INFINITY, f64::min);
    let close_tol = (diag * 1e-5).min(min_len * 0.25).max(diag * 1e-9);
    let tol2 = close_tol * close_tol;
    let match_tol = (diag * 1e-4).max(close_tol * 4.0);
    let match_tol2 = match_tol * match_tol;

    let mut used = vec![false; segs.len()];
    let mut loops = 0usize;
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        loops += 1;
        used[start] = true;
        let mut cur = segs[start].1;
        let origin = segs[start].0;
        let mut steps = 1usize;
        for _ in 0..segs.len() {
            if steps >= 2 && (cur.0 - origin.0).powi(2) + (cur.1 - origin.1).powi(2) < tol2 {
                break;
            }
            let mut next_idx = None;
            let mut best_d2 = match_tol2;
            for j in 0..segs.len() {
                if used[j] {
                    continue;
                }
                let d2 = (segs[j].0 .0 - cur.0).powi(2) + (segs[j].0 .1 - cur.1).powi(2);
                if d2 < best_d2 {
                    best_d2 = d2;
                    next_idx = Some(j);
                }
            }
            if let Some(ni) = next_idx {
                used[ni] = true;
                cur = segs[ni].1;
                steps += 1;
            } else {
                break;
            }
        }
    }

    SectionReport {
        z,
        area: 0.5 * area2.abs(),
        perimeter,
        loops,
        bbox_min: [min_x, min_y],
        bbox_max: [max_x, max_y],
        size: [max_x - min_x, max_y - min_y],
    }
}

/// Align `mesh`'s `min`, `center`, or `max` coordinate along `axis` ('x'|'y'|'z') to `target`.
pub fn align_mesh(mesh: &mut PolyMesh, axis: char, mode: &str, target: f64) -> Result<(), String> {
    let bb = mesh.aabb();
    if !bb.is_valid() {
        return Ok(());
    }
    let (mn, mx) = match axis.to_ascii_lowercase() {
        'x' => (bb.min.x, bb.max.x),
        'y' => (bb.min.y, bb.max.y),
        'z' => (bb.min.z, bb.max.z),
        _ => return Err(format!("invalid align axis '{axis}' (use x, y, z)")),
    };
    let cur = match mode.to_lowercase().as_str() {
        "min" | "bottom" | "left" | "front" | "lo" => mn,
        "max" | "top" | "right" | "back" | "hi" => mx,
        "center" | "mid" | "middle" => 0.5 * (mn + mx),
        _ => return Err(format!("invalid align mode '{mode}' (use min, center, max)")),
    };
    let delta = target - cur;
    match axis.to_ascii_lowercase() {
        'x' => mesh.translate(Vec3::new(delta, 0.0, 0.0)),
        'y' => mesh.translate(Vec3::new(0.0, delta, 0.0)),
        _ => mesh.translate(Vec3::new(0.0, 0.0, delta)),
    }
    Ok(())
}

/// Place `mesh` directly on top of `base` (`mesh.min.z = base.max.z + gap`).
pub fn place_on_mesh(mesh: &mut PolyMesh, base: &PolyMesh, gap: f64) {
    let bb_base = base.aabb();
    let bb_m = mesh.aabb();
    if bb_base.is_valid() && bb_m.is_valid() {
        mesh.translate(Vec3::new(0.0, 0.0, (bb_base.max.z + gap) - bb_m.min.z));
    }
}
