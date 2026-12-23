use crate::Result;
use crate::object::{Color, Style};
use crate::render::cache::{self, MeshPart};
use crate::scene::SceneState;
use glam::{Affine2, Vec2};
use kurbo::BezPath;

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

const TARGET_PIXEL_TOLERANCE: f32 = 0.2;

/// Tessellates all visible objects in painter's order at the given world-to-pixel scale.
pub(crate) fn tessellate_state(state: &SceneState, pixels_per_world: f32) -> Result<Mesh> {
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
        tessellate_node(
            state,
            index,
            Affine2::IDENTITY,
            1.0,
            pixels_per_world,
            &mut mesh,
        )?;
    }
    Ok(mesh)
}

fn tessellate_node(
    state: &SceneState,
    index: usize,
    parent_transform: Affine2,
    parent_opacity: f32,
    pixels_per_world: f32,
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
            tessellate_geometry(
                &object.geometry,
                object.style,
                transform,
                opacity,
                pixels_per_world,
                mesh,
            )?;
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
            tessellate_geometry(
                &glyph.geometry,
                style,
                transform,
                opacity,
                pixels_per_world,
                mesh,
            )?;
        }
    }
    for &child in &object.children {
        tessellate_node(state, child, transform, opacity, pixels_per_world, mesh)?;
    }
    Ok(())
}

fn tessellate_geometry(
    geometry: &BezPath,
    style: Style,
    transform: Affine2,
    opacity: f32,
    pixels_per_world: f32,
    mesh: &mut Mesh,
) -> Result<()> {
    let has_fill = style.fill.is_some();
    let has_stroke = style.stroke.is_some() && style.stroke_width > 0.0;
    let tolerance = local_tolerance(pixels_per_world, transform);
    let key = cache::key(
        geometry,
        has_fill,
        has_stroke,
        style.stroke_width,
        tolerance,
    );
    let template = cache::template(geometry, key)?;
    if let Some(color) = style.fill
        && let Some(part) = &template.fill
    {
        append_part(mesh, part, transform, color, opacity);
    }
    if let Some(color) = style.stroke
        && let Some(part) = &template.stroke
    {
        append_part(mesh, part, transform, color, opacity);
    }
    Ok(())
}

fn local_tolerance(pixels_per_world: f32, transform: Affine2) -> f32 {
    let local_scale = transform
        .matrix2
        .x_axis
        .length()
        .max(transform.matrix2.y_axis.length());
    let pixels_per_local = pixels_per_world * local_scale;
    if pixels_per_local.is_finite() && pixels_per_local > 0.0 {
        TARGET_PIXEL_TOLERANCE / pixels_per_local
    } else {
        TARGET_PIXEL_TOLERANCE
    }
}

fn append_part(mesh: &mut Mesh, part: &MeshPart, transform: Affine2, color: Color, opacity: f32) {
    let alpha = color.a * opacity;
    if alpha <= 0.0 {
        return;
    }
    let base = mesh.vertices.len() as u32;
    mesh.vertices.reserve(part.vertices.len());
    for vertex in &part.vertices {
        let position =
            transform.transform_point2(Vec2::new(vertex.position[0], vertex.position[1]));
        mesh.vertices.push(Vertex {
            position: [position.x, position.y],
            color: [color.r, color.g, color.b, alpha],
        });
    }
    mesh.indices
        .extend(part.indices.iter().map(|index| index + base));
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::BezPath;

    #[test]
    fn cache_reuses_tessellation_across_color_and_transform() -> Result<()> {
        let mut geometry = BezPath::new();
        geometry.move_to((-3.123, -1.271));
        geometry.curve_to((-2.53, 0.41), (-0.9, 2.31), (1.7, 0.77));
        geometry.close_path();
        let fill_vertices = {
            let template =
                cache::template(&geometry, cache::key(&geometry, true, false, 0.0, 0.002))?;
            template.fill.as_ref().map_or(0, |part| part.vertices.len())
        };
        let mut mesh = Mesh::new();
        let before = cache::stats();
        let red = Style {
            fill: Some(Color::RED),
            stroke: None,
            ..Style::default()
        };
        tessellate_geometry(&geometry, red, Affine2::IDENTITY, 1.0, 90.0, &mut mesh)?;
        let after_first = cache::stats();
        assert_eq!(after_first.0, before.0);
        assert_eq!(after_first.1, before.1 + 1);

        let blue = Style {
            fill: Some(Color::BLUE),
            stroke: None,
            ..Style::default()
        };
        let transform = Affine2::from_translation(Vec2::new(1.5, -2.0));
        tessellate_geometry(&geometry, blue, transform, 0.5, 90.0, &mut mesh)?;
        let after_second = cache::stats();
        assert_eq!(after_second.1, after_first.1);
        assert_eq!(after_second.0, after_first.0 + 1);
        assert_eq!(mesh.vertices.len(), fill_vertices * 2);

        let scaled = Affine2::from_scale(Vec2::splat(2.0));
        tessellate_geometry(&geometry, red, scaled, 1.0, 90.0, &mut mesh)?;
        let after_third = cache::stats();
        assert_eq!(after_third.1, after_second.1 + 1);
        Ok(())
    }
}
