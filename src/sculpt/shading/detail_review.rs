//! Controlled diagnostic alternatives on unchanged saved geometry.
use super::*;
thread_local! { pub(crate) static MODE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) }; }
pub(super) fn override_shading(mesh: &Mesh) -> Option<SurfaceShading> {
    let mode = MODE.get();
    if mode == 0 {
        return None;
    }
    let diagonals: std::collections::HashSet<_> = mesh
        .quads
        .iter()
        .map(|q| [q[0].min(q[2]), q[0].max(q[2])])
        .collect();
    let mut parents: Vec<_> = (0..mesh.triangles.len() * 3).collect();
    let normals = face_normals(mesh);
    SurfaceShadingTopology::for_each_pair(mesh, |a, x| {
        let tri = mesh.triangles[a / 3];
        let i = tri[a % 3];
        let j = tri[(a % 3 + 1) % 3];
        if mode == 1
            || (mode == 2 && diagonals.contains(&[i.min(j), i.max(j)]))
            || normals[a / 3].dot(normals[x / 3]) > 0.5
        {
            let b = a / 3 * 3 + (a % 3 + 1) % 3;
            let y = x / 3 * 3 + (x % 3 + 1) % 3;
            join(&mut parents, a, y);
            join(&mut parents, b, x);
        }
    });
    Some(finish_shading(mesh, parents, &normals, None))
}

#[cfg(any(not(feature = "focused-retopology"), feature = "qa-divide"))]
mod tests {
    use super::*;
    fn folded() -> Mesh {
        Mesh {
            vertices: vec![
                Vec3(0., 0., 0.),
                Vec3(1., 0., 0.),
                Vec3(0., 1., 0.),
                Vec3(0., -0.2, 1.),
            ],
            triangles: vec![[0, 1, 2], [1, 0, 3]],
            mask: vec![0.; 4],
            ..Default::default()
        }
    }
    #[test]
    fn detail_smooth_surface_preserves_continuity_and_exact_cached_shading() {
        let mut mesh = folded();
        assert_eq!(mesh.surface_shading().vertices.len(), 6);
        let topology = SurfaceShadingTopology::new(&mesh);
        mesh.mark_smooth_surface();
        let expected = mesh.surface_shading();
        assert_eq!(expected.vertices.len(), 4);
        for actual in [
            topology.shade(&mesh),
            topology.compact_shade(&mesh, |_| {}),
            topology.shade_wide(&mesh),
        ] {
            assert_eq!(actual.triangles, expected.triangles);
            for ((i, a), (j, b)) in actual.vertices.iter().zip(&expected.vertices) {
                assert_eq!(i, j);
                assert_eq!(
                    [a.0.to_bits(), a.1.to_bits(), a.2.to_bits()],
                    [b.0.to_bits(), b.1.to_bits(), b.2.to_bits()]
                );
            }
        }
    }
    #[test]
    fn detail_smooth_surface_keeps_explicit_edges_and_expires_on_reindex() {
        let mut mesh = folded();
        mesh.mark_smooth_surface();
        mesh.creases = vec![[0, 1]];
        assert_eq!(mesh.surface_shading().vertices.len(), 6);
        mesh.creases.clear();
        mesh.set_shading_seams(vec![[0, 1]]);
        assert!(mesh.has_smooth_shading());
        assert_eq!(mesh.surface_shading().vertices.len(), 6);
        let cached = SurfaceShadingTopology::new(&mesh).shade(&mesh);
        assert_eq!(cached.triangles, mesh.surface_shading().triangles);
        mesh.set_shading_seams(vec![]);
        assert!(mesh.has_smooth_shading());
        assert_eq!(mesh.surface_shading().vertices.len(), 4);
        let stored = serde_json::to_string(&mesh).unwrap();
        let loaded: Mesh = serde_json::from_str(&stored).unwrap();
        assert!(loaded.has_smooth_shading());
        mesh.triangles.rotate_left(1);
        assert!(!mesh.has_smooth_shading());
        assert_eq!(mesh.surface_shading().vertices.len(), 6);
    }
    #[test]
    fn detail_smooth_divide_inherits_policy_without_rounding_the_cage_or_losing_seams() {
        let mut p = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Cube);
        p.divisions = [1; 3];
        let mut mesh = p.mesh().unwrap();
        let edge = mesh.polygon_edges()[0];
        mesh.set_shading_seams(vec![edge]);
        let mut g = crate::sculpt::Geometry::new(mesh);
        g.divide(1.).unwrap();
        assert!(g.mesh.has_smooth_shading());
        assert!(!g.settings.lower[0].has_smooth_shading());
        assert_eq!(g.mesh.shading_edges().len(), 2);
        g.divide(0.).unwrap();
        assert!(g.mesh.has_smooth_shading());
        assert_eq!(g.mesh.shading_edges().len(), 4);
        g.set_level(1).unwrap();
        assert!(!g.mesh.has_smooth_shading());
        g.set_level(3).unwrap();
        assert!(g.mesh.has_smooth_shading());
    }
}
