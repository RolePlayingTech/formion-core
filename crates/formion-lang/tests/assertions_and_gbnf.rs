use formion_core::Scene;
use formion_lang::{eval_script, spec_topic, Dialect, SPEC_PIPE_GBNF};

#[test]
fn transactional_assert_pass_fail_and_rollback() {
    let mut scene = Scene::new();
    scene.strict_manifold = true;

    // Initial committed state
    eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        units("mm")
        base = box(20, 20, 4, z0=0)
        wall = box(20, 4, 12, at=(0, -8, 10))
        assert grounded(base)
        assert connected()
        assert not intersects(base, wall)
        assert volume(base) == 1600
        assert section_loops(base, z=2) == 1
        assert section_area(base, z=2) == 400
        "#,
    )
    .expect("valid assertions should pass");
    assert_eq!(scene.part_names().len(), 2);

    // Failing assert must roll back newly created parts, scalars, and unit changes!
    let err = eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        units("m")
        temp_scalar = 999
        floating = box(5, 5, 5, z0=10)
        assert grounded(floating), "floating part must touch build plate"
        "#,
    )
    .expect_err("grounded assertion must fail");
    assert!(err.contains("assert failed"), "err={err}");
    assert!(err.contains("floating part must touch build plate"), "err={err}");
    assert!(err.contains("delta=+10.0000"), "err={err}");
    // Verify complete CoW rollback
    assert_eq!(scene.unit, formion_core::Unit::Millimeter);
    assert!(scene.get_part("floating").is_err());
    assert_eq!(scene.get_scalar("temp_scalar"), None);
    assert_eq!(scene.part_names().len(), 2);

    // Numeric comparison failure prints exact observed / expected / delta.
    let cmp_err = eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        a = box(10, 10, 10)
        b = box(10, 10, 10, at=(10.2, 0, 0))
        assert(clearance(a, b) >= 0.5, "need 0.5mm clearance")
        "#,
    )
    .expect_err("clearance comparison must fail");
    assert!(cmp_err.contains("need 0.5mm clearance"), "err={cmp_err}");
    assert!(cmp_err.contains("observed 0.2"), "err={cmp_err}");
    assert!(cmp_err.contains("expected >= 0.5"), "err={cmp_err}");
    assert!(cmp_err.contains("delta -0.3"), "err={cmp_err}");

    // Non-boolean condition in assert AND in logical ops is rejected explicitly
    // (prevents silent truthy -1 collision coercion in `and`/`or`/`not`).
    let type_err = eval_script(&mut scene, Dialect::Pipe, "assert -1").expect_err("number in assert");
    assert!(type_err.contains("requires a boolean condition"), "err={type_err}");
    for bad_logic in [
        "assert true and -1",
        "assert false or -1",
        "assert not -1",
    ] {
        let e = eval_script(&mut scene, Dialect::Pipe, bad_logic).expect_err(bad_logic);
        assert!(e.contains("requires a boolean condition"), "{bad_logic}: {e}");
    }

    // Passing `not` / `or` / `cmp` must clear stale `last_cmp_failure` so downstream failures report accurate diagnostics.
    let stale1 = eval_script(
        &mut scene,
        Dialect::Pipe,
        "flt = box(2,2,2,z0=5)\nassert not (1 == 2) and grounded(flt)",
    )
    .expect_err("stale1");
    assert!(!stale1.contains("observed 1"), "stale cmp leaked through `not`: {stale1}");
    assert!(stale1.contains("grounded(flt): FAIL"), "{stale1}");

    let stale2 = eval_script(
        &mut scene,
        Dialect::Pipe,
        "flt = box(2,2,2,z0=5)\nassert ((1 == 2) or true) and grounded(flt)",
    )
    .expect_err("stale2");
    assert!(!stale2.contains("observed 1"), "stale cmp leaked through `or`: {stale2}");
    assert!(stale2.contains("grounded(flt): FAIL"), "{stale2}");
}

