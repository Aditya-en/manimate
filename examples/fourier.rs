use std::f32::consts::PI;

use glam::Vec2;
use manimate::prelude::*;

const TERMS: usize = 12;
const ORIGIN: Vec2 = Vec2::new(-4.2, -0.5);
const SPEED: f32 = 1.6; // radians per second

fn weight(i: usize, n: f32) -> f32 {
    (n - i as f32).clamp(0.0, 1.0)
}

/// Term i as a rotating arrow: the odd harmonic m = 2i + 1.
fn arm(i: usize, phase: f32, n: f32) -> (f32, Vec2) {
    let m = (2 * i + 1) as f32;
    let radius = 4.0 / (PI * m) * weight(i, n);
    let (sin, cos) = (m * phase).sin_cos();
    (radius, Vec2::new(cos, sin) * radius)
}

fn joint(count: usize, phase: f32, n: f32) -> Vec2 {
    (0..count).fold(ORIGIN, |p, i| p + arm(i, phase, n).1)
}

fn wave(phase: f32, n: f32) -> f32 {
    (0..TERMS).map(|i| arm(i, phase, n).1.y).sum()
}

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1920, 1080));
    let t = scene.tracker(0.0);
    let n = scene.tracker(0.0);
    let axes = Axes::new((0.0, 4.0 * PI), (-2.0, 2.0))
        .place(Vec2::new(2.8, -0.5), Vec2::new(8.0, 4.0));

    let title = scene.add(
        text("Can circles draw a square?")
            .scale(0.8)
            .translate(Vec2::new(0.0, 3.3)),
    );
    let frame = scene.add(axes.shape());

    // The goal: a true square wave, drawn faintly
    let a = axes.clone();
    let target = scene.add(always_redraw(move |v| {
        let phase = v.get(t);
        plot(&a, |x| (phase - x).sin().signum(), (0.0, 4.0 * PI))
            .stroke(GRAY)
            .stroke_width(0.025)
            .opacity(0.45)
    }));

    for i in 0..TERMS {
        scene.add(always_redraw(move |v| {
            let (phase, n) = (v.get(t), v.get(n));
            circle(arm(i, phase, n).0.max(0.001))
                .fill(TRANSPARENT)
                .stroke(BLUE)
                .stroke_width(0.02)
                .opacity(0.55 * weight(i, n))
                .translate(joint(i, phase, n))
        }));
        scene.add(always_redraw(move |v| {
            let (phase, n) = (v.get(t), v.get(n));
            line(joint(i, phase, n), joint(i + 1, phase, n))
                .stroke(WHITE)
                .stroke_width(0.03)
                .opacity(weight(i, n))
        }));
    }

    let a = axes.clone();
    scene.add(always_redraw(move |v| {
        let (phase, n) = (v.get(t), v.get(n));
        line(joint(TERMS, phase, n), a.point(0.0, wave(phase, n)))
            .stroke(YELLOW)
            .stroke_width(0.02)
            .opacity(0.6 * n.min(1.0))
    }));

    let a = axes.clone();
    scene.add(always_redraw(move |v| {
        let (phase, n) = (v.get(t), v.get(n));
        plot(&a, |x| wave(phase - x, n), (0.0, phase.clamp(0.01, 4.0 * PI)))
            .stroke(ORANGE)
            .stroke_width(0.055)
            .opacity(n.min(1.0))
    }));

    scene.add(always_redraw(move |v| {
        let (phase, n) = (v.get(t), v.get(n));
        circle(0.08)
            .fill(YELLOW)
            .opacity(n.min(1.0))
            .translate(joint(TERMS, phase, n))
    }));

    let count = scene.add(always_redraw(move |v| {
        text(&format!("circles: {}", v.get(n).ceil() as usize))
            .fill(YELLOW)
            .scale(0.65)
            .translate(Vec2::new(-4.2, -3.4))
    }));
    let series = scene.add(
        math("4/pi (sin t + (sin 3t)/3 + (sin 5t)/5 + dots.c)")
            .scale(0.6)
            .translate(Vec2::new(2.8, 2.3)),
    );
    let gibbs = scene.add(
        text("The corners always overshoot: the Gibbs phenomenon")
            .fill(GREEN)
            .scale(0.5)
            .translate(Vec2::new(2.8, -3.4)),
    );

    scene.play(write(title).secs(1.2));
    scene.play(all([
        create(frame).secs(1.0).boxed(),
        fade_in(target).secs(1.0).boxed(),
        fade_in(count).secs(1.0).boxed(),
    ]));

    // Add circles in stages while time keeps running
    let mut phase = 0.0;
    for (terms, secs) in [(1.0, 5.0), (2.0, 4.0), (3.0, 4.0), (6.0, 5.0), (12.0, 6.0)] {
        phase += SPEED * secs;
        scene.play(all([
            set_value(t, phase).secs(secs).ease(linear).boxed(),
            set_value(n, terms).secs(1.5).boxed(),
        ]));
    }

    phase += SPEED * 6.0;
    scene.play(all([
        set_value(t, phase).secs(6.0).ease(linear).boxed(),
        write(series).secs(2.0).boxed(),
        fade_in(gibbs).secs(2.0).boxed(),
    ]));

    scene.run()
}
