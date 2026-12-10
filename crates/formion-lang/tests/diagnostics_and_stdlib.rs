use formion_core::{MeshInvariants, Scene};
use formion_lang::{eval_script, spec_topic, Dialect};

#[test]
fn stdlib_topic_macros_all_produce_strict_watertight_solids() {
    let spec = spec_topic("stdlib").expect("stdlib topic");
    // Extract every `def ...` recipe verbatim from `spec_topic("stdlib")` so docs never drift!
    let mut defs = Vec::new();
    for line in spec.lines() {
        if let Some(rest) = line.trim().strip_prefix("- `") {
            if let Some((code, _)) = rest.split_once('`') {
                if code.starts_with("def ") {
                    defs.push(code.to_string());
                }
            }
        }
    }
    assert_eq!(defs.len(), 7, "expected 7 stdlib macros, got {}", defs.len());

    let script = format!(
        "units(\"mm\")\n{}\n\
         p_standoff = standoff()\n\
         p_cbore = box(14, 14, 10, z0=0) | cut(counterbore()) | move(25, 0, 0)\n\
         p_rib = gusset_rib() | move(50, 0, 0)\n\
         p_lip = snap_lip() | move(0, 35, 0)\n\
         p_hinge = knuckle_hinge() | move(55, 35, 0)\n\
         p_collar = flanged_collar() | move(0, 80, 0)\n\
         p_rail = dovetail_rail() | move(45, 80, 0)\n",
        defs.join("\n")
    );
    let mut scene = Scene::new();
    scene.strict_manifold = true;
    let obs = eval_script(&mut scene, Dialect::Pipe, &script).expect("all stdlib macros valid");
    assert!(obs.ok, "{}", obs.text);
    for name in [
        "p_standoff",
        "p_cbore",
        "p_rib",
        "p_lip",
        "p_hinge",
        "p_collar",
        "p_rail",
    ] {
        let m = scene.get_part(name).expect("part present");
        let inv = MeshInvariants::compute(m);
        assert!(
            inv.watertight
                && inv.consistent_winding
                && inv.non_manifold_edges == 0
                && inv.boundary_edges == 0
                && inv.volume > 1.0,
            "stdlib part '{name}' failed strict invariants: {inv:?}"
        );
    }
}

