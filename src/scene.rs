use std::path::{Path, PathBuf};

use clap::Parser;
use glam::{Affine2, Vec2};
use kurbo::BezPath;

use crate::anim::{Animation, TrackerValues, ValueTracker};
use crate::layout::{self, Bounds, DEFAULT_BUFF, apply_pending, bounds_of};
use crate::object::{AnyId, Group, Id, ObjectState, RedrawFn, Shape, Style};
use crate::output::{Mp4Writer, write_png};
#[cfg(feature = "three")]
use crate::three::{Camera3D, Mesh3D, Mesh3DState, Object3D, ThreeDState};
use crate::{Color, Error, Frame, RenderStats, Renderer, Result};

/// Scene dimensions and frame settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Number of world units covered vertically by the camera.
    pub frame_height: f32,
    /// Video frame rate in frames per second.
    pub fps: u32,
    /// Background clear color.
    pub background: Color,
}

impl Config {
    /// Creates a 1080p configuration at 60 fps with a black background.
    pub fn hd() -> Self {
        Self {
            width: 1920,
            height: 1080,
            frame_height: 8.0,
            fps: 60,
            background: Color::BLACK,
        }
    }

    /// Creates a configuration with the given pixel dimensions and defaults.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            frame_height: 8.0,
            fps: 60,
            background: Color::BLACK,
        }
    }

    /// Returns the world-space width covered by the camera.
    pub fn frame_width(&self) -> f32 {
        self.frame_height * self.width as f32 / self.height as f32
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::hd()
    }
}

/// The 2D camera's view center and vertical world extent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World-space point at the center of the view.
    pub center: Vec2,
    /// Number of world units covered vertically.
    pub frame_height: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center: Vec2::ZERO,
            frame_height: Config::hd().frame_height,
        }
    }
}

/// The evaluated state of every object in a scene at one point in time.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneState {
    pub(crate) objects: Vec<ObjectState>,
    pub(crate) trackers: Vec<f32>,
    pub(crate) camera: Camera,
    #[cfg(feature = "three")]
    pub(crate) three: ThreeDState,
}

impl SceneState {
    pub(crate) fn new(objects: Vec<ObjectState>, trackers: Vec<f32>, camera: Camera) -> Self {
        Self {
            objects,
            trackers,
            camera,
            #[cfg(feature = "three")]
            three: ThreeDState::default(),
        }
    }

    /// Returns the state of an object by handle.
    pub fn object(&self, id: impl Into<AnyId>) -> Option<&ObjectState> {
        self.objects.get(id.into().index)
    }

    /// Returns the world-space bounds of an object or group by handle.
    pub fn bounds(&self, id: impl Into<AnyId>) -> Option<Bounds> {
        bounds_of(self, id.into().index)
    }

    /// Returns the current value of a value tracker.
    pub fn tracker(&self, tracker: ValueTracker) -> f32 {
        self.trackers.get(tracker.index).copied().unwrap_or(0.0)
    }

    /// Returns the evaluated camera state.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// Returns the evaluated 3D transform of a mesh by handle.
    #[cfg(feature = "three")]
    pub fn object3d_transform(&self, id: Object3D) -> Option<glam::Affine3A> {
        self.three.meshes.get(id.index).map(|mesh| mesh.transform)
    }

    /// Returns the evaluated 3D camera.
    #[cfg(feature = "three")]
    pub fn camera3d(&self) -> Camera3D {
        self.three.camera
    }

    pub(crate) fn object_at(&self, index: usize) -> Option<&ObjectState> {
        self.objects.get(index)
    }

    pub(crate) fn object_at_mut(&mut self, index: usize) -> Option<&mut ObjectState> {
        self.objects.get_mut(index)
    }
}

#[derive(Clone, Copy)]
enum IntroVisibility {
    Unseen,
    Visible,
    Hidden(f32),
}

struct TimelineEntry {
    start: f32,
    end: f32,
    animation: Box<dyn Animation>,
}

/// A scene whose 2D camera can be animated with pan and zoom.
pub type MovingCameraScene = Scene;

/// A scene holding objects and a pure timeline of animations.
#[derive(Default)]
pub struct Scene {
    config: Config,
    objects: Vec<ObjectState>,
    redraws: Vec<Option<RedrawFn>>,
    trackers: Vec<f32>,
    timeline: Vec<TimelineEntry>,
    timeline_duration: f32,
    visibility: Vec<IntroVisibility>,
    #[cfg(feature = "three")]
    three: ThreeDState,
}

