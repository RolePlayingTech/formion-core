use formion_core::instancing::Trs;
use formion_core::math::Vec3;
use formion_core::primitives::{make_box, make_cylinder};
use formion_core::{AnimChannel, AnimInterp, AnimKeyframe, AnimTrack, Pivot, Scene, Unit};

fn parse_glb(bytes: &[u8]) -> (serde_json::Value, &[u8]) {
    assert!(bytes.len() >= 28 && &bytes[0..4] == b"glTF");
    let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    assert_eq!(&bytes[16..20], b"JSON");
    let json: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("valid glTF JSON");
    let bin_hdr = 20 + json_len;
    let bin_len = u32::from_le_bytes([
        bytes[bin_hdr],
        bytes[bin_hdr + 1],
        bytes[bin_hdr + 2],
        bytes[bin_hdr + 3],
    ]) as usize;
    assert_eq!(&bytes[bin_hdr + 4..bin_hdr + 8], b"BIN\0");
    (json, &bytes[bin_hdr + 8..bin_hdr + 8 + bin_len])
}

fn read_accessor_f32(json: &serde_json::Value, bin: &[u8], acc_idx: usize) -> Vec<f32> {
    let acc = &json["accessors"][acc_idx];
    let bv = &json["bufferViews"][acc["bufferView"].as_u64().expect("bufferView idx") as usize];
    let off = bv["byteOffset"].as_u64().expect("byteOffset") as usize;
    let count = acc["count"].as_u64().expect("count") as usize;
    let comps = match acc["type"].as_str().expect("accessor type") {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        other => panic!("unexpected accessor type {other}"),
    };
    let mut out = Vec::with_capacity(count * comps);
    for i in 0..(count * comps) {
        let p = off + i * 4;
        out.push(f32::from_le_bytes([bin[p], bin[p + 1], bin[p + 2], bin[p + 3]]));
    }
    out
}

