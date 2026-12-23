use std::time::Instant;

use glam::{Affine2, Vec2};
use manimate::prelude::*;

fn build_scene() -> Scene {
    let mut scene = Scene::new(Config::hd());
    let mut animations: Vec<Box<dyn Animation>> = Vec::new();
    for row in 0..20 {
        for col in 0..25 {
            let x = -6.4 + col as f32 * 0.5333;
            let y = -3.6 + row as f32 * 0.3789;
            let angle = (row * 25 + col) as f32 * 0.25;
            let color = [BLUE, RED, GREEN, YELLOW, ORANGE, PURPLE, WHITE, GRAY]
                [((row * 25 + col) % 8) as usize];
            let placement = Affine2::from_translation(Vec2::new(x, y)) * Affine2::from_angle(angle);
            let animation: Box<dyn Animation> = if (row + col) % 2 == 0 {
                let radius = 0.11 + ((row * 3 + col) % 5) as f32 * 0.012;
                let id = scene.add(
                    circle(radius)
                        .fill(color)
                        .stroke(WHITE)
                        .stroke_width(0.02)
                        .transform(placement),
                );
                Box::new(rotate(id, std::f32::consts::TAU).secs(2.0))
            } else {
                let side = 0.2 + ((row * 2 + col) % 4) as f32 * 0.02;
                let id = scene.add(square(side).fill(color).no_stroke().transform(placement));
                Box::new(rotate(id, std::f32::consts::TAU).secs(2.0))
            };
            animations.push(animation);
        }
    }
    scene.play(all(animations));
    scene
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let scene = build_scene();
    if args.iter().any(|arg| arg == "--preview") {
        return scene.run();
    }
    let seconds: f32 = args
        .windows(2)
        .find(|pair| pair[0] == "--seconds")
        .and_then(|pair| pair[1].parse().ok())
        .unwrap_or(5.0);
    let start = Instant::now();
    if args.iter().any(|arg| arg == "--pipeline") {
        let renderer = Renderer::new(scene.config())?;
        let frame_count = (seconds * scene.config().fps as f32).round().max(1.0) as usize;
        let mut stats = RenderStats::default();
        for index in 0..frame_count {
            let time = index as f32 / scene.config().fps as f32;
            let (_, frame_stats) = renderer.render_at_with_stats(&scene, time)?;
            stats.frames += 1;
            stats.evaluate_ms += frame_stats.evaluate_ms;
            stats.tessellate_ms += frame_stats.tessellate_ms;
            stats.gpu_readback_ms += frame_stats.gpu_readback_ms;
        }
        let elapsed = start.elapsed().as_secs_f32();
        stats.wall_ms = elapsed as f64 * 1000.0;
        println!("bench scene pipeline: 500 objects, {} frames", stats.frames);
        println!("{}", stats.summary());
        println!(
            "elapsed: {:.3} s, {:.1} fps, {:.2}x realtime",
            elapsed,
            stats.frames as f32 / elapsed,
            seconds / elapsed
        );
        return Ok(());
    }
    let stats = scene.render_to_mp4_with_stats("out/bench.mp4", seconds)?;
    let elapsed = start.elapsed().as_secs_f32();
    println!("bench scene: 500 objects, {} frames", stats.frames);
    println!("{}", stats.summary());
    println!(
        "elapsed: {:.3} s, {:.1} fps, {:.2}x realtime",
        elapsed,
        stats.frames as f32 / elapsed,
        seconds / elapsed
    );
    Ok(())
}