impl Scene {
    /// Creates an empty scene with the given configuration.
    pub fn new(config: Config) -> Self {
        Self {
            config,
            objects: Vec::new(),
            redraws: Vec::new(),
            trackers: Vec::new(),
            timeline: Vec::new(),
            timeline_duration: 0.0,
            visibility: Vec::new(),
            #[cfg(feature = "three")]
            three: ThreeDState::default(),
        }
    }

    /// Returns the scene's configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Adds an animatable scalar value tracker and returns its handle.
    pub fn tracker(&mut self, initial: f32) -> ValueTracker {
        let initial = if initial.is_finite() { initial } else { 0.0 };
        let tracker = ValueTracker {
            index: self.trackers.len(),
        };
        self.trackers.push(initial);
        tracker
    }

    /// Adds a shape to the scene and returns a typed handle to it.
    pub fn add<T>(&mut self, mut shape: Shape<T>) -> Id<T> {
        let redraw = shape.redraw.take();
        let (mut object, pending) = shape.into_parts();
        if let Some(pending_layout) = pending {
            let mut state = self.evaluate(self.timeline_duration);
            let moving = state.objects.len();
            state.objects.push(object.clone());
            apply_pending(&mut state, moving, pending_layout);
            if let Some(placed) = state.objects.pop() {
                object = placed;
            }
        }
        let index = self.objects.len();
        self.objects.push(object);
        self.redraws.push(redraw);
        self.visibility.push(IntroVisibility::Unseen);
        Id::new(index)
    }

    /// Adds a group containing the given object handles.
    pub fn group(&mut self, children: impl IntoIterator<Item = AnyId>) -> Id<Group> {
        let child_indices: Vec<usize> = children
            .into_iter()
            .map(|child| child.index)
            .filter(|&index| index < self.objects.len())
            .collect();
        let object = ObjectState::new(
            BezPath::new(),
            Style::default(),
            Affine2::IDENTITY,
            child_indices,
            Vec::new(),
        );
        let index = self.objects.len();
        self.objects.push(object);
        self.redraws.push(None);
        self.visibility.push(IntroVisibility::Unseen);
        Id::new(index)
    }

