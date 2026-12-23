//! A Rust library for programmatic math animations.

#![warn(missing_docs)]

mod anim;
mod geometry;
mod graph;
mod layout;
mod object;
mod output;
mod render;
mod scene;
#[cfg(feature = "text")]
mod text;
#[cfg(feature = "three")]
mod three;

pub use anim::{
    All, Animation, CameraAnimation, Create, Eased, Easing, FadeIn, FadeOut, Indicate, Rotate, Seq,
    SetValue, Stagger, Timed, TrackerValues, Transform, TransformMatchingTex, ValueTracker, Write,
    all, always_redraw, camera_to, create, ease_in, ease_in_out, ease_out, fade_in, fade_out,
    indicate, linear, pan_to, rotate, seq, set_value, smooth, stagger, transform,
    transform_matching_tex, write, zoom_to,
};
pub use geometry::{arc, arrow, circle, line, polygon, square};
pub use graph::{Axes, NumberPlane, area, plot};
pub use layout::{Bounds, DOWN, LEFT, ORIGIN, RIGHT, UP};
pub use object::{
    AnyId, Arc, Area, Arrow, Circle, Code, Color, Group, Id, Line, Math, ObjectState, Plot,
    Polygon, Redraw, Shape, Square, Style, Text,
};
pub use render::{Frame, RenderStats, Renderer};
pub use scene::{Camera, Config, MovingCameraScene, Scene, SceneState};
#[cfg(feature = "text")]
pub use text::{code, math, text};
#[cfg(feature = "three")]
pub use three::{Axes3D, Camera3D, Mesh3D, Object3D, Rotate3D, Surface, ThreeDScene, rotate3d};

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
    /// Typst failed to typeset a text, math or code source.
    #[cfg(feature = "text")]
    #[error("typesetting failed: {0}")]
    Text(String),
}

/// A convenient result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Common imports for working with `manimate`.
pub mod prelude {
    pub use crate::{
        All, Animation, AnyId, Arc, Area, Arrow, Axes, BLACK, BLUE, Bounds, Camera,
        CameraAnimation, Circle, Color, Config, Create, DOWN, Eased, Easing, Error, FadeIn,
        FadeOut, Frame, GRAY, GREEN, Group, Id, Indicate, LEFT, Line, MovingCameraScene,
        NumberPlane, ORANGE, ORIGIN, ObjectState, PURPLE, Plot, Polygon, RED, RIGHT, Redraw,
        RenderStats, Renderer, Result, Rotate, Scene, SceneState, Seq, SetValue, Shape, Square,
        Stagger, Style, TRANSPARENT, Timed, TrackerValues, Transform, TransformMatchingTex, UP,
        ValueTracker, WHITE, Write, YELLOW, all, always_redraw, arc, area, arrow, camera_to,
        circle, create, ease_in, ease_in_out, ease_out, fade_in, fade_out, indicate, line, linear,
        pan_to, plot, polygon, rotate, seq, set_value, smooth, square, stagger, transform,
        transform_matching_tex, write, zoom_to,
    };
    #[cfg(feature = "three")]
    pub use crate::{Axes3D, Camera3D, Mesh3D, Object3D, Rotate3D, Surface, ThreeDScene, rotate3d};
    #[cfg(feature = "text")]
    pub use crate::{Code, Math, Text, code, math, text};
}
