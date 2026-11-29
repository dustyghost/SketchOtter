use super::*;
use crate::sculpt::{Brush, Dab, Kind, Primitive, PrimitiveKind, Symmetry};

fn reconstructed<T>(f: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            RECONSTRUCT.set(false);
        }
    }
    let _reset = Reset;
    RECONSTRUCT.set(true);
    f()
}

fn fixtures() -> Vec<Mesh> {
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [6; 3];
    let mut quads = cube.mesh().unwrap();
    for vertex in &mut quads.vertices {
        *vertex = vertex.norm();
    }
    let mut triangles = quads.clone();
    triangles.quads.clear();
    let mut mixed = quads.clone();
    mixed.quads.truncate(mixed.quads.len() / 2);
    let mut reordered = quads.clone();
    reordered.triangles.reverse();
    for t in &mut reordered.triangles {
        t.rotate_left(1);
    }
    let mut alternate = quads.clone();
    alternate.triangles = alternate
        .quads
        .iter()
        .flat_map(|&[a, b, c, d]| [[a, b, d], [b, c, d]])
        .collect();
    let mut open = Primitive::for_kind(PrimitiveKind::Cube).mesh().unwrap();
    open.quads.pop();
    open.triangles.truncate(open.triangles.len() - 2);
    vec![quads, triangles, mixed, reordered, alternate, open]
}

#[test]
fn logical_face_order_matches_reconstruction_for_render_diagonals_and_mixed_meshes() {
    for mut mesh in fixtures() {
        mesh.validate().unwrap();
        for edit in 0..3 {
            let actual: Vec<_> = mesh
                .sculpt_faces()
                .map(|p| (p.vertices().to_vec(), p.area_vector(&mesh.vertices)))
                .collect();
            let expected: Vec<_> = mesh
                .polygons()
                .iter()
                .map(|p| (p.vertices.clone(), p.area_vector(&mesh.vertices)))
                .collect();
            assert_eq!(actual, expected, "topology edit {edit}");
            // Same face/vertex counts must not conceal connectivity changes.
            if !mesh.quads.is_empty() {
                mesh.quads.rotate_left(1);
            }
            mesh.triangles.rotate_left(1);
        }
    }
}

#[test]
fn brush_results_match_reconstruction_with_masks_visibility_symmetry_and_reductions() {
    for (fixture, mut mesh) in fixtures().into_iter().enumerate() {
        mesh.mask = (0..mesh.vertices.len())
            .map(|i| if i % 7 == 0 { 1. } else { (i % 3) as f32 * 0.2 })
            .collect();
        mesh.hidden_faces = (0..mesh.triangles.len()).map(|i| i % 19 == 0).collect();
        for kind in [
            Kind::Standard,
            Kind::Clay,
            Kind::Smooth,
            Kind::Inflate,
            Kind::Grab,
        ] {
            let mut brush = Brush::new(kind);
            brush.strength = 1.;
            for radius in [0.18, 0.65] {
                for symmetry in [false, true] {
                    let normal = Vec3(0.2, 0.23, 1.).norm();
                    let dab = Dab {
                        center: normal,
                        normal,
                        right: Vec3(1., 0., 0.),
                        up: Vec3(0., 1., 0.),
                        radius,
                        pressure: 0.75,
                        delta: Vec3(0., 0., -3.),
                        invert: false,
                    };
                    let dabs = Symmetry {
                        enabled: symmetry,
                        ..Default::default()
                    }
                    .dabs(dab);
                    let mut actual = mesh.clone();
                    let mut expected = mesh.clone();
                    for step in 0..3 {
                        let expected_changed = reconstructed(|| expected.stamp_many(&brush, &dabs));
                        let actual_changed = actual.stamp_many(&brush, &dabs);
                        assert_eq!(actual_changed, expected_changed);
                        let bits = |mesh: &Mesh| {
                            mesh.vertices
                                .iter()
                                .map(|v| [v.0.to_bits(), v.1.to_bits(), v.2.to_bits()])
                                .collect::<Vec<_>>()
                        };
                        assert_eq!(bits(&actual), bits(&expected));
                        assert_eq!(
                            actual, expected,
                            "fixture={fixture} kind={kind:?} radius={radius} symmetry={symmetry} step={step}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ordinary_quad_and_triangle_dabs_do_not_reconstruct_polygons() {
    for mut mesh in fixtures().into_iter().take(2) {
        let before = Mesh::polygon_build_count();
        for kind in [Kind::Standard, Kind::Smooth] {
            let changed = mesh.stamp_many(
                &Brush::new(kind),
                &[Dab {
                    center: Vec3(0., 0., 1.),
                    normal: Vec3(0., 0., 1.),
                    right: Vec3(1., 0., 0.),
                    up: Vec3(0., 1., 0.),
                    radius: 0.3,
                    pressure: 1.,
                    delta: Vec3::default(),
                    invert: false,
                }],
            );
            assert!(changed);
        }
        assert_eq!(Mesh::polygon_build_count(), before);
    }
}
