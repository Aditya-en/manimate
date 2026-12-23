use std::time::{Duration, Instant};

use crate::render::camera::Camera2d;
use crate::render::tess::{Mesh, tessellate_state};
#[cfg(feature = "three")]
use crate::render::three::{ThreeMesh, tessellate_three};
use crate::{Config, Result, Scene};

/// CPU-prepared geometry and camera matrices for one frame.
pub(crate) struct PreparedFrame {
    pub(crate) mesh: Mesh,
    #[cfg(feature = "three")]
    pub(crate) three_mesh: ThreeMesh,
    pub(crate) matrix_2d: [f32; 16],
    #[cfg(feature = "three")]
    pub(crate) matrix_3d: [f32; 16],
    pub(crate) evaluate_time: Duration,
    pub(crate) tessellate_time: Duration,
}

/// Evaluates and tessellates a scene at one time without touching the GPU.
pub(crate) fn prepare_frame(scene: &Scene, config: &Config, time: f32) -> Result<PreparedFrame> {
    let evaluate_start = Instant::now();
    let state = scene.evaluate(time);
    let evaluate_time = evaluate_start.elapsed();

    let camera_state = state.camera();
    let frame_height = camera_state.frame_height;
    let frame_width = frame_height * config.width as f32 / config.height as f32;
    let camera = Camera2d::centered(camera_state.center, frame_width, frame_height);
    let matrix_2d = camera.view_proj().to_cols_array();
    let pixels_per_world = if frame_height.is_finite() && frame_height > 0.0 {
        config.height as f32 / frame_height
    } else {
        1.0
    };

    let tessellate_start = Instant::now();
    let mesh = tessellate_state(&state, pixels_per_world)?;
    #[cfg(feature = "three")]
    let three_mesh = tessellate_three(&state);
    let tessellate_time = tessellate_start.elapsed();

    #[cfg(feature = "three")]
    let matrix_3d = {
        let aspect = config.width as f32 / config.height as f32;
        state.camera3d().view_proj(aspect).to_cols_array()
    };

    Ok(PreparedFrame {
        mesh,
        #[cfg(feature = "three")]
        three_mesh,
        matrix_2d,
        #[cfg(feature = "three")]
        matrix_3d,
        evaluate_time,
        tessellate_time,
    })
}
