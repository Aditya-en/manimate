use glam::Vec2;
use kurbo::{Arc as KurboArc, BezPath, Circle as KurboCircle, Point, Rect, Shape as _};

use crate::object::{Arc, Arrow, Circle, Line, Polygon, Shape, Square};

const TOLERANCE: f64 = 1e-3;

fn point(v: Vec2) -> Point {
    Point::new(f64::from(v.x), f64::from(v.y))
}

fn polygon_path(points: &[Vec2]) -> BezPath {
    let mut path = BezPath::new();
    if let Some(first) = points.first() {
        path.move_to(point(*first));
        for p in &points[1..] {
            path.line_to(point(*p));
        }
        path.close_path();
    }
    path
}

/// Creates a circle of the given radius centered at the origin.
pub fn circle(radius: f32) -> Shape<Circle> {
    let path = KurboCircle::new(Point::ZERO, f64::from(radius)).to_path(TOLERANCE);
    Shape::new(path)
}

/// Creates a square of the given side length centered at the origin.
pub fn square(side_length: f32) -> Shape<Square> {
    let half = f64::from(side_length) * 0.5;
    let path = Rect::new(-half, -half, half, half).to_path(TOLERANCE);
    Shape::new(path)
}

/// Creates a line segment between two points.
pub fn line(start: Vec2, end: Vec2) -> Shape<Line> {
    let mut path = BezPath::new();
    path.move_to(point(start));
    path.line_to(point(end));
    Shape::new(path)
}

/// Creates a filled-style arrow polygon from `start` to `end`.
pub fn arrow(start: Vec2, end: Vec2) -> Shape<Arrow> {
    let delta = end - start;
    let length = delta.length();
    if length <= f32::EPSILON {
        return Shape::new(polygon_path(&[start, end]));
    }
    let unit = delta / length;
    let perpendicular = Vec2::new(-unit.y, unit.x);
    let head_length = (length * 0.3).min(0.35);
    let head_half_width = head_length * 0.4;
    let shaft_half_width = head_half_width * 0.25;
    let base = end - unit * head_length;
    let points = [
        start + perpendicular * shaft_half_width,
        base + perpendicular * shaft_half_width,
        base + perpendicular * head_half_width,
        end,
        base - perpendicular * head_half_width,
        base - perpendicular * shaft_half_width,
        start - perpendicular * shaft_half_width,
    ];
    Shape::new(polygon_path(&points))
}

/// Creates a closed polygon through the given points.
pub fn polygon(points: &[Vec2]) -> Shape<Polygon> {
    Shape::new(polygon_path(points))
}

/// Creates a circular arc centered at `center`.
pub fn arc(center: Vec2, radius: f32, start_angle: f32, sweep_angle: f32) -> Shape<Arc> {
    let r = f64::from(radius);
    let arc = KurboArc::new(
        point(center),
        (r, r),
        f64::from(start_angle),
        f64::from(sweep_angle),
        0.0,
    );
    Shape::new(arc.to_path(TOLERANCE))
}
