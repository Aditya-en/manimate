# Design: a Rust math animation library

Adi · December 23, 2026 · Name: `manimate`

## How to use this document

This is the spec for a coding agent. Build one phase at a time, in order. A phase is done only when its acceptance checks pass. If something is not described here, choose the simplest option and record it in `DECISIONS.md`.

## Goals and non-goals

A Rust library for programmatic math animations, covering the parts of Manim people use most, with fast rendering and a small dependency tree.

**In scope:** 2D shapes, text and math typesetting, transforms and morphing, animation composition, value trackers and redraw closures, axes and graphs, basic 3D, video/GIF/PNG output, live preview.

**Out of scope for v1:** Python bindings or Manim script compatibility, LaTeX, audio, interactive widgets, a plugin system, a web build, dt-based simulation updaters.

## Core design

The one rule that shapes everything: **a frame is a pure function of time.** Calling `scene.play(...)` renders nothing. It records animations on a timeline, and the renderer later asks for the state at time `t`. This gives parallel frame preparation, instant seeking in preview, and deterministic tests.

Pipeline: user code → `Scene` (objects + timeline) → `evaluate(t)` → display list → tessellate → GPU → frame sink (ffmpeg, PNG or window).

### Objects

- Objects live in an arena inside `Scene`. Users hold small, copyable typed handles (`Id<Circle>`), so there is no `Rc<RefCell<_>>`.
- Every vector object reduces to paths of cubic Béziers plus a style (fill, stroke, width, opacity, z-index) and a transform.
- A group is an object with children. There is no deep type hierarchy: shapes are constructor functions that produce paths.
- Use `glam` for vectors and matrices, `kurbo` for curve math.

### Animations

```rust
trait Animation {
    fn duration(&self) -> f32;
    fn apply(&self, state: &mut SceneState, progress: f32);
}
```

- `apply` must depend only on the state at the animation’s start and on `progress`.
- Easing is a plain `fn(f32) -> f32`.
- Composition: `all` (parallel), `seq`, `stagger`.
- Morphing: match subpaths, subdivide until segment counts are equal, then interpolate control points.
- `ValueTracker` is an animatable `f32`. `always_redraw(|values| shape)` rebuilds an object from tracker values each frame. Closures must not mutate anything.

### Target API

```rust
use manimate::prelude::*;

fn main() -> Result<()> {
    let mut s = Scene::new(Config::hd());
    let c = s.add(circle(1.0).fill(BLUE));
    s.play(create(c));
    s.play(transform(c, square(2.0).fill(RED)).secs(1.5));
    let eq = s.add(math("e^(i pi) + 1 = 0").next_to(c, DOWN));
    s.play(write(eq));
    s.wait(1.0);
    s.run() // CLI: render or preview
}
```

## Rendering and output

- **GPU:** `wgpu` with a single renderer for 2D and 3D. Tessellate paths with `lyon`, use 4x MSAA, and render offscreen.
- **2D:** painter’s order by z-index, then insertion order.
- **3D:** depth buffer, perspective or orthographic camera, triangle meshes for surfaces, one directional light. Draw 3D first, then the 2D overlay.
- **Caching:** key tessellated meshes by geometry hash and stroke settings. A pure transform or color change must not re-tessellate.
- **Threads:** `rayon` evaluates and tessellates frames ahead; one thread submits to the GPU; a bounded channel feeds the encoder, in frame order.
- **Video:** pipe raw RGBA into an `ffmpeg` subprocess. Do not link FFmpeg libraries. Report a clear error if it is missing.
- **Text and math:** use the `typst` crates, convert glyph outlines to paths, and cache by source string. Math uses Typst syntax, not LaTeX. Code highlighting comes from Typst too.
- **Preview:** `winit` window with play, pause, frame step and scrub from the keyboard. Rerun the program to reload.

## Feature map

| Manim | Here | Phase |
| --- | --- | --- |
| Circle, Square, Line, Arrow, Polygon, Arc | shape functions | 1 |
| VGroup, next\_to, align\_to, arrange | groups and layout methods | 2 |
| Create, FadeIn/Out, Transform, Rotate, Indicate | animation functions | 2 |
| AnimationGroup, Succession, LaggedStart | all, seq, stagger | 2 |
| Text, MathTex, Code | Typst-backed | 3 |
| TransformMatchingTex | match glyphs by shape | 3 |
| ValueTracker, always\_redraw | same names | 4 |
| Axes, NumberPlane, plot, area | graphing module | 4 |
| MovingCameraScene | animatable camera | 4 |
| ThreeDScene, Surface | 3D module | 5 |

## Layout and dependencies

One crate. Split it only if compile times force it.

```
src/
  lib.rs  scene.rs  object.rs  geometry.rs  layout.rs
  anim/      (mod, create, transform, compose, easing)
  render/    (mod, tess, pipeline, camera, shader.wgsl)
  output/    (ffmpeg, png, preview)
  text.rs  graph.rs  three.rs
examples/  tests/
```

Allowed dependencies: `wgpu`, `lyon`, `kurbo`, `glam`, `rayon`, `bytemuck`, `pollster`, `thiserror`, `png`, `clap`. Behind feature flags: `typst` and its companion crates (`text`), `winit` (`preview`), 3D code (`three`). Use current stable versions via `cargo add`. Adding any other dependency needs a one-line reason in `DECISIONS.md`.

## Build phases

1. **Pixels.** Scene, shapes, offscreen renderer, PNG and MP4 output. *Check:* an example renders a filled and stroked circle and square to both formats.
2. **Motion.** Timeline, core animations, morphing, composition, layout. *Check:* evaluating `t` in any order gives identical state.
3. **Text.** Text, math, code, glyph morphing. *Check:* an equation is written on screen and morphs into another.
4. **Math tools.** Trackers, redraw closures, axes, plots, 2D camera. *Check:* a tangent line slides along a curve.
5. **3D.** Camera, meshes, surfaces, 3D axes. *Check:* a rotating shaded surface with a 2D label on top.
6. **Preview and speed.** Window, caching, parallel pipeline, benchmarks. *Check:* the performance targets below.

## Performance targets

These are goals to measure against, on a mid-range laptop GPU in release mode.

- 1080p60 scene with 500 simple objects renders at 3x real time or faster.
- Preview holds 60 fps on the same scene.
- First frame appears within 1 s of launch, with a warm text cache.

Add a `--stats` flag that prints time spent in evaluate, tessellate, GPU readback and encoding. Profile before optimizing.

## Rules for the coding agent

- Build only what the current phase needs. No stubs, placeholders or code for later phases.
- Add a trait only when there are at least two real implementations.
- No `#[allow(dead_code)]`, no commented-out code, no unused dependencies or features.
- No `unsafe`, and no `unwrap` in library code.
- Public items get a one-line doc comment. Keep files under about 400 lines.
- Tests cover timeline math, morphing and layout, plus a few golden-image tests with a pixel tolerance.
- Before ending a phase, run `cargo fmt --check`, `cargo clippy --all-features --all-targets -- -D warnings` and `cargo test --all-features`, then commit.
- Stop after each phase and report what was built, what was cut and what is unverified.
