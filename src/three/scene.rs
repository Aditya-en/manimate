use glam::{Affine3A, Mat4, Vec3};

use crate::anim::Animation;
use crate::scene::{Config, Scene, SceneState};
use crate::three::camera::Camera3D;
use crate::three::mesh::{Axes3D, Mesh3D, Surface};
use crate::{Frame, Result};

/// Handle to a 3D mesh in a `ThreeDScene`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Object3D {
    pub(crate) index: usize,
}

/// A mesh and its evaluated local-to-world transform.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mesh3DState {
    pub(crate) mesh: Mesh3D,
    pub(crate) transform: Affine3A,
}

/// The 3D portion of an evaluated scene state.
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct ThreeDState {
    pub(crate) meshes: Vec<Mesh3DState>,
    pub(crate) camera: Camera3D,
}

/// A scene with a perspective 3D layer underneath the 2D overlay.
pub struct ThreeDScene {
    scene: Scene,
}

impl ThreeDScene {
    /// Creates an empty 3D scene with the given configuration.
    pub fn new(config: Config) -> Self {
        Self {
            scene: Scene::new(config),
        }
    }

    /// Returns the scene's configuration.
    pub fn config(&self) -> &Config {
        self.scene.config()
    }

    /// Adds a 2D overlay shape and returns a typed handle to it.
    pub fn add<T>(&mut self, shape: crate::object::Shape<T>) -> crate::object::Id<T> {
        self.scene.add(shape)
    }

    /// Adds a custom triangle mesh to the 3D layer.
    pub fn add_mesh(&mut self, mesh: Mesh3D) -> Object3D {
        self.scene.add_three_mesh(mesh)
    }

    /// Adds a parametric surface to the 3D layer.
    pub fn add_surface(&mut self, surface: Surface) -> Object3D {
        self.scene.add_three_mesh(surface.into_mesh())
    }

    /// Adds colored 3D axes to the 3D layer.
    pub fn add_axes(&mut self, axes: Axes3D) -> Object3D {
        self.scene.add_three_mesh(axes.mesh())
    }

    /// Sets the scene's 3D camera and returns `self` for chaining.
    pub fn set_camera(&mut self, camera: Camera3D) -> &mut Self {
        self.scene.set_camera3d(camera);
        self
    }

    /// Returns the scene's current 3D camera.
    pub fn camera(&self) -> Camera3D {
        self.scene.camera3d()
    }

    /// Records an animation at the current end of the timeline.
    pub fn play(&mut self, animation: impl Animation + 'static) {
        self.scene.play(animation);
    }

    /// Advances the timeline by `seconds` without changing state.
    pub fn wait(&mut self, seconds: f32) {
        self.scene.wait(seconds);
    }

    /// Returns the total timeline duration in seconds.
    pub fn duration(&self) -> f32 {
        self.scene.duration()
    }

    /// Evaluates the scene's pure state at time `time`.
    pub fn evaluate(&self, time: f32) -> SceneState {
        self.scene.evaluate(time)
    }

    /// Renders the scene's final frame to a single RGBA frame.
    pub fn render_frame(&self) -> Result<Frame> {
        self.scene.render_frame()
    }

    /// Renders the scene at `time` to a single RGBA frame.
    pub fn render_frame_at(&self, time: f32) -> Result<Frame> {
        self.scene.render_frame_at(time)
    }

    /// Renders the scene's final frame to a PNG file.
    pub fn render_to_png(&self, path: impl AsRef<std::path::Path>) -> Result<()> {
        self.scene.render_to_png(path)
    }

    /// Renders `duration` seconds of animation to an MP4 file.
    pub fn render_to_mp4(&self, path: impl AsRef<std::path::Path>, duration: f32) -> Result<()> {
        self.scene.render_to_mp4(path, duration)
    }

    /// Parses command-line arguments and renders the scene.
    pub fn run(&self) -> Result<()> {
        self.scene.run()
    }
}

/// Animates a 3D mesh by rotating it around its local center.
pub struct Rotate3D {
    object: Object3D,
    axis: Vec3,
    angle: f32,
}

/// Creates an animation that rotates a 3D object by `angle` radians around `axis`.
pub fn rotate3d(object: Object3D, axis: Vec3, angle: f32) -> Rotate3D {
    Rotate3D {
        object,
        axis,
        angle,
    }
}

impl Animation for Rotate3D {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        if progress <= 0.0 || !self.angle.is_finite() {
            return;
        }
        let axis = self.axis.normalize_or_zero();
        if axis.length_squared() <= 0.0 {
            return;
        }
        let Some(slot) = state.three.meshes.get_mut(self.object.index) else {
            return;
        };
        let start_transform = slot.transform;
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for vertex in &slot.mesh.vertices {
            min = min.min(*vertex);
            max = max.max(*vertex);
        }
        let center = if min.is_finite() && max.is_finite() {
            (min + max) * 0.5
        } else {
            Vec3::ZERO
        };
        let pivot = start_transform.transform_point3(center);
        let rotation = Mat4::from_axis_angle(axis, self.angle * progress);
        let around = Affine3A::from_translation(pivot)
            * Affine3A::from_mat4(rotation)
            * Affine3A::from_translation(-pivot);
        slot.transform = around * start_transform;
    }
}
