use formion_core::Scene;
use formion_lang::{eval_script, spec_topic, Dialect};

#[test]
fn formion_pipe_anim_and_anim_clear_end_to_end() {
    let mut scene = Scene::new();
    scene.strict_manifold = true;

    let obs = eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        units("mm")
        housing = box(40, 20, 4, z0=0)
        lid = box(40, 20, 3, z0=4) | pivot((0, -10, 4))
        drawer = box(16, 16, 4, at=(0, 30, 2))
        d1 = anim("open", lid, rot=[(0, (0, 0, 0)), (1.5, (95, 0, 0))], interp="smooth")
        d2 = anim("open", drawer, move=[(0, (0, 0, 0)), (1.5, (0, 20, 0))], interp="linear")
        assert d1 == 1.5 and d2 == 1.5
        assert anim_clear("open", steps=16) >= 0.0
        "#,
    )
    .expect("valid animated assembly");

    assert!(obs.ok, "{}", obs.text);
    assert!(obs.text.contains("anims(1): open(dur=1.50s, tracks=2)"), "obs={}", obs.text);

    // Exported animated GLB contains both animated channels.
    let glb = scene.export_scene_glb_bytes(true).expect("animated glb");
    let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
    assert_eq!(json["animations"][0]["channels"].as_array().unwrap().len(), 2);

    // Colliding animation fails `assert anim_clear(...) >= 0` and rolls back the clip cleanly!
    let err = eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        anim("clash", drawer, move=[(0, (0, 0, 0)), (1.0, (0, -30, 0))])
        assert anim_clear("clash", drawer, housing, steps=16) >= 0, "drawer hits housing"
        "#,
    )
    .expect_err("clash must fail assert");
    assert!(err.contains("drawer hits housing"), "err={err}");
    assert!(err.contains("COLLISION"), "err={err}");
    assert!(!scene.animations().contains_key("clash"), "failed assert must roll back new clip");

    // Static scene emits zero anim tokens in observe().
    let mut static_scene = Scene::new();
    let static_obs = eval_script(&mut static_scene, Dialect::Pipe, "a = box(1, 1, 1)").unwrap();
    assert!(!static_obs.text.contains("anims("), "static scene must emit 0 anim tokens");
}

#[test]
fn anim_validation_group_step_and_uniform_scale() {
    let mut scene = Scene::new();
    scene.strict_manifold = true;
    eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        arm = box(6, 2, 2, at=(3, 0, 0)) | group("rig/arm")
        anim("step_demo", "rig/arm", rot=[(0, (0, 0, 0)), (1, (0, 0, 90))], scale=[(0, 1.0), (1, 1.5)], interp="step")
        "#,
    )
    .expect("group + step + uniform scale");
    assert_eq!(scene.animations()["step_demo"].tracks.len(), 2);

    // Invalid anim calls must return clear errors.
    for bad in [
        r#"a = box(1,1,1); anim("c", a)"#,
        r#"a = box(1,1,1); anim("c", "missing", move=[(0,(0,0,0))])"#,
        r#"a = box(1,1,1); anim("c", a, move=[(1,(0,0,0)), (0,(1,0,0))])"#,
        r#"a = box(1,1,1); anim("c", a, scale=[(0, 0.0)])"#,
        r#"a = box(1,1,1); anim("c", a, move=[(0,(0,0,0))], translate=[(0,(1,0,0))])"#,
        r#"a = box(1,1,1); anim(clip="c", name="d", target=a, move=[(0,(0,0,0))])"#,
        r#"a = box(1,1,1); anim("c", target=a, part=a, move=[(0,(0,0,0))])"#,
        r#"a = box(1,1,1); b = box(1,1,1,at=(5,0,0)); anim("c", a, move=[(0,(0,0,0))]); anim_clear("c", a=a, part=a, b=b)"#,
        r#"a = box(1,1,1); anim("c", a, move=[(0,(0,0,0))], interp="bounce")"#,
    ] {
        assert!(
            eval_script(&mut Scene::new(), Dialect::Pipe, bad).is_err(),
            "expected error for: {bad}"
        );
    }

    let spec = spec_topic("anim").expect("anim spec topic");
    assert!(spec.contains("anim_clear") && spec.contains("view=\"anim\""));
}
