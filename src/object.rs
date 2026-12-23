use std::fmt;
use std::marker::PhantomData;

use glam::Affine2;
use kurbo::BezPath;

/// An RGBA color with components in the range 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// Red component.
    pub r: f32,
    /// Green component.
    pub g: f32,
    /// Blue component.
    pub b: f32,
    /// Alpha component.
    pub a: f32,
}

impl Color {
    /// Creates an opaque color from red, green and blue components.
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// Creates a color from red, green, blue and alpha components.
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates a color from 8-bit red, green, blue and alpha components.
    pub const fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    /// The Manim blue.
    pub const BLUE: Self = Self::from_rgba8(88, 196, 221, 255);
    /// The Manim red.
    pub const RED: Self = Self::from_rgba8(252, 98, 85, 255);
    /// The Manim green.
    pub const GREEN: Self = Self::from_rgba8(131, 193, 103, 255);
    /// Yellow.
    pub const YELLOW: Self = Self::from_rgba8(255, 255, 0, 255);
    /// Orange.
    pub const ORANGE: Self = Self::from_rgba8(255, 134, 47, 255);
    /// Purple.
    pub const PURPLE: Self = Self::from_rgba8(154, 114, 172, 255);
    /// White.
    pub const WHITE: Self = Self::from_rgba8(255, 255, 255, 255);
    /// Black.
    pub const BLACK: Self = Self::from_rgba8(0, 0, 0, 255);
    /// Gray.
    pub const GRAY: Self = Self::from_rgba8(192, 192, 192, 255);
    /// Fully transparent.
    pub const TRANSPARENT: Self = Self::from_rgba8(0, 0, 0, 0);
}

/// Fill, stroke and ordering settings for a vector object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Fill color, or `None` for an unfilled shape.
    pub fill: Option<Color>,
    /// Stroke color, or `None` for no outline.
    pub stroke: Option<Color>,
    /// Stroke width in world units.
    pub stroke_width: f32,
    /// Overall opacity multiplier.
    pub opacity: f32,
    /// Painter's order key; larger values draw on top.
    pub z_index: i32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            fill: None,
            stroke: Some(Color::WHITE),
            stroke_width: 0.04,
            opacity: 1.0,
            z_index: 0,
        }
    }
}

/// A copiable typed handle to an object in a [`crate::Scene`].
pub struct Id<T> {
    pub(crate) index: usize,
    marker: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    pub(crate) fn new(index: usize) -> Self {
        Self {
            index,
            marker: PhantomData,
        }
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl<T> Eq for Id<T> {}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Id").field(&self.index).finish()
    }
}

/// Marker type for circles.
#[derive(Clone, Copy, Debug)]
pub struct Circle;
/// Marker type for squares.
#[derive(Clone, Copy, Debug)]
pub struct Square;
/// Marker type for lines.
#[derive(Clone, Copy, Debug)]
pub struct Line;
/// Marker type for arrows.
#[derive(Clone, Copy, Debug)]
pub struct Arrow;
/// Marker type for polygons.
#[derive(Clone, Copy, Debug)]
pub struct Polygon;
/// Marker type for arcs.
#[derive(Clone, Copy, Debug)]
pub struct Arc;

/// A vector shape before it is added to a scene.
#[derive(Clone, Debug)]
pub struct Shape<T> {
    pub(crate) geometry: BezPath,
    pub(crate) style: Style,
    pub(crate) transform: Affine2,
    marker: PhantomData<fn() -> T>,
}

impl<T> Shape<T> {
    pub(crate) fn new(geometry: BezPath) -> Self {
        Self {
            geometry,
            style: Style::default(),
            transform: Affine2::IDENTITY,
            marker: PhantomData,
        }
    }

    /// Sets the fill color.
    pub fn fill(mut self, color: Color) -> Self {
        self.style.fill = Some(color);
        self
    }

    /// Sets the stroke color.
    pub fn stroke(mut self, color: Color) -> Self {
        self.style.stroke = Some(color);
        self
    }

    /// Removes the stroke.
    pub fn no_stroke(mut self) -> Self {
        self.style.stroke = None;
        self
    }

    /// Sets the stroke width in world units.
    pub fn stroke_width(mut self, width: f32) -> Self {
        self.style.stroke_width = width;
        self
    }

    /// Sets the overall opacity.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.style.opacity = opacity;
        self
    }

    /// Sets the painter's order key.
    pub fn z_index(mut self, z_index: i32) -> Self {
        self.style.z_index = z_index;
        self
    }

    /// Applies an affine transform to the shape.
    pub fn transform(mut self, transform: Affine2) -> Self {
        self.transform = transform * self.transform;
        self
    }

    /// Translates the shape by an offset in world units.
    pub fn translate(mut self, offset: glam::Vec2) -> Self {
        self.transform = Affine2::from_translation(offset) * self.transform;
        self
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Object {
    pub(crate) geometry: BezPath,
    pub(crate) style: Style,
    pub(crate) transform: Affine2,
}

impl<T> From<Shape<T>> for Object {
    fn from(shape: Shape<T>) -> Self {
        Self {
            geometry: shape.geometry,
            style: shape.style,
            transform: shape.transform,
        }
    }
}