#[test]
fn swing_and_slide_clear_contracts_with_pivot_default() {
    let mut scene = Scene::new();
    scene.strict_manifold = true;

    // Door with custom hinge pivot at (0, 0, 10); swing_clear uses part's pivot automatically.
    eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        units("mm")
        door = box(10, 1, 20, at=(5, 0, 10)) | pivot((0, 0, 10))
        post = box(2, 2, 20, at=(2, 4, 10))
        assert swing_clear(door, post, axis=z, deg=-90, steps=16) > 2.0
        assert (swing_clear(door, post, axis=z, deg=90, steps=16) < 0) and (not intersects(door, post))
        "#,
    )
    .expect("swing_clear assertions");

    // Failing swing_clear reports COLLISION + angle + hit coords.
    let err = eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        assert swing_clear(door, post, axis=z, deg=90, steps=16) >= 0, "door hits post"
        "#,
    )
    .expect_err("swing collision should fail assert");
    assert!(err.contains("door hits post"), "err={err}");
    assert!(err.contains("COLLISION"), "err={err}");
    assert!(err.contains("observed -1, expected >= 0"), "err={err}");

    // Slide clear pass and fail.
    eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        drawer = box(4, 4, 2)
        stop = box(2, 4, 2, at=(8, 0, 0))
        assert slide_clear(drawer, stop, dir="-x", dist=10) >= 4.5
        assert slide_clear(drawer, stop, dir=x, dist=10) < 0
        "#,
    )
    .expect("slide_clear assertions");
}

