use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use kurbo::{BezPath, PathEl};
use lyon::path::Path as LyonPath;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};

use crate::Result;
use crate::render::tess::Vertex;

/// A geometry-and-stroke-settings key for the tessellation cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MeshKey {
    geometry_hash: u64,
    fill: bool,
    stroke: bool,
    stroke_width_bits: u32,
    tolerance_bucket: i32,
}

/// One color-unaware tessellated part (fill or stroke).
pub(crate) struct MeshPart {
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) indices: Vec<u32>,
}

/// A cached fill/stroke tessellation in local coordinates with white colors.
pub(crate) struct TessTemplate {
    pub(crate) fill: Option<MeshPart>,
    pub(crate) stroke: Option<MeshPart>,
}

static CACHE: LazyLock<Mutex<HashMap<MeshKey, Arc<TessTemplate>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static HITS: AtomicU64 = AtomicU64::new(0);
static MISSES: AtomicU64 = AtomicU64::new(0);

const CACHE_LIMIT: usize = 8192;
const TOLERANCE_STEPS_PER_OCTAVE: f32 = 4.0;

/// Computes a deterministic FNV-1a hash over a Bezier path.
pub(crate) fn geometry_hash(path: &BezPath) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for element in path.iter() {
        match element {
            PathEl::MoveTo(p) => {
                mix(&mut hash, &[0]);
                mix_f64(&mut hash, p.x);
                mix_f64(&mut hash, p.y);
            }
            PathEl::LineTo(p) => {
                mix(&mut hash, &[1]);
                mix_f64(&mut hash, p.x);
                mix_f64(&mut hash, p.y);
            }
            PathEl::QuadTo(ctrl, p) => {
                mix(&mut hash, &[2]);
                mix_f64(&mut hash, ctrl.x);
                mix_f64(&mut hash, ctrl.y);
                mix_f64(&mut hash, p.x);
                mix_f64(&mut hash, p.y);
            }
            PathEl::CurveTo(a, b, p) => {
                mix(&mut hash, &[3]);
                mix_f64(&mut hash, a.x);
                mix_f64(&mut hash, a.y);
                mix_f64(&mut hash, b.x);
                mix_f64(&mut hash, b.y);
                mix_f64(&mut hash, p.x);
                mix_f64(&mut hash, p.y);
            }
            PathEl::ClosePath => mix(&mut hash, &[4]),
        }
    }
    hash
}

fn mix(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn mix_f64(hash: &mut u64, value: f64) {
    mix(hash, &value.to_bits().to_le_bytes());
}

/// Returns a cached local-space template, tessellating it on a cache miss.
pub(crate) fn template(geometry: &BezPath, key: MeshKey) -> Result<Arc<TessTemplate>> {
    if let Ok(guard) = CACHE.lock()
        && let Some(found) = guard.get(&key)
    {
        HITS.fetch_add(1, Ordering::Relaxed);
        return Ok(Arc::clone(found));
    }
    MISSES.fetch_add(1, Ordering::Relaxed);
    let built = Arc::new(build_template(geometry, key)?);
    if let Ok(mut guard) = CACHE.lock() {
        if guard.len() >= CACHE_LIMIT {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&built));
    }
    Ok(built)
}

/// Builds the cache key from geometry, stroke settings and flattening tolerance.
pub(crate) fn key(
    geometry: &BezPath,
    fill: bool,
    stroke: bool,
    stroke_width: f32,
    tolerance: f32,
) -> MeshKey {
    MeshKey {
        geometry_hash: geometry_hash(geometry),
        fill,
        stroke,
        stroke_width_bits: if stroke_width.is_finite() {
            stroke_width.max(0.0).to_bits()
        } else {
            0
        },
        tolerance_bucket: tolerance_bucket(tolerance),
    }
}

fn tolerance_bucket(tolerance: f32) -> i32 {
    let tolerance = if tolerance.is_finite() && tolerance > 0.0 {
        tolerance
    } else {
        1.0
    };
    (tolerance.log2() * TOLERANCE_STEPS_PER_OCTAVE).floor() as i32
}

fn bucket_tolerance(bucket: i32) -> f32 {
    2.0_f32.powf(bucket as f32 / TOLERANCE_STEPS_PER_OCTAVE)
}

/// Returns `(hits, misses)` for cache testing.
#[cfg(test)]
pub(crate) fn stats() -> (u64, u64) {
    (HITS.load(Ordering::Relaxed), MISSES.load(Ordering::Relaxed))
}

fn to_lyon_path(path: &BezPath) -> LyonPath {
    let mut builder = LyonPath::builder();
    let mut open = false;
    for element in path.iter() {
        match element {
            PathEl::MoveTo(p) => {
                if open {
                    builder.end(false);
                }
                builder.begin(lyon::math::point(p.x as f32, p.y as f32));
                open = true;
            }
            PathEl::LineTo(p) => {
                builder.line_to(lyon::math::point(p.x as f32, p.y as f32));
            }
            PathEl::QuadTo(ctrl, p) => {
                builder.quadratic_bezier_to(
                    lyon::math::point(ctrl.x as f32, ctrl.y as f32),
                    lyon::math::point(p.x as f32, p.y as f32),
                );
            }
            PathEl::CurveTo(a, b, p) => {
                builder.cubic_bezier_to(
                    lyon::math::point(a.x as f32, a.y as f32),
                    lyon::math::point(b.x as f32, b.y as f32),
                    lyon::math::point(p.x as f32, p.y as f32),
                );
            }
            PathEl::ClosePath => {
                builder.close();
                open = false;
            }
        }
    }
    if open {
        builder.end(false);
    }
    builder.build()
}

fn build_template(geometry: &BezPath, key: MeshKey) -> Result<TessTemplate> {
    if geometry.iter().next().is_none() {
        return Ok(TessTemplate {
            fill: None,
            stroke: None,
        });
    }
    let path = to_lyon_path(geometry);
    let tolerance = bucket_tolerance(key.tolerance_bucket);
    let fill = if key.fill {
        let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let mut builder = BuffersBuilder::new(&mut buffers, |vertex: FillVertex| Vertex {
            position: [vertex.position().x, vertex.position().y],
            color: [1.0, 1.0, 1.0, 1.0],
        });
        let options = FillOptions::non_zero().with_tolerance(tolerance);
        FillTessellator::new().tessellate_path(&path, &options, &mut builder)?;
        Some(MeshPart {
            vertices: buffers.vertices,
            indices: buffers.indices,
        })
    } else {
        None
    };
    let stroke_width = f32::from_bits(key.stroke_width_bits);
    let stroke = if key.stroke && stroke_width > 0.0 {
        let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let mut builder = BuffersBuilder::new(&mut buffers, |vertex: StrokeVertex| Vertex {
            position: [vertex.position().x, vertex.position().y],
            color: [1.0, 1.0, 1.0, 1.0],
        });
        let options = StrokeOptions::default()
            .with_line_width(stroke_width)
            .with_tolerance(tolerance);
        StrokeTessellator::new().tessellate_path(&path, &options, &mut builder)?;
        Some(MeshPart {
            vertices: buffers.vertices,
            indices: buffers.indices,
        })
    } else {
        None
    };
    Ok(TessTemplate { fill, stroke })
}
