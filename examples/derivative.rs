use glam::Vec2;
use manimate::prelude::*;

fn curve(x: f32) -> f32 {
    x * x
}

fn secant_slope(h: f32) -> f32 {
    (curve(1.0 + h) - curve(1.0)) / h.max(1e-6)
}

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let axes =
        Axes::new((-1.0, 2.5), (-1.0, 5.5)).place(Vec2::new(-2.85, 0.25), Vec2::new(3.5, 6.5));
    let panel_x = 3.0;

    scene.add(axes.shape());
    scene.add(
        plot(&axes, curve, (-0.95, 2.25))
            .stroke(BLUE)
            .stroke_width(0.09),
    );

    let h = scene.tracker(1.2);

    let leg_axes = axes.clone();
    scene.add(always_redraw(move |values| {
        let h = values.get(h).max(1e-4);
        line(
            leg_axes.point(1.0, curve(1.0)),
            leg_axes.point(1.0 + h, curve(1.0)),
        )
        .stroke(GREEN)
        .stroke_width(0.045)
    }));

    let leg_axes = axes.clone();
    scene.add(always_redraw(move |values| {
        let h = values.get(h).max(1e-4);
        let x = 1.0 + h;
        line(leg_axes.point(x, curve(1.0)), leg_axes.point(x, curve(x)))
            .stroke(GREEN)
            .stroke_width(0.045)
    }));

    let secant_axes = axes.clone();
    scene.add(always_redraw(move |values| {
        let slope = secant_slope(values.get(h));
        let x0 = 0.45;
        let x1 = 1.85;
        let y0 = curve(1.0) + slope * (x0 - 1.0);
        let y1 = curve(1.0) + slope * (x1 - 1.0);
        line(secant_axes.point(x0, y0), secant_axes.point(x1, y1))
            .stroke(ORANGE)
            .stroke_width(0.075)
    }));

    let dot_axes = axes.clone();
    scene.add(always_redraw(move |_| {
        circle(0.11)
            .fill(RED)
            .translate(dot_axes.point(1.0, curve(1.0)))
    }));

    let dot_axes = axes.clone();
    scene.add(always_redraw(move |values| {
        let x = 1.0 + values.get(h).max(1e-4);
        circle(0.11)
            .fill(ORANGE)
            .translate(dot_axes.point(x, curve(x)))
    }));

    scene.add(
        text("The derivative")
            .fill(WHITE)
            .scale(0.75)
            .translate(Vec2::new(panel_x, 3.25)),
    );
    scene.add(
        math("f(x) = x^2")
            .fill(WHITE)
            .scale(0.6)
            .translate(Vec2::new(panel_x, 2.5)),
    );
    scene.add(
        math("m = ((1 + h)^2 - 1) / h")
            .fill(GRAY)
            .scale(0.55)
            .translate(Vec2::new(panel_x, 1.45)),
    );

    scene.add(always_redraw(move |values| {
        let h = values.get(h);
        text(&format!("h = {h:.3}"))
            .fill(YELLOW)
            .scale(0.8)
            .translate(Vec2::new(panel_x, 0.25))
    }));
    scene.add(always_redraw(move |values| {
        let slope = secant_slope(values.get(h));
        text(&format!("slope = {slope:.3}"))
            .fill(ORANGE)
            .scale(0.8)
            .translate(Vec2::new(panel_x, -0.65))
    }));

    let limit = scene.add(
        math("lim_(h -> 0) ((1 + h)^2 - 1) / h = 2")
            .fill(GREEN)
            .scale(0.55)
            .translate(Vec2::new(panel_x, -1.95)),
    );
    let result = scene.add(
        math("f'(1) = 2")
            .fill(GREEN)
            .scale(0.65)
            .translate(Vec2::new(panel_x, -3.1)),
    );

    scene.wait(4.0);
    scene.play(set_value(h, 0.6).secs(6.0));
    scene.wait(3.0);
    scene.play(set_value(h, 0.1).secs(7.0));
    scene.wait(3.0);
    scene.play(set_value(h, 0.001).secs(9.0));
    scene.wait(4.0);
    scene.play(fade_in(limit).secs(2.0));
    scene.wait(2.0);
    scene.play(fade_in(result).secs(2.0));
    scene.wait(8.0);
    scene.run()
}
