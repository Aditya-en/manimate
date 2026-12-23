/// A plain progress-easing function.
pub type Easing = fn(f32) -> f32;

/// Linear easing.
pub fn linear(t: f32) -> f32 {
    t
}

/// Smoothstep easing.
pub fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Cubic ease-in.
pub fn ease_in(t: f32) -> f32 {
    t * t * t
}

/// Cubic ease-out.
pub fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t;
    1.0 - u * u * u
}

/// Cubic ease-in-out.
pub fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let u = -2.0 * t + 2.0;
        1.0 - u * u * u / 2.0
    }
}
