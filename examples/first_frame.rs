use std::time::Instant;

use manimate::prelude::*;

fn build_scene() -> Result<Scene> {
    let mut scene = Scene::new(Config::hd());
    let equation = scene.add(math("e^(i pi) + 1 = 0").fill(WHITE));
    scene.play(write(equation));
    scene.wait(0.5);
    Ok(scene)
}

fn main() -> Result<()> {
    let start = Instant::now();
    let scene = build_scene()?;
    let scene_build = start.elapsed();
    let first = scene.render_to_png_with_stats("out/first_frame.png")?;
    let total = start.elapsed();
    println!(
        "scene build (warm text cache): {:.3} ms",
        scene_build.as_secs_f64() * 1000.0
    );
    println!("{}", first.summary());
    println!(
        "first frame end-to-end: {:.3} ms",
        total.as_secs_f64() * 1000.0
    );
    Ok(())
}
