use formion_core::features::extract_features;
use formion_core::instancing::{GlbSceneOptions, Trs};
use formion_core::invariants::{lint_part_with_mesh, LintOptions, MeshInvariants};
use formion_core::math::Vec3;
use formion_core::ops::{op_vcolor, VColorParams};
use formion_core::primitives::{make_box, make_cylinder};
use formion_core::render::{render_camera_png_bytes, Camera};
use formion_core::spatial::{
    check_connected, classify_contact, clearance, slide_clearance, swing_clearance, ContactKind,
};
use formion_core::{PolyMesh, Scene, Unit};

#[test]
fn concave_flush_contact_pin_in_bore_and_l_bracket() {
    // 1. Pin seated flush inside a 16-gon cylindrical bore: concave mating contact, not intersection.
    let block = make_box(10.0, 10.0, 4.0, 1);
    let bore_cutter = make_cylinder(2.0, 10.0, 16, 2);
    let plate_with_bore = formion_core::boolean::boolean_op(
        &block,
        &bore_cutter,
        formion_core::boolean::BoolOp::Difference,
        None,
        3,
    )
    .expect("bore cut");
    let pin = make_cylinder(2.0, 4.0, 16, 4);

    let rep = clearance(&plate_with_bore, &pin);
    assert!(
        !rep.intersecting && rep.flush_contact,
        "flush pin in matching bore should be FlushContact, got {rep:?}"
    );
    let (kind, dist) = classify_contact(&plate_with_bore, &pin, 0.02, None);
    assert_eq!(kind, ContactKind::FlushContact, "dist={dist}");

    // 2. Block seated flush in the inner corner of an L-bracket.
    let a = make_box(10.0, 10.0, 2.0, 5);
    let mut b = make_box(4.0, 4.0, 6.0, 6);
    b.translate(Vec3::new(3.0, 3.0, 0.0));
    let l_bracket = formion_core::boolean::boolean_op(
        &a,
        &b,
        formion_core::boolean::BoolOp::Difference,
        None,
        7,
    )
    .expect("L-bracket");
    let mut seated = make_box(4.0, 4.0, 2.0, 8);
    seated.translate(Vec3::new(3.0, 3.0, 0.0));

    let rep2 = clearance(&l_bracket, &seated);
    assert!(
        !rep2.intersecting && rep2.flush_contact,
        "flush block in L-bracket corner should not report intersection: {rep2:?}"
    );
    let (kind2, _) = classify_contact(&l_bracket, &seated, 0.02, None);
    assert_eq!(kind2, ContactKind::FlushContact);
}

#[test]
fn thin_embedded_plate_classified_as_intersecting() {
    // Large block (1000x1000x1000) with a very thin (0.05) plate embedded completely inside it.
    let big = make_box(1000.0, 1000.0, 1000.0, 1);
    let thin = make_box(500.0, 500.0, 0.05, 2);
    let (kind, _) = classify_contact(&big, &thin, 0.02, None);
    assert_eq!(
        kind,
        ContactKind::Intersecting,
        "thin plate embedded inside large solid must be Intersecting, not FlushContact"
    );

    // Zero grazing_ratio must still detect intersecting solids (never clamp contact_eps to 0).
    let (kind_zero, _) = classify_contact(&big, &thin, 0.0, None);
    assert_eq!(kind_zero, ContactKind::Intersecting);

    // Conversely, a thin 0.05 shim sitting EXTERIORLY FLUSH against a 1000-unit L-bracket
    // must classify as FlushContact (never overshoot through the shim into the L-bracket).
    let outer = make_box(1000.0, 1000.0, 200.0, 3);
    let mut cutout = make_box(500.0, 500.0, 400.0, 4);
    cutout.translate(Vec3::new(250.0, 250.0, 0.0));
    let huge_l = formion_core::boolean::boolean_op(
        &outer,
        &cutout,
        formion_core::boolean::BoolOp::Difference,
        None,
        5,
    )
    .expect("huge L-bracket");
    let mut shim = make_box(0.05, 400.0, 100.0, 6);
    shim.translate(Vec3::new(0.025, 250.0, 0.0)); // x in [0.0, 0.05], flush on x=0 wall of L-bracket
    let (shim_kind, _) = classify_contact(&huge_l, &shim, 0.02, None);
    assert_eq!(
        shim_kind,
        ContactKind::FlushContact,
        "thin shim flush against large concave L-bracket must remain FlushContact"
    );
    let shim_clr = clearance(&huge_l, &shim);
    assert!(!shim_clr.intersecting && shim_clr.flush_contact, "{shim_clr:?}");
}

