# Using manimate

`manimate` is a Rust library for programmatic, timeline-based math animations. Scenes are
evaluated purely at a time, tessellated into GPU meshes, and rendered offscreen to PNG frames
or H.264 MP4 video (via `ffmpeg`), with an optional interactive `winit` preview.

Add it to a project with the features you need:

```toml
[dependencies]
manimate = { path = "/mnt/data/manimate", features = ["text"] }
glam = "0.34"
```

Features:

| Feature | What it enables |
| --- | --- |
| *(default)* | 2D shapes, animations, graphs, PNG/MP4 output |
| `text` | `text`, `math`, `code`, `write`, `transform_matching_tex` (Typst typesetting) |
| `three` | `ThreeDScene`, `Surface`, `Mesh3D`, `Axes3D`, `Camera3D`, `rotate3d` |
| `preview` | `--preview` interactive window powered by `winit` |

The most common import is `use manimate::prelude::*;` plus `glam::{Vec2, Vec3, Affine2}`
for point and transform values accepted by the public API.

## Quick start

```rust
use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let ball = scene.add(circle(1.0).fill(BLUE).translate(Vec2::new(-2.0, 0.0)));
    let box_id = scene.add(square(1.5).fill(RED).next_to(ball, RIGHT));

    scene.play(create(ball).secs(1.0));
    scene.play(
        transform(
            ball,
            circle(1.0).fill(GREEN).translate(Vec2::new(2.0, 0.0)),
        )
        .secs(1.0),
    );
    scene.play(indicate(box_id).secs(0.5));
    scene.wait(0.5);

    // CLI: --png out/frame.png --mp4 out/anim.mp4 --preview --stats
    scene.run()
}
```

`Scene::add` stores a shape and returns a typed `Id<T>` (convertible to `AnyId`); animations
take those handles. `Scene::play` appends an animation to a pure timeline, and `Scene::wait`
inserts a timed pause. `Scene::evaluate(time)` returns a `SceneState` without touching the GPU.

## Shapes, styles and layout

Primitives: `circle(radius)`, `square(side)`, `line(start, end)`, `arrow(start, end)`,
`polygon(&points)`, `arc(center, radius, start_angle, sweep_angle)`.

Every `Shape<T>` supports `.fill(color)`, `.stroke(color)`, `.no_stroke()`,
`.stroke_width(width)`, `.opacity(alpha)`, `.z_index(n)`, `.scale(factor)` (uniform about the
origin), `.translate(Vec2)`, `.transform(Affine2)`, `.next_to(target, direction)` and
`.align_to(target, direction)`.
Root colors are `BLUE`, `RED`, `GREEN`, `YELLOW`, `ORANGE`, `PURPLE`, `WHITE`, `BLACK`,
`GRAY`, `TRANSPARENT`; custom colors use `Color::rgb`, `Color::rgba`, or
`Color::from_rgba8`. Directions are `UP`, `DOWN`, `LEFT`, `RIGHT`.

```rust
use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let a = scene.add(
        circle(0.8)
            .fill(BLUE)
            .stroke(WHITE)
            .stroke_width(0.05)
            .translate(Vec2::new(-3.0, 0.0)),
    );
    let b = scene.add(square(1.0).fill(RED).next_to(a, RIGHT));
    let c = scene.add(
        polygon(&[
            Vec2::new(-4.0, 1.0),
            Vec2::new(-3.0, 2.5),
            Vec2::new(-2.0, 1.0),
        ])
        .fill(GREEN)
        .align_to(a, UP),
    );
    let anchor = scene.add(circle(0.1).fill(WHITE).translate(Vec2::new(0.0, 3.0)));
    let group = scene.group([a.into(), b.into(), c.into()]);
    scene.arrange(group, RIGHT);
    scene.next_to(group, anchor, DOWN);
    scene.align_to(group, anchor, UP);

    let state = scene.evaluate(0.0);
    if let Some(bounds) = state.bounds(group) {
        let _center = bounds.center();
        let _size = (bounds.width(), bounds.height());
    }
    scene.wait(0.1);
    scene.run()
}
```

`scene.next_to(moving, target, dir)`, `scene.align_to(moving, target, dir)`, and
`scene.arrange(group, dir)` reposition already-added objects. `Shape::next_to` and
`Shape::align_to` are resolved when the shape is added. `Bounds` exposes `min`, `max`,
`width()`, `height()`, and `center()`.

## Animations and easing

