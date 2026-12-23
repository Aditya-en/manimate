use std::sync::Arc as StdArc;

use kurbo::BezPath;

use crate::anim::Animation;
use crate::object::{Redraw, RedrawFn, Shape};
use crate::scene::SceneState;

/// A handle to an animatable scalar value stored in a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueTracker {
    pub(crate) index: usize,
}

/// Read-only access to tracker values while a scene is evaluated.
pub struct TrackerValues<'a> {
    pub(crate) values: &'a [f32],
}

impl TrackerValues<'_> {
    /// Returns the current value of a tracker.
    pub fn get(&self, tracker: ValueTracker) -> f32 {
        self.values.get(tracker.index).copied().unwrap_or(0.0)
    }
}

/// Animates a value tracker linearly from its current value to a target.
pub struct SetValue {
    tracker: ValueTracker,
    target: f32,
}

/// Creates an animation that moves a tracker to `target`.
pub fn set_value(tracker: ValueTracker, target: f32) -> SetValue {
    SetValue { tracker, target }
}

impl Animation for SetValue {
    fn duration(&self) -> f32 {
        1.0
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        if let Some(slot) = state.trackers.get_mut(self.tracker.index) {
            let start = *slot;
            *slot = start + (self.target - start) * progress;
        }
    }
}

/// Rebuilds an object from tracker values every time the scene is evaluated.
pub fn always_redraw<T, F>(redraw: F) -> Shape<Redraw>
where
    F: Fn(&TrackerValues<'_>) -> Shape<T> + Send + Sync + 'static,
{
    let callback = RedrawFn(StdArc::new(move |values| {
        let shape = redraw(values);
        let (object, _) = shape.into_parts();
        Shape::from_object(object)
    }));
    let mut placeholder = Shape::<Redraw>::new(BezPath::new());
    placeholder.redraw = Some(callback);
    placeholder
}
