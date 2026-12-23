use glam::Mat4;

/// An orthographic 2D camera mapping world units to clip space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Camera2d {
    view_proj: Mat4,
}

impl Camera2d {
    /// Creates a camera whose view covers the given world-space dimensions.
    pub(crate) fn new(frame_width: f32, frame_height: f32) -> Self {
        let view_proj =
            Mat4::from_scale(glam::Vec3::new(2.0 / frame_width, 2.0 / frame_height, 1.0));
        Self { view_proj }
    }

    /// Returns the world-to-clip matrix.
    pub(crate) fn view_proj(&self) -> Mat4 {
        self.view_proj
    }
}