#[test]
fn gltf_animation_spec_compliance_and_cpu_world_position_parity() {
    let mut scene = Scene::new();
    scene.unit = Unit::Millimeter;
    scene.strict_manifold = true;

    let frame = make_box(20.0, 20.0, 2.0, 1);
    let mut door = make_box(10.0, 2.0, 20.0, 2);
    door.translate(Vec3::new(5.0, 0.0, 12.0));
    door.pivot = Some(Pivot::Point([0.0, 0.0, 12.0]));

    scene.set_part("frame", frame).unwrap();
    scene.set_part("door", door).unwrap();

    scene
        .add_anim_track(
            "open",
            AnimTrack::new(
                "door",
                AnimChannel::Rotation,
                AnimInterp::Smooth,
                vec![
                    AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 1.5, value: [0.0, 0.0, 110.0] },
                ],
            )
            .unwrap(),
        )
        .unwrap();
    scene
        .add_anim_track(
            "open",
            AnimTrack::new(
                "door",
                AnimChannel::Translation,
                AnimInterp::Linear,
                vec![
                    AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 1.5, value: [0.0, 0.0, 5.0] },
                ],
            )
            .unwrap(),
        )
        .unwrap();
    scene
        .add_anim_track(
            "open",
            AnimTrack::new(
                "door",
                AnimChannel::Scale,
                AnimInterp::Linear,
                vec![
                    AnimKeyframe { time: 0.0, value: [1.0, 1.0, 1.0] },
                    AnimKeyframe { time: 1.5, value: [1.0, 1.0, 1.2] },
                ],
            )
            .unwrap(),
        )
        .unwrap();

    let glb1 = scene.export_scene_glb_bytes(true).unwrap();
    let glb2 = scene.export_scene_glb_bytes(true).unwrap();
    assert_eq!(glb1, glb2, "animated GLB export must be byte-identical deterministic");

    let (json, bin) = parse_glb(&glb1);
    assert!(
        json.get("extensionsRequired").is_none(),
        "core glTF 2.0 animation must require zero extensions"
    );
    let anims = json["animations"].as_array().expect("animations array");
    assert_eq!(anims.len(), 1);
    assert_eq!(anims[0]["name"], "open");
    let channels = anims[0]["channels"].as_array().unwrap();
    let samplers = anims[0]["samplers"].as_array().unwrap();
    assert_eq!(channels.len(), 3);
    assert_eq!(samplers.len(), 3);

    // Validate glTF 2.0 spec invariants on every sampler/accessor/bufferView.
    let mut rot_times = Vec::new();
    let mut rot_vals = Vec::new();
    let mut trans_vals = Vec::new();
    let mut scale_vals = Vec::new();
    for ch in channels {
        let s_idx = ch["sampler"].as_u64().unwrap() as usize;
        let path = ch["target"]["path"].as_str().unwrap();
        let node_idx = ch["target"]["node"].as_u64().unwrap() as usize;
        assert_eq!(json["nodes"][node_idx]["name"], "door");

        let sampler = &samplers[s_idx];
        let in_acc_i = sampler["input"].as_u64().unwrap() as usize;
        let out_acc_i = sampler["output"].as_u64().unwrap() as usize;
        let in_acc = &json["accessors"][in_acc_i];
        let out_acc = &json["accessors"][out_acc_i];
        assert_eq!(in_acc["componentType"], 5126);
        assert_eq!(in_acc["type"], "SCALAR");
        assert!(in_acc.get("min").is_some() && in_acc.get("max").is_some());
        let in_bv = &json["bufferViews"][in_acc["bufferView"].as_u64().unwrap() as usize];
        let out_bv = &json["bufferViews"][out_acc["bufferView"].as_u64().unwrap() as usize];
        assert!(in_bv.get("target").is_none(), "animation input bufferView must omit target");
        assert!(out_bv.get("target").is_none(), "animation output bufferView must omit target");

        let times = read_accessor_f32(&json, bin, in_acc_i);
        assert!(times.windows(2).all(|w| w[1] > w[0]), "timestamps must be strictly increasing");
        let vals = read_accessor_f32(&json, bin, out_acc_i);
        match path {
            "rotation" => {
                assert_eq!(out_acc["type"], "VEC4");
                assert_eq!(vals.len(), times.len() * 4);
                let mut prev: Option<[f32; 4]> = None;
                for q in vals.chunks_exact(4) {
                    let norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
                    assert!((norm - 1.0).abs() < 1e-5, "quaternion not unit: {norm}");
                    if let Some(pq) = prev {
                        let dot = pq[0] * q[0] + pq[1] * q[1] + pq[2] * q[2] + pq[3] * q[3];
                        assert!(dot >= 0.0, "consecutive glTF quaternions must be hemisphere-aligned");
                    }
                    prev = Some([q[0], q[1], q[2], q[3]]);
                }
                rot_times = times;
                rot_vals = vals;
            }
            "translation" => {
                assert_eq!(out_acc["type"], "VEC3");
                trans_vals = vals;
            }
            "scale" => {
                assert_eq!(out_acc["type"], "VEC3");
                scale_vals = vals;
            }
            other => panic!("unexpected channel path {other}"),
        }
    }

    // Verify exact world-space parity at end keyframe t=1.5s between glTF animation and CPU `scene_at`.
    let posed = scene.scene_at(Some("open"), 1.5).unwrap();
    let cpu_bb = posed.get_part("door").unwrap().aabb();
    let cpu_center = (cpu_bb.min + cpu_bb.max) * 0.5;
    // Convert CPU center (Z-up mm) to glTF Y-up meters.
    let cpu_gltf = Vec3::new(cpu_center.x * 1e-3, cpu_center.z * 1e-3, -cpu_center.y * 1e-3);

    // Local door center relative to pivot (0, 0, 12) in Z-up mm is (5, 0, 0) -> Y-up meters (0.005, 0, 0).
    let q_end_off = (rot_times.len() - 1) * 4;
    let t_end_off = trans_vals.len() - 3;
    let s_end_off = scale_vals.len() - 3;
    let gltf_trs = Trs {
        translation: [
            trans_vals[t_end_off] as f64,
            trans_vals[t_end_off + 1] as f64,
            trans_vals[t_end_off + 2] as f64,
        ],
        rotation: [
            rot_vals[q_end_off] as f64,
            rot_vals[q_end_off + 1] as f64,
            rot_vals[q_end_off + 2] as f64,
            rot_vals[q_end_off + 3] as f64,
        ],
        scale: [
            scale_vals[s_end_off] as f64,
            scale_vals[s_end_off + 1] as f64,
            scale_vals[s_end_off + 2] as f64,
        ],
    };
    let gltf_center = gltf_trs.apply_point(Vec3::new(0.005, 0.0, 0.0));
    assert!(
        (cpu_gltf - gltf_center).len() < 1e-4,
        "CPU scene_at ({cpu_gltf:?}) and glTF animation ({gltf_center:?}) must match"
    );
}

