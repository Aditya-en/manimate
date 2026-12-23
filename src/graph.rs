use glam::Vec2;
use kurbo::BezPath;

use crate::geometry::combine_paths;
use crate::object::{Area, Plot, Shape};

const SAMPLES: usize = 256;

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

fn axis_ticks(paths: &mut Vec<BezPath>, x_range: (f32, f32), y_range: (f32, f32)) {
    let x_step = tick_step(x_range.1 - x_range.0);
    let y_step = tick_step(y_range.1 - y_range.0);
    let tick = 0.12;
    if y_range.0 <= 0.0 && y_range.1 >= 0.0 {
        let start = (x_range.0 / x_step).ceil() * x_step;
        let mut value = start;
        let mut count = 0;
        while value <= x_range.1 + x_step * 0.001 && count < 1000 {
            paths.push(line_path(Vec2::new(value, -tick), Vec2::new(value, tick)));
            value += x_step;
            count += 1;
        }
    }
    if x_range.0 <= 0.0 && x_range.1 >= 0.0 {
        let start = (y_range.0 / y_step).ceil() * y_step;
        let mut value = start;
        let mut count = 0;
        while value <= y_range.1 + y_step * 0.001 && count < 1000 {
            paths.push(line_path(Vec2::new(-tick, value), Vec2::new(tick, value)));
            value += y_step;
            count += 1;
        }
    }
}

/// A set of 2D coordinate axes covering the given data ranges.
#[derive(Clone, Debug)]
pub struct Axes {
    x_range: (f32, f32),
    y_range: (f32, f32),
}

impl Axes {
    /// Creates axes spanning `x_range` and `y_range` in data and world units.
    pub fn new(x_range: (f32, f32), y_range: (f32, f32)) -> Self {
        Self { x_range, y_range }
    }

    /// Returns the axes' x data range.
    pub fn x_range(&self) -> (f32, f32) {
        self.x_range
    }

    /// Returns the axes' y data range.
    pub fn y_range(&self) -> (f32, f32) {
        self.y_range
    }

    /// Converts a data point into a world-space point.
    pub fn point(&self, x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    /// Builds the drawable axes lines and tick marks.
    pub fn shape(&self) -> Shape<Axes> {
        let mut paths = Vec::new();
        let (x0, x1) = self.x_range;
        let (y0, y1) = self.y_range;
        if y0 <= 0.0 && y1 >= 0.0 {
            paths.push(line_path(self.point(x0, 0.0), self.point(x1, 0.0)));
        }
        if x0 <= 0.0 && x1 >= 0.0 {
            paths.push(line_path(self.point(0.0, y0), self.point(0.0, y1)));
        }
        axis_ticks(&mut paths, self.x_range, self.y_range);
        Shape::new(combine_paths(&paths))
            .stroke(crate::WHITE)
            .stroke_width(0.03)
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

/// Samples `f` into a smooth curve in data coordinates.
pub fn plot(axes: &Axes, f: impl Fn(f32) -> f32, x_range: (f32, f32)) -> Shape<Plot> {
    let mut path = BezPath::new();
    let (x0, x1) = x_range;
    for index in 0..=SAMPLES {
        let t = index as f32 / SAMPLES as f32;
        let x = x0 + (x1 - x0) * t;
        let y = f(x);
        if !y.is_finite() {
            continue;
        }
        let point = axes.point(x, y);
        if index == 0 {
            path.move_to((f64::from(point.x), f64::from(point.y)));
        } else {
            path.line_to((f64::from(point.x), f64::from(point.y)));
        }
    }
    Shape::new(path).stroke(crate::BLUE).stroke_width(0.06)
}

/// Fills the area between `f` and the x-axis over `x_range`.
pub fn area(axes: &Axes, f: impl Fn(f32) -> f32, x_range: (f32, f32)) -> Shape<Area> {
    let mut path = BezPath::new();
    let (x0, x1) = x_range;
    let mut started = false;
    let mut last_x = x0;
    for index in 0..=SAMPLES {
        let t = index as f32 / SAMPLES as f32;
        let x = x0 + (x1 - x0) * t;
        let y = f(x);
        if !y.is_finite() {
            continue;
        }
        let point = axes.point(x, y);
        if !started {
            path.move_to((f64::from(point.x), f64::from(point.y)));
            started = true;
        } else {
            path.line_to((f64::from(point.x), f64::from(point.y)));
        }
        last_x = x;
    }
    if started {
        let end = axes.point(last_x, 0.0);
        let start = axes.point(x0, 0.0);
        path.line_to((f64::from(end.x), f64::from(end.y)));
        path.line_to((f64::from(start.x), f64::from(start.y)));
        path.close_path();
    }
    Shape::new(path).fill(crate::BLUE).opacity(0.35).no_stroke()
}
