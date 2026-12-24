use glam::Vec2;
use kurbo::BezPath;
#[cfg(feature = "text")]
use kurbo::Shape as _;

use crate::geometry::combine_paths;
use crate::object::{Area, Plot, Shape};

const SAMPLES: usize = 256;
const TICK: f32 = 0.12;

fn line_path(start: Vec2, end: Vec2) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((f64::from(start.x), f64::from(start.y)));
    path.line_to((f64::from(end.x), f64::from(end.y)));
    path
}

fn tick_step(span: f32) -> f32 {
    let span = span.abs();
    if !(span > 0.0 && span.is_finite()) {
        return 1.0;
    }
    let target = span / 10.0;
    let power = 10.0_f32.powf(target.log10().floor());
    let scaled = target / power;
    let nice = if scaled < 2.0 {
        1.0
    } else if scaled < 5.0 {
        2.0
    } else {
        5.0
    };
    nice * power
}

fn tick_values(range: (f32, f32)) -> Vec<f32> {
    let step = tick_step(range.1 - range.0);
    let start = (range.0 / step).ceil() * step;
    let mut values = Vec::new();
    let mut value = start;
    let mut count = 0;
    while value <= range.1 + step * 0.001 && count < 1000 {
        values.push(if value.abs() < step * 1e-4 {
            0.0
        } else {
            value
        });
        value += step;
        count += 1;
    }
    values
}

