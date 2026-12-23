use std::f32::consts::FRAC_PI_2;

use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::hd());
    let circle_id = scene.add(circle(1.0).fill(BLUE).translate(Vec2::new(-3.0, 0.0)));
    let square_id = scene.add(
        square(1.5)
            .fill(RED)
            .stroke(WHITE)
            .next_to(circle_id, RIGHT),
    );
    scene.play(all([create(circle_id).boxed(), fade_in(square_id).boxed()]));
    scene.play(rotate(circle_id, FRAC_PI_2).secs(1.0));
    scene.play(
        transform(
            circle_id,
            square(2.0).fill(GREEN).translate(Vec2::new(-3.0, 0.0)),
        )
        .secs(1.5),
    );
    scene.play(all([
        indicate(circle_id).boxed(),
        fade_out(square_id).boxed(),
    ]));
    scene.wait(0.5);
    scene.run()
}
