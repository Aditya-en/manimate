use glam::{Affine2, Vec2};
use kurbo::{Arc as KurboArc, BezPath, Circle as KurboCircle, PathEl, Point, Rect, Shape as _};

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

pub(crate) fn combine_paths(paths: &[BezPath]) -> BezPath {
    let mut out = BezPath::new();
    for path in paths {
        for element in path.iter() {
            match element {
                PathEl::MoveTo(p) => out.move_to(p),
                PathEl::LineTo(p) => out.line_to(p),
                PathEl::QuadTo(c, p) => out.quad_to(c, p),
                PathEl::CurveTo(c1, c2, p) => out.curve_to(c1, c2, p),
                PathEl::ClosePath => out.close_path(),
            }
        }
    }
    out
}

pub(crate) fn transformed_path(path: &BezPath, transform: Affine2) -> BezPath {
    let apply = |p: Point| {
        let v = transform.transform_point2(Vec2::new(p.x as f32, p.y as f32));
        Point::new(f64::from(v.x), f64::from(v.y))
    };
    let mut out = BezPath::new();
    for element in path.iter() {
        match element {
            PathEl::MoveTo(p) => out.move_to(apply(p)),
            PathEl::LineTo(p) => out.line_to(apply(p)),
            PathEl::QuadTo(c, p) => out.quad_to(apply(c), apply(p)),
            PathEl::CurveTo(c1, c2, p) => out.curve_to(apply(c1), apply(c2), apply(p)),
            PathEl::ClosePath => out.close_path(),
        }
    }
    out
}

#[derive(Clone, Debug)]
struct CubicPath {
    start: Point,
    segments: Vec<[Point; 3]>,
    closed: bool,
}

fn line_segment(from: Point, to: Point) -> [Point; 3] {
    let c1 = lerp_point(from, to, 1.0 / 3.0);
    let c2 = lerp_point(from, to, 2.0 / 3.0);
    [c1, c2, to]
}

fn quad_segment(from: Point, ctrl: Point, to: Point) -> [Point; 3] {
    let c1 = lerp_point(from, ctrl, 2.0 / 3.0);
    let c2 = lerp_point(to, ctrl, 2.0 / 3.0);
    [c1, c2, to]
}

fn to_cubic_paths(path: &BezPath) -> Vec<CubicPath> {
    let mut paths = Vec::new();
    let mut current: Option<CubicPath> = None;
    let mut cursor = Point::ZERO;
    for element in path.iter() {
        match element {
            PathEl::MoveTo(p) => {
                if let Some(done) = current.take() {
                    paths.push(done);
                }
                current = Some(CubicPath {
                    start: p,
                    segments: Vec::new(),
                    closed: false,
                });
                cursor = p;
            }
            PathEl::LineTo(p) => {
                if let Some(subpath) = current.as_mut() {
                    subpath.segments.push(line_segment(cursor, p));
                }
                cursor = p;
            }
            PathEl::QuadTo(ctrl, p) => {
                if let Some(subpath) = current.as_mut() {
                    subpath.segments.push(quad_segment(cursor, ctrl, p));
                }
                cursor = p;
            }
            PathEl::CurveTo(c1, c2, p) => {
                if let Some(subpath) = current.as_mut() {
                    subpath.segments.push([c1, c2, p]);
                }
                cursor = p;
            }
            PathEl::ClosePath => {
                if let Some(subpath) = current.as_mut() {
                    if cursor != subpath.start {
                        subpath.segments.push(line_segment(cursor, subpath.start));
                    }
                    subpath.closed = true;
                    cursor = subpath.start;
                }
            }
        }
    }
    if let Some(done) = current {
        paths.push(done);
    }
    paths
}

