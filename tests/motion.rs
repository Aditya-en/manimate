use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine2, Vec2};
use kurbo::PathEl;
use manimate::prelude::*;

fn assert_close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}"
    );
}

fn assert_vec_close(actual: Vec2, expected: Vec2, tolerance: f32) {
    assert_close(actual.x, expected.x, tolerance);
    assert_close(actual.y, expected.y, tolerance);
}

fn curve_count(geometry: &kurbo::BezPath) -> usize {
    geometry
        .iter()
        .filter(|element| matches!(element, PathEl::CurveTo(..)))
        .count()
}

fn element_count(geometry: &kurbo::BezPath) -> usize {
    geometry.iter().count()
}

fn test_scene() -> Scene {
    let mut scene = Scene::new(Config::new(160, 90));
    let circle_id = scene.add(circle(1.0).fill(BLUE));
    let square_id = scene.add(square(0.8).fill(RED).translate(Vec2::new(2.0, 0.0)));
    scene.play(create(circle_id));
    scene.play(all([rotate(circle_id, PI).boxed(), fade_in(square_id).boxed()]).secs(2.0));
    scene.play(
        seq([
            transform(circle_id, square(1.5).fill(GREEN)).boxed(),
            indicate(square_id).boxed(),
        ])
        .secs(3.0),
    );
    scene.wait(0.25);
    scene.play(stagger(
        [
            fade_out(circle_id).boxed(),
            rotate(square_id, FRAC_PI_2).boxed(),
        ],
        0.2,
    ));
    scene
}

#[test]
fn timeline_duration_math() {
    let mut scene = Scene::new(Config::default());
    let id = scene.add(circle(1.0));
    assert_eq!(scene.duration(), 0.0);
    scene.play(create(id));
    assert_eq!(scene.duration(), 1.0);
    scene.play(fade_in(id).secs(1.5));
    assert_eq!(scene.duration(), 2.5);
    scene.wait(0.75);
    assert_eq!(scene.duration(), 3.25);
    scene.wait(-5.0);
    scene.wait(f32::NAN);
    assert_eq!(scene.duration(), 3.25);
    scene.play(create(id).secs(0.0));
    assert_eq!(scene.duration(), 3.25);
}

#[test]
fn evaluating_times_in_any_order_is_identical() {
    let scene = test_scene();
    let duration = scene.duration();
    let times = [
        0.0,
        0.1,
        0.5,
        1.0,
        1.999,
        2.0,
        2.3,
        3.5,
        4.75,
        5.0,
        5.1,
        6.5,
        duration,
        duration + 10.0,
    ];
    let forward: Vec<SceneState> = times.iter().map(|&t| scene.evaluate(t)).collect();
    let backward: Vec<SceneState> = times.iter().rev().map(|&t| scene.evaluate(t)).collect();
    for (index, state) in backward.iter().rev().enumerate() {
        assert_eq!(&forward[index], state);
    }
    let scrambled = [9usize, 2, 13, 0, 7, 5, 11, 1, 12, 8, 3, 10, 6, 4];
    for index in scrambled {
        assert_eq!(scene.evaluate(times[index]), forward[index]);
    }
    assert_eq!(scene.evaluate(-1.0), forward[0]);
    assert_eq!(scene.evaluate(f32::NAN), forward[0]);
}

#[test]
fn create_reveals_progressively() {
    let mut scene = Scene::new(Config::new(100, 100));
    let id = scene.add(circle(1.5).fill(BLUE));
    let full_geometry = scene.evaluate(0.0).object(id).unwrap().geometry.clone();
    scene.play(create(id));

    let start = scene.evaluate(0.0);
    assert_eq!(element_count(&start.object(id).unwrap().geometry), 0);
    let middle = scene.evaluate(0.5);
    let middle_geometry = &middle.object(id).unwrap().geometry;
    assert!(element_count(middle_geometry) > 1);
    assert_ne!(middle_geometry, &full_geometry);
    let end = scene.evaluate(1.0);
    assert_eq!(end.object(id).unwrap().geometry, full_geometry);
}

#[test]
fn create_on_group_reveals_children() {
    let mut scene = Scene::new(Config::new(100, 100));
    let a = scene.add(circle(1.0).fill(BLUE));
    let b = scene.add(square(1.0).fill(RED).translate(Vec2::new(2.0, 0.0)));
    let before = scene.evaluate(0.0);
    let full_a = before.object(a).unwrap().geometry.clone();
    let full_b = before.object(b).unwrap().geometry.clone();
    let group = scene.group([a.into(), b.into()]);
    scene.play(create(group).secs(1.0));

    let middle = scene.evaluate(0.5);
    assert!(element_count(&middle.object(a).unwrap().geometry) > 1);
    assert!(element_count(&middle.object(b).unwrap().geometry) > 1);
    let end = scene.evaluate(1.0);
    assert_eq!(end.object(a).unwrap().geometry, full_a);
    assert_eq!(end.object(b).unwrap().geometry, full_b);
}

