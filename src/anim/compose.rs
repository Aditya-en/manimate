use crate::anim::Animation;
use crate::scene::SceneState;

/// Runs a set of animations in parallel.
pub struct All {
    animations: Vec<Box<dyn Animation>>,
}

/// Creates an animation running all given animations in parallel.
pub fn all(animations: impl IntoIterator<Item = Box<dyn Animation>>) -> All {
    All {
        animations: animations.into_iter().collect(),
    }
}

impl Animation for All {
    fn duration(&self) -> f32 {
        self.animations
            .iter()
            .map(|animation| animation.duration().max(0.0))
            .fold(0.0, f32::max)
    }

    fn intro_targets(&self) -> Vec<(crate::object::AnyId, f32, bool)> {
        let total = self.duration();
        let mut events = Vec::new();
        for animation in &self.animations {
            let duration = animation.duration().max(0.0);
            for (id, start, intro) in animation.intro_targets() {
                let mapped = if duration <= 0.0 || total <= 0.0 {
                    0.0
                } else {
                    (start * duration / total).clamp(0.0, 1.0)
                };
                events.push((id, mapped, intro));
            }
        }
        events
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        let total = self.duration();
        for animation in &self.animations {
            let duration = animation.duration().max(0.0);
            let local = if duration <= 0.0 {
                if progress > 0.0 { 1.0 } else { 0.0 }
            } else if total <= 0.0 {
                1.0
            } else {
                (progress * total / duration).clamp(0.0, 1.0)
            };
            animation.apply(state, local);
        }
    }
}

/// Runs a set of animations one after another.
pub struct Seq {
    animations: Vec<Box<dyn Animation>>,
}

/// Creates an animation running the given animations sequentially.
pub fn seq(animations: impl IntoIterator<Item = Box<dyn Animation>>) -> Seq {
    Seq {
        animations: animations.into_iter().collect(),
    }
}

impl Animation for Seq {
    fn duration(&self) -> f32 {
        self.animations
            .iter()
            .map(|animation| animation.duration().max(0.0))
            .sum()
    }

    fn intro_targets(&self) -> Vec<(crate::object::AnyId, f32, bool)> {
        let total = self.duration();
        let mut offset = 0.0;
        let mut events = Vec::new();
        for animation in &self.animations {
            let duration = animation.duration().max(0.0);
            for (id, start, intro) in animation.intro_targets() {
                let mapped = if total <= 0.0 {
                    0.0
                } else {
                    ((offset + start * duration) / total).clamp(0.0, 1.0)
                };
                events.push((id, mapped, intro));
            }
            offset += duration;
        }
        events
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        let elapsed = progress * self.duration();
        let mut remaining = elapsed;
        for animation in &self.animations {
            let duration = animation.duration().max(0.0);
            if duration <= 0.0 {
                animation.apply(state, 1.0);
                continue;
            }
            if remaining >= duration {
                animation.apply(state, 1.0);
                remaining -= duration;
            } else {
                animation.apply(state, (remaining / duration).clamp(0.0, 1.0));
                break;
            }
        }
    }
}

/// Runs a set of animations with a fixed delay between starts.
pub struct Stagger {
    animations: Vec<Box<dyn Animation>>,
    delay: f32,
}

/// Creates an animation starting each animation `delay` seconds after the previous one.
pub fn stagger(animations: impl IntoIterator<Item = Box<dyn Animation>>, delay: f32) -> Stagger {
    let delay = if delay.is_finite() && delay > 0.0 {
        delay
    } else {
        0.0
    };
    Stagger {
        animations: animations.into_iter().collect(),
        delay,
    }
}

impl Animation for Stagger {
    fn duration(&self) -> f32 {
        self.animations
            .iter()
            .enumerate()
            .map(|(index, animation)| index as f32 * self.delay + animation.duration().max(0.0))
            .fold(0.0, f32::max)
    }

    fn intro_targets(&self) -> Vec<(crate::object::AnyId, f32, bool)> {
        let total = self.duration();
        let mut events = Vec::new();
        for (index, animation) in self.animations.iter().enumerate() {
            let duration = animation.duration().max(0.0);
            let offset = index as f32 * self.delay;
            for (id, start, intro) in animation.intro_targets() {
                let mapped = if total <= 0.0 {
                    0.0
                } else {
                    ((offset + start * duration) / total).clamp(0.0, 1.0)
                };
                events.push((id, mapped, intro));
            }
        }
        events
    }

    fn apply(&self, state: &mut SceneState, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        let total = self.duration();
        let elapsed = progress * total;
        for (index, animation) in self.animations.iter().enumerate() {
            let start = index as f32 * self.delay;
            if elapsed < start {
                break;
            }
            let duration = animation.duration().max(0.0);
            let local = if duration <= 0.0 {
                1.0
            } else {
                ((elapsed - start) / duration).clamp(0.0, 1.0)
            };
            animation.apply(state, local);
        }
    }
}
