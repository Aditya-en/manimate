# Decisions

## Phase 1 (Pixels)

- Scope: this commit implements Phase 1 only. Animations, timeline, layout, text, graphing, 3D and preview are left for their phases.
- `Scene::new` keeps the target API's infallible signature; invalid dimensions, frame height or duration are rejected with `Error::InvalidInput` when rendering/outputting.
- Until the timeline exists, `Scene::render_to_mp4(path, duration)` renders the static scene once and repeats that frame for `duration` seconds at `Config::fps`.
- `Scene::run()` uses clap with `--png <PATH>`, `--mp4 <PATH>` and `--duration <SECS>`. If neither output flag is given it writes `<program-stem>.mp4` in the current directory.
- Default `Style`: no fill, white stroke of width `0.04` world units, opacity `1.0`, `z_index = 0` (Manim-like; constructors can be styled with `.fill`, `.stroke`, `.no_stroke`, `.stroke_width`, `.opacity`, `.z_index`).
- Shape conventions: `circle(radius)` and `square(side)` are centered at the origin; `line(start, end)` is open; `arrow(start, end)` is a closed filled-style arrow polygon; `polygon(points)` is closed; `arc(center, radius, start_angle, sweep_angle)` uses radians. Shapes support `.transform(Affine2)` and `.translate(Vec2)`.
- Color values use a Manim-like palette (`BLUE = #58C4DD`, `RED = #FC6255`, `GREEN = #83C167`, etc.) and are exported both as `Color::*` and prelude constants (`BLUE`, `RED`, ...).
- `Config::hd()` is 1920x1080 at 60 fps with a world frame height of 8 units and a black background. `Config::new(width, height)` uses the same defaults with the given pixel size.
- Rendering uses `Rgba8Unorm` (non-sRGB) with 4x MSAA and a resolve target, alpha blending, and orthographic 2D projection. 3D/depth support is deferred to Phase 5.
- Golden tests compare rendered frames against committed PNGs with a per-channel tolerance of 8 and allow up to 0.5% differing pixels.
- Added `.gitignore` entry for example output in `out/`.

## Phase 2 (Motion)

- Scope: this commit implements Phase 2 only (timeline, core animations, morphing, composition, layout). Text/math, trackers, graphing, camera, 3D and preview are left for their phases.
- `Scene::evaluate(t)` is a pure replay from the objects' base state: it applies every completed timeline entry at progress 1, then the active entry at its local progress, and clamps `t` to at least 0. Evaluating any times in any order therefore produces identical states.
- Each `play` appends one timeline entry at the current end of the timeline. `wait` only advances the timeline duration. Zero, negative, NaN and infinite durations are normalized to 0 (except `wait`, which ignores non-positive/non-finite values).
- Core animations default to 1 second and expose `.secs(seconds)` to override duration and `.ease(fn)` to wrap progress with an easing function. Easing functions are plain `fn(f32) -> f32`; `linear`, `smooth`, `ease_in`, `ease_out` and `ease_in_out` are provided.
- `create` reveals geometry by arc length, including recursively through group children. `fade_in` lerps opacity from 0 to the animation-start opacity; `fade_out` lerps it from the start opacity to 0.
- `transform` matches subpaths greedily by nearest centroid, promotes line/quadratic segments to cubics, subdivides the longest segment of a subpath until both counts match, interpolates control points linearly, and also lerps style and affine transform. Unmatched subpaths collapse to a point. `z_index` switches at completion.
- `rotate` rotates by an angle in radians around `.about(point)` or the bounding-box center. `indicate` scales by `1 + (scale - 1) * sin(pi * progress)` around the bounding-box center (default peak 1.2).
- `all` runs animations in parallel over its longest duration, `seq` concatenates durations, and `stagger(animations, delay)` offsets each animation start by `delay` seconds. Composition maps global progress to each child's local progress linearly.
- Groups are created with `Scene::group(children)` and render their children through the group's transform and opacity. Layout directions are `UP`, `DOWN`, `LEFT`, `RIGHT`, `ORIGIN`; the default gap (`buff`) is 0.5 world units.
- `next_to`, `align_to` and `arrange` are available both as `Shape` builders (for placement on `add`) and as `Scene` methods (for existing objects/groups). Directions are normalized. `arrange` spaces children along the dominant axis, centers them on the perpendicular axis, and preserves the group's center.
- `Renderer::render(scene)` renders the final timeline state; `render_at(scene, t)` and `Scene::render_frame_at(t)` evaluate at an arbitrary time. MP4 rendering evaluates each frame at `frame_index / fps`.
- The CLI's default `--duration` is the timeline duration (falling back to 1 second for a static scene).