#[test]
fn diagnostic_renderer_views_wire_section_scale_produce_distinct_pngs() {
    let mut hollow = Scene::new();
    hollow.strict_manifold = true;
    eval_script(
        &mut hollow,
        Dialect::Pipe,
        r#"
        units("mm")
        enclosure = box(40, 26, 18, z0=0) | shell(2.5, open_top=false)
        "#,
    )
    .expect("hollow enclosure");

    let mut solid = Scene::new();
    solid.strict_manifold = true;
    eval_script(
        &mut solid,
        Dialect::Pipe,
        r#"
        units("mm")
        enclosure = box(40, 26, 18, z0=0)
        "#,
    )
    .expect("solid box");

    let iso = hollow.render_preview_scene_view_bytes(256, "iso").expect("iso");
    let wire = hollow.render_preview_scene_view_bytes(256, "wire").expect("wire");
    let sec_z = hollow.render_preview_scene_view_bytes(256, "section").expect("section");
    let sec_x = hollow.render_preview_scene_view_bytes(256, "section:x").expect("section:x");
    let sec_y = hollow.render_preview_scene_view_bytes(256, "section:y").expect("section:y");
    let scale = hollow.render_preview_scene_view_bytes(256, "scale").expect("scale");

    let solid_sec_z = solid.render_preview_scene_view_bytes(256, "section").expect("solid section");
    let solid_sec_x = solid.render_preview_scene_view_bytes(256, "section:x").expect("solid section:x");
    let solid_sec_y = solid.render_preview_scene_view_bytes(256, "section:y").expect("solid section:y");

    for (name, bytes) in [
        ("iso", &iso),
        ("wire", &wire),
        ("section", &sec_z),
        ("section:x", &sec_x),
        ("section:y", &sec_y),
        ("scale", &scale),
    ] {
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{name} not valid PNG");
        assert!(bytes.len() > 500, "{name} PNG unexpectedly tiny ({} B)", bytes.len());
    }
    assert_ne!(iso, wire, "wire view must visually differ from iso");
    assert_ne!(iso, sec_z, "section cutaway must visually differ from iso");
    assert_ne!(iso, scale, "scale ruler view must visually differ from iso");
    // Every section axis must expose the interior cavity toward the ISO camera.
    assert_ne!(sec_z, solid_sec_z, "section:z must reveal hollow interior vs solid box");
    assert_ne!(sec_x, solid_sec_x, "section:x must reveal hollow interior vs solid box");
    assert_ne!(sec_y, solid_sec_y, "section:y must reveal hollow interior vs solid box");

    // Sub-mm model in meters at minimum 128px canvas must render cleanly without panicking.
    let mut tiny = Scene::new();
    tiny.strict_manifold = true;
    eval_script(&mut tiny, Dialect::Pipe, "p = box(0.0002, 0.0002, 0.0002)").expect("tiny");
    let tiny_scale = tiny.render_preview_scene_view_bytes(128, "scale").expect("tiny scale");
    assert!(tiny_scale.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn fuzz_100_random_animated_clips_gltf_and_clearance_determinism() {
    struct Rng(u64);
    impl Rng {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn next_f(&mut self, lo: f64, hi: f64) -> f64 {
            let u = ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64);
            lo + (hi - lo) * u
        }
    }
    let mut rng = Rng(0x5EED_F021_A11A_0001);

    let interps = ["linear", "step", "smooth"];
    for iter in 0..100 {
        let mut scene = Scene::new();
        scene.strict_manifold = true;
        let dx = rng.next_f(-15.0, 15.0);
        let dy = rng.next_f(-15.0, 15.0);
        let rx = rng.next_f(-400.0, 400.0);
        let rz = rng.next_f(-720.0, 720.0);
        let sc = rng.next_f(0.4, 2.2);
        let t1 = rng.next_f(0.2, 1.5);
        let t2 = t1 + rng.next_f(0.2, 2.0);
        let interp = interps[(rng.next_u64() as usize) % interps.len()];
        let script = format!(
            "units(\"mm\")\n\
             base = box(10, 10, 4, z0=0)\n\
             arm = box(8, 3, 3, at=(15, 0, 8)) | pivot((11, 0, 8))\n\
             anim(\"c{iter}\", arm, move=[(0,(0,0,0)), ({t1:.3},({dx:.2},{dy:.2},2)), ({t2:.3},(0,0,0))], \
                  rot=[(0,(0,0,0)), ({t1:.3},({rx:.1},0,{rz:.1})), ({t2:.3},(0,0,0))], \
                  scale=[(0,1), ({t1:.3},{sc:.3}), ({t2:.3},1)], interp=\"{interp}\")\n"
        );
        eval_script(&mut scene, Dialect::Pipe, &script).expect("fuzz anim script");
        let rep = scene
            .anim_clearance(Some(&format!("c{iter}")), None, 10)
            .expect("anim_clearance");
        assert!(rep.min_clearance.is_finite());

        let glb1 = scene.export_scene_glb_bytes(true).expect("glb1");
        let glb2 = scene.export_scene_glb_bytes(true).expect("glb2");
        assert_eq!(glb1, glb2, "iter {iter}: non-deterministic animated GLB");

        let jlen = u32::from_le_bytes([glb1[12], glb1[13], glb1[14], glb1[15]]) as usize;
        let json: serde_json::Value = serde_json::from_slice(&glb1[20..20 + jlen]).expect("json");
        let anims = json["animations"].as_array().expect("animations");
        assert_eq!(anims.len(), 1);
        assert_eq!(anims[0]["channels"].as_array().expect("channels").len(), 3);
        // Spot-check storyboard rendering every 10th iteration.
        if iter % 10 == 0 {
            let png = scene
                .render_preview_scene_view_bytes(128, "anim")
                .expect("storyboard");
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        }
    }
}

#[test]
fn cubic_easing_anim_couple_and_diagnostic_storyboards() {
    // 1. Verify exact EaseIn (u^3 -> 0.125 at midpoint) and EaseOut (1-(1-u)^3 -> 0.875 at midpoint)
    let mut ease_scene = Scene::new();
    let ease_code = r#"
units("mm")
a = box(10, 10, 10, z0=0)
b = box(10, 10, 10, z0=0) | move(30, 0, 0)
anim("ease_test", a, move=[(0, (0, 0, 0)), (1.0, (0, 0, 100))], interp="ease_in")
anim("ease_test", b, move=[(0, (0, 0, 0)), (1.0, (0, 0, 100))], interp="ease_out")
"#;
    eval_script(&mut ease_scene, Dialect::Pipe, ease_code).expect("ease eval");
    let mid = ease_scene.scene_at(Some("ease_test"), 0.5).expect("pose mid");
    let az = mid.get_part("a").unwrap().aabb().min.z;
    let bz = mid.get_part("b").unwrap().aabb().min.z;
    assert!((az - 12.5).abs() < 1e-6, "ease_in midpoint should be 12.5mm, got {az}");
    assert!((bz - 87.5).abs() < 1e-6, "ease_out midpoint should be 87.5mm, got {bz}");

    // 2. Coupled gear train (same-channel ratio=-0.5) + rack-and-pinion (cross-channel rot->move)
    let mut mech = Scene::new();
    let mech_code = r#"
units("mm")
housing = box(80, 44, 24, z0=0) | shell(2.5, open_top=false) | mat("teal", color=(0.18, 0.58, 0.64))
pinion = gear(12, module=1.5, h=8) | move(-15, 0, 6) | pivot((-15, 0, 6)) | mat("gold", color=(0.90, 0.72, 0.25))
driven = gear(24, module=1.5, h=8) | move(12, 0, 6) | pivot((12, 0, 6)) | mat("steel", color=(0.58, 0.68, 0.78))
slider = box(16, 6, 6, z0=15) | move(-20, -10, 0) | mat("amber", color=(0.92, 0.55, 0.16))
anim("drive", pinion, rot=[(0, (0, 0, 0)), (2.0, (0, 0, 360))], interp="ease_out")
anim_couple("drive", driven, pinion, ratio=-0.5)
anim_couple("drive", slider, pinion, ratio=0.05, from="rot", to="move", from_axis=z, axis=x)
"#;
    let obs = eval_script(&mut mech, Dialect::Pipe, mech_code).expect("coupled mechanism eval");
    assert!(obs.ok);
    // Verify coupled GLB exports 3 channels in 1 clip
    let glb = mech.export_scene_bytes("glb").expect("coupled glb");
    let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&glb[20..20 + jlen]).unwrap();
    assert_eq!(doc["animations"].as_array().unwrap().len(), 1);
    assert_eq!(doc["animations"][0]["channels"].as_array().unwrap().len(), 3);

    // Verify slider moved by 360 * 0.05 = 18 mm along +X at t=2.0s
    let rest_x = mech.get_part("slider").unwrap().aabb().min.x;
    let end_scene = mech.scene_at(Some("drive"), 2.0).expect("end pose");
    let end_x = end_scene.get_part("slider").unwrap().aabb().min.x;
    assert!(((end_x - rest_x) - 18.0).abs() < 1e-5, "expected +18mm rack slide, got {}", end_x - rest_x);

    // 3. Diagnostic storyboards: wire, section, section:x, and single-frame posed section:y@1.0
    let iso_sb = mech.render_preview_scene_view_bytes(256, "anim:drive").expect("iso storyboard");
    let wire_sb = mech.render_preview_scene_view_bytes(256, "anim:drive:wire").expect("wire storyboard");
    let sec_sb = mech.render_preview_scene_view_bytes(256, "anim:drive:section").expect("section storyboard");
    let sec_x_sb = mech.render_preview_scene_view_bytes(256, "anim:drive:section:x").expect("section:x storyboard");
    let sec_y_at = mech.render_preview_scene_view_bytes(256, "anim:drive:section:y@1.0").expect("section:y@1.0");
    for (lbl, png) in [
        ("iso", &iso_sb),
        ("wire", &wire_sb),
        ("section", &sec_sb),
        ("section:x", &sec_x_sb),
        ("section:y@1.0", &sec_y_at),
    ] {
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "{lbl} must be valid PNG");
    }
    assert_ne!(iso_sb, wire_sb, "wire storyboard must differ from solid storyboard");
    assert_ne!(iso_sb, sec_sb, "section cutaway storyboard must differ from solid storyboard");

    // 4. Error handling & edge cases: self-coupling (including normalized group paths), missing driver,
    // trailing empty colons, rot->scale identity base, scalar offset following resolved axis, and
    // zero-span default Z axis + high-turn cubic easing substeps.
    assert!(eval_script(&mut mech, Dialect::Pipe, "anim_couple(\"drive\", pinion, pinion, ratio=2.0)").is_err());
    assert!(eval_script(&mut mech, Dialect::Pipe, "anim_couple(\"drive\", driven, housing, ratio=1.0)").is_err());
    assert!(mech.render_preview_scene_view_bytes(128, "anim::").is_err());
    assert!(mech.render_preview_scene_view_bytes(128, "anim:drive:").is_err());

    let mut edge_s = Scene::new();
    let edge_code = r#"
