use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc as StdArc;

use glam::Affine2;
use kurbo::BezPath;

use crate::layout::PendingLayout;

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

/// One positioned glyph outline with an optional Typst-provided color.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GlyphPath {
    /// Outline in object-local coordinates.
    pub(crate) geometry: BezPath,
    /// Color overriding the object's fill color when present.
    pub(crate) color: Option<Color>,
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

/// A type-erased copiable handle to a scene object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnyId {
    pub(crate) index: usize,
}

impl<T> From<Id<T>> for AnyId {
    fn from(id: Id<T>) -> Self {
        Self { index: id.index }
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
/// Marker type for groups.
#[derive(Clone, Copy, Debug)]
pub struct Group;
/// Marker type for plain Typst text.
#[derive(Clone, Copy, Debug)]
pub struct Text;
/// Marker type for Typst math.
#[derive(Clone, Copy, Debug)]
pub struct Math;
/// Marker type for Typst code blocks.
#[derive(Clone, Copy, Debug)]
pub struct Code;
/// Marker type for plotted curves.
#[derive(Clone, Copy, Debug)]
pub struct Plot;
/// Marker type for filled areas under curves.
#[derive(Clone, Copy, Debug)]
pub struct Area;
/// Marker type for redrawn objects.
#[derive(Clone, Copy, Debug)]
pub struct Redraw;

/// Signature of a redraw callback.
pub(crate) type RedrawCallback =
    StdArc<dyn Fn(&crate::anim::TrackerValues<'_>) -> Shape<Redraw> + Send + Sync>;

/// A redraw callback evaluated from tracker values each frame.
#[derive(Clone)]
pub(crate) struct RedrawFn(pub(crate) RedrawCallback);

impl fmt::Debug for RedrawFn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RedrawFn")
    }
}

/// The state of one object: its geometry, style and local transform.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectState {
    /// Path geometry in object-local coordinates.
    pub geometry: BezPath,
    /// Fill, stroke and opacity settings.
    pub style: Style,
    /// Local affine transform.
    pub transform: Affine2,
    pub(crate) children: Vec<usize>,
    pub(crate) glyphs: Vec<GlyphPath>,
}

impl ObjectState {
    pub(crate) fn new(
        geometry: BezPath,
        style: Style,
        transform: Affine2,
        children: Vec<usize>,
        glyphs: Vec<GlyphPath>,
    ) -> Self {
        Self {
            geometry,
            style,
            transform,
            children,
            glyphs,
        }
    }
}

/// A vector shape or group before it is added to a scene.
#[derive(Clone, Debug)]
pub struct Shape<T> {
    pub(crate) geometry: BezPath,
    pub(crate) style: Style,
    pub(crate) transform: Affine2,
    pub(crate) children: Vec<usize>,
    pub(crate) glyphs: Vec<GlyphPath>,
    pub(crate) layout: Option<PendingLayout>,
    pub(crate) redraw: Option<RedrawFn>,
    marker: PhantomData<fn() -> T>,
}

impl<T> Shape<T> {
    pub(crate) fn new(geometry: BezPath) -> Self {
        Self {
            geometry,
            style: Style::default(),
            transform: Affine2::IDENTITY,
            children: Vec::new(),
            glyphs: Vec::new(),
            layout: None,
            redraw: None,
            marker: PhantomData,
        }
    }

    /// Sets the fill color.
    pub fn fill(mut self, color: Color) -> Self {
        self.style.fill = Some(color);
        for glyph in &mut self.glyphs {
            glyph.color = None;
        }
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

    /// Uniformly scales the shape by `factor` about the origin.
    pub fn scale(mut self, factor: f32) -> Self {
        if factor.is_finite() {
            self.transform = Affine2::from_scale(glam::Vec2::splat(factor)) * self.transform;
        }
        self
    }

    /// Places this shape next to `target` in `direction` with a default gap.
    pub fn next_to(mut self, target: impl Into<AnyId>, direction: glam::Vec2) -> Self {
        self.layout = Some(PendingLayout::NextTo {
            target: target.into(),
            direction,
        });
        self
    }

    /// Aligns this shape with `target` according to `direction`.
    pub fn align_to(mut self, target: impl Into<AnyId>, direction: glam::Vec2) -> Self {
        self.layout = Some(PendingLayout::AlignTo {
            target: target.into(),
            direction,
        });
        self
    }

    pub(crate) fn into_parts(self) -> (ObjectState, Option<PendingLayout>) {
        let object = ObjectState::new(
            self.geometry,
            self.style,
            self.transform,
            self.children,
            self.glyphs,
        );
        (object, self.layout)
    }

    #[cfg(feature = "text")]
    pub(crate) fn from_text(geometry: BezPath, glyphs: Vec<GlyphPath>, fill: Color) -> Shape<T> {
        let style = Style {
            fill: Some(fill),
            stroke: None,
            ..Style::default()
        };
        Shape {
            geometry,
            style,
            transform: Affine2::IDENTITY,
            children: Vec::new(),
            glyphs,
            layout: None,
            redraw: None,
            marker: PhantomData,
        }
    }

    pub(crate) fn from_object(object: ObjectState) -> Shape<T> {
        Shape {
            geometry: object.geometry,
            style: object.style,
            transform: object.transform,
            children: object.children,
            glyphs: object.glyphs,
            layout: None,
            redraw: None,
            marker: PhantomData,
        }
    }
}
