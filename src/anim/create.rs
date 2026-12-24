use kurbo::BezPath;

use crate::anim::Animation;
use crate::geometry::{combine_paths, partial_path};
use crate::object::{AnyId, GlyphPath};
use crate::scene::SceneState;

/// Reveals an object's path progressively.
pub struct Create {
    id: AnyId,
}

/// Creates a [`Create`] animation for an object.
pub fn create(id: impl Into<AnyId>) -> Create {
    Create { id: id.into() }
}

fn apply_create(state: &mut SceneState, index: usize, progress: f32) {
    let Some(object) = state.object_at(index) else {
        return;
    };
    if !object.children.is_empty() {
        let children = object.children.clone();
        for child in children {
            apply_create(state, child, progress);
        }
        return;
    }
    if !object.glyphs.is_empty() {
        let glyphs = object
            .glyphs
            .iter()
            .map(|glyph| GlyphPath {
                geometry: partial_path(&glyph.geometry, progress),
                color: glyph.color,
            })
            .collect::<Vec<_>>();
        let geometry = combine_paths(
            &glyphs
                .iter()
                .map(|glyph| glyph.geometry.clone())
                .collect::<Vec<_>>(),
        );
        if let Some(object) = state.object_at_mut(index) {
            object.geometry = geometry;
            object.glyphs = glyphs;
        }
        return;
    }
    let geometry = if progress <= 0.0 {
        BezPath::new()
    } else if progress >= 1.0 {
        object.geometry.clone()
    } else {
        partial_path(&object.geometry, progress)
    };
    if let Some(object) = state.object_at_mut(index) {
        object.geometry = geometry;
    }
}

fn apply_write(state: &mut SceneState, index: usize, progress: f32) {
    let Some(object) = state.object_at(index) else {
        return;
    };
    if !object.children.is_empty() {
        let children = object.children.clone();
        let count = children.len() as f32;
        for (position, child) in children.into_iter().enumerate() {
            let local = (progress * count - position as f32).clamp(0.0, 1.0);
            apply_write(state, child, local);
        }
        return;
    }
    if object.glyphs.is_empty() {
        apply_create(state, index, progress);
        return;
    }
    let scaled = progress * object.glyphs.len() as f32;
    let glyphs = object
        .glyphs
        .iter()
        .enumerate()
        .map(|(position, glyph)| {
            let local = (scaled - position as f32).clamp(0.0, 1.0);
            GlyphPath {
                geometry: if local <= 0.0 {
                    BezPath::new()
                } else if local >= 1.0 {
                    glyph.geometry.clone()
                } else {
                    partial_path(&glyph.geometry, local)
                },
                color: glyph.color,
            }
        })
        .collect::<Vec<_>>();
    let geometry = combine_paths(
        &glyphs
            .iter()
            .map(|glyph| glyph.geometry.clone())
            .collect::<Vec<_>>(),
    );
    if let Some(object) = state.object_at_mut(index) {
        object.geometry = geometry;
        object.glyphs = glyphs;
    }
}

impl Animation for Create {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        apply_create(state, self.id.index, progress.clamp(0.0, 1.0));
    }

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, true)]
    }
}

/// Writes text glyph by glyph, or reveals shapes like [`Create`].
pub struct Write {
    id: AnyId,
}

/// Creates a [`Write`] animation for an object.
pub fn write(id: impl Into<AnyId>) -> Write {
    Write { id: id.into() }
}

impl Animation for Write {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        apply_write(state, self.id.index, progress.clamp(0.0, 1.0));
    }

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, true)]
    }
}

/// Fades an object in from transparent to opaque.
pub struct FadeIn {
    id: AnyId,
}

/// Creates a [`FadeIn`] animation for an object.
pub fn fade_in(id: impl Into<AnyId>) -> FadeIn {
    FadeIn { id: id.into() }
}

impl Animation for FadeIn {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        if let Some(object) = state.object_at_mut(self.id.index) {
            let start_opacity = object.style.opacity;
            object.style.opacity = start_opacity * progress;
        }
    }

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, true)]
    }
}

/// Fades an object out to transparent.
pub struct FadeOut {
    id: AnyId,
}

/// Creates a [`FadeOut`] animation for an object.
pub fn fade_out(id: impl Into<AnyId>) -> FadeOut {
    FadeOut { id: id.into() }
}

impl Animation for FadeOut {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        if let Some(object) = state.object_at_mut(self.id.index) {
            let start_opacity = object.style.opacity;
            object.style.opacity = start_opacity * (1.0 - progress);
        }
    }

    fn intro_targets(&self) -> Vec<(AnyId, f32, bool)> {
        vec![(self.id, 0.0, false)]
    }
}