fn lerp_point(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn distance(a: Point, b: Point) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

fn eval_cubic(p0: Point, seg: &[Point; 3], t: f64) -> Point {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    Point::new(
        a * p0.x + b * seg[0].x + c * seg[1].x + d * seg[2].x,
        a * p0.y + b * seg[0].y + c * seg[1].y + d * seg[2].y,
    )
}

fn cubic_length(p0: Point, seg: &[Point; 3]) -> f64 {
    const STEPS: usize = 12;
    let mut total = 0.0;
    let mut previous = p0;
    for step in 1..=STEPS {
        let current = eval_cubic(p0, seg, step as f64 / STEPS as f64);
        total += distance(previous, current);
        previous = current;
    }
    total
}

fn split_cubic(p0: Point, seg: &[Point; 3], t: f64) -> ([Point; 3], [Point; 3]) {
    let q0 = lerp_point(p0, seg[0], t);
    let q1 = lerp_point(seg[0], seg[1], t);
    let q2 = lerp_point(seg[1], seg[2], t);
    let r0 = lerp_point(q0, q1, t);
    let r1 = lerp_point(q1, q2, t);
    let mid = lerp_point(r0, r1, t);
    ([q0, r0, mid], [r1, q2, seg[2]])
}

fn subdivide_to(path: &mut CubicPath, count: usize) {
    while path.segments.len() < count {
        if path.segments.is_empty() {
            path.segments.push([path.start, path.start, path.start]);
            continue;
        }
        let mut p0 = path.start;
        let mut best_index = 0;
        let mut best_length = -1.0;
        let mut best_start = path.start;
        for (index, segment) in path.segments.iter().enumerate() {
            let length = cubic_length(p0, segment);
            if length > best_length {
                best_length = length;
                best_index = index;
                best_start = p0;
            }
            p0 = segment[2];
        }
        let segment = path.segments[best_index];
        let (left, right) = split_cubic(best_start, &segment, 0.5);
        path.segments[best_index] = left;
        path.segments.insert(best_index + 1, right);
    }
}

fn centroid(path: &CubicPath) -> Point {
    let mut x = path.start.x;
    let mut y = path.start.y;
    let mut count = 1.0;
    for segment in &path.segments {
        x += segment[2].x;
        y += segment[2].y;
        count += 1.0;
    }
    Point::new(x / count, y / count)
}

fn total_length(path: &CubicPath) -> f64 {
    let mut p0 = path.start;
    let mut total = 0.0;
    for segment in &path.segments {
        total += cubic_length(p0, segment);
        p0 = segment[2];
    }
    total
}

pub(crate) fn morph_paths(from: &BezPath, to: &BezPath, progress: f32) -> BezPath {
    let t = f64::from(progress.clamp(0.0, 1.0));
    if t <= 0.0 {
        return from.clone();
    }
    if t >= 1.0 {
        return to.clone();
    }

    let prepare = |path: &BezPath| -> Vec<CubicPath> {
        let mut paths = to_cubic_paths(path);
        for subpath in &mut paths {
            if subpath.segments.is_empty() {
                subpath
                    .segments
                    .push([subpath.start, subpath.start, subpath.start]);
            }
        }
        paths
    };
    let mut sources = prepare(from);
    let mut targets = prepare(to);
    if sources.is_empty() && targets.is_empty() {
        return BezPath::new();
    }

    let mut pairs = Vec::new();
    while !sources.is_empty() && !targets.is_empty() {
        let mut best = (0usize, 0usize);
        let mut best_distance = f64::INFINITY;
        for (si, source) in sources.iter().enumerate() {
            let sc = centroid(source);
            for (ti, target) in targets.iter().enumerate() {
                let d = distance(sc, centroid(target));
                if d < best_distance {
                    best_distance = d;
                    best = (si, ti);
                }
            }
        }
        let source = sources.remove(best.0);
        let target = targets.remove(best.1);
        pairs.push((source, target));
    }
    for source in sources {
        let target = CubicPath {
            start: source.start,
            segments: vec![[source.start, source.start, source.start]],
            closed: source.closed,
        };
        pairs.push((source, target));
    }
    for target in targets {
        let source = CubicPath {
            start: target.start,
            segments: vec![[target.start, target.start, target.start]],
            closed: target.closed,
        };
        pairs.push((source, target));
    }

    let mut out = BezPath::new();
    for (mut source, mut target) in pairs {
        let count = source.segments.len().max(target.segments.len());
        subdivide_to(&mut source, count);
        subdivide_to(&mut target, count);
        out.move_to(lerp_point(source.start, target.start, t));
        for (s, d) in source.segments.iter().zip(target.segments.iter()) {
            out.curve_to(
                lerp_point(s[0], d[0], t),
                lerp_point(s[1], d[1], t),
                lerp_point(s[2], d[2], t),
            );
        }
        if source.closed || target.closed {
            out.close_path();
        }
    }
    out
}

pub(crate) fn partial_path(path: &BezPath, fraction: f32) -> BezPath {
    let fraction = f64::from(fraction.clamp(0.0, 1.0));
    if fraction <= 0.0 {
        return BezPath::new();
    }
    if fraction >= 1.0 {
        return path.clone();
    }
    let paths = to_cubic_paths(path);
    let total: f64 = paths.iter().map(total_length).sum();
    if total <= f64::EPSILON {
        return BezPath::new();
    }
    let mut remaining = total * fraction;
    let mut out = BezPath::new();
    for subpath in paths {
        if remaining <= 0.0 {
            break;
        }
        let subpath_length = total_length(&subpath);
        out.move_to(subpath.start);
        if remaining >= subpath_length {
            for segment in &subpath.segments {
                out.curve_to(segment[0], segment[1], segment[2]);
            }
            if subpath.closed {
                out.close_path();
            }
            remaining -= subpath_length;
            continue;
        }
        let mut p0 = subpath.start;
        for segment in &subpath.segments {
            if remaining <= 0.0 {
                break;
            }
            let length = cubic_length(p0, segment);
            if remaining >= length {
                out.curve_to(segment[0], segment[1], segment[2]);
                remaining -= length;
                p0 = segment[2];
            } else {
                let t = if length > f64::EPSILON {
                    (remaining / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (left, _) = split_cubic(p0, segment, t);
                out.curve_to(left[0], left[1], left[2]);
                remaining = 0.0;
            }
        }
        if remaining <= 0.0 {
            break;
        }
    }
    out
}