units("mm")
a = box(10, 10, 10, z0=0) | group("robot/arm")
b = box(10, 10, 10, z0=0) | move(30, 0, 0)
c = box(10, 10, 10, z0=0) | move(60, 0, 0)
anim("k", a, rot=[(0, (0, 0, 0)), (1.0, (0, 0, 100))], interp="ease_in")
anim("k", "robot/arm", rot=[(0, (0, 0, 0)), (1.0, (0, 0, 90))])
# rot -> scale with default offset=(0,0,0) keeps identity 1.0 base on all axes
anim_couple("k", b, a, ratio=0.01, from="rot", to="scale", axis=z)
# rot -> move with omitted axis resolves to X and scalar offset applies to X (not Z!)
anim_couple("k", c, a, ratio=0.1, from="rot", to="move", offset=5)
"#;
    eval_script(&mut edge_s, Dialect::Pipe, edge_code).expect("edge_code eval");
    // Normalized group self-coupling rejected cleanly
    assert!(eval_script(&mut edge_s, Dialect::Pipe, "anim_couple(\"k\", \"robot / arm\", \"robot/arm\", ratio=2.0)").is_err());
    // Verify b scales Z from 10mm (1.0x) at t=0 to 20mm (2.0x) at t=1 while X/Y stay 10mm
    let b0 = edge_s.scene_at(Some("k"), 0.0).unwrap().get_part("b").unwrap().aabb().size();
    let b1 = edge_s.scene_at(Some("k"), 1.0).unwrap().get_part("b").unwrap().aabb().size();
    assert!((b0.x - 10.0).abs() < 1e-5 && (b0.y - 10.0).abs() < 1e-5 && (b0.z - 10.0).abs() < 1e-5, "b0={b0:?}");
    assert!((b1.x - 10.0).abs() < 1e-5 && (b1.y - 10.0).abs() < 1e-5 && (b1.z - 20.0).abs() < 1e-5, "b1={b1:?}");
    // Verify c translated +5 on X at t=0 and +15 on X at t=1 with ZERO drift on Z!
    let c_rest = edge_s.get_part("c").unwrap().aabb().min;
    let c0 = edge_s.scene_at(Some("k"), 0.0).unwrap().get_part("c").unwrap().aabb().min;
    let c1 = edge_s.scene_at(Some("k"), 1.0).unwrap().get_part("c").unwrap().aabb().min;
    assert!(((c0.x - c_rest.x) - 5.0).abs() < 1e-5 && (c0.z - c_rest.z).abs() < 1e-5, "c0={c0:?}");
    assert!(((c1.x - c_rest.x) - 15.0).abs() < 1e-5 && (c1.z - c_rest.z).abs() < 1e-5, "c1={c1:?}");
}
