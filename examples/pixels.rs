use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::hd());
    scene.add(
        circle(1.5)
            .fill(BLUE)
            .stroke(WHITE)
            .stroke_width(0.08)
            .translate(glam::Vec2::new(-2.5, 0.0)),
    );
    scene.add(
        square(3.0)
            .fill(RED)
            .stroke(YELLOW)
            .stroke_width(0.08)
            .translate(glam::Vec2::new(2.5, 0.0)),
    );
    scene.render_to_png("out/pixels.png")?;
    scene.render_to_mp4("out/pixels.mp4", 1.0)?;
    Ok(())
}