#[test]
fn glb_export_rejects_mixed_finite_and_nan_vertex() {
    let mut m = make_box(2.0, 2.0, 2.0, 1);
    m.verts[0] = Vec3::new(f64::NAN, 0.0, 0.0);
    assert!(
        formion_core::export::write_glb_bytes(&m, true).is_err(),
        "GLB export must reject mesh with mixed finite and NaN vertices"
    );
}

#[test]
fn closed_hollow_solid_not_flagged_as_floating_shell() {
    // Outer box with a completely enclosed inner cavity (1 positive shell + 1 negative cavity shell).
    let outer = make_box(10.0, 10.0, 10.0, 1);
    let inner = make_box(4.0, 4.0, 4.0, 2);
    let hollow = formion_core::boolean::boolean_op(
        &outer,
        &inner,
        formion_core::boolean::BoolOp::Difference,
        None,
        3,
    )
    .expect("hollow box");
    let inv = MeshInvariants::compute(&hollow);
    assert_eq!(inv.components, 2);
    assert!(inv.watertight && inv.non_manifold_edges == 0);
    let mut diags = Vec::new();
    lint_part_with_mesh("hollow", &hollow, &inv, 1, LintOptions::default(), &mut diags);
    assert!(
        !diags.iter().any(|d| d.code == "FLOATING_SHELL"),
        "closed hollow solid should not trigger FLOATING_SHELL: {diags:?}"
    );

    // Genuine 2 disconnected positive shells MUST trigger FLOATING_SHELL.
    let mut islands = make_box(2.0, 2.0, 2.0, 4);
    let mut island2 = make_box(2.0, 2.0, 2.0, 5);
    island2.translate(Vec3::new(10.0, 0.0, 0.0));
    islands.append_mesh(&island2);
    let inv2 = MeshInvariants::compute(&islands);
    let mut diags2 = Vec::new();
    lint_part_with_mesh("islands", &islands, &inv2, 1, LintOptions::default(), &mut diags2);
    assert!(
        diags2.iter().any(|d| d.code == "FLOATING_SHELL"),
        "two positive disconnected shells must trigger FLOATING_SHELL: {diags2:?}"
    );
}

#[test]
fn triangulated_cylinder_reports_full_360_arc() {
    let mut cyl = make_cylinder(5.0, 12.0, 24, 1);
    // Split every quad wall into triangles (duplicates azimuths along Z rings).
    let mut tri_mesh = PolyMesh::new();
    tri_mesh.verts = cyl.verts.clone();
    tri_mesh.surfaces = cyl.surfaces.clone();
    for fi in 0..cyl.faces.len() {
        let f = &cyl.faces[fi];
        for tri in cyl.triangulate_face(fi) {
            let mut nf = formion_core::Face::new(tri.to_vec(), f.lineage, f.op_id);
            nf.surface = f.surface;
            tri_mesh.faces.push(nf);
        }
    }
    cyl = tri_mesh;
    let rep = extract_features(&cyl);
    assert_eq!(rep.cylinders.len(), 1, "expected 1 cylinder, got {:?}", rep.cylinders);
    assert!(
        rep.cylinders[0].arc_deg >= 359.0,
        "full triangulated cylinder should have ~360 deg arc, got {}",
        rep.cylinders[0].arc_deg
    );
}

