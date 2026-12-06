//! Explicit local repairs. Never replace the source on rejection or cancellation.
use super::fusion::{Boundary, boundaries_cancellable, cancelled};
use super::{CapOptions, CapStrategy, Mesh};

pub(crate) struct Repair {
    pub mesh: Mesh,
    /// One outcome per detected rim, including excluded rims.
    pub outcomes: Vec<String>,
    pub sealed: usize,
    pub remaining: usize,
}

pub(crate) fn preview(
    source: &Mesh,
    rims: &[Boundary],
    included: &[bool],
    spacing: u32,
    fairing: u32,
    cancel: &dyn Fn() -> bool,
) -> Result<Repair, String> {
    if included.len() != rims.len() {
        return Err("Detect the openings again".into());
    }
    let mut mesh = source.clone();
    let mut outcomes = Vec::new();
    let mut sealed = 0;
    for (rim, &include) in rims.iter().zip(included) {
        cancelled(cancel)?;
        if !include {
            outcomes.push("Left open by choice".into());
            continue;
        }
        let attempt = (|| {
            source.protect_model_vertices(&rim.vertices, true)?;
            let edges: Vec<_> = rim
                .vertices
                .iter()
                .copied()
                .zip(rim.vertices.iter().copied().cycle().skip(1))
                .take(rim.vertices.len())
                .map(|(a, b)| [a, b])
                .collect();
            let candidate = mesh.sculpt_boundary_patch(
                &edges,
                CapOptions {
                    strategy: CapStrategy::Adaptive,
                    spacing,
                    fairing,
                    sculpt: true,
                    ..Default::default()
                },
                cancel,
            )?;
            source.check_model_protection(&candidate, true)?;
            Ok::<_, String>(candidate)
        })();
        cancelled(cancel)?;
        match attempt {
            Ok(candidate) => {
                let faces = candidate.triangles.len() - mesh.triangles.len();
                mesh = candidate;
                sealed += 1;
                outcomes.push(format!("Ready · {faces} triangles"));
            }
            Err(reason) => outcomes.push(format!("Rejected · {reason}")),
        }
    }
    let remaining = boundaries_cancellable(&mesh, cancel)?.len();
    if remaining + sealed != rims.len() {
        return Err("Repair did not close exactly the intended rims; original kept".into());
    }
    Ok(Repair {
        mesh,
        outcomes,
        sealed,
        remaining,
    })
}

#[cfg(all(test, not(feature = "focused-retopology")))]
pub(crate) mod tests {
    use super::*;
    use crate::sculpt::Vec3;