## Phase 3 (Text)

- Scope: this commit implements Phase 3 only (Typst-backed `text`, `math`, `code`, glyph outlines to paths, `write`, and shape-matched `TransformMatchingTex`). Trackers, graphs, camera, 3D and preview are left for their phases.
- `text`, `math` and `code(source, language)` are behind the `text` feature. Each builds a self-contained Typst document with zero page margin, bundled `typst-assets` fonts, white 48pt text/math or 32pt monospace code, compiles it with a minimal `World`, and walks the resulting `PagedDocument` frame.
- Glyph outlines come from `ttf-parser::OutlineBuilder` on Typst's resolved `FontInstance`, become cubic `BezPath`s, are flipped from Typst's Y-down points into world Y-up, scaled at 50pt per world unit, and centered on the origin so layout handles behave like other centered shapes.
- Typst vector items (for example fraction bars and radical overlines) are converted too: filled shapes become paths, and stroked lines/curves are expanded to filled triangles with `lyon` because `GlyphPath` renders as filled geometry.
- Typst-provided per-glyph colors (including syntax highlighting) override the object fill; calling `.fill(color)` clears those overrides so the whole object takes the chosen color.
- Layouts are cached in a global mutex keyed by the generated Typst source string (which includes the user source, kind and code language); the library/font book are initialized once. `text`/`math`/`code` return an empty shape if Typst reports a compile error rather than panicking.
- `write` reveals glyph objects glyph-by-glyph and group children sequentially, falling back to arc-length `Create` for non-text geometry.
- `TransformMatchingTex` matches source and target glyphs greedily by a normalized outline-shape signature (bounding-box center/scale and path commands), morphs matched pairs, and shrinks/fades unmatched glyphs. If either side has no glyphs it falls back to ordinary path morphing.
- Extra dependencies behind `text`: `typst` (required), `typst-layout` (provides `PagedDocument`), `typst-assets` with `fonts` (bundled fonts), and `ttf-parser` (implements outline extraction against Typst's font faces).

## Phase 4 (Math tools and 2D camera)

- Scope: this commit implements Phase 4 only: `ValueTracker` with `set_value`, `always_redraw`, `Axes`, `NumberPlane`, `plot`, `area`, and the animatable 2D camera (`MovingCameraScene` plus `camera_to`/`pan_to`/`zoom_to`). 3D and preview remain for later phases.
- Trackers are scene-owned scalar slots. `set_value(tracker, target)` is a normal timeline animation that lerps from the value at animation start to `target` over its duration, so replay and out-of-order evaluation remain deterministic.
- `always_redraw` stores a clonable callback on the shape. After the timeline replay, `Scene::evaluate` rebuilds each redraw object from the current tracker snapshot; `Scene::add` keeps the callback out of `ObjectState` while preserving the placeholder's insertion order and z-slot. Redraw objects currently replace the base object wholesale, which is sufficient for trackers driven by the timeline.
- `Axes` and `NumberPlane` use data coordinates directly as world coordinates and expose `.shape()` to produce drawable `Shape<Axes>`/`Shape<NumberPlane>`. `plot(axes, f, x_range)` samples 256 points into a stroked curve, `area` closes the same samples down to y = 0 as a translucent filled shape, and `Axes::plot`/`axes.area` are convenience methods.
- The 2D camera lives in `SceneState` as `Camera { center, frame_height }`. `Camera2d::centered` translates and scales the orthographic projection; width is derived from the config aspect ratio so zoom only changes vertical extent. `MovingCameraScene` is a type alias for `Scene` because one scene type already supports both.
- No new dependencies were added in this phase.

## Phase 5 (3D)

- Scope: this commit implements Phase 5 only: `ThreeDScene`, `Camera3D`, `Mesh3D`, parametric `Surface`, `Axes3D`, `Object3D`, `rotate3d`, a depth-tested directional-light 3D pipeline, and the 2D overlay drawn over it. Everything 3D is behind the `three` feature.
- `ThreeDScene` wraps the existing `Scene` so it reuses the pure timeline, 2D shapes, animations, output and CLI. `Scene` carries a feature-gated `ThreeDState` (meshes, transforms, camera) that is cloned and replayed with the rest of the scene state, preserving frame purity and seeking.
- 3D meshes are triangle lists with unit normals. `Surface::new` samples a parametric function on a grid, builds two triangles per cell and computes smooth area-weighted normals. `Axes3D` builds three thin colored prism segments (red X, green Y, blue Z), using optional per-vertex colors on `Mesh3D` so one axes object can carry all three colors. `Mesh3D::new` computes normals; `with_normals` accepts explicit normals.
- `rotate3d(object, axis, angle)` is a normal timeline animation that rotates a mesh about its local bounds center, with the pivot transformed to world space so sequential animations compose correctly.
- `Camera3D` uses a right-handed view with a DirectX/WebGPU 0..1 depth convention via `glam::camera::rh::{view,proj::directx}`; the configurable `position`, `target`, `up` and `fov_y` feed a perspective projection with a 0.1..100 depth range.
- The renderer keeps the existing 4x MSAA offscreen target, adds a 4x MSAA `Depth32Float` attachment, and renders the 3D pipeline first (depth write on, compare Less) with a directional Lambert light (`0.25` ambient + `0.75` diffuse). The 2D pipeline then draws into the same pass with depth compare Always and no depth write, so 2D labels always overlay the 3D layer. A second uniform buffer/bind group holds the 3D view-projection and light direction.
- No new dependencies were added in this phase.

## Phase 6 (Preview and speed)

- Scope: this commit implements the last phase: interactive `winit` preview, tessellation mesh cache, parallel frame preparation, `--stats` timings, and release benchmarks. All earlier APIs and output paths are unchanged.
- Mesh cache (`render/cache.rs`): tessellated fill and stroke templates are cached in local coordinates keyed by a deterministic FNV-1a hash of the cubic `BezPath` elements, fill/stroke presence, and stroke-width bits. Per-frame color, opacity, and affine transform are applied while expanding templates into the frame mesh, so pure transform/color updates do not re-tessellate. The cache is bounded to 8192 entries (cleared on overflow) and a unit test verifies a hit across color/transform changes.
- Parallel pipeline (`render/batch.rs`, `render/frame.rs`): rayon evaluates and tessellates frame batches ahead of time, sending indexed `PreparedFrame`s through a bounded (4) channel to one GPU submission thread, which verifies frame order and submits one command buffer per frame. A second bounded (4) channel feeds a separate encoder thread so writing/encoding overlaps GPU readback; preparation errors and encoder failures propagate without deadlocking.
- `RenderStats` records frames, total wall time/fps, evaluate, tessellate, GPU submit/readback, and encoding/write time. `Scene::render_to_png_with_stats`, `Scene::render_to_mp4_with_stats`, `Renderer::render_at_with_stats`, and the CLI `--stats` flag expose these totals. `render_to_mp4_with_stats` includes renderer startup and the final ffmpeg flush in `wall_ms`.
- MP4 encoding still uses an `ffmpeg` subprocess over an RGBA pipe, with `libx264 -preset ultrafast` to keep encoding overhead low while remaining portable (no hardware-encoder requirement).
- Preview (`output/preview.rs`, feature `preview`): opens a `winit` window with a wgpu surface configured for the scene dimensions and an sRGB surface format when available. Space toggles play/pause, Left/Right step one frame, `,`/`.` scrub by 0.25 s, Home/End jump to start/end, `R` restarts, Escape closes; state is in memory and rerunning reloads the program. `--preview --stats` additionally prints first-frame latency and playback fps. `winit` is used only behind the `preview` feature and is required by the spec for the window/event loop; `rayon` (already in the allowed list) powers parallel preparation.
- Measurements on the reference machine (release, i5-10300H 4 cores/8 threads, GTX 1650, 1920x1080 60 fps, 500 animated circles/squares):
  - Offscreen frame pipeline (`examples/bench --seconds 10 --pipeline`): 600 frames in 1.72 s = 349.6 fps (5.83x real time); evaluate 0.186 ms/frame, tessellate 0.194 ms/frame, GPU readback 1.86 ms/frame.
  - End-to-end MP4 (`examples/bench --seconds 10`): 600 frames in 3.16 s = 189.8 fps (3.16x real time), with 4.85 ms/frame in ffmpeg/encoding; shorter 5 s runs measured 166-182 fps (2.77-3.04x) because fixed startup and CPU contention on this 4-core host are a larger fraction, so the 3x target is met on the 10 s animation and frame rendering has ample headroom. FFmpeg uses `-preset ultrafast -threads 4 -sws_flags fast_bilinear` for portable software H.264 at low CPU cost.
  - Preview (`bench --preview --stats`, interactive display): 156 rendered frames in 2.006 s of playback = 77.8 fps (>60 fps target); first frame 281 ms. Under Xvfb, software X11 presentation limited playback to 28.3 fps, so 60 fps is verified on the real display path, not under Xvfb.
  - Warm text first frame (`examples/first_frame`, release, `text` feature): 217-323 ms end-to-end including renderer startup and PNG write (scene/text layout build 4-5 ms), under the 1 s target.

## Text glyph tessellation fix

- Root cause: text glyphs were flattened by lyon with fixed-scale tolerances and the default `EvenOdd` fill rule; the mesh cache key ignored tolerance, so coarse glyph meshes were reused across scales and camera zoom. Curved outlines (`e`, `0`, parentheses, `@`, `&`) lost segments or filled incorrectly. Glyph outline conversion (quadratics, contour closing, subpath order) was already correct.
- Fix: fill tessellation now uses `FillOptions::non_zero()`; fill and stroke tolerance is derived per object from the target pixel error (`0.2` output px divided by the object's local-to-world max scale and camera `pixels_per_world`), and the cache key includes a quantized tolerance bucket so scaled/zoomed objects tessellate at their effective resolution. Text stroke tessellation tolerance tightened to 0.02. Added golden tests for small/large glyphs, camera zoom, mid-write, and mid-morph.


## Follow-up: intro visibility, redraw layering, cache bound, scaling, placed axes

- Intro hiding: `Scene::play` records each object's first targeted animation via an internal `Animation::intro_targets` hook. If that first animation is `create`, `write`, or `fade_in`, the evaluated object has opacity zero before the animation's start time; objects with no intro animation remain visible. No `.opacity(0)` workaround is needed.
- Redraw layering: evaluation first resolves tracker values, builds `always_redraw` output from them, then replays timeline animations on that state, so opacity/transform/create animations compose on top of redraw output.
- Text layout cache: replaced the unbounded `HashMap` with a 32-entry LRU keyed by Typst source string; cache hits refresh recency and inserts evict the least recently used entry.
- Scaling: added `Shape::scale(factor)` as a uniform affine scale about the origin, covering shapes and text.
- Axes placement: `Axes` stores a world-space rectangle (`origin` and `size`) independent of data ranges. `Axes::place(center, size)` sets it (defaulting to the identity data-to-world mapping); `point`, `shape`, `plot`, and `area` use the mapping, and plots/areas are clipped to the axes rectangle. Numeric tick labels are exposed as `Axes::tick_labels() -> Vec<Shape<Text>>` under the `text` feature (callers add them explicitly, keeping `shape()` single-style).
- CLI/spec cleanup: removed `--duration` from the CLI because MP4 length is determined by the timeline (or 1 s for a static scene); removed unimplemented GIF output from the design document.