#[test]
fn instancing_preserves_analytic_surfaces_and_step_wr1_order() {
    let proto = make_cylinder(4.0, 10.0, 24, 1);
    assert!(!proto.surfaces.is_empty());

    let trs = Trs::from_translation_rot_deg_scale(
        Vec3::new(12.0, 0.0, 5.0),
        Vec3::new(0.0, 90.0, 0.0),
        Vec3::new(1.0, 1.0, 1.0),
    );
    let world = trs.transform_mesh(&proto);
    assert!(
        !world.surfaces.is_empty(),
        "Trs::transform_mesh should preserve analytic surfaces"
    );

    // Negative-determinant scale must keep watertight outward winding & positive volume.
    let neg_trs = Trs::from_translation_rot_deg_scale(
        Vec3::ZERO,
        Vec3::ZERO,
        Vec3::new(-1.0, 1.0, 1.0),
    );
    let mirrored = neg_trs.transform_mesh(&proto);
    let minv = MeshInvariants::compute(&mirrored);
    assert!(minv.watertight && minv.non_manifold_edges == 0);
    assert!(mirrored.signed_volume() > 0.0);

    // Scene STEP assembly export: verify CYLINDRICAL_SURFACE and WR1 operand order (#p_ax, #root_ax).
    let mut scene = Scene::new();
    scene.unit = Unit::Millimeter;
    scene
        .add_instances(
            "peg",
            proto,
            vec![
                Trs::from_translation(Vec3::new(0.0, 0.0, 0.0)),
                Trs::from_translation(Vec3::new(20.0, 0.0, 0.0)),
            ],
            None,
        )
        .expect("add instances");
    let step_bytes = scene.export_scene_bytes("step").expect("step assembly");
    let step = String::from_utf8(step_bytes).expect("utf8 step");
    assert!(
        step.contains("CYLINDRICAL_SURFACE"),
        "instanced cylinders should preserve analytic CYLINDRICAL_SURFACE in STEP"
    );
    // Find the ITEM_DEFINED_TRANSFORMATION and verify it puts (#part_ax, #root_ax) with part_ax > root_ax.
    let idt_line = step
        .lines()
        .find(|l| l.contains("ITEM_DEFINED_TRANSFORMATION("))
        .expect("assembly STEP must contain ITEM_DEFINED_TRANSFORMATION");
    let args = idt_line
        .split_once("ITEM_DEFINED_TRANSFORMATION(")
        .unwrap()
        .1;
    let refs: Vec<usize> = args
        .split('#')
        .skip(1)
        .map(|s| {
            s.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<usize>()
                .unwrap()
        })
        .collect();
    assert_eq!(refs.len(), 2, "unexpected ITEM_DEFINED_TRANSFORMATION: {idt_line}");
    assert!(
        refs[0] > refs[1],
        "ISO 10303-43 WR1 expects (#part_ax, #root_ax) where part_ax > root_ax, got {idt_line}"
    );
}