Built-in animations: `create`, `write`, `fade_in`, `fade_out`, `transform`,
`transform_matching_tex`, `rotate` (with `.about(point)`), `indicate` (with `.scale(factor)`),
`camera_to`, `pan_to`, `zoom_to`, and `set_value` for trackers. Every animation implements
the `Animation` trait (`duration`, `apply`, `.secs(duration)`, `.ease(easing)`, `.boxed()`).
Easing functions are `linear`, `smooth`, `ease_in`, `ease_out`, and `ease_in_out`.

Composition helpers: `all([...])` runs animations in parallel, `seq([...])` sequentially, and
`stagger([...], delay)` with a fixed delay between starts. An object whose first animation is
`create`, `write`, or `fade_in` is hidden until that animation starts; objects without an intro
animation are visible immediately. `fade_in` needs no manual initial opacity.

```rust
use std::f32::consts::FRAC_PI_2;

use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let a = scene.add(circle(1.0).fill(BLUE).translate(Vec2::new(-2.0, 0.0)));
    let b = scene.add(square(1.2).fill(RED).translate(Vec2::new(2.0, 0.0)));

    scene.play(all([
        create(a).ease(ease_out).boxed(),
        fade_in(b).secs(1.5).boxed(),
    ]));
    scene.play(
        seq([
            rotate(a, FRAC_PI_2).about(Vec2::new(-2.0, 0.0)).boxed(),
            indicate(b).boxed(),
        ])
        .secs(2.0),
    );
    scene.play(stagger(
        [indicate(a).scale(1.15).boxed(), fade_out(b).boxed()],
        0.25,
    ));
    scene.wait(0.5);
    scene.run()
}
```

## Text, math and code (`text` feature)

`text(&str)`, `math(typst_math)` and `code(source, language)` typeset with Typst and return
`Shape<Text>`, `Shape<Math>` and `Shape<Code>` with per-glyph vector outlines. Plain text
uses 48 pt type; math is centered Typst math; code uses 32 pt syntax highlighting. Use
`.scale(factor)` to resize labels, and `.fill(color)` to recolor glyphs. Compiled Typst layouts
are kept in a small bounded LRU cache, so changing numeric readouts does not grow memory
without limit.

```rust
use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let title = scene.add(text("Euler's identity").translate(Vec2::new(0.0, 2.4)));
    let equation = scene.add(math("e^(i pi) + 1 = 0"));
    let snippet = scene.add(code("let x = 1;", "rust").translate(Vec2::new(0.0, -2.4)));

    scene.play(write(title).secs(0.8));
    scene.play(write(equation).secs(1.2));
    scene.play(transform_matching_tex(equation, math("e^(i pi) = -1")).secs(1.2));
    scene.play(write(snippet).secs(0.8));
    scene.wait(0.5);
    scene.run()
}
```

`write` reveals text glyph by glyph and shapes like `create`; `transform_matching_tex`
matches glyphs by outline shape and morphs the remaining glyphs in or out.

## Trackers and always_redraw

A `ValueTracker` is a scene-owned scalar slot. `set_value(tracker, target)` animates it
linearly from its current value to `target` (default 1 second). `always_redraw(callback)`
rebuilds an object from tracker values on every `SceneState` evaluation; the callback returns
any `Shape<T>` and must be `Send + Sync + 'static`. Timeline animations such as `fade_in`,
`rotate`, or `create` apply on top of the redrawn result instead of being overwritten.

```rust
use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let t = scene.tracker(-2.0);

    let dot = scene.add(always_redraw(move |values| {
        let x = values.get(t);
        circle(0.16).fill(RED).translate(Vec2::new(x, (x * x - 4.0) * 0.25))
    }));

    scene.play(set_value(t, 2.0).secs(3.0));
    scene.wait(0.4);
    let state = scene.evaluate(1.0);
    let _value = state.tracker(t);
    let _center = state.bounds(dot).map(|bounds| bounds.center());
    let _ = scene.duration();
    scene.run()
}
```

## Graphs

`Axes::new(x_range, y_range)` maps data coordinates to world coordinates. By default the data
rectangle is also the world rectangle; `.place(center, size)` moves and resizes that rectangle
in world space independently of the data ranges. `axes.point(x, y)` converts data to world,
`axes.shape()` draws axis lines and ticks, `axes.plot(f, range)` and `plot(&axes, f, range)`
sample `f` into `Shape<Plot>`, and `axes.area(f, range)` / `area(&axes, f, range)` fill the
area to the x-axis as `Shape<Area>`. Plots and areas are clipped to the axes rectangle. With
the `text` feature, `axes.tick_labels()` returns numeric `Shape<Text>` labels for the visible
axes. `NumberPlane::new(x_range, y_range).step(spacing).shape()` draws a square grid. `Axes`
also exposes `x_range()`, `y_range()`, `point`, `plot`, and `area`.

