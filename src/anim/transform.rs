use glam::{Affine2, Mat2, Vec2};
use kurbo::{BezPath, PathEl, Shape as _};

use crate::anim::Animation;
use crate::geometry::{combine_paths, morph_paths, transformed_path};
use crate::layout::{Bounds, bounds_of};
use crate::object::{AnyId, Color, GlyphPath, ObjectState, Shape, Style};
use crate::scene::SceneState;

pub(crate) fn lerp_color(a: Color, b: Color, t: f32) -> Color {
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
            object.glyphs = self.target.glyphs.clone();
            return;
        }
        let start_geometry = object.geometry.clone();
        let start_style = object.style;
        let start_transform = object.transform;
        object.geometry = morph_paths(&start_geometry, &self.target.geometry, progress);
        object.style = lerp_style(start_style, self.target.style, progress);
        object.transform = lerp_affine(start_transform, self.target.transform, progress);
        object.glyphs.clear();
    }

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, false)]
    }
}

fn glyph_signature(path: &BezPath) -> Vec<f32> {
    let rect = path.bounding_box();
    let center = Vec2::new(
        ((rect.x0 + rect.x1) * 0.5) as f32,
        ((rect.y0 + rect.y1) * 0.5) as f32,
    );
    let scale = (rect.width() as f32).max(rect.height() as f32).max(1e-4);
    let mut out = Vec::new();
    for element in path.iter() {
        let (points, tag) = match element {
            PathEl::MoveTo(p) => (vec![p], 0.0),
            PathEl::LineTo(p) => (vec![p], 1.0),
            PathEl::QuadTo(c, p) => (vec![c, p], 2.0),
            PathEl::CurveTo(c1, c2, p) => (vec![c1, c2, p], 3.0),
            PathEl::ClosePath => (vec![], 4.0),
        };
        out.push(tag);
        for point in points {
            out.push((point.x as f32 - center.x) / scale);
            out.push((point.y as f32 - center.y) / scale);
        }
    }
    out
}

fn glyph_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return f32::INFINITY;
    }
    if a.is_empty() {
        return 0.0;
    }
    let total: f32 = a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum();
    total / a.len() as f32
}

fn match_glyphs(
    sources: &[GlyphPath],
    targets: &[GlyphPath],
) -> (Vec<(usize, usize)>, Vec<usize>, Vec<usize>) {
    let source_signatures: Vec<Vec<f32>> = sources
        .iter()
        .map(|glyph| glyph_signature(&glyph.geometry))
        .collect();
    let target_signatures: Vec<Vec<f32>> = targets
        .iter()
        .map(|glyph| glyph_signature(&glyph.geometry))
        .collect();
    let mut candidates = Vec::new();
    for (source_index, source_signature) in source_signatures.iter().enumerate() {
        for (target_index, target_signature) in target_signatures.iter().enumerate() {
            let distance = glyph_distance(source_signature, target_signature);
            if distance < 0.08 {
                candidates.push((distance, source_index, target_index));
            }
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used_sources = vec![false; sources.len()];
    let mut used_targets = vec![false; targets.len()];
    let mut matched = Vec::new();
    for (_, source_index, target_index) in candidates {
        if !used_sources[source_index] && !used_targets[target_index] {
            used_sources[source_index] = true;
            used_targets[target_index] = true;
            matched.push((source_index, target_index));
        }
    }
    let unmatched_sources = used_sources
        .iter()
        .enumerate()
        .filter(|(_, used)| !**used)
        .map(|(index, _)| index)
        .collect();
    let unmatched_targets = used_targets
        .iter()
        .enumerate()
        .filter(|(_, used)| !**used)
        .map(|(index, _)| index)
        .collect();
    (matched, unmatched_sources, unmatched_targets)
}

fn glyph_center(path: &BezPath) -> Vec2 {
    let rect = path.bounding_box();
    Vec2::new(
        ((rect.x0 + rect.x1) * 0.5) as f32,
        ((rect.y0 + rect.y1) * 0.5) as f32,
    )
}

fn scale_about(center: Vec2, factor: f32) -> Affine2 {
    Affine2::from_translation(center)
        * Affine2::from_scale(Vec2::new(factor, factor))
        * Affine2::from_translation(-center)
}

fn effective_color(glyph: &GlyphPath, fallback: Style) -> Color {
    glyph.color.or(fallback.fill).unwrap_or(Color::WHITE)
}

/// Morphs between text-like objects, matching glyphs by their shape.
pub struct TransformMatchingTex {
    id: AnyId,
    target: ObjectState,
}

/// Creates a [`TransformMatchingTex`] animation matching source glyphs to target glyphs.
pub fn transform_matching_tex<U>(id: impl Into<AnyId>, target: Shape<U>) -> TransformMatchingTex {
    let (target, _) = target.into_parts();
    TransformMatchingTex {
        id: id.into(),
        target,
    }
}

impl Animation for TransformMatchingTex {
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
            object.glyphs = self.target.glyphs.clone();
            return;
        }
        let start_style = object.style;
        let start_transform = object.transform;
        let start_geometry = object.geometry.clone();
        if object.glyphs.is_empty() || self.target.glyphs.is_empty() {
            object.geometry = morph_paths(&start_geometry, &self.target.geometry, progress);
            object.style = lerp_style(start_style, self.target.style, progress);
            object.transform = lerp_affine(start_transform, self.target.transform, progress);
            object.glyphs.clear();
            return;
        }
        let sources = object.glyphs.clone();
        let targets = self.target.glyphs.clone();
        let (matched, unmatched_sources, unmatched_targets) = match_glyphs(&sources, &targets);
        let mut result = Vec::new();
        for (source_index, target_index) in matched {
            let source = &sources[source_index];
            let target = &targets[target_index];
            result.push(GlyphPath {
                geometry: morph_paths(&source.geometry, &target.geometry, progress),
                color: Some(lerp_color(
                    effective_color(source, start_style),
                    effective_color(target, self.target.style),
                    progress,
                )),
            });
        }
        for source_index in unmatched_sources {
            let source = &sources[source_index];
            let center = glyph_center(&source.geometry);
            result.push(GlyphPath {
                geometry: transformed_path(
                    &source.geometry,
                    scale_about(center, (1.0 - progress).max(0.0)),
                ),
                color: Some(effective_color(source, start_style)),
            });
        }
        for target_index in unmatched_targets {
            let target = &targets[target_index];
            let center = glyph_center(&target.geometry);
            result.push(GlyphPath {
                geometry: transformed_path(&target.geometry, scale_about(center, progress)),
                color: Some(effective_color(target, self.target.style)),
            });
        }
        let paths: Vec<BezPath> = result.iter().map(|glyph| glyph.geometry.clone()).collect();
        object.geometry = combine_paths(&paths);
        object.glyphs = result;
        object.style = lerp_style(start_style, self.target.style, progress);
        object.transform = lerp_affine(start_transform, self.target.transform, progress);
    }

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, false)]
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

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, false)]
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

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, false)]
    }
}
