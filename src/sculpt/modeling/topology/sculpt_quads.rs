//! Quad layouts for a fixed Sculpt rim. No rim splitting or triangle-only fallback.
use super::*;

/// Bound layout search and interior allocation independently of whole-mesh capacity.
const MAX_RIM: usize = 128;

pub(super) fn fill(
    source: &Mesh,
    mesh: &mut Mesh,
    cycle: &[usize],
    normal: Vec3,
    scale: f32,
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    if cycle.len() > MAX_RIM {
        return Err(format!(
            "Quad-oriented repair supports up to {MAX_RIM} rim edges; choose Adaptive for a larger opening"
        ));
    }
    crate::sculpt::fusion::cancelled(cancel)?;
    let first_quad = mesh.quads.len();
    let first_face = mesh.triangles.len();
    // Coons grids provide interior rows, with one shared edge per original rim edge.
    // Sculpt has already validated its curved projection; Modeling's 5% limit is
    // deliberately not used here. Discard a poor grid before trying quad pairing.
    if cycle.len().is_multiple_of(2) {
        let mut grid = mesh.clone();
        if super::grid::fill(
            source,
            &mut grid,
            cycle,
            normal,
            scale,
            CapOptions::default(),
        )
        .is_ok()
            && quality(&grid, first_quad, first_face, normal, scale).is_ok()
        {
            crate::sculpt::fusion::cancelled(cancel)?;
            *mesh = grid;
            return Ok(());
        }
    }
    crate::sculpt::fusion::cancelled(cancel)?;
    // The tree matcher requires a boundary-only seed. Never feed it the grid's
    // interior vertices or Adaptive's refined (cyclic-dual) triangle mesh.
    let (seed, _) = super::manual::triangulate_boundary_with_depth(source, cycle, true)?;
    let mut paired = mesh.clone();
    super::caps::quad_cap(&mut paired, seed, normal);
    quality(&paired, first_quad, first_face, normal, scale)?;
    crate::sculpt::fusion::cancelled(cancel)?;
    *mesh = paired;
    Ok(())
}

fn quality(
    mesh: &Mesh,
    first_quad: usize,
    first_face: usize,
    normal: Vec3,
    scale: f32,
) -> Result<(), String> {
    if mesh.quads.len() == first_quad {
        return Err("No sound quad layout fits this fixed rim; choose Adaptive. A triangle-only patch is not a quad solution".into());
    }
    for q in &mesh.quads[first_quad..] {
        let p = q.map(|i| mesh.vertices[i]);
        for i in 0..4 {
            let a = p[(i + 1) % 4] - p[i];
            let b = p[(i + 2) % 4] - p[(i + 1) % 4];
            let scaled_corner = a.cross(b).dot(normal) / (a.len() * b.len());
            let ratio = a.len().max(b.len()) / a.len().min(b.len());
            if !scaled_corner.is_finite() || scaled_corner < 0.12 || ratio > 10. {
                return Err("Quad layout has a folded, pinched or severely stretched corner; choose Adaptive or reconstruct this rim".into());
            }
        }
        let n1 = (p[1] - p[0]).cross(p[2] - p[0]).norm();
        let n2 = (p[2] - p[0]).cross(p[3] - p[0]).norm();
        if n1.dot(n2) < 0.5 {
            return Err("Quad layout is too twisted for a sound surface; choose Adaptive".into());
        }
    }
    // Gate both rendered halves of each quad and any explicitly retained triangles.
    for t in &mesh.triangles[first_face..] {
        let [a, b, c] = t.map(|i| mesh.vertices[i]);
        let area = (b - a).cross(c - a);
        let longest = [(b - a), (c - b), (a - c)]
            .into_iter()
            .map(|e| e.dot(e))
            .fold(0_f32, f32::max);
        if area.dot(normal) <= scale * scale * 1e-10 || longest / area.len() > 20. {
            return Err("Quad-oriented patch would contain folded or narrow faces; choose Adaptive or reconstruct this rim".into());
        }
    }
    Ok(())
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn sculpt_quad_gate_rejects_a_valid_logical_quad_folded_during_fitting() {
        let mut mesh = Mesh {
            vertices: vec![
                Vec3(-1., -1., 0.),
                Vec3(1., -1., 0.),
                Vec3(1., 1., 0.),
                Vec3(-1., 1., 0.),
            ],
            mask: vec![0.; 4],
            ..Default::default()
        };
        mesh.push_polygon(&[0, 1, 2, 3], 0, false);
        let n = Vec3(0., 0., 1.);
        quality(&mesh, 0, 0, n, 3.).unwrap();
        // Logical face count and storage stay valid, but fitting flips one half
        // of either possible render diagonal. Logical quads alone cannot pass it.
        mesh.vertices.swap(2, 3);
        assert_eq!(mesh.quads.len(), 1);
        assert_eq!(mesh.triangles.len(), 2);
        for diagonal in [[[0, 1, 2], [0, 2, 3]], [[0, 1, 3], [1, 2, 3]]] {
            assert!(diagonal.into_iter().any(|t| {
                let [a, b, c] = t.map(|i| mesh.vertices[i]);
                (b - a).cross(c - a).dot(n) <= 0.
            }));
        }
        assert!(quality(&mesh, 0, 0, n, 3.).is_err());
        let reopened: Mesh = serde_json::from_slice(&serde_json::to_vec(&mesh).unwrap()).unwrap();
        assert!(quality(&reopened, 0, 0, n, 3.).is_err());
    }
}
