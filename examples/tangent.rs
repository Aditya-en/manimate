use manimate::prelude::*;

fn curve(x: f32) -> f32 {
    x * x
}

fn main() -> Result<()> {
    let mut scene = MovingCameraScene::new(Config::new(1280, 720));
    let axes = Axes::new((-4.0, 4.0), (-1.5, 5.0));
    scene.add(axes.shape());
    scene.add(area(&axes, curve, (-2.4, 2.4)));
    scene.add(plot(&axes, curve, (-2.6, 2.6)));

    let t = scene.tracker(-2.2);
    let tangent_axes = axes.clone();
    let tangent = scene.add(always_redraw(move |values| {
        let x = values.get(t);
        let y = curve(x);
        let slope = 2.0 * x;
        let half_width = 0.9;
        line(
            tangent_axes.point(x - half_width, y - slope * half_width),
            tangent_axes.point(x + half_width, y + slope * half_width),
        )
        .stroke(ORANGE)
        .stroke_width(0.08)
    }));
    let dot_axes = axes.clone();
    let _dot = scene.add(always_redraw(move |values| {
        let x = values.get(t);
        circle(0.1).fill(RED).translate(dot_axes.point(x, curve(x)))
    }));
    let _ = tangent;

    scene.play(set_value(t, 2.2).secs(3.0));
    scene.wait(0.4);
    scene.run()
}
