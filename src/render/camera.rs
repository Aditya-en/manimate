use glam::Mat4;

/// An orthographic 2D camera mapping world units to clip space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Camera2d {
    view_proj: Mat4,
}

impl Camera2d {
    /// Creates a camera looking at `center` with the given world-space extents.
    pub(crate) fn centered(center: glam::Vec2, frame_width: f32, frame_height: f32) -> Self {
        let sx = 2.0 / frame_width;
        let sy = 2.0 / frame_height;
        let view_proj =
            Mat4::from_translation(glam::Vec3::new(-center.x * sx, -center.y * sy, 0.0))
                * Mat4::from_scale(glam::Vec3::new(sx, sy, 1.0));
        Self { view_proj }
    }

    /// Returns the world-to-clip matrix.
    pub(crate) fn view_proj(&self) -> Mat4 {
        self.view_proj
    }
}