#[test]
fn multi_turn_360_spin_moves_through_180_at_midpoint() {
    let mut scene = Scene::new();
    let mut arm = make_box(4.0, 1.0, 1.0, 1);
    arm.translate(Vec3::new(2.0, 0.0, 0.0));
    scene.set_part("arm", arm).unwrap();
    scene
        .add_anim_track(
            "spin",
            AnimTrack::new(
                "arm",
                AnimChannel::Rotation,
                AnimInterp::Linear,
                vec![
                    AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 2.0, value: [0.0, 0.0, 360.0] },
                ],
            )
            .unwrap(),
        )
        .unwrap();

    // At t = 1.0s (halfway through 360 deg spin), the +X arm must point along -X (180 deg).
    let mid = scene.scene_at(Some("spin"), 1.0).unwrap();
    let bb = mid.get_part("arm").unwrap().aabb();
    assert!(
        bb.max.x < 0.01 && bb.min.x < -3.9,
        "360 deg spin must reach 180 deg at midpoint (not collapse to 0 deg): {bb:?}"
    );
}

#[test]
fn hierarchical_group_animation_moves_children_and_instances() {
    let mut scene = Scene::new();
    let mut link = make_box(10.0, 2.0, 2.0, 1);
    link.translate(Vec3::new(5.0, 0.0, 0.0));
    scene.set_part("link", link).unwrap();
    scene.set_part_group("link", "robot/arm").unwrap();

    let bolt = make_cylinder(0.5, 2.0, 12, 2);
    scene
        .add_instances(
            "bolt",
            bolt,
            vec![Trs::from_translation(Vec3::new(9.0, 0.0, 0.0))],
            Some("robot/arm".to_string()),
        )
        .unwrap();

    scene
        .add_anim_track(
            "swing",
            AnimTrack::new(
                "robot/arm",
                AnimChannel::Rotation,
                AnimInterp::Linear,
                vec![
                    AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 1.0, value: [0.0, 0.0, 90.0] },
                ],
            )
            .unwrap(),
        )
        .unwrap();

    let posed = scene.scene_at(Some("swing"), 1.0).unwrap();
    let link_bb = posed.get_part("link").unwrap().aabb();
    let bolt_bb = posed.get_part("bolt").unwrap().aabb();
    assert!(link_bb.max.y > 9.5, "group rotation must rotate child part: {link_bb:?}");
    assert!(bolt_bb.max.y > 8.5, "group rotation must rotate child instances: {bolt_bb:?}");

    // Exported glTF must target the `arm` group node.
    let glb = scene.export_scene_glb_bytes(true).unwrap();
    let (json, _) = parse_glb(&glb);
    let target_node = json["animations"][0]["channels"][0]["target"]["node"].as_u64().unwrap() as usize;
    assert_eq!(json["nodes"][target_node]["name"], "arm");
}

