use glam::{Affine2, Vec2};
use kurbo::Shape as _;

use crate::geometry::transformed_path;
use crate::object::AnyId;
use crate::scene::SceneState;

/// World-space unit vector pointing up.
pub const UP: Vec2 = Vec2::new(0.0, 1.0);
/// World-space unit vector pointing down.
pub const DOWN: Vec2 = Vec2::new(0.0, -1.0);
/// World-space unit vector pointing right.
pub const RIGHT: Vec2 = Vec2::new(1.0, 0.0);
/// World-space unit vector pointing left.
pub const LEFT: Vec2 = Vec2::new(-1.0, 0.0);
/// The world-space origin.
pub const ORIGIN: Vec2 = Vec2::ZERO;

pub(crate) const DEFAULT_BUFF: f32 = 0.5;

/// An axis-aligned world-space bounding box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Minimum corner (left, bottom).
    pub min: Vec2,
    /// Maximum corner (right, top).
    pub max: Vec2,
}

impl Bounds {
    /// Returns the width of the box.
    pub fn width(self) -> f32 {
        self.max.x - self.min.x
    }

    /// Returns the height of the box.
    pub fn height(self) -> f32 {
        self.max.y - self.min.y
    }

    /// Returns the center of the box.
    pub fn center(self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
}

/// A layout requested on a shape before it is added to a scene.
#[derive(Clone, Debug)]
pub(crate) enum PendingLayout {
    NextTo { target: AnyId, direction: Vec2 },
    AlignTo { target: AnyId, direction: Vec2 },
}

pub(crate) fn path_bounds(path: &kurbo::BezPath, transform: Affine2) -> Option<Bounds> {
    path.iter().next()?;
    let transformed = transformed_path(path, transform);
    let rect = transformed.bounding_box();
    if !rect.is_finite() {
        return None;
    }
    Some(Bounds {
        min: Vec2::new(rect.x0 as f32, rect.y0 as f32),
        max: Vec2::new(rect.x1 as f32, rect.y1 as f32),
    })
}

fn object_bounds(state: &SceneState, index: usize, parent_transform: Affine2) -> Option<Bounds> {
    let object = state.object_at(index)?;
    let world = parent_transform * object.transform;
    let mut bounds = path_bounds(&object.geometry, world);
    for &child in &object.children {
        if let Some(child_bounds) = object_bounds(state, child, world) {
            bounds = Some(match bounds {
                Some(existing) => existing.union(child_bounds),
                None => child_bounds,
            });
        }
    }
    bounds
}

pub(crate) fn bounds_of(state: &SceneState, index: usize) -> Option<Bounds> {
    object_bounds(state, index, Affine2::IDENTITY)
}

fn translate(state: &mut SceneState, index: usize, offset: Vec2) {
    if let Some(object) = state.object_at_mut(index) {
        object.transform = Affine2::from_translation(offset) * object.transform;
    }
}

pub(crate) fn next_to(
    state: &mut SceneState,
    moving: usize,
    target: usize,
    direction: Vec2,
    buff: f32,
) {
    let Some(moving_bounds) = bounds_of(state, moving) else {
        return;
    };
    let Some(target_bounds) = bounds_of(state, target) else {
        return;
    };
    let direction = direction.normalize_or_zero();
    let mut shift = Vec2::ZERO;
    if direction.x > 0.0 {
        shift.x = target_bounds.max.x + buff * direction.x - moving_bounds.min.x;
    } else if direction.x < 0.0 {
        shift.x = target_bounds.min.x + buff * direction.x - moving_bounds.max.x;
    }
    if direction.y > 0.0 {
        shift.y = target_bounds.max.y + buff * direction.y - moving_bounds.min.y;
    } else if direction.y < 0.0 {
        shift.y = target_bounds.min.y + buff * direction.y - moving_bounds.max.y;
    }
    translate(state, moving, shift);
}

pub(crate) fn align_to(state: &mut SceneState, moving: usize, target: usize, direction: Vec2) {
    let Some(moving_bounds) = bounds_of(state, moving) else {
        return;
    };
    let Some(target_bounds) = bounds_of(state, target) else {
        return;
    };
    let moving_center = moving_bounds.center();
    let target_center = target_bounds.center();
    let mut shift = Vec2::ZERO;
    if direction.x < 0.0 {
        shift.x = target_bounds.min.x - moving_bounds.min.x;
    } else if direction.x > 0.0 {
        shift.x = target_bounds.max.x - moving_bounds.max.x;
    } else {
        shift.x = target_center.x - moving_center.x;
    }
    if direction.y < 0.0 {
        shift.y = target_bounds.min.y - moving_bounds.min.y;
    } else if direction.y > 0.0 {
        shift.y = target_bounds.max.y - moving_bounds.max.y;
    } else {
        shift.y = target_center.y - moving_center.y;
    }
    translate(state, moving, shift);
}

pub(crate) fn arrange(state: &mut SceneState, group: usize, direction: Vec2, buff: f32) {
    let Some(children) = state.object_at(group).map(|object| object.children.clone()) else {
        return;
    };
    let Some(old_center) = bounds_of(state, group).map(Bounds::center) else {
        return;
    };
    let direction = direction.normalize_or_zero();
    if direction == Vec2::ZERO {
        return;
    }
    let horizontal = direction.x.abs() >= direction.y.abs();
    let mut previous: Option<Bounds> = None;
    for child in children {
        let Some(current) = bounds_of(state, child) else {
            continue;
        };
        let current_center = current.center();
        let mut offset = Vec2::ZERO;
        if horizontal {
            offset.y = old_center.y - current_center.y;
            if let Some(prev) = previous {
                if direction.x > 0.0 {
                    offset.x = prev.max.x + buff - current.min.x;
                } else {
                    offset.x = prev.min.x - buff - current.max.x;
                }
            }
        } else {
            offset.x = old_center.x - current_center.x;
            if let Some(prev) = previous {
                if direction.y > 0.0 {
                    offset.y = prev.max.y + buff - current.min.y;
                } else {
                    offset.y = prev.min.y - buff - current.max.y;
                }
            }
        }
        translate(state, child, offset);
        previous = bounds_of(state, child);
    }
    if let Some(new_center) = bounds_of(state, group).map(Bounds::center) {
        translate(state, group, old_center - new_center);
    }
}

pub(crate) fn apply_pending(state: &mut SceneState, moving: usize, layout: PendingLayout) {
    match layout {
        PendingLayout::NextTo { target, direction } => {
            next_to(state, moving, target.index, direction, DEFAULT_BUFF);
        }
        PendingLayout::AlignTo { target, direction } => {
            align_to(state, moving, target.index, direction);
        }
    }
}
