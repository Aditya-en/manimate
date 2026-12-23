use kurbo::BezPath;

use crate::anim::Animation;
use crate::geometry::partial_path;
use crate::object::AnyId;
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

impl Animation for Create {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        apply_create(state, self.id.index, progress.clamp(0.0, 1.0));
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
}
