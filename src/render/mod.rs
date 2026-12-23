mod batch;
mod cache;
mod camera;
mod frame;
mod gpu;
mod pipeline;
mod tess;
#[cfg(feature = "three")]
mod three;

use std::time::Duration;

pub(crate) use batch::render_parallel;
#[cfg(feature = "preview")]
pub(crate) use frame::prepare_frame;
pub use pipeline::Renderer;

/// Timing totals for a rendered frame or animation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderStats {
    /// Number of frames rendered.
    pub frames: usize,
    /// Total CPU time spent evaluating scene state, in milliseconds.
    pub evaluate_ms: f64,
    /// Total CPU time spent tessellating geometry, in milliseconds.
    pub tessellate_ms: f64,
    /// Total time spent in GPU submission and pixel readback, in milliseconds.
    pub gpu_readback_ms: f64,
    /// Total time spent encoding/writing frames, in milliseconds.
    pub encode_ms: f64,
    /// Total wall-clock time for the measured work, in milliseconds.
    pub wall_ms: f64,
}

impl RenderStats {
    pub(crate) fn add_evaluate(&mut self, duration: Duration) {
        self.evaluate_ms += duration.as_secs_f64() * 1000.0;
    }

    pub(crate) fn add_tessellate(&mut self, duration: Duration) {
        self.tessellate_ms += duration.as_secs_f64() * 1000.0;
    }

    pub(crate) fn add_gpu(&mut self, duration: Duration) {
        self.gpu_readback_ms += duration.as_secs_f64() * 1000.0;
    }

    pub(crate) fn add_encode(&mut self, duration: Duration) {
        self.encode_ms += duration.as_secs_f64() * 1000.0;
    }

    /// Formats a human-readable timing summary.
    pub fn summary(&self) -> String {
        let frames = self.frames.max(1) as f64;
        let fps = if self.wall_ms > 0.0 {
            frames * 1000.0 / self.wall_ms
        } else {
            0.0
        };
        format!(
            "frames: {}\nwall: {:.3} ms ({:.2} fps)\nevaluate: {:.3} ms total ({:.3} ms/frame)\ntessellate: {:.3} ms total ({:.3} ms/frame)\ngpu readback: {:.3} ms total ({:.3} ms/frame)\nencoding: {:.3} ms total ({:.3} ms/frame)",
            self.frames,
            self.wall_ms,
            fps,
            self.evaluate_ms,
            self.evaluate_ms / frames,
            self.tessellate_ms,
            self.tessellate_ms / frames,
            self.gpu_readback_ms,
            self.gpu_readback_ms / frames,
            self.encode_ms,
            self.encode_ms / frames,
        )
    }
}

/// A rendered image in row-major RGBA8 order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// RGBA8 pixel data, four bytes per pixel.
    pub rgba: Vec<u8>,
}

impl Frame {
    /// Returns the RGBA color of a pixel, or `None` if out of bounds.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let index = ((y * self.width + x) * 4) as usize;
        self.rgba
            .get(index..index + 4)
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
    }
}