#[cfg(feature = "text")]
fn format_tick(value: f32, step: f32) -> String {
    let decimals = if step > 0.0 && step.is_finite() {
        (-step.log10().floor()).clamp(0.0, 6.0) as usize
    } else {
        0
    };
    let mut text = format!("{value:.decimals$}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" {
        text = "0".into();
    }
    text
}

fn clip_segment(start: Vec2, end: Vec2, min: Vec2, max: Vec2) -> Option<(Vec2, Vec2)> {
    let delta = end - start;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;
    let checks = [
        (-delta.x, start.x - min.x),
        (delta.x, max.x - start.x),
        (-delta.y, start.y - min.y),
        (delta.y, max.y - start.y),
    ];
    for (p, q) in checks {
        if p.abs() <= f32::EPSILON {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t1 {
                return None;
            }
            t0 = t0.max(r);
        } else {
            if r < t0 {
                return None;
            }
            t1 = t1.min(r);
        }
    }
    if t0 > t1 {
        return None;
    }
    Some((start + delta * t0, start + delta * t1))
}

fn clip_polygon(points: &[Vec2], min: Vec2, max: Vec2) -> Vec<Vec2> {
    let mut current = points.to_vec();
    let edges = [
        (0, min.x, true),
        (0, max.x, false),
        (1, min.y, true),
        (1, max.y, false),
    ];
    for (axis, limit, keep_greater) in edges {
        if current.is_empty() {
            break;
        }
        let mut next = Vec::new();
        let mut previous = *current.last().unwrap_or(&Vec2::ZERO);
        let mut previous_inside = if keep_greater {
            previous[axis] >= limit
        } else {
            previous[axis] <= limit
        };
        for &point in &current {
            let inside = if keep_greater {
                point[axis] >= limit
            } else {
                point[axis] <= limit
            };
            if inside != previous_inside {
                let delta = point[axis] - previous[axis];
                let t = if delta.abs() > f32::EPSILON {
                    (limit - previous[axis]) / delta
                } else {
                    0.0
                };
                let mut intersection = previous.lerp(point, t);
                intersection[axis] = limit;
                next.push(intersection);
            }
            if inside {
                next.push(point);
            }
            previous = point;
            previous_inside = inside;
        }
        current = next;
    }
    current
}

/// A set of 2D coordinate axes covering the given data ranges.
#[derive(Clone, Debug)]
pub struct Axes {
    x_range: (f32, f32),
    y_range: (f32, f32),
    origin: Vec2,
    size: Vec2,
}

impl Axes {
    /// Creates axes spanning `x_range` and `y_range` in data and world units.
    pub fn new(x_range: (f32, f32), y_range: (f32, f32)) -> Self {
        Self {
            x_range,
            y_range,
            origin: Vec2::new(x_range.0, y_range.0),
            size: Vec2::new(x_range.1 - x_range.0, y_range.1 - y_range.0),
        }
    }

    /// Places the data rectangle centered at `center` with world-space `size`.
    pub fn place(mut self, center: Vec2, size: Vec2) -> Self {
        if center.is_finite() && size.is_finite() && size.x > 0.0 && size.y > 0.0 {
            self.origin = center - size * 0.5;
            self.size = size;
        }
        self
    }

    /// Returns the axes' x data range.
    pub fn x_range(&self) -> (f32, f32) {
        self.x_range
    }

    /// Returns the axes' y data range.
    pub fn y_range(&self) -> (f32, f32) {
        self.y_range
    }

    fn map(value: f32, range: (f32, f32), origin: f32, extent: f32) -> f32 {
        let span = range.1 - range.0;
        if span.is_finite() && span.abs() > f32::EPSILON && extent.is_finite() {
            origin + (value - range.0) / span * extent
        } else {
            origin
        }
    }

    /// Converts a data point into a world-space point inside the axes rectangle.
    pub fn point(&self, x: f32, y: f32) -> Vec2 {
        Vec2::new(
            Self::map(x, self.x_range, self.origin.x, self.size.x),
            Self::map(y, self.y_range, self.origin.y, self.size.y),
        )
    }

    fn rect(&self) -> (Vec2, Vec2) {
        (self.origin, self.origin + self.size)
    }

    /// Builds the drawable axes lines and tick marks.
    pub fn shape(&self) -> Shape<Axes> {
        let mut paths = Vec::new();
        let (x0, x1) = self.x_range;
        let (y0, y1) = self.y_range;
        if y0 <= 0.0 && y1 >= 0.0 {
            paths.push(line_path(self.point(x0, 0.0), self.point(x1, 0.0)));
            for value in tick_values(self.x_range) {
                let center = self.point(value, 0.0);
                paths.push(line_path(
                    center - Vec2::new(0.0, TICK),
                    center + Vec2::new(0.0, TICK),
                ));
            }
        }
        if x0 <= 0.0 && x1 >= 0.0 {
            paths.push(line_path(self.point(0.0, y0), self.point(0.0, y1)));
            for value in tick_values(self.y_range) {
                let center = self.point(0.0, value);
                paths.push(line_path(
                    center - Vec2::new(TICK, 0.0),
                    center + Vec2::new(TICK, 0.0),
                ));
            }
        }
        Shape::new(combine_paths(&paths))
            .stroke(crate::WHITE)
            .stroke_width(0.03)
    }

    /// Returns numeric tick labels for the visible axes when the `text` feature is enabled.
    #[cfg(feature = "text")]
    pub fn tick_labels(&self) -> Vec<Shape<crate::object::Text>> {
        let mut labels = Vec::new();
        let scale = 0.32;
        let (x0, x1) = self.x_range;
        let (y0, y1) = self.y_range;
        if y0 <= 0.0 && y1 >= 0.0 {
            let step = tick_step(x1 - x0);
            for value in tick_values(self.x_range) {
                let label = crate::text::text(&format_tick(value, step));
                let height = (label.geometry.bounding_box().height() as f32) * scale;
                let position = self.point(value, 0.0) - Vec2::new(0.0, TICK + height * 0.65);
                labels.push(label.scale(scale).translate(position));
            }
        }
        if x0 <= 0.0 && x1 >= 0.0 {
            let step = tick_step(y1 - y0);
            for value in tick_values(self.y_range) {
                if value == 0.0 && y0 <= 0.0 && y1 >= 0.0 {
                    continue;
                }
                let label = crate::text::text(&format_tick(value, step));
                let width = (label.geometry.bounding_box().width() as f32) * scale;
                let position = self.point(0.0, value) - Vec2::new(TICK + width * 0.65, 0.0);
                labels.push(label.scale(scale).translate(position));
            }
        }
        labels
    }

    /// Plots `f` over `x_range` on these axes.
    pub fn plot(&self, f: impl Fn(f32) -> f32, x_range: (f32, f32)) -> Shape<Plot> {
        plot(self, f, x_range)
    }

    /// Fills the area between `f` and y = 0 over `x_range` on these axes.
    pub fn area(&self, f: impl Fn(f32) -> f32, x_range: (f32, f32)) -> Shape<Area> {
        area(self, f, x_range)
    }
}

/// A square grid of lines covering the given data ranges.
#[derive(Clone, Debug)]
pub struct NumberPlane {
    x_range: (f32, f32),
    y_range: (f32, f32),
    grid_step: f32,
}

impl NumberPlane {
    /// Creates a number plane covering `x_range` and `y_range` with unit grid spacing.
    pub fn new(x_range: (f32, f32), y_range: (f32, f32)) -> Self {
        Self {
            x_range,
            y_range,
            grid_step: 1.0,
        }
    }

    /// Sets the spacing between grid lines.
    pub fn step(mut self, step: f32) -> Self {
        if step.is_finite() && step > 0.0 {
            self.grid_step = step;
        }
        self
    }

    /// Builds the drawable grid lines.
    pub fn shape(&self) -> Shape<NumberPlane> {
        let mut paths = Vec::new();
        let step = self.grid_step;
        let mut x = (self.x_range.0 / step).ceil() * step;
        let mut count = 0;
        while x <= self.x_range.1 + step * 0.001 && count < 2000 {
            paths.push(line_path(
                Vec2::new(x, self.y_range.0),
                Vec2::new(x, self.y_range.1),
            ));
            x += step;
            count += 1;
        }
        let mut y = (self.y_range.0 / step).ceil() * step;
        count = 0;
        while y <= self.y_range.1 + step * 0.001 && count < 2000 {
            paths.push(line_path(
                Vec2::new(self.x_range.0, y),
                Vec2::new(self.x_range.1, y),
            ));
            y += step;
            count += 1;
        }
        Shape::new(combine_paths(&paths))
            .stroke(crate::GRAY)
            .stroke_width(0.015)
    }
}

/// Samples `f` into a smooth curve clipped to the axes rectangle.
pub fn plot(axes: &Axes, f: impl Fn(f32) -> f32, x_range: (f32, f32)) -> Shape<Plot> {
    let (min, max) = axes.rect();
    let mut path = BezPath::new();
    let (x0, x1) = x_range;
    let mut previous = None;
    let mut current = None;
    for index in 0..=SAMPLES {
        let t = index as f32 / SAMPLES as f32;
        let x = x0 + (x1 - x0) * t;
        let y = f(x);
        if !y.is_finite() {
            previous = None;
            current = None;
            continue;
        }
        let point = axes.point(x, y);
        if let Some(last) = previous
            && let Some((start, end)) = clip_segment(last, point, min, max)
        {
            if current != Some(start) {
                path.move_to((f64::from(start.x), f64::from(start.y)));
            }
            path.line_to((f64::from(end.x), f64::from(end.y)));
            current = Some(end);
        } else {
            current = None;
        }
        previous = Some(point);
    }
    Shape::new(path).stroke(crate::BLUE).stroke_width(0.06)
}

/// Fills the area between `f` and the x-axis, clipped to the axes rectangle.
pub fn area(axes: &Axes, f: impl Fn(f32) -> f32, x_range: (f32, f32)) -> Shape<Area> {
    let (min, max) = axes.rect();
    let (x0, x1) = x_range;
    let mut points = Vec::new();
    let mut last_x = x0;
    for index in 0..=SAMPLES {
        let t = index as f32 / SAMPLES as f32;
        let x = x0 + (x1 - x0) * t;
        let y = f(x);
        if !y.is_finite() {
            continue;
        }
        points.push(axes.point(x, y));
        last_x = x;
    }
    let mut path = BezPath::new();
    if !points.is_empty() {
        points.push(axes.point(last_x, 0.0));
        points.push(axes.point(x0, 0.0));
        let clipped = clip_polygon(&points, min, max);
        if let Some(first) = clipped.first() {
            path.move_to((f64::from(first.x), f64::from(first.y)));
            for point in &clipped[1..] {
                path.line_to((f64::from(point.x), f64::from(point.y)));
            }
            path.close_path();
        }
    }
    Shape::new(path).fill(crate::BLUE).opacity(0.35).no_stroke()
}
