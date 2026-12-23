use glam::Vec2;

use crate::anim::Animation;
use crate::scene::SceneState;

/// Animates the 2D camera's center and/or vertical frame height.
pub struct CameraAnimation {
    center: Option<Vec2>,
    frame_height: Option<f32>,
}

/// Moves the camera to `center` and sets the vertical world extent to `frame_height`.
pub fn camera_to(center: Vec2, frame_height: f32) -> CameraAnimation {
    CameraAnimation {
        center: Some(center),
        frame_height: Some(frame_height),
    }
}

/// Pans the camera to `center` while keeping its current zoom.
pub fn pan_to(center: Vec2) -> CameraAnimation {
    CameraAnimation {
        center: Some(center),
        frame_height: None,
    }
}

/// Zooms the camera to a vertical world extent while keeping its current center.
pub fn zoom_to(frame_height: f32) -> CameraAnimation {
    CameraAnimation {
        center: None,
        frame_height: Some(frame_height),
    }
}

impl Animation for CameraAnimation {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        let start = state.camera;
        if let Some(center) = self.center {
            state.camera.center = start.center.lerp(center, progress);
        }
        if let Some(height) = self.frame_height
            && height.is_finite()
            && height > 0.0
        {
            state.camera.frame_height =
                start.frame_height + (height - start.frame_height) * progress;
        }
    }
}
