use glam::{Affine2, Mat2, Vec2};

use crate::anim::Animation;
use crate::geometry::morph_paths;
use crate::layout::{Bounds, bounds_of};
use crate::object::{AnyId, Color, ObjectState, Shape, Style};
use crate::scene::SceneState;

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn lerp_optional_color(a: Option<Color>, b: Option<Color>, t: f32) -> Option<Color> {
    match (a, b) {
        (Some(a), Some(b)) => Some(lerp_color(a, b, t)),
        (None, Some(b)) => Some(Color { a: b.a * t, ..b }),
        (Some(a), None) => Some(Color {
            a: a.a * (1.0 - t),
            ..a
        }),
        (None, None) => None,
    }
}

fn lerp_style(a: Style, b: Style, t: f32) -> Style {
    Style {
        fill: lerp_optional_color(a.fill, b.fill, t),
        stroke: lerp_optional_color(a.stroke, b.stroke, t),
        stroke_width: a.stroke_width + (b.stroke_width - a.stroke_width) * t,
        opacity: a.opacity + (b.opacity - a.opacity) * t,
        z_index: if t >= 1.0 { b.z_index } else { a.z_index },
    }
}

fn lerp_affine(a: Affine2, b: Affine2, t: f32) -> Affine2 {
    let matrix2 = Mat2::from_cols(
        a.matrix2.x_axis.lerp(b.matrix2.x_axis, t),
        a.matrix2.y_axis.lerp(b.matrix2.y_axis, t),
    );
    Affine2::from_mat2_translation(matrix2, a.translation.lerp(b.translation, t))
}

/// Morphs an object's geometry and style into a target shape.
pub struct Transform {
    id: AnyId,
    target: ObjectState,
}

/// Creates a [`Transform`] animation from an object into a target shape.
pub fn transform<U>(id: impl Into<AnyId>, target: Shape<U>) -> Transform {
    let (target, _) = target.into_parts();
    Transform {
        id: id.into(),
        target,
    }
}

impl Animation for Transform {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        if progress <= 0.0 {
            return;
        }
        let Some(object) = state.object_at_mut(self.id.index) else {
            return;
        };
        if progress >= 1.0 {
            object.geometry = self.target.geometry.clone();
            object.style = self.target.style;
            object.transform = self.target.transform;
            return;
        }
        let start_geometry = object.geometry.clone();
        let start_style = object.style;
        let start_transform = object.transform;
        object.geometry = morph_paths(&start_geometry, &self.target.geometry, progress);
        object.style = lerp_style(start_style, self.target.style, progress);
        object.transform = lerp_affine(start_transform, self.target.transform, progress);
    }
}

/// Rotates an object around a pivot point.
pub struct Rotate {
    id: AnyId,
    angle: f32,
    about: Option<Vec2>,
}

/// Creates a [`Rotate`] animation by `angle` radians.
pub fn rotate(id: impl Into<AnyId>, angle: f32) -> Rotate {
    Rotate {
        id: id.into(),
        angle,
        about: None,
    }
}

impl Rotate {
    /// Sets the rotation pivot; defaults to the object's bounding-box center.
    pub fn about(mut self, point: Vec2) -> Self {
        self.about = Some(point);
        self
    }
}

impl Animation for Rotate {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        if progress <= 0.0 {
            return;
        }
        let pivot = self.about.unwrap_or_else(|| {
            bounds_of(state, self.id.index)
                .map(Bounds::center)
                .unwrap_or(Vec2::ZERO)
        });
        let Some(object) = state.object_at_mut(self.id.index) else {
            return;
        };
        let rotation = Affine2::from_translation(pivot)
            * Affine2::from_mat2(Mat2::from_angle(self.angle * progress))
            * Affine2::from_translation(-pivot);
        object.transform = rotation * object.transform;
    }
}

/// Briefly scales an object up and back down to indicate it.
pub struct Indicate {
    id: AnyId,
    scale: f32,
}

/// Creates an [`Indicate`] animation for an object.
pub fn indicate(id: impl Into<AnyId>) -> Indicate {
    Indicate {
        id: id.into(),
        scale: 1.2,
    }
}

impl Indicate {
    /// Sets the peak scale factor.
    pub fn scale(mut self, factor: f32) -> Self {
        self.scale = factor;
        self
    }
}

impl Animation for Indicate {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        if progress <= 0.0 || progress >= 1.0 {
            return;
        }
        let pivot = bounds_of(state, self.id.index)
            .map(Bounds::center)
            .unwrap_or(Vec2::ZERO);
        let factor = 1.0 + (self.scale - 1.0) * (progress * std::f32::consts::PI).sin();
        let Some(object) = state.object_at_mut(self.id.index) else {
            return;
        };
        let scaling = Affine2::from_translation(pivot)
            * Affine2::from_scale(Vec2::splat(factor))
            * Affine2::from_translation(-pivot);
        object.transform = scaling * object.transform;
    }
}
