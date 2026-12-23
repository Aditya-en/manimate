use glam::Vec3;

use crate::object::Color;

/// A triangle mesh with per-vertex normals and a single base color.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh3D {
    /// Vertex positions in object-local coordinates.
    pub vertices: Vec<Vec3>,
    /// Unit vertex normals used for directional lighting.
    pub normals: Vec<Vec3>,
    /// Triangle-list indices into `vertices`.
    pub indices: Vec<u32>,
    /// Base color before lighting.
    pub color: Color,
    /// Optional per-vertex colors that override `color` when present.
    pub vertex_colors: Vec<Color>,
}

impl Mesh3D {
    /// Creates a mesh and computes smooth area-weighted vertex normals.
    pub fn new(vertices: Vec<Vec3>, indices: Vec<u32>, color: Color) -> Self {
        let mut normals = vec![Vec3::ZERO; vertices.len()];
        for triangle in indices.as_chunks::<3>().0 {
            let (Some(&a), Some(&b), Some(&c)) = (
                vertices.get(triangle[0] as usize),
                vertices.get(triangle[1] as usize),
                vertices.get(triangle[2] as usize),
            ) else {
                continue;
            };
            let normal = (b - a).cross(c - a);
            for index in triangle {
                if let Some(slot) = normals.get_mut(*index as usize) {
                    *slot += normal;
                }
            }
        }
        for normal in &mut normals {
            *normal = if normal.length_squared() > 1e-12 {
                normal.normalize()
            } else {
                Vec3::Z
            };
        }
        Self {
            vertices,
            normals,
            indices,
            color,
            vertex_colors: Vec::new(),
        }
    }

    /// Creates a mesh with explicit normals and a base color.
    pub fn with_normals(
        vertices: Vec<Vec3>,
        normals: Vec<Vec3>,
        indices: Vec<u32>,
        color: Color,
    ) -> Self {
        let normals = vertices
            .iter()
            .enumerate()
            .map(|(index, _)| {
                normals.get(index).copied().map_or(Vec3::Z, |normal| {
                    if normal.length_squared() > 1e-12 {
                        normal.normalize()
                    } else {
                        Vec3::Z
                    }
                })
            })
            .collect();
        Self {
            vertices,
            normals,
            indices,
            color,
            vertex_colors: Vec::new(),
        }
    }

    /// Returns a copy of this mesh with a different base color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// A smooth parametric surface mesh z = f(u, v) over a rectangular domain.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    mesh: Mesh3D,
}

impl Surface {
    /// Builds a surface by sampling `f` over `u_range` and `v_range`.
    pub fn new(
        f: impl Fn(f32, f32) -> Vec3,
        u_range: (f32, f32),
        v_range: (f32, f32),
        resolution: (usize, usize),
    ) -> Self {
        let nu = resolution.0.max(1);
        let nv = resolution.1.max(1);
        let mut vertices = Vec::with_capacity((nu + 1) * (nv + 1));
        for iu in 0..=nu {
            let tu = iu as f32 / nu as f32;
            let u = u_range.0 + (u_range.1 - u_range.0) * tu;
            for iv in 0..=nv {
                let tv = iv as f32 / nv as f32;
                let v = v_range.0 + (v_range.1 - v_range.0) * tv;
                let point = f(u, v);
                vertices.push(if point.is_finite() { point } else { Vec3::ZERO });
            }
        }
        let mut indices = Vec::with_capacity(nu * nv * 6);
        let stride = nv + 1;
        for iu in 0..nu {
            for iv in 0..nv {
                let a = (iu * stride + iv) as u32;
                let b = ((iu + 1) * stride + iv) as u32;
                let c = ((iu + 1) * stride + iv + 1) as u32;
                let d = (iu * stride + iv + 1) as u32;
                indices.extend_from_slice(&[a, b, c, a, c, d]);
            }
        }
        Self {
            mesh: Mesh3D::new(vertices, indices, crate::BLUE),
        }
    }

    /// Returns a copy of the surface with a different base color.
    pub fn color(mut self, color: Color) -> Self {
        self.mesh.color = color;
        self
    }

    /// Returns the generated triangle mesh.
    pub fn mesh(&self) -> &Mesh3D {
        &self.mesh
    }

    pub(crate) fn into_mesh(self) -> Mesh3D {
        self.mesh
    }
}

/// A set of three colored 3D axes centered at the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes3D {
    length: f32,
}

impl Axes3D {
    /// Creates axes extending `length` units along each positive and negative direction.
    pub fn new(length: f32) -> Self {
        Self {
            length: if length.is_finite() && length > 0.0 {
                length
            } else {
                1.0
            },
        }
    }

    /// Builds the triangle mesh for the three axes.
    pub fn mesh(&self) -> Mesh3D {
        let radius = (self.length * 0.008).clamp(0.015, 0.05);
        let mut builder = MeshBuilder::default();
        builder.segment(
            Vec3::new(-self.length, 0.0, 0.0),
            Vec3::new(self.length, 0.0, 0.0),
            radius,
            crate::RED,
        );
        builder.segment(
            Vec3::new(0.0, -self.length, 0.0),
            Vec3::new(0.0, self.length, 0.0),
            radius,
            crate::GREEN,
        );
        builder.segment(
            Vec3::new(0.0, 0.0, -self.length),
            Vec3::new(0.0, 0.0, self.length),
            radius,
            crate::BLUE,
        );
        builder.build()
    }
}

#[derive(Default)]
struct MeshBuilder {
    vertices: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<Color>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, normal: Vec3, color: Color) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&[a, b, c, d]);
        self.normals
            .extend_from_slice(&[normal, normal, normal, normal]);
        self.colors.extend_from_slice(&[color, color, color, color]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn segment(&mut self, start: Vec3, end: Vec3, radius: f32, color: Color) {
        let direction = (end - start).normalize_or_zero();
        if direction.length_squared() <= 0.0 {
            return;
        }
        let helper = if direction.y.abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::X
        };
        let u = direction.cross(helper).normalize_or_zero() * radius;
        let v = direction.cross(u.normalize_or_zero()).normalize_or_zero() * radius;
        let corners = [u + v, -u + v, -u - v, u - v];
        let s: Vec<Vec3> = corners.iter().map(|corner| start + *corner).collect();
        let e: Vec<Vec3> = corners.iter().map(|corner| end + *corner).collect();
        for i in 0..4 {
            let j = (i + 1) % 4;
            let normal = (corners[i] - corners[j])
                .cross(direction)
                .normalize_or_zero();
            self.quad(s[i], s[j], e[j], e[i], normal, color);
        }
        self.quad(s[0], s[1], s[2], s[3], -direction, color);
        self.quad(e[0], e[3], e[2], e[1], direction, color);
    }

    fn build(self) -> Mesh3D {
        let mut mesh =
            Mesh3D::with_normals(self.vertices, self.normals, self.indices, crate::WHITE);
        mesh.vertex_colors = self.colors;
        mesh
    }
}