#[test]
fn fade_animations_respect_start_opacity() {
    let mut scene = Scene::new(Config::new(100, 100));
    let id = scene.add(circle(1.0).fill(BLUE).opacity(0.5));
    scene.play(fade_in(id));
    scene.play(fade_out(id));

    assert_close(
        scene.evaluate(0.0).object(id).unwrap().style.opacity,
        0.0,
        1e-6,
    );
    assert_close(
        scene.evaluate(0.5).object(id).unwrap().style.opacity,
        0.25,
        1e-6,
    );
    assert_close(
        scene.evaluate(1.0).object(id).unwrap().style.opacity,
        0.5,
        1e-6,
    );
    assert_close(
        scene.evaluate(1.5).object(id).unwrap().style.opacity,
        0.25,
        1e-6,
    );
    assert_close(
        scene.evaluate(2.0).object(id).unwrap().style.opacity,
        0.0,
        1e-6,
    );
}

#[test]
fn transform_morphs_geometry_style_and_transform() {
    let mut scene = Scene::new(Config::new(100, 100));
    let id = scene.add(circle(1.0).fill(BLUE));
    scene.play(transform(id, square(2.0).fill(RED)).secs(2.0));

    let start = scene.evaluate(0.0);
    assert_eq!(start.object(id).unwrap().geometry, {
        let mut reference = Scene::new(Config::new(100, 100));
        let reference_id = reference.add(circle(1.0).fill(BLUE));
        reference
            .evaluate(0.0)
            .object(reference_id)
            .unwrap()
            .geometry
            .clone()
    });

    let middle = scene.evaluate(1.0);
    let middle_object = middle.object(id).unwrap();
    assert_eq!(curve_count(&middle_object.geometry), 4);
    let fill = middle_object.style.fill.unwrap();
    assert_close(fill.r, (Color::BLUE.r + Color::RED.r) * 0.5, 1e-5);
    assert_close(fill.g, (Color::BLUE.g + Color::RED.g) * 0.5, 1e-5);
    assert_close(fill.b, (Color::BLUE.b + Color::RED.b) * 0.5, 1e-5);

    let end = scene.evaluate(2.0);
    let end_object = end.object(id).unwrap();
    assert_eq!(end_object.style.fill, Some(RED));
    assert_eq!(end_object.style.stroke, Some(WHITE));
    let bounds = end.bounds(id).unwrap();
    assert_vec_close(bounds.min, Vec2::new(-1.0, -1.0), 1e-3);
    assert_vec_close(bounds.max, Vec2::new(1.0, 1.0), 1e-3);
    assert_eq!(scene.evaluate(100.0), end);
}

#[test]
fn morph_subdivides_to_equal_segment_counts() {
    let mut scene = Scene::new(Config::new(100, 100));
    let id = scene.add(circle(1.0).fill(BLUE));
    let triangle = polygon(&[
        Vec2::new(-1.0, -1.0),
        Vec2::new(1.0, -1.0),
        Vec2::new(0.0, 1.0),
    ])
    .fill(RED);
    scene.play(transform(id, triangle));

    let middle = scene.evaluate(0.5);
    assert_eq!(curve_count(&middle.object(id).unwrap().geometry), 4);
    let bounds = middle.bounds(id).unwrap();
    assert!(bounds.min.x.is_finite() && bounds.max.y.is_finite());
}

#[test]
fn rotate_and_indicate_use_centered_pivots() {
    let mut scene = Scene::new(Config::new(100, 100));
    let id = scene.add(square(2.0).fill(BLUE));
    scene.play(rotate(id, FRAC_PI_2).about(Vec2::new(2.0, 0.0)).secs(1.0));

    let half = scene.evaluate(0.5);
    let half_transform = half.object(id).unwrap().transform;
    let angle = FRAC_PI_2 * 0.5;
    let rotated = half_transform.transform_point2(Vec2::new(0.0, 0.0));
    assert_vec_close(
        rotated,
        Vec2::new(2.0 - 2.0 * angle.cos(), -2.0 * angle.sin()),
        1e-5,
    );
    let end = scene.evaluate(1.0);
    assert_vec_close(
        end.object(id)
            .unwrap()
            .transform
            .transform_point2(Vec2::ZERO),
        Vec2::new(2.0, -2.0),
        1e-5,
    );
    assert_vec_close(
        end.object(id)
            .unwrap()
            .transform
            .transform_point2(Vec2::new(1.0, 0.0)),
        Vec2::new(2.0, -1.0),
        1e-5,
    );

    let mut scene = Scene::new(Config::new(100, 100));
    let id = scene.add(square(2.0).fill(BLUE));
    scene.play(indicate(id));
    assert_eq!(
        scene.evaluate(0.0).object(id).unwrap().transform,
        Affine2::IDENTITY
    );
    let half = scene.evaluate(0.5);
    assert_close(half.bounds(id).unwrap().width(), 2.4, 1e-4);
    assert_eq!(
        scene.evaluate(1.0).object(id).unwrap().transform,
        Affine2::IDENTITY
    );
}

