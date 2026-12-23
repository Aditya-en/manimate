use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let title = scene.add(text("Euler's identity").translate(Vec2::new(0.0, 2.4)));
    let equation = scene.add(math("e^(i pi) + 1 = 0"));
    let code_block =
        scene.add(code("let answer = e^(i pi) + 1;", "rust").translate(Vec2::new(0.0, -2.5)));
    scene.play(write(title).secs(0.6));
    scene.play(write(equation).secs(1.2));
    scene.play(transform_matching_tex(equation, math("e^(i pi) = -1")).secs(1.4));
    scene.play(write(code_block).secs(0.8));
    scene.wait(0.5);
    scene.run()
}
