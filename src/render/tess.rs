use glam::{Affine2, Vec2};
use kurbo::{BezPath, PathEl};
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};

use crate::Result;
use crate::object::Style;
use crate::scene::SceneState;

/// A colored triangle-list vertex in world coordinates.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex {
    pub(crate) position: [f32; 2],
    pub(crate) color: [f32; 4],
}

impl Vertex {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 2] =
        wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4];

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// A tessellated mesh ready for upload to the GPU.
pub(crate) struct Mesh {
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) indices: Vec<u32>,
}

impl Mesh {
    fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }
}

/// Tessellates all visible objects in a scene state in painter's order.
pub(crate) fn tessellate_state(state: &SceneState) -> Result<Mesh> {
    let count = state.objects.len();
    let mut is_child = vec![false; count];
    for object in &state.objects {
        for &child in &object.children {
            if let Some(flag) = is_child.get_mut(child) {
                *flag = true;
            }
        }
    }
    let mut roots: Vec<usize> = (0..count)
        .filter(|&index| !is_child.get(index).copied().unwrap_or(false))
        .collect();
    roots.sort_by_key(|&index| (state.objects[index].style.z_index, index));

    let mut mesh = Mesh::new();
    for index in roots {
        tessellate_node(state, index, Affine2::IDENTITY, 1.0, &mut mesh)?;
    }
    Ok(mesh)
}

fn tessellate_node(
    state: &SceneState,
    index: usize,
    parent_transform: Affine2,
    parent_opacity: f32,
    mesh: &mut Mesh,
) -> Result<()> {
    let Some(object) = state.object_at(index) else {
        return Ok(());
    };
    let opacity = parent_opacity * object.style.opacity;
    if opacity <= 0.0 {
        return Ok(());
    }
    let transform = parent_transform * object.transform;
    if object.glyphs.is_empty() {
        if object.geometry.iter().next().is_some() {
            tessellate_geometry(&object.geometry, object.style, transform, opacity, mesh)?;
        }
    } else {
        for glyph in &object.glyphs {
            if glyph.geometry.iter().next().is_none() {
                continue;
            }
            let mut style = object.style;
            if let Some(color) = glyph.color {
                style.fill = Some(color);
            }
            tessellate_geometry(&glyph.geometry, style, transform, opacity, mesh)?;
        }
    }
    for &child in &object.children {
        tessellate_node(state, child, transform, opacity, mesh)?;
    }
    Ok(())
}

fn tessellate_geometry(
    geometry: &BezPath,
    style: Style,
    transform: Affine2,
    opacity: f32,
    mesh: &mut Mesh,
) -> Result<()> {
    let path = to_lyon_path(geometry, transform);
    let mut buffers = VertexBuffers::new();
    tessellate_fill(&path, style, opacity, &mut buffers)?;
    tessellate_stroke(&path, style, transform, opacity, &mut buffers)?;

    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend(buffers.vertices);
    mesh.indices
        .extend(buffers.indices.into_iter().map(|index| index + base));
    Ok(())
}

fn tessellate_fill(
    path: &Path,
    style: Style,
    opacity: f32,
    buffers: &mut VertexBuffers<Vertex, u32>,
) -> Result<()> {
    let Some(color) = style.fill else {
        return Ok(());
    };
    let alpha = color.a * opacity;
    if alpha <= 0.0 {
        return Ok(());
    }
    let mut builder = BuffersBuilder::new(buffers, |vertex: FillVertex| Vertex {
        position: [vertex.position().x, vertex.position().y],
        color: [color.r, color.g, color.b, alpha],
    });
    FillTessellator::new().tessellate_path(path, &FillOptions::default(), &mut builder)?;
    Ok(())
}

fn tessellate_stroke(
    path: &Path,
    style: Style,
    transform: Affine2,
    opacity: f32,
    buffers: &mut VertexBuffers<Vertex, u32>,
) -> Result<()> {
    let Some(color) = style.stroke else {
        return Ok(());
    };
    let scale = transform.matrix2.determinant().abs().sqrt();
    let width = style.stroke_width * scale;
    let alpha = color.a * opacity;
    if width <= 0.0 || alpha <= 0.0 {
        return Ok(());
    }
    let mut builder = BuffersBuilder::new(buffers, |vertex: StrokeVertex| Vertex {
        position: [vertex.position().x, vertex.position().y],
        color: [color.r, color.g, color.b, alpha],
    });
    let options = StrokeOptions::default()
        .with_line_width(width)
        .with_tolerance(0.001);
    StrokeTessellator::new().tessellate_path(path, &options, &mut builder)?;
    Ok(())
}

fn to_lyon_path(path: &BezPath, transform: Affine2) -> Path {
    let apply = |p: kurbo::Point| {
        let v = transform.transform_point2(Vec2::new(p.x as f32, p.y as f32));
        lyon::math::point(v.x, v.y)
    };
    let mut builder = Path::builder();
    let mut open = false;
    for element in path.iter() {
        match element {
            PathEl::MoveTo(p) => {
                if open {
                    builder.end(false);
                }
                builder.begin(apply(p));
                open = true;
            }
            PathEl::LineTo(p) => {
                builder.line_to(apply(p));
            }
            PathEl::QuadTo(ctrl, p) => {
                builder.quadratic_bezier_to(apply(ctrl), apply(p));
            }
            PathEl::CurveTo(ctrl1, ctrl2, p) => {
                builder.cubic_bezier_to(apply(ctrl1), apply(ctrl2), apply(p));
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