#[test]
fn easing_and_composition_timing() {
    assert_close(linear(0.25), 0.25, 1e-6);
    assert_close(smooth(0.25), 0.15625, 1e-6);
    assert_close(ease_in(0.5), 0.125, 1e-6);
    assert_close(ease_out(0.5), 0.875, 1e-6);
    assert_close(ease_in_out(0.25), 0.0625, 1e-6);
    assert_close(ease_in_out(0.75), 0.9375, 1e-6);

    let mut scene = Scene::new(Config::new(100, 100));
    let a = scene.add(circle(0.5).fill(BLUE));
    let b = scene.add(circle(0.5).fill(RED).translate(Vec2::new(2.0, 0.0)));
    scene.play(all([fade_in(a).secs(1.0).boxed(), fade_in(b).secs(2.0).boxed()]).secs(2.0));
    assert_eq!(scene.duration(), 2.0);
    let state = scene.evaluate(1.0);
    assert_close(state.object(a).unwrap().style.opacity, 1.0, 1e-6);
    assert_close(state.object(b).unwrap().style.opacity, 0.5, 1e-6);

    let mut scene = Scene::new(Config::new(100, 100));
    let a = scene.add(circle(0.5).fill(BLUE));
    scene.play(seq([
        fade_in(a).secs(1.0).boxed(),
        fade_out(a).secs(1.0).boxed(),
    ]));
    assert_eq!(scene.duration(), 2.0);
    assert_close(
        scene.evaluate(0.5).object(a).unwrap().style.opacity,
        0.5,
        1e-6,
    );
    assert_close(
        scene.evaluate(1.25).object(a).unwrap().style.opacity,
        0.75,
        1e-6,
    );

    let mut scene = Scene::new(Config::new(100, 100));
    let a = scene.add(circle(0.5).fill(BLUE));
    let b = scene.add(circle(0.5).fill(RED));
    scene.play(stagger([fade_in(a).boxed(), fade_in(b).boxed()], 0.5));
    assert_close(scene.duration(), 1.5, 1e-6);
    let state = scene.evaluate(0.75);
    assert_close(state.object(a).unwrap().style.opacity, 0.75, 1e-6);
    assert_close(state.object(b).unwrap().style.opacity, 0.25, 1e-6);

    let mut scene = Scene::new(Config::new(100, 100));
    let a = scene.add(circle(0.5).fill(BLUE));
    scene.play(fade_in(a).ease(ease_in));
    assert_close(
        scene.evaluate(0.5).object(a).unwrap().style.opacity,
        0.125,
        1e-6,
    );
}

#[test]
fn layout_methods_place_and_align_shapes() {
    let mut scene = Scene::new(Config::new(100, 100));
    let c = scene.add(circle(1.0).fill(BLUE));
    let right = scene.add(square(1.0).fill(RED).next_to(c, RIGHT));
    let above = scene.add(square(1.0).fill(GREEN).next_to(c, UP));
    let top_aligned = scene.add(square(1.0).fill(YELLOW).align_to(c, UP));

    let right_bounds = scene.evaluate(0.0).bounds(right).unwrap();
    assert_vec_close(right_bounds.min, Vec2::new(1.5, -0.5), 1e-4);
    assert_vec_close(right_bounds.max, Vec2::new(2.5, 0.5), 1e-4);

    let above_bounds = scene.evaluate(0.0).bounds(above).unwrap();
    assert_vec_close(above_bounds.min, Vec2::new(-0.5, 1.5), 1e-4);
    assert_vec_close(above_bounds.max, Vec2::new(0.5, 2.5), 1e-4);

    let aligned_bounds = scene.evaluate(0.0).bounds(top_aligned).unwrap();
    assert_close(aligned_bounds.center().x, 0.0, 1e-4);
    assert_close(aligned_bounds.max.y, 1.0, 1e-4);

    scene.next_to(top_aligned, c, LEFT);
    let moved_bounds = scene.evaluate(0.0).bounds(top_aligned).unwrap();
    assert_close(moved_bounds.max.x, -1.5, 1e-4);

    scene.align_to(top_aligned, c, RIGHT);
    let aligned_bounds = scene.evaluate(0.0).bounds(top_aligned).unwrap();
    assert_close(aligned_bounds.max.x, 1.0, 1e-4);
    assert_close(aligned_bounds.center().y, 0.0, 1e-4);
}

