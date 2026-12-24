use glam::Vec2;
use manimate::prelude::*;

#[test]
fn value_tracker_animates_linearly() -> Result<()> {
    let mut scene = Scene::new(Config::new(320, 180));
    let tracker = scene.tracker(2.0);
    scene.play(set_value(tracker, 10.0).secs(2.0));
    assert!((scene.evaluate(0.0).tracker(tracker) - 2.0).abs() < 1e-6);
    assert!((scene.evaluate(1.0).tracker(tracker) - 6.0).abs() < 1e-6);
    assert!((scene.evaluate(2.0).tracker(tracker) - 10.0).abs() < 1e-6);
    assert!((scene.evaluate(5.0).tracker(tracker) - 10.0).abs() < 1e-6);

    scene.play(set_value(tracker, 0.0).secs(1.0));
    assert!((scene.evaluate(2.5).tracker(tracker) - 5.0).abs() < 1e-6);
    assert!((scene.evaluate(3.0).tracker(tracker) - 0.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn always_redraw_rebuilds_from_tracker_values() -> Result<()> {
    let mut scene = Scene::new(Config::new(320, 180));
    let t = scene.tracker(0.0);
    let dot = scene.add(always_redraw(move |values| {
        let x = values.get(t);
        circle(0.2).fill(RED).translate(Vec2::new(x, x * 0.5))
    }));
    scene.play(set_value(t, 4.0).secs(2.0));

    let start = scene.evaluate(0.0);
    let start_center = start.bounds(dot).expect("start bounds").center();
    assert!(start_center.x.abs() < 1e-4);
    let mid = scene.evaluate(1.0);
    let mid_center = mid.bounds(dot).expect("mid bounds").center();
    assert!((mid_center.x - 2.0).abs() < 0.01);
    assert!((mid_center.y - 1.0).abs() < 0.01);
    let end = scene.evaluate(2.0);
    let end_center = end.bounds(dot).expect("end bounds").center();
    assert!((end_center.x - 4.0).abs() < 0.01);
    assert!((end_center.y - 2.0).abs() < 0.01);
    Ok(())
}

#[test]
fn axes_plot_area_and_number_plane_build_expected_geometry() -> Result<()> {
    let axes = Axes::new((-4.0, 4.0), (-2.0, 4.0));
    assert_eq!(axes.point(1.5, -1.0), Vec2::new(1.5, -1.0));
    let axes_shape = axes.shape();
    let axes_bounds = Bounds {
        min: Vec2::new(-4.0, -2.0),
        max: Vec2::new(4.0, 4.0),
    };
    let mut scene = Scene::new(Config::new(320, 180));
    let axes_id = scene.add(axes_shape);
    let curve_id = scene.add(axes.plot(|x| x * x, (-2.0, 2.0)));
    let area_id = scene.add(axes.area(|x| x * x, (-2.0, 2.0)));
    let plane_id = scene.add(NumberPlane::new((-2.0, 2.0), (-1.0, 1.0)).step(0.5).shape());
    let state = scene.evaluate(0.0);

    let a = state.bounds(axes_id).expect("axes bounds");
    assert!(a.min.x <= axes_bounds.min.x && a.max.x >= axes_bounds.max.x);
    assert!(a.min.y <= axes_bounds.min.y && a.max.y >= axes_bounds.max.y);

    let plot_bounds = state.bounds(curve_id).expect("plot bounds");
    assert!((plot_bounds.min.x + 2.0).abs() < 0.01);
    assert!((plot_bounds.max.x - 2.0).abs() < 0.01);
    assert!(plot_bounds.min.y.abs() < 0.01);
    assert!((plot_bounds.max.y - 4.0).abs() < 0.01);

    let area = state.object(area_id).expect("area object");
    assert!(area.style.fill.is_some());
    assert!(area.style.stroke.is_none());
    let area_bounds = state.bounds(area_id).expect("area bounds");
    assert!((area_bounds.max.y - 4.0).abs() < 0.01);

    let plane_bounds = state.bounds(plane_id).expect("plane bounds");
    assert!((plane_bounds.min.x + 2.0).abs() < 0.01);
    assert!((plane_bounds.max.x - 2.0).abs() < 0.01);
    assert!((plane_bounds.min.y + 1.0).abs() < 0.01);
    assert!((plane_bounds.max.y - 1.0).abs() < 0.01);
    Ok(())
}

#[test]
fn moving_camera_animates_center_and_zoom() -> Result<()> {
    let mut scene = MovingCameraScene::new(Config::new(320, 180));
    let _circle = scene.add(circle(0.5).fill(BLUE));
    let _unused = scene.add(line(Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0)));
    scene.play(camera_to(Vec2::new(2.0, 1.0), 4.0).secs(2.0));
    let start = scene.evaluate(0.0).camera();
    assert_eq!(start.center, Vec2::ZERO);
    assert!((start.frame_height - 8.0).abs() < 1e-6);
    let mid = scene.evaluate(1.0).camera();
    assert!((mid.center - Vec2::new(1.0, 0.5)).length() < 1e-5);
    assert!((mid.frame_height - 6.0).abs() < 1e-5);
    let end = scene.evaluate(2.0).camera();
    assert!((end.center - Vec2::new(2.0, 1.0)).length() < 1e-5);
    assert!((end.frame_height - 4.0).abs() < 1e-5);

    scene.play(pan_to(Vec2::new(-1.0, 3.0)).secs(1.0));
    scene.play(zoom_to(10.0).secs(1.0));
    let final_camera = scene.evaluate(4.0).camera();
    assert!((final_camera.center - Vec2::new(-1.0, 3.0)).length() < 1e-5);
    assert!((final_camera.frame_height - 10.0).abs() < 1e-5);
    Ok(())
}

#[test]
fn placed_axes_map_and_clip_plots_and_areas() {
    let axes = Axes::new((-4.0, 4.0), (0.0, 6.0)).place(Vec2::new(2.0, 1.0), Vec2::new(8.0, 4.0));
    assert!((axes.point(-4.0, 0.0) - Vec2::new(-2.0, -1.0)).length() < 1e-5);
    assert!((axes.point(0.0, 3.0) - Vec2::new(2.0, 1.0)).length() < 1e-5);
    assert!((axes.point(4.0, 6.0) - Vec2::new(6.0, 3.0)).length() < 1e-5);

    let mut scene = Scene::new(Config::new(320, 180));
    let line_id = scene.add(axes.plot(|_| 3.0, (-10.0, 10.0)));
    let area_id = scene.add(axes.area(|_| 100.0, (-10.0, 10.0)));
    let state = scene.evaluate(0.0);

    let line = state.bounds(line_id).expect("clipped plot bounds");
    assert!((line.min.x + 2.0).abs() < 0.02);
    assert!((line.max.x - 6.0).abs() < 0.02);
    assert!((line.min.y - 1.0).abs() < 0.02);
    assert!((line.max.y - 1.0).abs() < 0.02);

    let area = state.bounds(area_id).expect("clipped area bounds");
    assert!((area.min.x + 2.0).abs() < 0.02);
    assert!((area.max.x - 6.0).abs() < 0.02);
    assert!((area.min.y + 1.0).abs() < 0.02);
    assert!((area.max.y - 3.0).abs() < 0.02);
}
