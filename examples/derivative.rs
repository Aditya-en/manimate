use glam::Vec2;
use manimate::prelude::*;

const PANEL_X: f32 = 3.2;

fn slope(h: f32) -> f32 {
    ((1.0 + h) * (1.0 + h) - 1.0) / h
}

fn label(content: &str, color: Color, scale: f32, y: f32) -> Shape<Text> {
    text(content)
        .fill(color)
        .scale(scale)
        .translate(Vec2::new(PANEL_X, y))
}

fn formula(source: &str, color: Color, y: f32) -> Shape<Math> {
    math(source)
        .fill(color)
        .scale(0.6)
        .translate(Vec2::new(PANEL_X, y))
}

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1920, 1080));
    let axes = Axes::new((-1.0, 2.5), (-1.0, 5.5))
        .place(Vec2::new(-3.3, -0.1), Vec2::new(5.0, 6.6));
    let h = scene.tracker(1.2);

    let title = scene.add(label("What is a derivative?", WHITE, 0.75, 3.3));
    let frame = scene.add(axes.shape());
    let graph = scene.add(
        plot(&axes, |x| x * x, (-0.95, 2.34))
            .stroke(BLUE)
            .stroke_width(0.05),
    );
    let function = scene.add(formula("f(x) = x^2", BLUE, 2.4));

    let a = axes.clone();
    let point = scene.add(always_redraw(move |_| {
        circle(0.11).fill(RED).translate(a.point(1.0, 1.0))
    }));

    let a = axes.clone();
    let moving = scene.add(always_redraw(move |v| {
        let x = 1.0 + v.get(h);
        circle(0.11).fill(ORANGE).translate(a.point(x, x * x))
    }));

    let a = axes.clone();
    let secant = scene.add(always_redraw(move |v| {
        let m = slope(v.get(h));
        line(
            a.point(0.4, 1.0 - 0.6 * m),
            a.point(2.35, 1.0 + 1.35 * m),
        )
        .stroke(ORANGE)
        .stroke_width(0.02)
    }));

    let a = axes.clone();
    let run = scene.add(always_redraw(move |v| {
        line(a.point(1.0, 1.0), a.point(1.0 + v.get(h), 1.0))
            .stroke(GREEN)
            .stroke_width(0.02)
    }));

    let a = axes.clone();
    let rise = scene.add(always_redraw(move |v| {
        let x = 1.0 + v.get(h);
        line(a.point(x, 1.0), a.point(x, x * x))
            .stroke(GREEN)
            .stroke_width(0.02)
    }));

    let h_value = scene.add(always_redraw(move |v| {
        label(&format!("h = {:.3}", v.get(h)), YELLOW, 0.65, 0.4)
    }));
    let m_value = scene.add(always_redraw(move |v| {
        label(&format!("slope = {:.3}", slope(v.get(h))), ORANGE, 0.65, -0.3)
    }));

    let ask = scene.add(label("How steep is it at x = 1?", GRAY, 0.55, 1.4));
    let pick = scene.add(label("Take a second point, h away", GRAY, 0.55, 1.4));
    let slide = scene.add(label("Now slide it closer", GRAY, 0.55, 1.4));
    let why = scene.add(label("Why does it reach 2?", GRAY, 0.55, 1.4));

    let algebra = scene.add(formula("m = ((1 + h)^2 - 1) / h", WHITE, -1.6));
    let answer = scene.add(formula("f'(1) = lim_(h -> 0) (2 + h) = 2", GREEN, -3.0));

    // Set up the question
    scene.play(write(title).secs(1.0));
    scene.play(all([
        create(frame).secs(1.2).boxed(),
        create(graph).secs(1.8).boxed(),
        write(function).secs(1.2).boxed(),
    ]));
    scene.play(all([
        fade_in(ask).secs(0.6).boxed(),
        fade_in(point).secs(0.6).boxed(),
    ]));
    scene.play(indicate(point).scale(1.8).secs(0.9));

    // Build the secant
    scene.play(seq([
        fade_out(ask).secs(0.3).boxed(),
        fade_in(pick).secs(0.4).boxed(),
    ]));
    scene.play(fade_in(moving).secs(0.5));
    scene.play(fade_in(secant).secs(0.8));
    scene.play(all([
        fade_in(run).secs(0.6).boxed(),
        fade_in(rise).secs(0.6).boxed(),
        fade_in(h_value).secs(0.6).boxed(),
        fade_in(m_value).secs(0.6).boxed(),
    ]));
    scene.play(write(algebra).secs(1.2));
    scene.wait(1.0);

    // One continuous sweep
    scene.play(seq([
        fade_out(pick).secs(0.3).boxed(),
        fade_in(slide).secs(0.4).boxed(),
    ]));
    scene.play(set_value(h, 0.001).secs(8.0).ease(smooth));
    scene.wait(1.0);

    // Explain the limit
    scene.play(seq([
        fade_out(slide).secs(0.3).boxed(),
        fade_in(why).secs(0.4).boxed(),
    ]));
    scene.play(
        transform_matching_tex(algebra, formula("m = (2h + h^2) / h", WHITE, -1.6)).secs(1.2),
    );
    scene.wait(0.8);
    scene.play(transform_matching_tex(algebra, formula("m = 2 + h", WHITE, -1.6)).secs(1.2));
    scene.wait(0.8);
    scene.play(write(answer).secs(1.8));
    scene.play(indicate(answer).secs(1.0));
    scene.wait(2.0);

    scene.run()
}