    /// Records an animation at the current end of the timeline.
    pub fn play(&mut self, animation: impl Animation + 'static) {
        let duration = animation.duration();
        let duration = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            0.0
        };
        let start = self.timeline_duration;
        let end = start + duration;
        let mut events = animation.intro_targets();
        events.sort_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.0.index.cmp(&b.0.index))
        });
        let mut first_for_object: Vec<(crate::object::AnyId, f32, bool)> = Vec::new();
        for (id, offset, intro) in events {
            if !first_for_object.iter().any(|event| event.0 == id) {
                first_for_object.push((id, offset, intro));
            }
        }
        for (id, offset, intro) in first_for_object {
            if let Some(slot) = self.visibility.get_mut(id.index)
                && matches!(slot, IntroVisibility::Unseen)
            {
                *slot = if intro {
                    IntroVisibility::Hidden(start + duration * offset)
                } else {
                    IntroVisibility::Visible
                };
            }
        }
        self.timeline.push(TimelineEntry {
            start,
            end,
            animation: Box::new(animation),
        });
        self.timeline_duration = end;
    }

    /// Advances the timeline by `seconds` without changing object state.
    pub fn wait(&mut self, seconds: f32) {
        if seconds.is_finite() && seconds > 0.0 {
            self.timeline_duration += seconds;
        }
    }

    /// Returns the total timeline duration in seconds.
    pub fn duration(&self) -> f32 {
        self.timeline_duration
    }

    /// Adds a 3D mesh and returns a handle to it.
    #[cfg(feature = "three")]
    pub(crate) fn add_three_mesh(&mut self, mesh: Mesh3D) -> Object3D {
        let index = self.three.meshes.len();
        self.three.meshes.push(Mesh3DState {
            mesh,
            transform: glam::Affine3A::IDENTITY,
        });
        Object3D { index }
    }

    /// Sets the 3D camera.
    #[cfg(feature = "three")]
    pub(crate) fn set_camera3d(&mut self, camera: Camera3D) {
        self.three.camera = camera;
    }

    /// Returns the 3D camera.
    #[cfg(feature = "three")]
    pub(crate) fn camera3d(&self) -> Camera3D {
        self.three.camera
    }

    /// Evaluates the scene's pure state at time `time`.
    pub fn evaluate(&self, time: f32) -> SceneState {
        let t = if time.is_finite() { time.max(0.0) } else { 0.0 };
        let camera = Camera {
            center: Vec2::ZERO,
            frame_height: self.config.frame_height,
        };
        let mut tracker_state =
            SceneState::new(self.objects.clone(), self.trackers.clone(), camera);
        #[cfg(feature = "three")]
        {
            tracker_state.three = self.three.clone();
        }
        self.apply_timeline(&mut tracker_state, t);
        let final_trackers = tracker_state.trackers;
        let values = TrackerValues {
            values: &final_trackers,
        };
        let mut objects = self.objects.clone();
        for (index, redraw) in self.redraws.iter().enumerate() {
            if let Some(redraw) = redraw {
                let shape = (redraw.0)(&values);
                let (object, _) = shape.into_parts();
                if let Some(slot) = objects.get_mut(index) {
                    *slot = object;
                }
            }
        }
        let mut state = SceneState::new(objects, self.trackers.clone(), camera);
        #[cfg(feature = "three")]
        {
            state.three = self.three.clone();
        }
        self.apply_timeline(&mut state, t);
        for (index, visibility) in self.visibility.iter().enumerate() {
            if let IntroVisibility::Hidden(until) = *visibility
                && t < until
                && let Some(object) = state.object_at_mut(index)
            {
                object.style.opacity = 0.0;
            }
        }
        state
    }

    fn apply_timeline(&self, state: &mut SceneState, t: f32) {
        for entry in &self.timeline {
            if t < entry.start {
                break;
            }
            let progress = if entry.end <= entry.start {
                1.0
            } else {
                ((t - entry.start) / (entry.end - entry.start)).clamp(0.0, 1.0)
            };
            entry.animation.apply(state, progress);
            if progress < 1.0 {
                break;
            }
        }
    }

    fn base_state(&self) -> SceneState {
        let state = SceneState::new(
            self.objects.clone(),
            self.trackers.clone(),
            Camera {
                center: Vec2::ZERO,
                frame_height: self.config.frame_height,
            },
        );
        #[cfg(feature = "three")]
        let state = {
            let mut state = state;
            state.three = self.three.clone();
            state
        };
        state
    }

    fn copy_transforms(&mut self, state: &SceneState) {
        for (base, evaluated) in self.objects.iter_mut().zip(state.objects.iter()) {
            base.transform = evaluated.transform;
        }
    }

    /// Places an existing object next to another object in `direction`.
    pub fn next_to(&mut self, moving: impl Into<AnyId>, target: impl Into<AnyId>, direction: Vec2) {
        let mut state = self.base_state();
        layout::next_to(
            &mut state,
            moving.into().index,
            target.into().index,
            direction,
            DEFAULT_BUFF,
        );
        self.copy_transforms(&state);
    }

    /// Aligns an existing object with another object according to `direction`.
    pub fn align_to(
        &mut self,
        moving: impl Into<AnyId>,
        target: impl Into<AnyId>,
        direction: Vec2,
    ) {
        let mut state = self.base_state();
        layout::align_to(
            &mut state,
            moving.into().index,
            target.into().index,
            direction,
        );
        self.copy_transforms(&state);
    }

    /// Arranges a group's children in `direction` with a default gap.
    pub fn arrange(&mut self, group: impl Into<AnyId>, direction: Vec2) {
        let mut state = self.base_state();
        layout::arrange(&mut state, group.into().index, direction, DEFAULT_BUFF);
        self.copy_transforms(&state);
    }

    /// Renders the scene's final frame to a single RGBA frame.
    pub fn render_frame(&self) -> Result<Frame> {
        let renderer = Renderer::new(&self.config)?;
        renderer.render(self)
    }

    /// Renders the scene at `time` to a single RGBA frame.
    pub fn render_frame_at(&self, time: f32) -> Result<Frame> {
        let renderer = Renderer::new(&self.config)?;
        renderer.render_at(self, time)
    }

    /// Renders the scene's final frame to a PNG file.
    pub fn render_to_png(&self, path: impl AsRef<Path>) -> Result<()> {
        self.render_to_png_with_stats(path).map(|_| ())
    }

    /// Renders the scene's final frame to PNG and returns timing totals.
    pub fn render_to_png_with_stats(&self, path: impl AsRef<Path>) -> Result<RenderStats> {
        let path = path.as_ref();
        ensure_parent_dir(path)?;
        let start = std::time::Instant::now();
        let renderer = Renderer::new(&self.config)?;
        let (frame, mut stats) = renderer.render_at_with_stats(self, self.duration())?;
        write_png(path, &frame)?;
        stats.wall_ms = start.elapsed().as_secs_f64() * 1000.0;
        Ok(stats)
    }

    /// Renders `duration` seconds of animation to an MP4 file.
    pub fn render_to_mp4(&self, path: impl AsRef<Path>, duration: f32) -> Result<()> {
        self.render_to_mp4_with_stats(path, duration).map(|_| ())
    }

    /// Renders `duration` seconds to MP4 and returns timing totals.
    pub fn render_to_mp4_with_stats(
        &self,
        path: impl AsRef<Path>,
        duration: f32,
    ) -> Result<RenderStats> {
        if !(duration > 0.0 && duration.is_finite()) {
            return Err(Error::InvalidInput(
                "duration must be a positive finite number".into(),
            ));
        }
        if self.config.fps == 0 {
            return Err(Error::InvalidInput("fps must be greater than zero".into()));
        }
        let path = path.as_ref();
        ensure_parent_dir(path)?;
        let start = std::time::Instant::now();
        let renderer = Renderer::new(&self.config)?;
        let frame_count = ((duration * self.config.fps as f32).round() as usize).max(1);
        let mut writer =
            Mp4Writer::new(path, self.config.width, self.config.height, self.config.fps)?;
        let mut stats =
            crate::render::render_parallel(&renderer, self, &self.config, frame_count, |frame| {
                writer.write_frame(&frame.rgba)
            })?;
        let finish_start = std::time::Instant::now();
        writer.finish()?;
        stats.add_encode(finish_start.elapsed());
        stats.wall_ms = start.elapsed().as_secs_f64() * 1000.0;
        Ok(stats)
    }

    /// Parses command-line arguments and renders the scene.
    ///
    /// Use `--png <PATH>` and/or `--mp4 <PATH>` to choose outputs, or
    /// `--preview` to open the interactive preview window. Without an output
    /// flag, an MP4 is written next to the executable's current name.
    /// MP4 output length is the scene's timeline duration, or 1 second if the
    /// scene is static. `--stats` prints timing totals per output.
    pub fn run(&self) -> Result<()> {
        let cli = Cli::parse();
        let duration = if self.timeline_duration > 0.0 {
            self.timeline_duration
        } else {
            1.0
        };
        let mut rendered = false;
        if cli.preview {
            #[cfg(feature = "preview")]
            {
                crate::output::preview::run_preview(self, cli.stats)?;
                rendered = true;
            }
            #[cfg(not(feature = "preview"))]
            {
                return Err(Error::InvalidInput(
                    "preview support requires the `preview` feature".into(),
                ));
            }
        }
        if let Some(path) = &cli.png {
            if cli.stats {
                let stats = self.render_to_png_with_stats(path)?;
                println!("PNG {}:\n{}", path.display(), stats.summary());
            } else {
                self.render_to_png(path)?;
            }
            rendered = true;
        }
        if let Some(path) = &cli.mp4 {
            if cli.stats {
                let stats = self.render_to_mp4_with_stats(path, duration)?;
                println!("MP4 {}:\n{}", path.display(), stats.summary());
            } else {
                self.render_to_mp4(path, duration)?;
            }
            rendered = true;
        }
        if !rendered {
            let path = default_mp4_path();
            if cli.stats {
                let stats = self.render_to_mp4_with_stats(&path, duration)?;
                println!("MP4 {}:\n{}", path.display(), stats.summary());
            } else {
                self.render_to_mp4(&path, duration)?;
            }
        }
        Ok(())
    }
}

#[derive(Parser)]
#[command(about = "Render a manimate scene to PNG and/or MP4")]
struct Cli {
    /// Write a PNG image to this path.
    #[arg(long)]
    png: Option<PathBuf>,
    /// Write an MP4 video to this path.
    #[arg(long)]
    mp4: Option<PathBuf>,
    /// Open the interactive preview window.
    #[arg(long)]
    preview: bool,
    /// Print evaluate, tessellate, GPU readback and encoding timings.
    #[arg(long)]
    stats: bool,
}

fn default_mp4_path() -> PathBuf {
    std::env::args_os()
        .next()
        .and_then(|argument| {
            PathBuf::from(argument)
                .file_stem()
                .map(|s| s.to_os_string())
        })
        .map(|stem| PathBuf::from(stem).with_extension("mp4"))
        .unwrap_or_else(|| PathBuf::from("manimate.mp4"))
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_has_no_duration_flag() {
        assert!(Cli::try_parse_from(["manimate", "--duration", "2"]).is_err());
        assert!(Cli::try_parse_from(["manimate", "--mp4", "out.mp4"]).is_ok());
    }
}
