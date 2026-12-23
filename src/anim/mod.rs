mod camera;
mod compose;
mod create;
mod easing;
mod tracker;
mod transform;

pub use camera::{CameraAnimation, camera_to, pan_to, zoom_to};
pub use compose::{All, Seq, Stagger, all, seq, stagger};
pub use create::{Create, FadeIn, FadeOut, Write, create, fade_in, fade_out, write};
pub use easing::{Easing, ease_in, ease_in_out, ease_out, linear, smooth};
pub use tracker::{SetValue, TrackerValues, ValueTracker, always_redraw, set_value};
pub use transform::{
    Indicate, Rotate, Transform, TransformMatchingTex, indicate, rotate, transform,
    transform_matching_tex,
};

use crate::scene::SceneState;

/// An animation that maps a scene's starting state and progress to a new state.
pub trait Animation: Send + Sync {
    /// Returns the animation's duration in seconds.
    fn duration(&self) -> f32;
    /// Applies the animation to `state` at `progress` within `0..=1`.
    fn apply(&self, state: &mut SceneState, progress: f32);
    /// Overrides the animation's duration in seconds.
    fn secs(self, seconds: f32) -> Timed<Self>
    where
        Self: Sized,
    {
        Timed::new(self, seconds)
    }
    /// Applies an easing function to the animation's progress.
    fn ease(self, easing: Easing) -> Eased<Self>
    where
        Self: Sized,
    {
        Eased {
            animation: self,
            easing,
        }
    }
    /// Erases the animation's concrete type for composition.
    fn boxed(self) -> Box<dyn Animation>
    where
        Self: Sized + 'static,
    {
        Box::new(self)
    }
}

impl Animation for Box<dyn Animation> {
    fn duration(&self) -> f32 {
        (**self).duration()
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        (**self).apply(state, progress);
    }
}

/// An animation with an overridden duration.
pub struct Timed<A> {
    animation: A,
    seconds: f32,
}

impl<A> Timed<A> {
    fn new(animation: A, seconds: f32) -> Self {
        let seconds = if seconds.is_finite() && seconds > 0.0 {
            seconds
        } else {
            0.0
        };
        Self { animation, seconds }
    }
}

impl<A: Animation> Animation for Timed<A> {
    fn duration(&self) -> f32 {
        self.seconds
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        self.animation.apply(state, progress.clamp(0.0, 1.0));
    }
}

/// An animation with an easing function applied to its progress.
pub struct Eased<A> {
    animation: A,
    easing: Easing,
}

impl<A: Animation> Animation for Eased<A> {
    fn duration(&self) -> f32 {
        self.animation.duration()
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let eased = (self.easing)(progress.clamp(0.0, 1.0));
        self.animation.apply(state, eased);
    }
}
