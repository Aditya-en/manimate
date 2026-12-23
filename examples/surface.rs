use glam::{Vec2, Vec3};
use manimate::prelude::*;

fn radius_surface(u: f32, v: f32) -> Vec3 {
    let r = (u * u + v * v).sqrt();
    Vec3::new(u, v, (r * 2.0).sin())
}

fn main() -> Result<()> {
    let mut scene = ThreeDScene::new(Config::new(1280, 720));
    let surface = scene
        .add_surface(Surface::new(radius_surface, (-3.0, 3.0), (-3.0, 3.0), (72, 72)).color(BLUE));
    scene.add_axes(Axes3D::new(2.2));
    scene.add(
        text("z = sin(2 sqrt(x^2 + y^2))")
            .fill(WHITE)
            .translate(Vec2::new(0.0, 3.15)),
    );
    scene.play(rotate3d(surface, Vec3::new(1.0, 0.35, 0.4), std::f32::consts::TAU).secs(4.0));
    scene.wait(0.4);
    scene.run()
}