#[test]
fn groups_arrange_children_and_preserve_center() {
    let mut scene = Scene::new(Config::new(100, 100));
    let a = scene.add(square(1.0).fill(RED).translate(Vec2::new(-2.0, 1.0)));
    let b = scene.add(square(2.0).fill(GREEN).translate(Vec2::new(0.0, -1.5)));
    let c = scene.add(square(1.0).fill(BLUE).translate(Vec2::new(2.5, 0.5)));
    let group = scene.group([a.into(), b.into(), c.into()]);
    let old_center = scene.evaluate(0.0).bounds(group).unwrap().center();
    scene.arrange(group, RIGHT);

    let state = scene.evaluate(0.0);
    let a_bounds = state.bounds(a).unwrap();
    let b_bounds = state.bounds(b).unwrap();
    let c_bounds = state.bounds(c).unwrap();
    assert_close(b_bounds.min.x - a_bounds.max.x, 0.5, 1e-4);
    assert_close(c_bounds.min.x - b_bounds.max.x, 0.5, 1e-4);
    assert_close(a_bounds.center().y, b_bounds.center().y, 1e-4);
    assert_close(b_bounds.center().y, c_bounds.center().y, 1e-4);
    let new_center = state.bounds(group).unwrap().center();
    assert_vec_close(new_center, old_center, 1e-4);
    assert_close(state.bounds(group).unwrap().width(), 5.0, 1e-4);
}

#[test]
fn intro_animations_hide_objects_until_they_start() {
    let mut scene = Scene::new(Config::new(100, 100));
    let created = scene.add(circle(1.0).fill(BLUE));
    let written = scene.add(square(1.0).fill(RED));
    let faded = scene.add(circle(0.5).fill(GREEN));
    let visible = scene.add(square(0.5).fill(YELLOW));
    let _ = visible;

    scene.wait(2.0);
    scene.play(create(created));
    scene.wait(1.0);
    scene.play(write(written));
    scene.wait(1.0);
    scene.play(fade_in(faded));

    let before = scene.evaluate(1.0);
    assert_close(before.object(created).unwrap().style.opacity, 0.0, 1e-6);
    assert_close(before.object(written).unwrap().style.opacity, 0.0, 1e-6);
    assert_close(before.object(faded).unwrap().style.opacity, 0.0, 1e-6);
    assert_close(before.object(visible).unwrap().style.opacity, 1.0, 1e-6);

    let during_create = scene.evaluate(2.5);
    assert_close(
        during_create.object(created).unwrap().style.opacity,
        1.0,
        1e-6,
    );
    assert!(element_count(&during_create.object(created).unwrap().geometry) > 0);
    assert_close(
        during_create.object(written).unwrap().style.opacity,
        0.0,
        1e-6,
    );

    let during_fade = scene.evaluate(6.5);
    assert_close(during_fade.object(faded).unwrap().style.opacity, 0.5, 1e-6);
    let after_fade = scene.evaluate(7.0);
    assert_close(after_fade.object(faded).unwrap().style.opacity, 1.0, 1e-6);
}

#[test]
fn timeline_animations_apply_on_top_of_redraw_output() {
    let mut scene = Scene::new(Config::new(100, 100));
    let dot = scene.add(always_redraw(move |_| square(1.0).fill(BLUE)));
    scene.play(
        all([
            fade_in(dot).boxed(),
            rotate(dot, FRAC_PI_2).about(Vec2::ZERO).boxed(),
        ])
        .secs(2.0),
    );

    let state = scene.evaluate(1.0);
    let object = state.object(dot).unwrap();
    assert_close(object.style.opacity, 0.5, 1e-6);
    assert_vec_close(
        object.transform.transform_point2(Vec2::ZERO),
        Vec2::ZERO,
        1e-5,
    );
    assert_vec_close(
        object.transform.transform_point2(Vec2::new(1.0, 0.0)),
        Vec2::new(0.5_f32.sqrt(), 0.5_f32.sqrt()),
        1e-5,
    );
}

#[test]
fn scale_uniformly_resizes_shapes() {
    let mut scene = Scene::new(Config::new(100, 100));
    let id = scene.add(
        square(2.0)
            .fill(BLUE)
            .scale(1.5)
            .translate(Vec2::new(1.0, 2.0)),
    );
    let bounds = scene.evaluate(0.0).bounds(id).unwrap();
    assert_vec_close(bounds.min, Vec2::new(-0.5, 0.5), 1e-5);
    assert_vec_close(bounds.max, Vec2::new(2.5, 3.5), 1e-5);
}