#[test]
fn parser_bugfixes_regression_suite() {
    // 1. vcolor & pivot mark consumed refinement source (no false PART_INTERSECTION lint).
    let mut scene = Scene::new();
    scene.strict_manifold = true;
    eval_script(
        &mut scene,
        Dialect::Pipe,
        r#"
        body = box(2, 2, 2)
        painted = body | vcolor(low=(1,0,0), high=(0,0,1))
        pivoted = painted | pivot("base")
        "#,
    )
    .expect("vcolor + pivot refinement");
    assert!(scene.is_consumed_operand("body"));
    assert!(scene.is_consumed_operand("painted"));
    assert!(!scene.is_consumed_operand("pivoted"));
    let lint = scene.lint(formion_core::invariants::LintOptions::default());
    assert!(
        lint.findings.is_empty(),
        "in-place vcolor/pivot refinements must not trigger PART_INTERSECTION: {:?}",
        lint.findings
    );

    // 2. Duplicate positional + keyword slot (e.g. `box(sx=2, 3)`) is rejected instead of silently dropping `3`.
    let err_pos = eval_script(&mut Scene::new(), Dialect::Pipe, "a = box(sx=2, 3)").unwrap_err();
    assert!(
        err_pos.contains("passed both positionally and by keyword"),
        "err={err_pos}"
    );

    // 3. Scene-default flat(123) and pivot("base", "extra") are rejected; mesh-list smooth/flat/pivot work.
    assert!(eval_script(&mut Scene::new(), Dialect::Pipe, "flat(123)").is_err());
    assert!(eval_script(&mut Scene::new(), Dialect::Pipe, "pivot(\"base\", \"extra\")").is_err());
    eval_script(
        &mut Scene::new(),
        Dialect::Pipe,
        r#"
        a = box(1, 1, 1)
        b = box(1, 1, 1, at=(0.5, 0, 0))
        c = smooth([a, b], 45)
        d = flat([a, b])
        e = pivot([a, b], "base")
        "#,
    )
    .expect("mesh-list smooth/flat/pivot");

    // 4. pending_group applies to standalone "result" and does not leak out of nested args.
    let mut s_standalone = Scene::new();
    eval_script(&mut s_standalone, Dialect::Pipe, "box(1, 1, 1) | group(\"solo/g\")").unwrap();
    assert_eq!(s_standalone.part_group("result"), Some("solo/g"));

    let mut s_nested = Scene::new();
    eval_script(
        &mut s_nested,
        Dialect::Pipe,
        "outer = box(1, 1, 1) | add(box(1, 1, 1, at=(0.5, 0, 0)) | group(\"leaked\"))",
    )
    .unwrap();
    assert_eq!(
        s_nested.part_group("outer"),
        None,
        "nested | group() inside argument must not leak onto outer part"
    );

    let mut s_comp = Scene::new();
    eval_script(
        &mut s_comp,
        Dialect::Pipe,
        "outer = [box(1, 1, 1) | move(i * 2, 0, 0) | group(\"leaked\") for i in range(2)] | move(0, 0, 1)",
    )
    .unwrap();
    assert_eq!(
        s_comp.part_group("outer"),
        None,
        "nested | group() inside list comprehension must not leak onto outer part"
    );

    // Duplicate positional + keyword arguments on new spatial query builtins are rejected.
    for dup in [
        "a = box(1,1,1)\nconnected(0.01, 0.02)",
        "a = box(1,1,1)\nconnected(0.01, tol=0.02)",
        "a = box(1,1,1)\ngrounded(a, 0, z=1)",
        "a = box(1,1,1)\nb = box(1,1,1,at=(5,0,0))\nswing_clear(a, b, a=a, deg=30)",
    ] {
        assert!(
            eval_script(&mut Scene::new(), Dialect::Pipe, dup).is_err(),
            "expected duplicate arg error for: {dup}"
        );
    }

    // Multi-line pipe with `\` continuation after newline parses cleanly.
    let mut s_ml_pipe = Scene::new();
    eval_script(
        &mut s_ml_pipe,
        Dialect::Pipe,
        "a = box(2, 2, 2)\n\\\n| move(1, 0, 0)\n",
    )
    .expect("multiline pipe with backslash continuation");
    assert!(s_ml_pipe.get_part("a").is_ok());

    // 5. Reserved constants & keywords rejected in assignments, macro params, and list-comp vars.
    for bad in [
        "for = 1",
        "assert = 1",
        "and = 1",
        "def f(pi) = pi",
        "def f(for) = 1",
        "xs = [i for pi in range(3)]",
        "xs = [i for assert in range(3)]",
    ] {
        assert!(
            eval_script(&mut Scene::new(), Dialect::Pipe, bad).is_err(),
            "expected error for reserved name misuse: {bad}"
        );
    }

    // 6. Windows CRLF line continuation, multiline string line counting, and unary '+' type check.
    let mut s_crlf = Scene::new();
    eval_script(&mut s_crlf, Dialect::Pipe, "x = 1 + \\\r\n 2\r\na = box(x, 1, 1)\r\n").unwrap();
    assert_eq!(s_crlf.get_scalar("x"), Some(3.0));

    let err_plus = eval_script(&mut Scene::new(), Dialect::Pipe, "x = +\"nope\"").unwrap_err();
    assert!(err_plus.contains("unary '+'"), "err={err_plus}");

    let err_ml = eval_script(&mut Scene::new(), Dialect::Pipe, "s = \"line1\nline2\"\nunknown_ident").unwrap_err();
    assert!(err_ml.starts_with("line 3:"), "multiline string must advance line counter: {err_ml}");
}

#[test]
fn gbnf_and_assert_topic_spec_parity() {
    let topic = spec_topic("assert").expect("assert topic");
    for kw in [
        "assert",
        "grounded",
        "connected",
        "intersects",
        "swing_clear",
        "slide_clear",
        "section_loops",
        "volume",
    ] {
        assert!(topic.contains(kw), "assert spec topic missing '{kw}'");
    }

    // Verify formal GBNF includes all Iteration 2 grammar updates & fixes.
    for rule in [
        "assert-stmt",
        "or-expr",
        "and-expr",
        "not-expr",
        "cmp-expr",
        "req-param",
        "opt-param",
        "ws-nl-semi",
    ] {
        assert!(SPEC_PIPE_GBNF.contains(rule), "GBNF missing rule '{rule}'");
    }
    // Leading/trailing semicolons and EOF comment without trailing newline must parse cleanly.
    let mut s = Scene::new();
    eval_script(&mut s, Dialect::Pipe, "; a = box(1, 1, 1); # eof comment").unwrap();
    assert!(s.get_part("a").is_ok());
}
