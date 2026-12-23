use glam::{Mat4, Vec3};

/// A perspective 3D camera looking from `position` at `target`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera3D {
    /// Camera position in world coordinates.
    pub position: Vec3,
    /// Point the camera looks at.
    pub target: Vec3,
    /// Up vector used to orient the view.
    pub up: Vec3,
    /// Vertical field of view in radians.
    pub fov_y: f32,
}

impl Camera3D {
    /// Creates a camera at `position` looking at `target` with a 45 degree field of view.
    pub fn new(position: Vec3, target: Vec3) -> Self {
        Self {
            position,
            target,
            up: Vec3::Z,
            fov_y: std::f32::consts::FRAC_PI_4,
        }
    }

    /// Returns the combined view-projection matrix for the given aspect ratio.
    pub(crate) fn view_proj(&self, aspect: f32) -> Mat4 {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        let fov = if self.fov_y.is_finite() && self.fov_y > 0.0 && self.fov_y < std::f32::consts::PI
        {
            self.fov_y
        } else {
            std::f32::consts::FRAC_PI_4
        };
        let up = if self.up.length_squared() > 1e-12 {
            self.up
        } else {
            Vec3::Z
        };
        glam::camera::rh::proj::directx::perspective(fov, aspect, 0.1, 100.0)
            * glam::camera::rh::view::look_at_mat4(self.position, self.target, up)
    }
}

impl Default for Camera3D {
    fn default() -> Self {
        Self::new(Vec3::new(0.0, -8.0, 5.0), Vec3::ZERO)
    }
}