    /// Open tube: mixed/quad side walls and independently selectable end rims.
    pub(crate) fn fixture(points: &[[f32; 3]], mixed: bool) -> Mesh {
        let n = points.len();
        let mut mesh = Mesh {
            vertices: points
                .iter()
                .map(|p| Vec3(p[0], p[1], p[2]))
                .chain(points.iter().map(|p| Vec3(p[0], p[1], -2.)))
                .collect(),
            mask: vec![0.; n * 2],
            ..Default::default()
        };
        for i in 0..n {
            let j = (i + 1) % n;
            if mixed && i % 2 == 0 {
                mesh.push_polygon(&[j, i, i + n], 0, false);
                mesh.push_polygon(&[j, i + n, j + n], 0, false);
            } else {
                mesh.push_polygon(&[j, i, i + n, j + n], 0, false);
            }
        }
        mesh
    }
    pub(crate) fn curved() -> Mesh {
        fixture(
            &[
                [-1., -1., 0.],
                [0., -1., 0.35],
                [1., -1., 0.],
                [1., 1., 0.4],
                [0.2, 1., 0.1],
                [0.2, 0., 0.3],
                [-1., 0.4, 0.],
            ],
            true,
        )
    }
    pub(crate) fn top_only(mesh: &Mesh, rims: &[Boundary]) -> Vec<bool> {
        rims.iter()
            .map(|r| r.vertices.iter().all(|&v| mesh.vertices[v].2 > -1.))
            .collect()
    }
    #[test]
    fn sculpt_repair_curved_concave_mixed_welds_and_preserves_source() {
        for mixed in [false, true] {
            let mut source = curved();
            if !mixed {
                source.quads.clear();
            } // same geometry, all triangle representation
            let rims = boundaries_cancellable(&source, &|| false).unwrap();
            assert_eq!(rims.len(), 2);
            let included = top_only(&source, &rims);
            let result = preview(&source, &rims, &included, 65, 30, &|| false).unwrap();
            assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
            assert_eq!(result.remaining, 1);
            assert_eq!(
                &result.mesh.vertices[..source.vertices.len()],
                &source.vertices
            );
            assert_eq!(
                &result.mesh.triangles[..source.triangles.len()],
                &source.triangles
            );
            assert_eq!(&result.mesh.quads[..source.quads.len()], &source.quads);
            crate::sculpt::fusion::validate_surface(&result.mesh).unwrap();
            let old = crate::sculpt::ModelingSymmetry::new(&source, &Default::default()).unwrap();
            let rim = rims.iter().zip(&included).find(|(_, yes)| **yes).unwrap().0;
            let edges: Vec<_> = rim
                .vertices
                .iter()
                .copied()
                .zip(rim.vertices.iter().copied().cycle().skip(1))
                .take(rim.vertices.len())
                .map(|(a, b)| [a, b])
                .collect();
            assert!(
                source
                    .fill_model_boundary(&edges, &old, Default::default())
                    .is_err(),
                "fixture exceeds Modeling depth tolerance"
            );
            let coarse = preview(&source, &rims, &included, 200, 0, &|| false).unwrap();
            assert!(result.mesh.triangles.len() > coarse.mesh.triangles.len());
        }
    }
    #[test]
    fn sculpt_repair_seals_small_triangle_and_quad_punctures() {
        for points in [
            vec![[-0.01, -0.01, 0.], [0.01, -0.01, 0.], [0., 0.01, 0.]],
            vec![
                [-0.01, -0.01, 0.],
                [0.01, -0.01, 0.],
                [0.01, 0.01, 0.],
                [-0.01, 0.01, 0.],
            ],
        ] {
            let source = fixture(&points, false);
            let rims = boundaries_cancellable(&source, &|| false).unwrap();
            let result = preview(&source, &rims, &top_only(&source, &rims), 100, 30, &|| {
                false
            })
            .unwrap();
            assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
            assert_eq!(result.remaining, 1);
            assert_eq!(
                &result.mesh.vertices[..source.vertices.len()],
                &source.vertices
            );
            crate::sculpt::fusion::validate_surface(&result.mesh).unwrap();
        }
    }
    #[test]
    fn sculpt_repair_preserves_attributes_and_marks_added_uvs_unmapped() {
        let mut source = curved();
        source.materials = vec![
            crate::sculpt::Material::from_srgb([0.3, 0.5, 0.7], 0.4, 0.);
            source.vertices.len()
        ];
        source.create_vertex_group("Rim".into(), 0., true).unwrap();
        source.creases = vec![[0, 1]];
        source.set_shading_seams(vec![[0, 1]]);
        source.uv.topology = source.triangles.clone();
        source.uv.corners = vec![[[0., 0.], [1., 0.], [0., 1.]]; source.triangles.len()];
        source.uv.masks = vec![[0.3; 3]; source.triangles.len()];
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        let result = preview(&source, &rims, &top_only(&source, &rims), 50, 30, &|| false).unwrap();
        assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
        let out = result.mesh;
        assert!(out.vertices.len() > source.vertices.len());
        assert_eq!(&out.materials[..source.vertices.len()], &source.materials);
        assert!(
            out.materials
                .iter()
                .all(|m| (m.roughness - 0.4).abs() < 1e-5)
        );
        assert_eq!(
            &out.vertex_groups[0].weights[..source.vertices.len()],
            &source.vertex_groups[0].weights
        );
        assert_eq!(&out.mask[..source.vertices.len()], &source.mask);
        assert_eq!(out.creases, source.creases);
        assert_eq!(out.shading_edges(), source.shading_edges());
        assert!(out.uv.current(&out));
        assert_eq!(
            &out.uv.corners[..source.triangles.len()],
            &source.uv.corners
        );
        assert_eq!(&out.uv.masks[..source.triangles.len()], &source.uv.masks);
        assert!((source.triangles.len()..out.triangles.len()).all(|f| !out.uv.mapped(f)));
        out.validate().unwrap();
    }
    #[test]
    fn sculpt_repair_reports_protection_exclusion_and_cancel_without_edits() {
        let mut source = curved();
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        source.mask[0] = 1.;
        let before = source.clone();
        let result = preview(&source, &rims, &top_only(&source, &rims), 100, 30, &|| {
            false
        })
        .unwrap();
        assert_eq!(result.sealed, 0);
        assert!(result.outcomes.iter().any(|s| s.contains("masked")));
        assert_eq!(result.mesh, before);
        source.mask[0] = 0.;
        source.hidden_faces[0] = true;
        let result = preview(&source, &rims, &[true, true], 100, 30, &|| false).unwrap();
        assert!(result.outcomes.iter().any(|s| s.contains("hidden")));
        let excluded = preview(&source, &rims, &[false, false], 100, 30, &|| false).unwrap();
        assert_eq!(excluded.mesh, source);
        assert!(preview(&source, &rims, &[true, true], 100, 30, &|| true).is_err());
    }
    #[test]
    fn sculpt_repair_rejects_crossing_rims_and_intersecting_thin_sheets() {
        let source = fixture(
            &[[-1., -1., 0.], [1., 1., 0.], [-1., 1., 0.], [1., -1., 0.]],
            false,
        );
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        let result = preview(&source, &rims, &top_only(&source, &rims), 100, 30, &|| {
            false
        })
        .unwrap();
        assert_eq!(result.sealed, 0);
        assert_eq!(result.mesh, source);
        let mut source = fixture(
            &[[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]],
            true,
        );
        let start = source.vertices.len();
        source.vertices.extend([
            Vec3(-0.4, 0., -0.02),
            Vec3(0.4, 0., -0.02),
            Vec3(0., 0.4, 0.02),
        ]);
        source.mask.resize(source.vertices.len(), 0.);
        source.push_polygon(&[start, start + 1, start + 2], 0, false);
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        let included: Vec<_> = rims.iter().map(|r| r.vertices.contains(&0)).collect();
        let result = preview(&source, &rims, &included, 100, 30, &|| false).unwrap();
        assert_eq!(result.sealed, 0, "{:?}", result.outcomes);
        assert!(result.outcomes.iter().any(|s| s.contains("intersect")));
        assert_eq!(result.mesh, source);
    }
}
