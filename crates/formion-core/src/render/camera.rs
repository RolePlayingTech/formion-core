use super::{OrthoCam, PolyMesh, Vec3};
use serde::Deserialize;
use std::collections::HashMap;

/// One frame of a camera path, in Formion's right-handed Z-up scene coordinates.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub eye: [f64; 3],
    pub target: [f64; 3],
    pub up: [f64; 3],
    pub width: usize,
    pub height: usize,
    pub ortho_height: Option<f64>,
    pub fov_y_degrees: Option<f64>,
}

pub(super) struct Frame {
    pub axes: OrthoCam,
    pub eye: Vec3,
    center: [f64; 2],
    scale: f64,
    pub perspective: bool,
    pub near: f64,
    depth_min: f64,
    depth_span: f64,
}

impl Frame {
    pub fn new(camera: &Camera, mesh: &PolyMesh) -> Result<Self, String> {
        if !(1..=2048).contains(&camera.width) || !(1..=2048).contains(&camera.height) {
            return Err("camera width and height must each be in 1..=2048".into());
        }
        let eye = Vec3::from_array(camera.eye);
        let target = Vec3::from_array(camera.target);
        let up = Vec3::from_array(camera.up);
        if !eye.is_finite() || !target.is_finite() || !up.is_finite() {
            return Err("eye, target and up must define a finite camera frame".into());
        }
        let direction = target - eye;
        let axes = OrthoCam::from_dir(direction, up.normalized());
        if !axes.right.len_sq().is_finite() || axes.right.len_sq() < 0.99 || !direction.len().is_finite() {
            return Err("eye, target and up must define a finite camera frame".into());
        }
        let height = camera.height as f64;
        let (scale, perspective) = match (camera.ortho_height, camera.fov_y_degrees) {
            (Some(h), None) if h.is_finite() && h > 0.0 => (height / h, false),
            (None, Some(a)) if a > 0.0 && a < 180.0 => {
                (height * 0.5 / (a.to_radians() * 0.5).tan(), true)
            }
            _ => {
                return Err("supply one positive ortho_height or fov_y_degrees in (0, 180)".into())
            }
        };
        let near = direction.len() * 1e-4;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &p in &mesh.verts {
            let d = (p - eye).dot(axes.fwd).max(near);
            lo = lo.min(d);
            hi = hi.max(d);
        }
        if perspective {
            // Negative reciprocal eye distance interpolates linearly on screen.
            lo = -1.0 / lo;
            hi = -1.0 / hi;
        }
        Ok(Self {
            axes,
            eye,
            center: [camera.width as f64 * 0.5, height * 0.5],
            scale,
            perspective,
            near,
            depth_min: lo,
            depth_span: (hi - lo).max(1e-12),
        })
    }

    pub fn distance(&self, p: Vec3) -> f64 {
        (p - self.eye).dot(self.axes.fwd)
    }

    pub fn buffer_depth(&self, d: f64) -> f64 {
        let z = if self.perspective { -1.0 / d } else { d };
        (z - self.depth_min) / self.depth_span
    }

    pub fn project(&self, p: Vec3) -> [f64; 3] {
        let offset = p - self.eye;
        let d = offset.dot(self.axes.fwd);
        let s = if self.perspective {
            self.scale / d
        } else {
            self.scale
        };
        [
            self.center[0] + offset.dot(self.axes.right) * s,
            self.center[1] - offset.dot(self.axes.up) * s,
            d,
        ]
    }

    // Clip only when the mesh crosses the eye plane. Keep shared intersections
    // indexed so the feature-edge pass does not outline triangle boundaries.
    pub fn clip(&self, mesh: &PolyMesh) -> Option<PolyMesh> {
        if mesh.verts.iter().all(|&p| self.distance(p) >= self.near) {
            return None;
        }
        let mut out = PolyMesh::new();
        out.materials = mesh.materials.clone();
        out.smooth_angle_deg = mesh.smooth_angle_deg;
        out.weighted_normals = mesh.weighted_normals;
        out.verts = mesh.verts.clone();
        let mut intersections = HashMap::new();
        for (i, face) in mesh.faces.iter().enumerate() {
            if face
                .verts
                .iter()
                .all(|&v| self.distance(mesh.verts[v]) >= self.near)
            {
                out.faces.push(face.clone());
                continue;
            }
            let has_colors = face.colors.len() == face.verts.len();
            for tri in mesh.triangulate_face_corners(i) {
                let mut clipped = smallvec::SmallVec::<[usize; 4]>::new();
                let mut clipped_colors: Vec<[f32; 4]> = Vec::new();
                for (ca, cb) in tri.into_iter().zip([tri[1], tri[2], tri[0]]) {
                    let (a, b) = (face.verts[ca], face.verts[cb]);
                    let (p, q) = (mesh.verts[a], mesh.verts[b]);
                    let (da, db) = (self.distance(p), self.distance(q));
                    if da >= self.near {
                        clipped.push(a);
                        if has_colors {
                            clipped_colors.push(face.colors[ca]);
                        }
                    }
                    if (da < self.near && db > self.near) || (da > self.near && db < self.near) {
                        let t = (self.near - da) / (db - da);
                        let k = crate::mesh::edge_key(a, b);
                        clipped.push(*intersections.entry(k).or_insert_with(|| {
                            out.add_vert(p + (q - p) * t)
                        }));
                        if has_colors {
                            let c0 = face.colors[ca];
                            let c1 = face.colors[cb];
                            let tf = t as f32;
                            clipped_colors.push([
                                c0[0] + (c1[0] - c0[0]) * tf,
                                c0[1] + (c1[1] - c0[1]) * tf,
                                c0[2] + (c1[2] - c0[2]) * tf,
                                c0[3] + (c1[3] - c0[3]) * tf,
                            ]);
                        }
                    }
                }
                if clipped.len() >= 3 {
                    let index = out.add_face(clipped, face.op_id, None);
                    out.faces[index].mat_id = face.mat_id;
                    if has_colors && clipped_colors.len() == out.faces[index].verts.len() {
                        out.faces[index].colors = clipped_colors;
                    }
                }
            }
        }
        out.compact_unused_verts();
        Some(out)
    }
}