#[test]
fn camera_render_with_near_clipped_vertex_colors_succeeds() {
    let base = make_box(2.0, 2.0, 2.0, 1);
    let params = VColorParams {
        low: Some([1.0, 0.0, 0.0, 1.0]),
        high: Some([0.0, 0.0, 1.0, 1.0]),
        axis: 1,
        ..Default::default()
    };
    let colored = op_vcolor(&base, &params).expect("vcolor");

    let cam = Camera {
        eye: [0.0, 0.0, 0.0],
        target: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        width: 128,
        height: 128,
        ortho_height: None,
        fov_y_degrees: Some(60.0),
    };
    let png = render_camera_png_bytes(&colored, &cam).expect("camera png");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn swing_slide_and_connected_sweeps() {
    // Door hinged at (0, 0, 0) along Z, extending along +X.
    let mut door = make_box(10.0, 1.0, 20.0, 1);
    door.translate(Vec3::new(5.0, 0.0, 10.0));

    // Post sitting at (2, 4, 10) — clear at 0 deg, collided during +90 deg swing around Z!
    let mut post = make_box(2.0, 2.0, 20.0, 2);
    post.translate(Vec3::new(2.0, 4.0, 10.0));

    let hit = swing_clearance(&door, &post, Vec3::ZERO, Vec3::Z, 90.0, 24, 0.0).expect("swing hit");
    assert!(!hit.clear && hit.min_clearance < 0.0, "expected collision, got {hit:?}");
    assert!(hit.worst_param > 0.0 && hit.worst_param < 90.0, "got {hit:?}");
    assert!(hit.steps_evaluated < 25, "early collision should report actual steps evaluated: {hit:?}");

    // Swinging -90 deg away from the post clears it completely.
    let ok = swing_clearance(&door, &post, Vec3::ZERO, Vec3::Z, -90.0, 24, 0.0).expect("swing ok");
    assert!(ok.clear && ok.min_clearance > 2.0, "expected clear, got {ok:?}");

    // Drawer sliding along +X into a stop block vs clear slide along -X.
    let drawer = make_box(4.0, 4.0, 2.0, 3);
    let mut stop = make_box(2.0, 4.0, 2.0, 4);
    stop.translate(Vec3::new(8.0, 0.0, 0.0));

    let slide_hit = slide_clearance(&drawer, &stop, Vec3::X, 10.0, 20, 0.0).expect("slide hit");
    assert!(!slide_hit.clear && slide_hit.min_clearance < 0.0, "{slide_hit:?}");

    let slide_ok = slide_clearance(&drawer, &stop, -Vec3::X, 10.0, 20, 0.0).expect("slide ok");
    assert!(slide_ok.clear && slide_ok.min_clearance >= 4.9, "{slide_ok:?}");

    // Connected graph: two touching boxes + one detached box.
    let a = make_box(2.0, 2.0, 2.0, 5);
    let mut b = make_box(2.0, 2.0, 2.0, 6);
    b.translate(Vec3::new(2.0, 0.0, 0.0));
    let mut c = make_box(2.0, 2.0, 2.0, 7);
    c.translate(Vec3::new(10.0, 0.0, 0.0));

    let (ok_ab, groups_ab) = check_connected(&[("a", &a), ("b", &b)], 1e-4);
    assert!(ok_ab && groups_ab.len() == 1, "{groups_ab:?}");

    let (ok_abc, groups_abc) = check_connected(&[("a", &a), ("b", &b), ("c", &c)], 1e-4);
    assert!(!ok_abc && groups_abc.len() == 2, "{groups_abc:?}");

    // Verify scene smooth_deg propagation to instanced GLB export actually affects output bytes.
    let cyl = make_cylinder(1.0, 2.0, 16, 8);
    let mut scene_smooth = Scene::new();
    scene_smooth
        .add_instances("cyl_inst", cyl.clone(), vec![Trs::from_translation(Vec3::ZERO)], None)
        .expect("add inst");
    let glb_smooth = scene_smooth
        .export_scene_glb_bytes_with_options(GlbSceneOptions::default())
        .expect("glb smooth");

    let mut scene_flat = Scene::new();
    scene_flat.export_settings.smooth_deg = Some(0.0);
    scene_flat
        .add_instances("cyl_inst", cyl, vec![Trs::from_translation(Vec3::ZERO)], None)
        .expect("add inst flat");
    let glb_flat = scene_flat
        .export_scene_glb_bytes_with_options(GlbSceneOptions::default())
        .expect("glb flat");
    assert!(glb_smooth.starts_with(b"glTF") && glb_flat.starts_with(b"glTF"));
    assert_ne!(
        glb_smooth, glb_flat,
        "scene smooth_deg=0.0 must propagate to instanced prototypes"
    );
}