```rust
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let axes = Axes::new((-4.0, 4.0), (-1.0, 5.0)).place(glam::Vec2::ZERO, glam::Vec2::new(6.0, 4.5));
    scene.add(NumberPlane::new((-4.0, 4.0), (-1.0, 5.0)).step(0.5).shape());
    scene.add(axes.shape());
    for label in axes.tick_labels() {
        scene.add(label);
    }
    scene.add(area(&axes, |x| x * x, (-1.0, 1.0)));
    scene.add(plot(&axes, |x| x * x, (-2.2, 2.2)).stroke(BLUE));
    scene.add(circle(0.1).fill(RED).translate(axes.point(1.0, 1.0)));
    scene.wait(0.1);
    scene.run()
}
```

## Configuration and 2D camera

`Config::new(width, height)` creates a 60 fps configuration with `frame_height = 8.0` and a
black background; `Config::hd()` is 1920x1080. Its public fields are `width`, `height`,
`frame_height`, `fps`, and `background`; `frame_width()` returns the world-space width implied
by the aspect ratio. `MovingCameraScene` is a type alias for `Scene`; the `Camera` in a
`SceneState` has `center` and `frame_height`.

```rust
use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut config = Config::new(1280, 720);
    config.frame_height = 8.0;
    config.fps = 60;
    config.background = Color::rgb(0.02, 0.02, 0.05);

    let mut scene = MovingCameraScene::new(config);
    scene.add(circle(0.6).fill(BLUE));
    scene.play(pan_to(Vec2::new(1.0, 0.0)).secs(1.0));
    scene.play(zoom_to(5.0).secs(1.0));
    scene.play(camera_to(Vec2::new(0.0, 0.5), 6.0).secs(1.0));

    let camera: Camera = scene.evaluate(2.5).camera();
    let _ = (camera.center, camera.frame_height);
    scene.wait(0.1);
    scene.run()
}
```

## Rendering, output and statistics

`Scene::run()` parses CLI flags and renders the scene:

| Flag | Effect |
| --- | --- |
| `--png <PATH>` | Render the final frame to PNG |
| `--mp4 <PATH>` | Render the animation to H.264 MP4 using the timeline duration (or 1 s if static) |
| `--preview` | Open the interactive preview (`preview` feature) |
| `--stats` | Print evaluate/tessellate/GPU-readback/encoding timings |

Without `--png`, `--mp4`, or `--preview`, `run()` writes an MP4 named after the executable
(such as `pixels.mp4`). Programmatic output: `Scene::render_frame()`,
`Scene::render_frame_at(time)`, `Scene::render_to_png(path)`,
`Scene::render_to_png_with_stats(path)`, `Scene::render_to_mp4(path, duration)`, and
`Scene::render_to_mp4_with_stats(path, duration)`. `Renderer::new(config)` builds a reusable
offscreen renderer with `render(&scene)`, `render_at(&scene, time)`, and
`render_at_with_stats(&scene, time)`. `Frame` exposes `width`, `height`, `rgba`, and
`pixel(x, y)`. `RenderStats` exposes `frames`, `evaluate_ms`, `tessellate_ms`,
`gpu_readback_ms`, `encode_ms`, `wall_ms`, and `summary()`.

```rust
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(640, 360));
    let ball = scene.add(circle(1.0).fill(BLUE).translate(glam::Vec2::new(-1.0, 0.0)));
    scene.play(create(ball).secs(0.5));
    scene.wait(0.5);

    let renderer = Renderer::new(scene.config())?;
    let (frame, stats) = renderer.render_at_with_stats(&scene, 0.25)?;
    let _pixel = frame.pixel(0, 0);
    println!("{}", stats.summary());

    let stats = scene.render_to_png_with_stats("out/circle.png")?;
    println!("{}", stats.summary());
    scene.render_to_mp4("out/circle.mp4", scene.duration())?;
    Ok(())
}
```

## Interactive preview (`preview` feature)

Compile with `--features preview` and pass `--preview` to `Scene::run` (add `--stats` to print
first-frame latency and playback fps):

