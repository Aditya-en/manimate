# manimate

A Rust library for programmatic, timeline-based math animations.

`manimate` evaluates every frame as a pure function of time, tessellates vector shapes into GPU
meshes with `wgpu` and `lyon`, and renders crisp PNG frames or H.264 MP4 video via `ffmpeg`.
It typesets text, math, and code with Typst, supports morphing and value-tracker redraw
closures, and includes 2D graphs, a moving camera, basic 3D scenes, and an interactive preview.

## Demo

### What is a derivative?

<video controls loop muted playsinline src="https://github.com/user-attachments/assets/8182ded8-6c21-4694-aecf-86773abb341b"></video>

![Derivative explainer preview](assets/derivative.png)

[Watch the derivative explainer (MP4)](assets/derivative.mp4) · [Example source](examples/derivative.rs)

The scene shows a secant line through `x = 1` and `x = 1 + h`, sweeps `h` toward zero while
displaying the live height and slope, and derives `f'(1) = 2` through a limit.

### Can circles draw a square?

<video controls loop muted playsinline src="https://github.com/user-attachments/assets/ba2c9dd0-bfb4-4cf2-858f-300865b8ca3f"></video>

![Fourier series preview](assets/fourier.png)

[Watch the Fourier series explainer (MP4)](assets/fourier.mp4) · [Example source](examples/fourier.rs)

Rotating epicycles build up the Fourier series for a square wave, showing how the partial sums
overshoot at the discontinuities (the Gibbs phenomenon).

## Features

- **Pure timeline:** scenes are evaluated by `scene.evaluate(time)`; rendering, seeking, and
  parallel frame preparation all see the same deterministic state.
- **Vector shapes:** circles, squares, lines, arrows, polygons, arcs, groups, layout helpers,
  fills, strokes, opacity, z-ordering, scaling, and affine transforms.
- **Animation:** create, write, fade, morph, glyph-matching text transforms, rotate, indicate,
  composition (`all`, `seq`, `stagger`), easing, animatable camera, and value trackers with
  `always_redraw` closures.
- **Text and math (`text` feature):** Typst-backed `text`, `math`, and `code` with per-glyph
  outlines, glyph morphing, and a bounded LRU layout cache.
- **Graphs:** placed and resized `Axes` independent of data ranges, clipped `plot` and `area`
  helpers, numeric tick labels, and `NumberPlane` grids.
- **3D (`three` feature):** shaded parametric surfaces, meshes, lights, a perspective camera,
  3D axes, and 2D overlays drawn on top.
- **Fast rendering:** offscreen 4x MSAA GPU rendering, cached tessellation, parallel frame
  evaluation/tessellation, and MP4 encoding through an `ffmpeg` subprocess.
- **Output:** CLI-friendly PNG/MP4 rendering with timing statistics, plus an optional `winit`
  preview with play, pause, frame stepping, and scrubbing.

## Requirements

- Rust with edition 2024 support
- A GPU adapter supported by `wgpu`
- `ffmpeg` on `PATH` for MP4 output (PNG output does not require it)
- Optional: system libraries required by `winit` when building with the `preview` feature

## Installation

`manimate` is not yet published on crates.io. Clone the repository and add it as a path or Git
dependency:

```toml
[dependencies]
manimate = { path = "../manimate", features = ["text"] }
glam = "0.34"
```

### Feature flags

| Feature | Description |
| --- | --- |
| *(default)* | 2D shapes, animations, graphs, camera, PNG/MP4 output |
| `text` | Typst `text`, `math`, `code`, `write`, `transform_matching_tex`, and axes tick labels |
| `three` | `ThreeDScene`, `Surface`, `Mesh3D`, `Axes3D`, `Camera3D`, `rotate3d` |
| `preview` | Interactive `--preview` window powered by `winit` |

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

    scene.run()
}
```

`Scene::add` stores a shape and returns a typed handle (`Id<T>`). `Scene::play` appends
animations to a pure timeline, and `Scene::wait` inserts a pause. Calling `Scene::run()` parses
CLI flags and renders the scene:

| Flag | Effect |
| --- | --- |
| `--png <PATH>` | Render the final frame to a PNG |
| `--mp4 <PATH>` | Render the timeline to an H.264 MP4 |
| `--preview` | Open the interactive preview (`preview` feature) |
| `--stats` | Print evaluate, tessellate, GPU readback, and encoding timings |

Without an output flag, `run()` writes an MP4 named after the executable. Programmatic
rendering is also available through `render_frame`, `render_frame_at`, `render_to_png`,
`render_to_mp4`, and the reusable `Renderer` type.

## Examples

```bash
# Rendered demo videos (1920x1080, 60 fps)
cargo run --release --example derivative --features text -- --mp4 assets/derivative.mp4
cargo run --release --example fourier --features text -- --mp4 assets/fourier.mp4

# Text, math, and glyph morphing
cargo run --release --example text --features text -- --mp4 out/text.mp4

# 2D primitives, groups, layout, and motion
cargo run --release --example pixels
cargo run --release --example motion -- --mp4 out/motion.mp4
cargo run --release --example tangent -- --mp4 out/tangent.mp4

# 3D surface with a 2D text overlay
cargo run --release --example surface --features three,text -- --mp4 out/surface.mp4

# Interactive preview
cargo run --release --example motion --features preview -- --preview
```

See [`USAGE.md`](USAGE.md) for a complete guide to shapes, animations, text and math, trackers,
graphs, cameras, rendering, preview, and 3D. Implementation notes live in
[`DECISIONS.md`](DECISIONS.md).