#[test]
fn anim_clearance_detects_keyframe_spike_and_renders_storyboard() {
    let mut scene = Scene::new();
    let mut slider = make_box(2.0, 2.0, 2.0, 1);
    slider.translate(Vec3::new(0.0, 0.0, 0.0));
    let mut pillar = make_box(2.0, 2.0, 2.0, 2);
    pillar.translate(Vec3::new(6.0, 0.0, 0.0));
    scene.set_part("slider", slider).unwrap();
    scene.set_part("pillar", pillar).unwrap();

    // Brief spike at t=0.37s hits pillar at x=6, then returns to x=0 before t=0.5s.
    scene
        .add_anim_track(
            "spike",
            AnimTrack::new(
                "slider",
                AnimChannel::Translation,
                AnimInterp::Linear,
                vec![
                    AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 0.37, value: [6.0, 0.0, 0.0] },
                    AnimKeyframe { time: 0.5, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 2.0, value: [0.0, 0.0, 0.0] },
                ],
            )
            .unwrap(),
        )
        .unwrap();

    // Even with coarse steps=4 (grid 0, 0.5, 1.0, 1.5, 2.0), exact keyframe t=0.37 MUST be caught!
    let rep = scene.anim_clearance(Some("spike"), None, 4).unwrap();
    assert!(!rep.clear && rep.min_clearance < 0.0, "exact keyframe collision must be detected: {rep:?}");
    assert!((rep.worst_time - 0.37).abs() < 1e-6, "got worst_time={}", rep.worst_time);

    // Storyboard PNG and single-frame `anim@t` PNGs render cleanly and deterministically.
    let sb1 = scene.render_preview_scene_view_bytes(256, "anim").unwrap();
    let sb2 = scene.render_preview_scene_view_bytes(256, "anim:spike:iso").unwrap();
    assert!(sb1.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(sb1, sb2, "storyboard rendering must be byte-identical");

    let f0 = scene.render_preview_scene_view_bytes(128, "anim:spike@0.0").unwrap();
    let f1 = scene.render_preview_scene_view_bytes(128, "anim:spike@0.37").unwrap();
    assert!(f0.starts_with(b"\x89PNG\r\n\x1a\n") && f1.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_ne!(f0, f1, "animated frames at different timestamps must visibly differ");

    // Transactional rollback & remove_part clean up animations.
    scene.checkpoint("has_anim");
    scene.remove_part("slider").unwrap();
    assert!(scene.animations().is_empty(), "removing animated part must prune its clip");
    scene.rollback("has_anim").unwrap();
    assert!(scene.animations().contains_key("spike"), "rollback must restore animations");
}

#[test]
fn anim_clearance_flush_start_collision_instances_and_same_name_group() {
    // 1. Regression for Finding #1: flush contact at t=0 (`min_clear = 0.0`) must NOT suppress later collisions!
    let mut scene = Scene::new();
    let housing = make_box(40.0, 20.0, 4.0, 1);
    let mut lid = make_box(40.0, 20.0, 3.0, 2);
    lid.translate(Vec3::new(0.0, 0.0, 3.5)); // flush on top of housing (z=2.0)
    lid.pivot = Some(Pivot::Point([0.0, -10.0, 2.0]));
    scene.set_part("housing", housing).unwrap();
    scene.set_part("lid", lid).unwrap();
    // Rotate -95 deg around +X straight DOWN into housing!
    scene
        .add_anim_track(
            "crash",
            AnimTrack::new(
                "lid",
                AnimChannel::Rotation,
                AnimInterp::Linear,
                vec![
                    AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 1.0, value: [-95.0, 0.0, 0.0] },
                ],
            )
            .unwrap(),
        )
        .unwrap();
    let rep = scene.anim_clearance(Some("crash"), None, 16).unwrap();
    assert!(
        !rep.clear && rep.min_clearance < 0.0,
        "flush start must not mask later volumetric collision: {rep:?}"
    );

    // 2. Regression for Finding #2: part `arm` inside same-named group `"arm"` must rotate ONCE (90 deg), not 180 deg!
    let mut s2 = Scene::new();
    let mut arm = make_box(4.0, 1.0, 1.0, 3);
    arm.translate(Vec3::new(2.0, 0.0, 0.0));
    s2.set_part("arm", arm).unwrap();
    s2.set_part_group("arm", "arm").unwrap();
    s2.add_anim_track(
        "wave",
        AnimTrack::new(
            "arm",
            AnimChannel::Rotation,
            AnimInterp::Linear,
            vec![
                AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                AnimKeyframe { time: 1.0, value: [0.0, 0.0, 90.0] },
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let p2 = s2.scene_at(Some("wave"), 1.0).unwrap();
    let bb2 = p2.get_part("arm").unwrap().aabb();
    assert!(
        bb2.max.y > 3.9 && bb2.min.x > -0.6 && bb2.max.x < 0.6,
        "part named 'arm' in group 'arm' must rotate 90 deg (not double-rotated 180 deg): {bb2:?}"
    );

    // 3. Regression for Finding #3 & #7: `anim_clearance` includes `self.instances`, and `set_part_group` prunes dead group tracks.
    let mut s3 = Scene::new();
    let mut post = make_box(2.0, 2.0, 4.0, 4);
    post.translate(Vec3::new(0.0, 8.0, 0.0));
    s3.set_part("post", post).unwrap();
    let peg = make_cylinder(1.0, 4.0, 16, 5);
    s3.add_instances(
        "peg",
        peg,
        vec![Trs::from_translation(Vec3::new(8.0, 0.0, 0.0))],
        Some("rotor".to_string()),
    )
    .unwrap();
    s3.add_anim_track(
        "spin",
        AnimTrack::new(
            "rotor",
            AnimChannel::Rotation,
            AnimInterp::Linear,
            vec![
                AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                AnimKeyframe { time: 1.0, value: [0.0, 0.0, 90.0] },
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let rep3 = s3.anim_clearance(Some("spin"), None, 16).unwrap();
    assert!(
        !rep3.clear && rep3.min_clearance < 0.0,
        "animated group instance colliding with static part must be caught: {rep3:?}"
    );
    // Moving the only member out of `"rotor"` prunes the dangling group track.
    s3.set_part_group("peg", "").unwrap();
    assert!(s3.animations().is_empty(), "empty group must prune dangling group tracks");

    // 4. Regression for Finding #5: f32 timestamp overflow near f32::MAX is rejected cleanly (never +Inf / JSON null).
    let mut s4 = Scene::new();
    s4.set_part("b", make_box(1.0, 1.0, 1.0, 6)).unwrap();
    s4.add_anim_track(
        "huge_t",
        AnimTrack::new(
            "b",
            AnimChannel::Translation,
            AnimInterp::Linear,
            vec![
                AnimKeyframe { time: 3.4028234e38, value: [0.0, 0.0, 0.0] },
                AnimKeyframe { time: 3.4028235e38, value: [1.0, 0.0, 0.0] },
            ],
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        s4.export_scene_glb_bytes(true).is_err(),
        "f32::MAX timestamp ULP bump must return Err instead of emitting +Inf/null"
    );
}

#[test]
fn non_finite_pose_sweeps_and_exporters_reject_overflow_cleanly() {
    use formion_core::export::{
        write_3mf_bytes_with_unit, write_obj_bytes, write_scene_3mf_bytes_with_unit,
        write_scene_obj_bytes, write_scene_step_bytes_with_unit, write_step_bytes_with_unit,
        write_stl_binary_bytes,
    };
    use formion_core::spatial::{slide_clearance, swing_clearance};
    use formion_core::Unit;

    // 1. Animation pose overflow (`10.0 * 1e308 -> Inf`) rejected in scene_at, merged_scene_mesh_at, anim_clearance
    let mut s = Scene::new();
    s.set_part("a", make_box(10.0, 10.0, 10.0, 1)).unwrap();
    let mut b = make_box(2.0, 2.0, 2.0, 2);
    b.translate(Vec3::new(30.0, 0.0, 0.0));
    s.set_part("b", b).unwrap();
    s.add_anim_track(
        "blowup",
        AnimTrack::new(
            "a",
            AnimChannel::Scale,
            AnimInterp::Linear,
            vec![
                AnimKeyframe { time: 0.0, value: [1.0, 1.0, 1.0] },
                AnimKeyframe { time: 1.0, value: [1e308, 1.0, 1.0] },
            ],
        )
        .unwrap(),
    )
    .unwrap();
    assert!(s.scene_at(Some("blowup"), 1.0).is_err(), "scene_at must reject Inf vertices");
    assert!(
        s.merged_scene_mesh_at(Some("blowup"), 1.0).is_err(),
        "merged_scene_mesh_at must reject Inf vertices"
    );
    assert!(
        s.anim_clearance(Some("blowup"), None, 4).is_err(),
        "anim_clearance must reject Inf vertices instead of returning CLEAR"
    );

    // 1b. Smooth interpolation across [-1e308, 1e308] never overflows to Inf-Inf=NaN, and NaN Trs is never identity
    let nan_trs = formion_core::instancing::Trs {
        translation: [f64::NAN, 0.0, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0, 1.0, 1.0],
    };
    assert!(!nan_trs.is_finite());
    assert!(!nan_trs.is_identity(), "NaN Trs must never masquerade as identity");
    let smooth_huge = AnimTrack::new(
        "a",
        AnimChannel::Translation,
        AnimInterp::Smooth,
        vec![
            AnimKeyframe { time: 0.0, value: [-1e308, 0.0, 0.0] },
            AnimKeyframe { time: 1.0, value: [1e308, 0.0, 0.0] },
        ],
    )
    .unwrap();
    let baked = smooth_huge.bake();
    match &baked.values {
        formion_core::anim::BakedChannelValues::Vec3(vs) => {
            for v in vs {
                assert!(
                    v.iter().all(|c| c.is_finite()),
                    "overflow-safe lerp must keep baked smoothstep values finite: {v:?}"
                );
            }
        }
        _ => panic!("expected Vec3 baked values for Translation track"),
    }

    // 2. Kinematic sweeps reject precision-collapsing origins/distances (including micro-scale parts)
    // and safely pre-scale huge finite axis/dir vectors instead of collapsing them to Vec3::ZERO.
    let ma = make_box(10.0, 10.0, 10.0, 1);
    let mut mb = make_box(2.0, 2.0, 2.0, 2);
    mb.translate(Vec3::new(5.0, 0.0, 0.0));
    assert!(
        swing_clearance(&ma, &mb, Vec3::new(1e308, 0.0, 0.0), Vec3::Z, 90.0, 8, 0.0).is_err(),
        "swing_clearance must reject catastrophic origin overflow"
    );
    assert!(
        slide_clearance(&ma, &mb, Vec3::X, 1e308, 8, 0.0).is_err(),
        "slide_clearance must reject catastrophic distance overflow"
    );
    let micro_a = make_box(1e-5, 1e-5, 1e-5, 1);
    let micro_b = make_box(1e-5, 1e-5, 1e-5, 2);
    assert!(
        slide_clearance(&micro_a, &micro_b, Vec3::X, 1e11, 4, 0.0).is_err(),
        "slide_clearance must reject precision-destroying travel relative to micro-scale part"
    );
    assert!(
        swing_clearance(&micro_a, &micro_b, Vec3::new(1e11, 0.0, 0.0), Vec3::Z, 45.0, 4, 0.0).is_err(),
        "swing_clearance must reject precision-destroying origin relative to micro-scale part"
    );
    let mut sep_b = make_box(2.0, 2.0, 2.0, 2);
    sep_b.translate(Vec3::new(10.0, 0.0, 0.0));
    let huge_dir_rep = slide_clearance(&ma, &sep_b, Vec3::new(1e200, 0.0, 0.0), 10.0, 8, 0.0).unwrap();
    assert!(!huge_dir_rep.clear, "huge finite dir (1e200,0,0) must normalize cleanly and detect collision");

    // 3. All mesh exporters & SVG reject non-finite vertices, and STL/GLB reject f32 overflow
    let mut bad = make_box(2.0, 2.0, 2.0, 1);
    bad.verts[0].x = f64::INFINITY;
    assert!(write_stl_binary_bytes(&bad).is_err());
    assert!(write_obj_bytes(&bad).is_err());
    assert!(write_scene_obj_bytes(&[("bad", &bad)]).is_err());
    assert!(write_3mf_bytes_with_unit(&bad, Unit::Millimeter).is_err());
    assert!(write_scene_3mf_bytes_with_unit(&[("bad", &bad)], Unit::Millimeter).is_err());
    assert!(write_step_bytes_with_unit(&bad, Unit::Millimeter).is_err());
    assert!(write_scene_step_bytes_with_unit(&[("bad", &bad)], Unit::Millimeter).is_err());
    assert!(formion_core::export::write_glb_bytes_with_unit(&bad, true, Unit::Millimeter).is_err());
    assert!(formion_core::render::render_blueprint_svg_string_with_unit(&bad, "bad", Unit::Millimeter).is_err());

    let mut huge_f32 = make_box(2.0, 2.0, 2.0, 1);
    huge_f32.verts[0].x = 1e100;
    assert!(
        write_stl_binary_bytes(&huge_f32).is_err(),
        "binary STL must reject coordinates that overflow f32"
    );
    assert!(
        formion_core::export::write_glb_bytes_with_unit(&huge_f32, true, Unit::Millimeter).is_err(),
        "GLB must reject coordinates that overflow f32"
    );
    let mut huge_inst_scene = Scene::new();
    huge_inst_scene
        .add_instances(
            "far_away",
            make_box(2.0, 2.0, 2.0, 1),
            vec![formion_core::instancing::Trs {
                translation: [1e100, 0.0, 0.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
            }],
            None,
        )
        .unwrap();
    assert!(
        huge_inst_scene.export_scene_bytes("glb").is_err(),
        "GLB scene export must reject node TRS overflowing f32 instead of emitting JSON null"
    );
}

#[test]
fn bisect_and_multipart_section_preserve_per_part_cut_cap_materials() {
    use formion_core::remesh::bisect_mesh;
    use formion_core::Material;

    // 1. Single multi-material mesh: walls use non-zero mat_id=1; bisect_cap must inherit it!
    let mut m = make_box(10.0, 10.0, 10.0, 1);
    m.materials.push(Material {
        name: "gold".into(),
        color: [0.9, 0.72, 0.25, 1.0],
        ..Default::default()
    });
    m.materials.push(Material {
        name: "teal".into(),
        color: [0.2, 0.6, 0.65, 1.0],
        metallic: 0.2,
        roughness: 0.5,
        ..Default::default()
    });
    let teal_id = (m.materials.len() - 1) as u16;
    assert_ne!(teal_id, 0, "second material should occupy non-zero slot");
    for f in &mut m.faces {
        f.mat_id = teal_id;
    }
    let cut = bisect_mesh(&m, Vec3::Z, 0.0, false, 2).unwrap();
    let cap_faces: Vec<_> = cut
        .faces
        .iter()
        .filter(|f| f.tags.iter().any(|t| t == "bisect_cap"))
        .collect();
    assert!(!cap_faces.is_empty(), "expected bisect_cap faces");
    assert!(
        cap_faces.iter().all(|f| f.mat_id == teal_id),
        "bisect_cap faces must inherit loop mat_id ({teal_id}), got {:?}",
        cap_faces.iter().map(|f| f.mat_id).collect::<Vec<_>>()
    );

    // 2. Multi-part scene section cutaway renders distinct PNGs vs solid and preserves per-part materials
    let mut scene = Scene::new();
    let mut core = make_cylinder(3.0, 10.0, 24, 1);
    core.assign_material(
        Material {
            name: "gold".into(),
            color: [0.9, 0.72, 0.25, 1.0],
            ..Default::default()
        },
        None,
    );
    let mut housing = formion_core::ops::shell_solid(&make_box(30.0, 20.0, 16.0, 2), 2.5, false, 3).unwrap();
    housing.assign_material(
        Material {
            name: "teal".into(),
            color: [0.2, 0.6, 0.65, 1.0],
            ..Default::default()
        },
        None,
    );
    scene.set_part("core", core).unwrap();
    scene.set_part("housing", housing).unwrap();
    let iso_png = scene.render_preview_scene_view_bytes(256, "iso").unwrap();
    let sec_png = scene.render_preview_scene_view_bytes(256, "section").unwrap();
    assert!(sec_png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_ne!(sec_png, iso_png, "section cutaway must differ from solid iso render");

    // Verify file-output API (`render_preview_scene_view`) produces byte-identical per-part cutaway
    let tmp_png = std::env::temp_dir().join(format!("formion_sec_parity_{}.png", std::process::id()));
    scene.render_preview_scene_view(&tmp_png, 256, "section").unwrap();
    let file_png = std::fs::read(&tmp_png).unwrap();
    let _ = std::fs::remove_file(&tmp_png);
    assert_eq!(file_png, sec_png, "render_preview_scene_view must match render_preview_scene_view_bytes");

    // Animated section cutaway (`anim:lift:section@0.5`) and invalid camera/axis rejection
    scene
        .add_anim_track(
            "lift",
            AnimTrack::new(
                "core",
                AnimChannel::Translation,
                AnimInterp::Linear,
                vec![
                    AnimKeyframe { time: 0.0, value: [0.0, 0.0, 0.0] },
                    AnimKeyframe { time: 1.0, value: [0.0, 0.0, 4.0] },
                ],
            )
            .unwrap(),
        )
        .unwrap();
    let anim_sec_png = scene.render_preview_scene_view_bytes(256, "anim:lift:section@0.5").unwrap();
    assert!(anim_sec_png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(
        scene.render_preview_scene_view_bytes(256, "anim:lift:anim@0.5").is_err(),
        "recursive anim camera must be rejected"
    );
    let m_ref = scene.get_part("core").unwrap();
    assert!(
        formion_core::render::render_section_cutaway_parts_png_bytes(&[m_ref.as_ref()], 128, "bogus").is_err(),
        "invalid section axis must return Err"
    );
}