```rust
use glam::Vec2;
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = Scene::new(Config::new(1280, 720));
    let ball = scene.add(circle(0.8).fill(BLUE).translate(Vec2::new(-2.0, 0.0)));
    scene.play(
        transform(ball, circle(0.8).fill(BLUE).translate(Vec2::new(2.0, 0.0))).secs(2.0),
    );
    scene.wait(0.5);
    scene.run() // cargo run --features preview -- --preview --stats
}
```

Controls: `Space` play/pause, `Left`/`Right` step one frame, `,`/`.` scrub by 0.25 s,
`Home`/`End` jump to start/end, `R` restart, `Escape` close.

## 3D scenes (`three` feature)

`ThreeDScene` wraps a `Scene` plus a perspective 3D layer drawn under the 2D overlay. Add
meshes with `add_mesh(Mesh3D)`, surfaces with `add_surface(Surface)`, axes with
`add_axes(Axes3D)`, and 2D overlay shapes with `add(shape)`. `Surface::new(f, u_range,
v_range, resolution)` samples `f(u, v) -> Vec3` with smooth normals and `.color(...)`.
`Mesh3D` has public `vertices`, `normals`, `indices`, `color`, and `vertex_colors`, plus
`new(vertices, indices, color)`, `with_normals(...)`, and `.color(...)`. `Camera3D::new(
position, target)` has public `position`, `target`, `up`, and `fov_y`; `set_camera` installs
it. `rotate3d(object, axis, angle)` rotates a mesh around its local bounds center.

```rust
use glam::{Vec2, Vec3};
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut scene = ThreeDScene::new(Config::new(1280, 720));
    let surface = scene.add_surface(
        Surface::new(
            |u, v| Vec3::new(u, v, (u * u + v * v).sin()),
            (-2.0, 2.0),
            (-2.0, 2.0),
            (48, 48),
        )
        .color(BLUE),
    );
    let _axes = scene.add_axes(Axes3D::new(2.0));
    let _triangle = scene.add_mesh(Mesh3D::new(
        vec![
            Vec3::new(-0.5, -0.5, 0.0),
            Vec3::new(0.5, -0.5, 0.0),
            Vec3::new(0.0, 0.5, 0.0),
        ],
        vec![0, 1, 2],
        RED,
    ));
    scene.set_camera(Camera3D::new(
        Vec3::new(0.0, -8.0, 5.0),
        Vec3::ZERO,
    ));
    scene.add(circle(0.4).fill(WHITE).translate(Vec2::new(4.5, 3.0)));

    scene.play(rotate3d(surface, Vec3::new(1.0, 0.35, 0.4), std::f32::consts::TAU).secs(3.0));
    scene.wait(0.4);
    scene.run()
}
```

## Public API summary

- Scene: `Scene`, `MovingCameraScene`, `Config`, `Camera`, `SceneState`, `ObjectState`, `Id<T>`,
  `AnyId`, `Bounds`, `Result`, `Error`.
- Objects: `Shape<T>`, `Style`, `Color`, markers `Circle`, `Square`, `Line`, `Arrow`, `Polygon`,
  `Arc`, `Group`, `Text`, `Math`, `Code`, `Plot`, `Area`, `Redraw`; constructors `circle`,
  `square`, `line`, `arrow`, `polygon`, `arc`, `text`, `math`, `code`.
- Animations: `Animation`, `Timed`, `Eased`, `All`, `Seq`, `Stagger`, `Create`, `Write`,
  `FadeIn`, `FadeOut`, `Transform`, `TransformMatchingTex`, `Rotate`, `Indicate`, `SetValue`,
  `CameraAnimation`, `ValueTracker`, `TrackerValues`; functions `create`, `write`, `fade_in`,
  `fade_out`, `transform`, `transform_matching_tex`, `rotate`, `indicate`, `set_value`,
  `always_redraw`, `all`, `seq`, `stagger`, `camera_to`, `pan_to`, `zoom_to`, `linear`,
  `smooth`, `ease_in`, `ease_out`, `ease_in_out`.
- Graphs: `Axes`, `NumberPlane`, `plot`, `area`.
- Rendering: `Renderer`, `Frame`, `RenderStats`.
- 3D: `ThreeDScene`, `Surface`, `Mesh3D`, `Axes3D`, `Camera3D`, `Object3D`, `Rotate3D`,
  `rotate3d`.

For runnable scenes, see `examples/` (`pixels`, `motion`, `text`, `tangent`, `surface`,
`derivative`, `bench`, `first_frame`).
