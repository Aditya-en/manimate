use glam::{Affine3A, Vec3};

use crate::object::Color;
use crate::scene::SceneState;

/// A lit 3D vertex with position, normal and base color.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex3D {
    pub(crate) position: [f32; 3],
    pub(crate) normal: [f32; 3],
    pub(crate) color: [f32; 4],
}

impl Vertex3D {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// A CPU-side triangle mesh for the 3D pipeline.
pub(crate) struct ThreeMesh {
    pub(crate) vertices: Vec<Vertex3D>,
    pub(crate) indices: Vec<u32>,
}

/// Tessellates all 3D objects in a scene state with baked model transforms.
pub(crate) fn tessellate_three(state: &SceneState) -> ThreeMesh {
    let mut out = ThreeMesh {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for slot in &state.three.meshes {
        let base = out.vertices.len() as u32;
        for (index, vertex) in slot.mesh.vertices.iter().enumerate() {
            let position = transform_point(&slot.transform, *vertex);
            let normal = transform_normal(&slot.transform, slot.mesh.normals.get(index).copied());
            let color = slot
                .mesh
                .vertex_colors
                .get(index)
                .copied()
                .unwrap_or(slot.mesh.color);
            push_vertex(&mut out.vertices, position, normal, color);
        }
        for &index in &slot.mesh.indices {
            out.indices.push(base + index);
        }
    }
    out
}

fn transform_point(transform: &Affine3A, point: Vec3) -> Vec3 {
    transform.transform_point3(point)
}

fn transform_normal(transform: &Affine3A, normal: Option<Vec3>) -> Vec3 {
    let normal = normal.map_or(Vec3::Z, |normal| {
        transform.transform_vector3(normal).normalize_or_zero()
    });
    if normal.length_squared() > 1e-12 {
        normal
    } else {
        Vec3::Z
    }
}

fn push_vertex(vertices: &mut Vec<Vertex3D>, position: Vec3, normal: Vec3, color: Color) {
    vertices.push(Vertex3D {
        position: [position.x, position.y, position.z],
        normal: [normal.x, normal.y, normal.z],
        color: [color.r, color.g, color.b, color.a],
    });
}
