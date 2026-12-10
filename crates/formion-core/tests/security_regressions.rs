//! Security, DoS, panic-safety, and oracle-resistance regression tests.

use formion_core::import::{read_glb_bytes, read_obj_bytes};
use formion_core::math::Vec3;
use formion_core::mesh::PolyMesh;
use formion_core::render::{
    render_blueprint_svg_string_with_unit, render_camera_png_bytes, render_quad_png_bytes, Camera,
};
use formion_core::{Scene, Unit};

fn build_glb(json_val: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
    let mut json_bytes = json_val.to_string().into_bytes();
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let mut bin_bytes = bin.to_vec();
    while bin_bytes.len() % 4 != 0 {
        bin_bytes.push(0);
    }
    let total_len = 12 + 8 + json_bytes.len() + 8 + bin_bytes.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&bin_bytes);
    out
}

#[test]
fn glb_merged_import_enforces_cumulative_vertex_budget() {
    // One 1000-vertex quantized primitive instanced 700 times = 700,000 > 600,000 vertex budget,
    // even with zero faces emitted (empty indices accessor).
    let pos_count = 1000usize;
    let mut bin = Vec::with_capacity(pos_count * 3);
    for i in 0..pos_count {
        bin.push((i % 127) as u8);
        bin.push(((i / 127) % 127) as u8);
        bin.push(0u8);
    }
    let mut nodes = Vec::new();
    let mut roots = Vec::new();
    for i in 0..700usize {
        nodes.push(serde_json::json!({
            "mesh": 0,
            "translation": [i as f64, 0.0, 0.0]
        }));
        roots.push(i);
    }
    let gltf = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "indices": 1
            }]
        }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": bin.len() }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5121, "count": pos_count, "type": "VEC3" },
            { "bufferView": 0, "componentType": 5123, "count": 0, "type": "SCALAR" }
        ],
        "buffers": [{ "byteLength": bin.len() }]
    });
    let glb = build_glb(&gltf, &bin);
    let err = read_glb_bytes(&glb).unwrap_err();
    assert!(
        err.contains("total position budget"),
        "expected vertex amplification cap error, got: {err}"
    );
}

#[test]
fn glb_post_transform_overflow_is_rejected() {
    let mut bin = Vec::new();
    for v in [[1e30f32, 0.0, 0.0], [0.0, 1e30, 0.0], [0.0, 0.0, 1e30]] {
        for c in v {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let gltf = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{
            "mesh": 0,
            "scale": [1e300, 1e300, 1e300]
        }],
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0 }
            }]
        }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": bin.len() }],
        "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }],
        "buffers": [{ "byteLength": bin.len() }]
    });
    let glb = build_glb(&gltf, &bin);
    let err = read_glb_bytes(&glb).unwrap_err();
    assert!(
        err.contains("non-finite vertex"),
        "expected post-transform non-finite rejection, got: {err}"
    );
}

#[test]
fn renderer_handles_non_finite_vertices_and_nan_camera_up_without_panic() {
    let mut bad = PolyMesh::new();
    let v0 = bad.add_vert(Vec3::new(f64::NAN, 0.0, 0.0));
    let v1 = bad.add_vert(Vec3::new(f64::NAN, 1.0, 0.0));
    let v2 = bad.add_vert(Vec3::new(f64::NAN, 0.0, 1.0));
    bad.add_face(smallvec::smallvec![v0, v1, v2], 0, None);

    let err = render_quad_png_bytes(&bad, 256).unwrap_err();
    assert!(err.contains("non-finite"), "{err}");

    // Partially-NaN mesh (one finite vertex + one NaN vertex) must also be rejected for both quad and camera renders.
    let mut partial_nan = formion_core::primitives::make_box(1.0, 1.0, 1.0, 1);
    partial_nan.verts[0].x = f64::NAN;
    assert!(render_quad_png_bytes(&partial_nan, 128).is_err());
    let valid_cam = Camera {
        eye: [2.0, 2.0, 2.0],
        target: [0.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        width: 128,
        height: 128,
        ortho_height: Some(2.0),
        fov_y_degrees: None,
    };
    assert!(render_camera_png_bytes(&partial_nan, &valid_cam).is_err());

    // Extreme finite coordinates whose projected span overflows to infinity must return Err cleanly.
    let mut huge = formion_core::primitives::make_box(1.0, 1.0, 1.0, 1);
    huge.verts[0] = Vec3::new(-1e308, -1e308, -1e308);
    huge.verts[1] = Vec3::new(1e308, 1e308, 1e308);
    assert!(render_quad_png_bytes(&huge, 128).is_err());

    let box_mesh = formion_core::primitives::make_box(1.0, 1.0, 1.0, 1);
    let nan_cam = Camera {
        eye: [2.0, 2.0, 2.0],
        target: [0.0, 0.0, 0.0],
        up: [f64::NAN, 0.0, 1.0],
        width: 128,
        height: 128,
        ortho_height: Some(2.0),
        fov_y_degrees: None,
    };
    let cam_err = render_camera_png_bytes(&box_mesh, &nan_cam).unwrap_err();
    assert!(cam_err.contains("finite camera"), "{cam_err}");
}

#[test]
fn svg_escapes_all_xml_chars_and_marks_open_mesh_red() {
    let mut open = PolyMesh::new();
    let a = open.add_vert(Vec3::new(0.0, 0.0, 0.0));
    let b = open.add_vert(Vec3::new(1.0, 0.0, 0.0));
    let c = open.add_vert(Vec3::new(0.0, 1.0, 0.0));
    open.add_face(smallvec::smallvec![a, b, c], 0, None);

    let svg = render_blueprint_svg_string_with_unit(&open, "A&B<C>\"'D", Unit::Meter).unwrap();
    assert!(svg.contains("A&amp;B&lt;C&gt;&quot;&apos;D"), "{svg}");
    assert!(svg.contains("fill=\"#dc2626\">NON-MANIFOLD"), "{svg}");
}

#[test]
fn resolve_import_path_hides_outside_existence_oracle() {
    let base = std::env::temp_dir().join(format!(
        "formion_oracle_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("root");
    let outside = base.join("outside");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let existing = outside.join("secret.obj");
    let missing = outside.join("nope.obj");
    std::fs::write(&existing, "v 0 0 0\n").unwrap();

    let mut scene = Scene::new();
    scene.set_fs_import_roots(vec![root]);

    let err_existing = scene.load_asset_mesh(existing.to_str().unwrap()).unwrap_err();
    let err_missing = scene.load_asset_mesh(missing.to_str().unwrap()).unwrap_err();
    let err_file_dotdot = scene
        .load_asset_mesh(existing.join("..").join("x.obj").to_str().unwrap())
        .unwrap_err();
    let err_missing_dotdot = scene
        .load_asset_mesh(missing.join("..").join("x.obj").to_str().unwrap())
        .unwrap_err();
    for err in [&err_existing, &err_missing, &err_file_dotdot, &err_missing_dotdot] {
        assert!(err.contains("outside the allowed --root"), "{err}");
    }

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn obj_vertex_budget_is_bounded() {
    // 600,001 vertices of 6 bytes each ≈ 3.6 MiB (< 32 MiB byte cap), must still be rejected.
    let mut data = String::with_capacity(600_002 * 8);
    for _ in 0..600_001 {
        data.push_str("v 0 0 0\n");
    }
    let err = read_obj_bytes(data.as_bytes()).unwrap_err();
    assert!(err.contains("max vertex budget"), "{err}");
}
