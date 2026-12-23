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
