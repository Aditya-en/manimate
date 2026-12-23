#![cfg(feature = "text")]

use manimate::prelude::*;

#[test]
fn text_math_and_code_layout_to_centered_paths() -> Result<()> {
    let mut scene = Scene::new(Config::new(640, 360));
    let text_id = scene.add(text("hello world"));
    let math_id = scene.add(
        math("x = (-b plus.minus sqrt(b^2 - 4 a c)) / (2 a)").translate(glam::Vec2::new(0.0, 2.0)),
    );
    let code_id = scene.add(code("let x = 1;", "rust").translate(glam::Vec2::new(0.0, -2.5)));
    let state = scene.evaluate(0.0);

    for id in [
        AnyId::from(text_id),
        AnyId::from(math_id),
        AnyId::from(code_id),
    ] {
        let object = state.object(id).expect("object exists");
        assert!(object.geometry.iter().next().is_some());
        let bounds = state.bounds(id).expect("bounds exist");
        assert!(bounds.width() > 0.1);
        assert!(bounds.height() > 0.1);
        assert!(bounds.min.x.is_finite() && bounds.max.y.is_finite());
    }
    let math_bounds = state.bounds(math_id).expect("math bounds");
    assert!((math_bounds.center().x).abs() < 0.01);
    Ok(())
}

#[test]
fn write_reveals_math_progressively() -> Result<()> {
    let mut scene = Scene::new(Config::new(640, 360));
    let equation = scene.add(math("a^2 + b^2 = c^2"));
    scene.play(write(equation).secs(2.0));
    let start = scene.evaluate(0.0);
    let early = scene.evaluate(0.5);
    let late = scene.evaluate(1.5);
    let done = scene.evaluate(2.0);

    assert!(start.bounds(equation).is_none());
    let early_width = early.bounds(equation).expect("early bounds").width();
    let late_width = late.bounds(equation).expect("late bounds").width();
    let done_width = done.bounds(equation).expect("done bounds").width();
    assert!(early_width > 0.0);
    assert!(early_width < late_width);
    assert!(late_width < done_width);
    assert!(
        (done_width
            - scene
                .evaluate(10.0)
                .bounds(equation)
                .expect("final")
                .width())
        .abs()
            < 1e-5
    );
    Ok(())
}

#[test]
fn transform_matching_tex_morphs_equation_to_target() -> Result<()> {
    let mut scene = Scene::new(Config::new(640, 360));
    let equation = scene.add(math("e^(i pi) + 1 = 0"));
    scene.play(transform_matching_tex(equation, math("e^(i pi) = -1")).secs(2.0));
    let source_bounds = scene.evaluate(0.0).bounds(equation).expect("source");
    let mid = scene.evaluate(1.0);
    let mid_bounds = mid.bounds(equation).expect("mid");
    let final_state = scene.evaluate(2.0);
    let final_bounds = final_state.bounds(equation).expect("final");

    assert!(source_bounds.width() > final_bounds.width());
    assert!(mid_bounds.width() > 0.0);
    assert!(mid_bounds.min.x.is_finite());

    let mut target_scene = Scene::new(Config::new(640, 360));
    let target_id = target_scene.add(math("e^(i pi) = -1"));
    let target_state = target_scene.evaluate(0.0);
    let expected = target_state.object(target_id).expect("target");
    let actual = final_state.object(equation).expect("actual");
    assert_eq!(actual.geometry, expected.geometry);
    assert_eq!(actual.style, expected.style);
    Ok(())
}

#[test]
fn text_constructor_is_cached_deterministically() -> Result<()> {
    let mut first = Scene::new(Config::new(640, 360));
    let a = first.add(text("cache me"));
    let mut second = Scene::new(Config::new(640, 360));
    let b = second.add(text("cache me"));
    let first_state = first.evaluate(0.0);
    let second_state = second.evaluate(0.0);
    assert_eq!(
        first_state.object(a).expect("first").geometry,
        second_state.object(b).expect("second").geometry
    );
    Ok(())
}
