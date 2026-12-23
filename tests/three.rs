#![cfg(feature = "three")]

use glam::{Affine3A, Vec3};
use manimate::prelude::*;
use std::f32::consts::{PI, TAU};

#[test]
fn surface_and_axes_build_valid_meshes() {
    let surface = Surface::new(
        |u, v| Vec3::new(u, v, (u * u + v * v).sin()),
        (-1.0, 1.0),
        (-1.0, 1.0),
        (8, 6),
    )
    .color(GREEN);
    let mesh = surface.mesh();
    assert_eq!(mesh.vertices.len(), 9 * 7);
    assert_eq!(mesh.normals.len(), mesh.vertices.len());
    assert_eq!(mesh.indices.len(), 8 * 6 * 6);
    assert_eq!(mesh.color, GREEN);
    assert!(
        mesh.indices
            .iter()
            .all(|&i| (i as usize) < mesh.vertices.len())
    );
    assert!(mesh.normals.iter().all(|n| (n.length() - 1.0).abs() < 1e-4));

    let axes = Axes3D::new(2.0).mesh();
    assert!(axes.vertices.len() >= 24);
    assert_eq!(axes.vertices.len(), axes.normals.len());
    assert_eq!(axes.vertices.len(), axes.vertex_colors.len());
    assert!(axes.indices.len().is_multiple_of(3));
    let colors: std::collections::HashSet<_> = axes
        .vertex_colors
        .iter()
        .map(|c| (c.r.to_bits(), c.g.to_bits(), c.b.to_bits()))
        .collect();
    assert_eq!(colors.len(), 3);
}

#[test]
fn three_d_scene_rotates_purely_and_camera_is_configurable() -> Result<()> {
    let mut scene = ThreeDScene::new(Config::new(320, 180));
    let surface = scene.add_surface(Surface::new(
        |u, v| Vec3::new(u, v, 0.2 * (u - v)),
        (-2.0, 2.0),
        (-2.0, 2.0),
        (4, 4),
    ));
    let camera = Camera3D::new(Vec3::new(1.0, -6.0, 4.0), Vec3::new(0.0, 0.0, 0.5));
    scene.set_camera(camera);
    scene.play(rotate3d(surface, Vec3::Y, PI).secs(2.0));

    let start = scene.evaluate(0.0);
    assert_eq!(start.camera3d(), camera);
    assert_eq!(
        start.object3d_transform(surface).expect("surface"),
        Affine3A::IDENTITY
    );
    let mid = scene.evaluate(1.0);
    let mid_transform = mid.object3d_transform(surface).expect("surface");
    assert_ne!(mid_transform, Affine3A::IDENTITY);
    let end = scene.evaluate(2.0);
    let end_transform = end.object3d_transform(surface).expect("surface");
    let rotated = end_transform.transform_point3(Vec3::X);
    assert!((rotated.x + 1.0).abs() < 1e-4, "x should flip: {rotated:?}");
    assert!(
        rotated.z.abs() < 1e-4,
        "rotation should stay in plane: {rotated:?}"
    );

    let repeat = scene.evaluate(1.0);
    assert_eq!(mid, repeat);
    assert_eq!(scene.evaluate(5.0), end);

    let full = rotate3d(surface, Vec3::Z, TAU);
    assert_eq!(full.duration(), 1.0);
    Ok(())
}
