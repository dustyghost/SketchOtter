use super::*;
#[test]
fn adaptive_protection_respects_hidden_groups_without_hidden_faces() {
    let mut mesh = Mesh::starting_sphere();
    mesh.vertex_groups[0].visible = false;
    assert!(mesh.hidden_faces.is_empty());
    assert!(
        mesh.adaptive_protected_vertices(false)
            .into_iter()
            .all(|v| v)
    );
}

#[test]
fn adaptive_topology_keeps_face_visibility_and_hidden_positions() {
    let mut m = crate::sculpt::Mesh::starting_sphere();
    m.hidden_faces = m
        .triangles
        .iter()
        .map(|t| t.iter().any(|&v| m.vertices[v].0 > 0.))
        .collect();
    let hidden_points: Vec<_> = m
        .triangles
        .iter()
        .enumerate()
        .filter(|(i, _)| !m.face_visible(*i))
        .flat_map(|(_, t)| t.iter().map(|&v| m.vertices[v]))
        .collect();
    let brush = Brush::new(Kind::Standard);
    let dab = Dab {
        center: Vec3(-1., 0., 0.),
        normal: Vec3(-1., 0., 0.),
        right: Vec3(0., 0., 1.),
        up: Vec3(0., 1., 0.),
        radius: 2.,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    assert!(m.split_local(&brush, &[dab], &[], 0.02, 16, false) > 0);
    m.validate_closed().unwrap();
    assert!(m.hidden_face_count() > 0);
    m.collapse_local(
        &brush,
        &[dab],
        &[],
        CollapseOptions {
            threshold: 0.3,
            limit: 16,
            unmasked_only: false,
            preserve_surface: false,
        },
    );
    m.validate_closed().unwrap();
    assert!(m.hidden_face_count() > 0);
    for p in hidden_points {
        assert!(m.vertices.contains(&p));
    }
}
#[test]
fn adaptive_splits_and_collapses_preserve_groups() {
    let mut m = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Cube)
        .mesh()
        .unwrap();
    m.create_vertex_group("Whole".into(), 0.5, true).unwrap();
    let brush = Brush::new(Kind::Standard);
    let dab = Dab {
        center: Vec3(0., 0., 1.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 10.,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    assert!(m.split_local(&brush, &[dab], &[], 0.1, 16, false) > 0);
    m.validate_closed().unwrap();
    assert_eq!(m.polygroups, vec![1; m.triangles.len()]);
    assert!(m.vertex_groups[0].weights.iter().all(|&w| w == 1.));
    let count = m.collapse_local(
        &brush,
        &[dab],
        &[],
        CollapseOptions {
            threshold: 3.,
            limit: 16,
            unmasked_only: false,
            preserve_surface: false,
        },
    );
    assert!(count > 0);
    m.validate_closed().unwrap();
    assert_eq!(m.polygroups, vec![1; m.triangles.len()]);
    assert!(m.vertex_groups[0].weights.iter().all(|&w| w == 1.));
}
