//! A Rust library for programmatic math animations.

#![warn(missing_docs)]

mod geometry;
mod object;
mod output;
mod render;
mod scene;

pub use geometry::{arc, arrow, circle, line, polygon, square};
pub use object::{Arc, Arrow, Circle, Color, Id, Line, Polygon, Shape, Square, Style};
pub use render::{Frame, Renderer};
pub use scene::{Config, Scene};

/// The Manim blue.
pub const BLUE: Color = Color::BLUE;
/// The Manim red.
pub const RED: Color = Color::RED;
/// The Manim green.
pub const GREEN: Color = Color::GREEN;
/// Yellow.
pub const YELLOW: Color = Color::YELLOW;
/// Orange.
pub const ORANGE: Color = Color::ORANGE;
/// Purple.
pub const PURPLE: Color = Color::PURPLE;
/// White.
pub const WHITE: Color = Color::WHITE;
/// Black.
pub const BLACK: Color = Color::BLACK;
/// Gray.
pub const GRAY: Color = Color::GRAY;
/// Fully transparent.
pub const TRANSPARENT: Color = Color::TRANSPARENT;

/// The crate's error type.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No suitable GPU adapter was available.
    #[error("no suitable GPU adapter found: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    /// Creating the GPU device failed.
    #[error("failed to create GPU device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    /// Tessellating a shape failed.
    #[error("tessellation failed: {0}")]
    Tessellation(#[from] lyon::tessellation::TessellationError),
    /// Reading pixels back from the GPU failed.
    #[error("GPU readback failed")]
    Readback,
    /// A file operation failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Encoding a PNG failed.
    #[error("PNG encoding error: {0}")]
    Png(#[from] png::EncodingError),
    /// Decoding a PNG failed.
    #[error("PNG decoding error: {0}")]
    PngDecoding(#[from] png::DecodingError),
    /// `ffmpeg` is not installed or not on `PATH`.
    #[error("ffmpeg was not found on PATH; install ffmpeg to render MP4 video")]
    FfmpegNotFound,
    /// `ffmpeg` exited with an error.
    #[error("ffmpeg failed: {0}")]
    FfmpegFailed(String),
    /// An argument or configuration value was invalid.
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

/// A convenient result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Common imports for working with `manimate`.
pub mod prelude {
    pub use crate::{
        Arc, Arrow, BLACK, BLUE, Circle, Color, Config, Error, Frame, GRAY, GREEN, Id, Line,
        ORANGE, PURPLE, Polygon, RED, Renderer, Result, Scene, Shape, Square, Style, TRANSPARENT,
        WHITE, YELLOW, arc, arrow, circle, line, polygon, square,
    };
}
