//! Explicit local repairs. Never replace the source on rejection or cancellation.
use super::fusion::{Boundary, boundaries_cancellable, cancelled};
use super::{CapOptions, CapStrategy, Mesh};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Strategy {
    Adaptive,
    #[default]
    Quads,
}
impl Strategy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Adaptive => "Adaptive triangles",
            Self::Quads => "Quad-oriented",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Options {
    pub strategy: Strategy,
    pub spacing: u32,
    pub fairing: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            strategy: Strategy::Quads,
            spacing: 100,
            fairing: 30,
        }
    }
}

pub(crate) struct Repair {
    pub mesh: Mesh,
    /// One outcome per detected rim, including excluded rims.
    pub outcomes: Vec<String>,
    pub sealed: usize,
    pub remaining: usize,
    pub quads: usize,
    pub triangles: usize,
}

pub(crate) fn preview(
    source: &Mesh,
    rims: &[Boundary],
    included: &[bool],
    options: Options,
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
                    strategy: match options.strategy {
                        Strategy::Adaptive => CapStrategy::Adaptive,
                        Strategy::Quads => CapStrategy::Quads,
                    },
                    spacing: options.spacing,
                    fairing: options.fairing,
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
                let quads = candidate.quads.len() - mesh.quads.len();
                let triangles = candidate.triangles.len() - mesh.triangles.len() - 2 * quads;
                let mut outcome = format!("Ready · {quads} quads · {triangles} triangles");
                if options.strategy == Strategy::Quads && rim.vertices.len() > 128 {
                    outcome.push_str(" · Dense fixed-rim layout");
                }
                if options.strategy == Strategy::Quads && triangles > 0 {
                    outcome.push_str(if rim.vertices.len().is_multiple_of(2) {
                        " · Mixed patch: triangles retained for layout quality"
                    } else {
                        " · Mixed patch: an odd fixed rim cannot be all quads"
                    });
                }
                mesh = candidate;
                sealed += 1;
                outcomes.push(outcome);
            }
            Err(reason) => outcomes.push(format!("Rejected · {reason}")),
        }
    }
    let remaining = boundaries_cancellable(&mesh, cancel)?.len();
    if remaining + sealed != rims.len() {
        return Err("Repair did not close exactly the intended rims; original kept".into());
    }
    let quads = mesh.quads.len() - source.quads.len();
    let triangles = mesh.triangles.len() - source.triangles.len() - 2 * quads;
    Ok(Repair {
        mesh,
        quads,
        triangles,
        outcomes,
        sealed,
        remaining,
    })
}

#[cfg(all(test, not(feature = "focused-retopology")))]
pub(crate) mod tests {
    use super::*;
    use crate::sculpt::Vec3;
    use std::collections::BTreeMap;
    fn preview(
        source: &Mesh,
        rims: &[Boundary],
        included: &[bool],
        spacing: u32,
        fairing: u32,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Repair, String> {
        super::preview(
            source,
            rims,
            included,
            Options {
                strategy: Strategy::Adaptive,
                spacing,
                fairing,
                ..Default::default()
            },
            cancel,
        )
    }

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
    #[ignore = "manual exact dense sculpt regression; set CLAY_DENSE_REPAIR_PROJECT to a copied recovery .clay"]
    fn dense_quad_exact_recovery_review() {
        exact_saved_review(Strategy::Quads);
    }
    #[test]
    #[ignore = "manual Adaptive regression on a stable saved scene copy"]
    fn adaptive_exact_saved_scene_review() {
        exact_saved_review(Strategy::Adaptive);
    }
    fn exact_saved_review(strategy: Strategy) {
        let path = std::env::var("CLAY_DENSE_REPAIR_PROJECT").unwrap();
        let project = crate::persistence::load_project(&path).unwrap();
        let source = &project.mesh;
        let start = std::time::Instant::now();
        let rims = boundaries_cancellable(source, &|| false).unwrap();
        eprintln!(
            "Dense source: {} vertices, {} logical faces, rims {:?}; detection {:?}",
            source.vertices.len(),
            source.triangles.len() - source.quads.len(),
            rims.iter().map(|r| r.vertices.len()).collect::<Vec<_>>(),
            start.elapsed()
        );
        let start = std::time::Instant::now();
        let result = super::preview(
            source,
            &rims,
            &vec![true; rims.len()],
            Options {
                strategy,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap();
        eprintln!(
            "Dense preview {:?}: {:?}; {} quads, {} triangles, {} added vertices",
            start.elapsed(),
            result.outcomes,
            result.quads,
            result.triangles,
            result.mesh.vertices.len() - source.vertices.len()
        );
        if strategy == Strategy::Adaptive
            && std::env::var_os("CLAY_EXPECT_ADAPTIVE_REJECTION").is_some()
        {
            assert_eq!(result.sealed, 0);
            assert_eq!(result.mesh, *source);
            assert!(
                result
                    .outcomes
                    .iter()
                    .any(|s| s.contains("The boundary would produce a folded or collapsed face")),
                "{:?}",
                result.outcomes
            );
            return;
        }
        assert_eq!(result.sealed, rims.len(), "{:?}", result.outcomes);
        assert_eq!(result.remaining, 0);
        match strategy {
            Strategy::Quads => assert!(result.quads >= result.triangles),
            Strategy::Adaptive => {
                assert_eq!(result.quads, 0);
                assert!(result.triangles > 0);
            }
        }
        assert_eq!(
            &result.mesh.vertices[..source.vertices.len()],
            &source.vertices
        );
        assert_eq!(
            &result.mesh.triangles[..source.triangles.len()],
            &source.triangles
        );
        assert_eq!(&result.mesh.quads[..source.quads.len()], &source.quads);
        let mut cap_edges: BTreeMap<[usize; 2], Vec<[usize; 2]>> = BTreeMap::new();
        for &[a, b, c] in &result.mesh.triangles[source.triangles.len()..] {
            for [a, b] in [[a, b], [b, c], [c, a]] {
                cap_edges
                    .entry([a.min(b), a.max(b)])
                    .or_default()
                    .push([a, b]);
            }
        }
        for rim in &rims {
            for (&a, &b) in rim
                .vertices
                .iter()
                .zip(rim.vertices.iter().cycle().skip(1))
                .take(rim.vertices.len())
            {
                assert_eq!(
                    cap_edges[&[a.min(b), a.max(b)]],
                    vec![[b, a]],
                    "each original rim edge must gain exactly one oppositely wound cap face"
                );
            }
        }
        let added = result.mesh.vertices.len() - source.vertices.len();
        assert_eq!(
            2 * result.quads + result.triangles,
            rims[0].vertices.len() + 2 * added - 2,
            "connected disk Euler/parity check"
        );
        assert_eq!(&result.mesh.mask[..source.mask.len()], &source.mask);
        assert_eq!(
            &result.mesh.materials[..source.materials.len()],
            &source.materials
        );
        assert_eq!(
            &result.mesh.hidden_faces[..source.hidden_faces.len()],
            &source.hidden_faces
        );
        assert_eq!(
            &result.mesh.polygroups[..source.polygroups.len()],
            &source.polygroups
        );
        assert_eq!(result.mesh.creases, source.creases);
        for (group, old) in result.mesh.vertex_groups.iter().zip(&source.vertex_groups) {
            assert_eq!(&group.weights[..old.weights.len()], &old.weights);
        }
        result.mesh.validate_closed().unwrap();
        let normal = rims[0]
            .vertices
            .iter()
            .copied()
            .zip(rims[0].vertices.iter().copied().cycle().skip(1))
            .take(rims[0].vertices.len())
            .fold(Vec3::default(), |sum, (a, b)| {
                sum + source.vertices[a].cross(source.vertices[b])
            })
            .norm()
            * -1.;
        for t in &result.mesh.triangles[source.triangles.len()..] {
            let [a, b, c] = t.map(|i| result.mesh.vertices[i]);
            assert!((b - a).cross(c - a).dot(normal) > 1e-10);
        }
        if let Ok(out) = std::env::var("CLAY_DENSE_REPAIR_OUTPUT") {
            let mut repaired = project.clone();
            repaired.mesh = result.mesh;
            crate::persistence::save_project(&out, &repaired).unwrap();
            let reopened = crate::persistence::load_project(&out).unwrap();
            assert_eq!(reopened.mesh, repaired.mesh);
            for t in &reopened.mesh.triangles[source.triangles.len()..] {
                let [a, b, c] = t.map(|i| reopened.mesh.vertices[i]);
                assert!((b - a).cross(c - a).dot(normal) > 1e-10);
            }
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for l in status.lines().filter(|l| l.starts_with("VmHWM:")) {
                eprintln!("Dense test {l}");
            }
        }
    }
    pub(crate) fn dense_loop(count: usize) -> Mesh {
        let points: Vec<_> = (0..count)
            .map(|i| {
                let f = i as f32 / count as f32;
                let t = std::f32::consts::TAU * f + 0.2 * (std::f32::consts::TAU * f).sin();
                let radius = 1. + 0.08 * (3. * t).cos() + if i % 2 == 0 { 0.002 } else { -0.002 };
                [
                    radius * t.cos(),
                    0.8 * radius * t.sin(),
                    0.2 * (2. * t).cos() + 0.025 * ((i / 11) % 2) as f32,
                ]
            })
            .collect();
        fixture(&points, true)
    }
    // Same smooth shape at every resolution, so scaling measures vertex count
    // rather than increasing the frequency/steepness of discontinuous steps.
    fn dense_scaling_loop(count: usize) -> Mesh {
        let points: Vec<_> = (0..count)
            .map(|i| {
                let f = i as f32 / count as f32;
                let t = std::f32::consts::TAU * f + 0.2 * (std::f32::consts::TAU * f).sin();
                let r = 1. + 0.08 * (3. * t).cos();
                [r * t.cos(), 0.8 * r * t.sin(), 0.2 * (2. * t).cos()]
            })
            .collect();
        fixture(&points, true)
    }
    #[test]
    fn dense_quad_extremely_jagged_rim_fails_quality_without_changes() {
        let source = dense_loop(2048);
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        let result = super::preview(
            &source,
            &rims,
            &top_only(&source, &rims),
            Options {
                strategy: Strategy::Quads,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap();
        assert_eq!(result.sealed, 0);
        assert_eq!(result.mesh, source);
        assert!(
            result
                .outcomes
                .iter()
                .any(|s| s.contains("narrow or folded rendered face")),
            "{:?}",
            result.outcomes
        );
    }
    pub(crate) fn trimmed_sphere(divisions: u32) -> Mesh {
        use crate::sculpt::{Primitive, PrimitiveKind};
        let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
        primitive.divisions = [divisions; 3];
        let mut sphere = primitive.mesh().unwrap();
        for v in &mut sphere.vertices {
            *v = v.norm();
        }
        let n = Vec3(0.61, -0.78, 0.09).norm();
        let u = n.cross(Vec3(0., 0., 1.)).norm();
        let v = n.cross(u);
        let mut out = Mesh::default();
        let mut indices = BTreeMap::new();
        for q in sphere.quads {
            let center = q
                .iter()
                .fold(Vec3::default(), |sum, &i| sum + sphere.vertices[i])
                * (0.25);
            if center.dot(n)
                > 0.55 + 0.065 * (center.dot(u) * 5.).sin() * (center.dot(v) * 3.).cos()
            {
                continue;
            }
            let q = q.map(|i| {
                *indices.entry(i).or_insert_with(|| {
                    let j = out.vertices.len();
                    out.vertices.push(sphere.vertices[i]);
                    out.mask.push(0.);
                    j
                })
            });
            out.push_polygon(&q, 0, false);
        }
        out
    }
    #[test]
    fn dense_quad_even_odd_uneven_nonplanar_rims_keep_exact_seams() {
        for count in [512, 513] {
            let source = dense_loop(count);
            let rims = boundaries_cancellable(&source, &|| false).unwrap();
            let included = top_only(&source, &rims);
            let result = super::preview(
                &source,
                &rims,
                &included,
                Options {
                    strategy: Strategy::Quads,
                    ..Default::default()
                },
                &|| false,
            )
            .unwrap();
            assert_eq!(result.sealed, 1, "n={count}: {:?}", result.outcomes);
            assert_eq!(result.remaining, 1);
            assert!(result.quads >= result.triangles);
            assert_eq!(result.triangles % 2, count % 2);
            assert!(
                result
                    .outcomes
                    .iter()
                    .any(|s| s.contains("Dense fixed-rim"))
            );
            if count % 2 == 1 {
                assert!(result.outcomes.iter().any(|s| s.contains("odd fixed rim")));
            }
            assert_eq!(
                &result.mesh.vertices[..source.vertices.len()],
                &source.vertices
            );
            assert_eq!(
                &result.mesh.triangles[..source.triangles.len()],
                &source.triangles
            );
            assert_eq!(&result.mesh.quads[..source.quads.len()], &source.quads);
            assert_rendered_patch_outward(&result.mesh, source.triangles.len());
            crate::sculpt::fusion::validate_surface(&result.mesh).unwrap();
        }
    }
    #[test]
    fn dense_quad_trimmed_sphere_has_comparable_context_and_preserves_protection() {
        let mut source = trimmed_sphere(112);
        let normal = Vec3(0.61, -0.78, 0.09).norm();
        for (i, p) in source.vertices.iter().enumerate() {
            if p.dot(normal) < -0.8 {
                source.mask[i] = 0.7;
            }
        }
        let hidden = source
            .triangles
            .iter()
            .position(|t| t.iter().all(|&i| source.vertices[i].dot(normal) < -0.8))
            .unwrap();
        source.hidden_faces[hidden] = true;
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        assert_eq!(rims.len(), 1);
        assert!(rims[0].vertices.len() > 128);
        assert!(source.vertices.len() > 55_000);
        eprintln!(
            "Synthetic dense sphere: {} vertices, {} logical faces, {} rim edges",
            source.vertices.len(),
            source.triangles.len() - source.quads.len(),
            rims[0].vertices.len()
        );
        let result = super::preview(
            &source,
            &rims,
            &[true],
            Options {
                strategy: Strategy::Quads,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap();
        assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
        assert_eq!(result.remaining, 0);
        assert!(result.quads >= result.triangles);
        assert!(result.mesh.vertices.len() - source.vertices.len() < 32768);
        assert_eq!(
            &result.mesh.vertices[..source.vertices.len()],
            &source.vertices
        );
        assert_eq!(&result.mesh.mask[..source.mask.len()], &source.mask);
        assert_eq!(
            &result.mesh.hidden_faces[..source.hidden_faces.len()],
            &source.hidden_faces
        );
        for t in &result.mesh.triangles[source.triangles.len()..] {
            let [a, b, c] = t.map(|i| result.mesh.vertices[i]);
            assert!((b - a).cross(c - a).dot(normal) > 1e-10);
        }
        result.mesh.validate_closed().unwrap();
    }
    #[test]
    fn dense_quad_cancel_and_obstructing_sheet_fail_without_partial_geometry() {
        for strategy in [Strategy::Quads, Strategy::Adaptive] {
            let mut source = dense_loop(256);
            let first = source.vertices.len();
            source.vertices.extend([
                Vec3(-0.4, 0., -0.3),
                Vec3(0.4, 0., -0.3),
                Vec3(0., 0.4, 0.4),
            ]);
            source.mask.resize(source.vertices.len(), 0.);
            source.push_polygon(&[first, first + 1, first + 2], 0, false);
            let rims = boundaries_cancellable(&source, &|| false).unwrap();
            let included: Vec<_> = rims.iter().map(|r| r.vertices.contains(&0)).collect();
            let result = super::preview(
                &source,
                &rims,
                &included,
                Options {
                    strategy,
                    ..Default::default()
                },
                &|| false,
            )
            .unwrap();
            assert_eq!(result.sealed, 0, "{:?}", result.outcomes);
            assert_eq!(result.mesh, source);
            assert!(
                result.outcomes.iter().any(|s| s.contains("intersect")),
                "{:?}",
                result.outcomes
            );
            let checks = std::cell::Cell::new(0);
            let cancel = || {
                checks.set(checks.get() + 1);
                checks.get() > 300
            };
            assert!(
                super::preview(
                    &source,
                    &rims,
                    &included,
                    Options {
                        strategy,
                        ..Default::default()
                    },
                    &cancel
                )
                .is_err()
            );
        }
    }

    #[test]
    fn dense_quad_attributes_and_unmapped_new_uvs_are_preserved() {
        for strategy in [Strategy::Quads, Strategy::Adaptive] {
            let mut source = dense_loop(256);
            source.materials = vec![
                crate::sculpt::Material::from_srgb([0.3, 0.5, 0.7], 0.4, 0.);
                source.vertices.len()
            ];
            source.create_vertex_group("Rim".into(), 0., true).unwrap();
            source.creases = vec![[0, 1]];
            source.set_shading_seams(vec![[0, 1]]);
            source.uv.topology = source.triangles.clone();
            source.uv.corners = vec![[[0., 0.], [1., 0.], [0., 1.]]; source.triangles.len()];
            let rims = boundaries_cancellable(&source, &|| false).unwrap();
            let result = super::preview(
                &source,
                &rims,
                &top_only(&source, &rims),
                Options {
                    strategy,
                    ..Default::default()
                },
                &|| false,
            )
            .unwrap();
            assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
            let out = result.mesh;
            assert_eq!(&out.materials[..source.materials.len()], &source.materials);
            assert!(
                out.materials
                    .iter()
                    .all(|m| (m.roughness - 0.4).abs() < 1e-5)
            );
            assert_eq!(
                &out.vertex_groups[0].weights[..source.vertices.len()],
                &source.vertex_groups[0].weights
            );
            assert_eq!(out.creases, source.creases);
            assert_eq!(out.shading_edges(), source.shading_edges());
            assert!(out.uv.current(&out));
            assert_eq!(
                &out.uv.corners[..source.triangles.len()],
                &source.uv.corners
            );
            assert!((source.triangles.len()..out.triangles.len()).all(|f| !out.uv.mapped(f)));
        }
    }

    #[test]
    #[ignore = "manual bounded scaling measurements for dense curved rims"]
    fn dense_quad_scaling_review() {
        let mut rows = Vec::new();
        for count in [256, 512, 1024, 2048, 2049] {
            let source = dense_scaling_loop(count);
            let start = std::time::Instant::now();
            let rims = boundaries_cancellable(&source, &|| false).unwrap();
            let result = super::preview(
                &source,
                &rims,
                &top_only(&source, &rims),
                Options {
                    strategy: Strategy::Quads,
                    ..Default::default()
                },
                &|| false,
            )
            .unwrap();
            assert_eq!(result.sealed, 1, "n={count}: {:?}", result.outcomes);
            assert_eq!(result.triangles % 2, count % 2);
            assert_eq!(
                &result.mesh.vertices[..source.vertices.len()],
                &source.vertices
            );
            assert_rendered_patch_outward(&result.mesh, source.triangles.len());
            crate::sculpt::fusion::validate_surface(&result.mesh).unwrap();
            let row = serde_json::json!({"rim_edges":count,"milliseconds":start.elapsed().as_millis(),"quads":result.quads,"triangles":result.triangles,"new_vertices":result.mesh.vertices.len()-source.vertices.len()});
            eprintln!("{row}");
            rows.push(row);
        }
        if let Ok(path) = std::env::var("CLAY_DENSE_SCALING_OUTPUT") {
            std::fs::write(path, serde_json::to_vec_pretty(&rows).unwrap()).unwrap();
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for l in status.lines().filter(|l| l.starts_with("VmHWM:")) {
                eprintln!("Scaling {l}");
            }
        }
    }
    pub(crate) fn even_curved() -> Mesh {
        let xy = [
            [-1.5, -1.],
            [-0.5, -1.],
            [0.5, -1.],
            [1.5, -1.],
            [1.5, -0.3],
            [1.5, 0.3],
            [1.5, 1.],
            [0.5, 1.],
            [-0.5, 1.],
            [-1.5, 1.],
            [-1.5, 0.3],
            [-1.5, -0.3],
        ];
        let points: Vec<_> = xy
            .into_iter()
            .map(|[x, y]| [x, y, 0.35 * (2.25 - x * x) + 0.12 * y])
            .collect();
        fixture(&points, true)
    }
    pub(crate) fn odd_curved() -> Mesh {
        let points: Vec<_> = (0..5)
            .map(|i| {
                let t = std::f32::consts::TAU * i as f32 / 5.;
                [t.cos(), t.sin(), 0.25 * (2. * t).cos()]
            })
            .collect();
        fixture(&points, true)
    }
    fn quads(source: &Mesh) -> Repair {
        let rims = boundaries_cancellable(source, &|| false).unwrap();
        super::preview(
            source,
            &rims,
            &top_only(source, &rims),
            Options {
                strategy: Strategy::Quads,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap()
    }
    pub(crate) fn assert_rendered_patch_outward(mesh: &Mesh, first: usize) {
        for face in &mesh.triangles[first..] {
            let [a, b, c] = face.map(|i| mesh.vertices[i]);
            let cross = (b - a).cross(c - a);
            assert!(cross.len() > 1e-10, "collapsed rendered triangle: {face:?}");
            assert!(
                cross.dot(Vec3(0., 0., 1.)) > 1e-10,
                "inward rendered triangle after fitting: {face:?}"
            );
        }
    }
    #[test]
    fn sculpt_quad_solver_ten_edge_grid_positive_control_has_six_real_quads() {
        let source = fixture(
            &[
                [-1.5, -1., 0.],
                [-0.5, -1., 0.],
                [0.5, -1., 0.],
                [1.5, -1., 0.],
                [1.5, 0., 0.],
                [1.5, 1., 0.],
                [0.5, 1., 0.],
                [-0.5, 1., 0.],
                [-1.5, 1., 0.],
                [-1.5, 0., 0.],
            ],
            false,
        );
        let result = quads(&source);
        assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
        assert_eq!((result.quads, result.triangles), (6, 0));
        assert_rendered_patch_outward(&result.mesh, source.triangles.len());
    }
    #[test]
    fn sculpt_quad_solver_even_curved_and_concave_rims_are_welded_and_counted() {
        let concave = fixture(
            &[
                [-1.3, -1., 0.],
                [-0.2, -1.1, 0.35],
                [1.2, -1., 0.],
                [1.3, 0.9, 0.45],
                [0.2, 1., 0.15],
                [0.1, -0.1, 0.3],
                [-1.1, 0.3, 0.],
                [-1.4, -0.3, 0.2],
            ],
            true,
        );
        for source in [even_curved(), concave] {
            let result = quads(&source);
            assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
            assert!(result.quads > 0, "{:?}", result.outcomes);
            assert_eq!(result.quads, result.mesh.quads.len() - source.quads.len());
            assert_eq!(
                result.triangles,
                result.mesh.triangles.len() - source.triangles.len() - 2 * result.quads
            );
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
            assert_rendered_patch_outward(&result.mesh, source.triangles.len());
        }
        let source = even_curved();
        let result = quads(&source);
        assert_eq!(result.triangles, 0);
        assert!(
            result.mesh.vertices.len() > source.vertices.len(),
            "structured interior rows required"
        );
        // The same fixture is beyond the Modeling 5% depth tolerance.
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        let rim = &rims[0];
        let edges: Vec<_> = rim
            .vertices
            .iter()
            .copied()
            .zip(rim.vertices.iter().copied().cycle().skip(1))
            .take(rim.vertices.len())
            .map(|(a, b)| [a, b])
            .collect();
        let symmetry = crate::sculpt::ModelingSymmetry::new(&source, &Default::default()).unwrap();
        assert!(
            source
                .fill_model_boundary(
                    &edges,
                    &symmetry,
                    CapOptions {
                        strategy: CapStrategy::Grid,
                        ..Default::default()
                    }
                )
                .is_err()
        );
    }
    #[test]
    fn sculpt_quad_solver_odd_rim_is_explicitly_mixed_and_never_triangle_only() {
        let source = odd_curved();
        let result = quads(&source);
        assert_rendered_patch_outward(&result.mesh, source.triangles.len());
        assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
        assert!(result.quads > 0);
        assert!(result.triangles > 0);
        assert!(
            result
                .outcomes
                .iter()
                .any(|s| s.contains("Mixed patch") && s.contains("odd fixed rim"))
        );
        let source = fixture(&[[-0.1, -0.1, 0.], [0.1, -0.1, 0.], [0., 0.1, 0.]], false);
        let result = quads(&source);
        assert_eq!(result.sealed, 0);
        assert_eq!(result.mesh, source);
        assert!(result.outcomes.iter().any(|s| s.contains("triangle-only")));
        let rims = boundaries_cancellable(&source, &|| false).unwrap();
        let adaptive = preview(&source, &rims, &top_only(&source, &rims), 100, 30, &|| {
            false
        })
        .unwrap();
        assert_eq!(adaptive.sealed, 1);
        assert_eq!(adaptive.quads, 0);
        assert!(adaptive.triangles > 0);
    }
    #[test]
    fn sculpt_quad_solver_rejects_bad_layouts_intersections_and_protected_rims() {
        let source = fixture(
            &[
                [-1., -0.00001, 0.],
                [1., -0.00001, 0.],
                [1., 0.00001, 0.],
                [-1., 0.00001, 0.],
            ],
            false,
        );
        let result = quads(&source);
        assert_eq!(result.sealed, 0);
        assert_eq!(result.mesh, source);
        assert!(
            result
                .outcomes
                .iter()
                .any(|s| s.contains("choose Adaptive")),
            "{:?}",
            result.outcomes
        );
        let mut source = even_curved();
        source.mask[0] = 1.;
        let result = quads(&source);
        assert_eq!(result.sealed, 0);
        assert_eq!(result.mesh, source);
        assert!(result.outcomes.iter().any(|s| s.contains("masked")));
        source.mask[0] = 0.;
        source.hidden_faces[0] = true;
        let result = quads(&source);
        assert_eq!(result.sealed, 0);
        assert!(result.outcomes.iter().any(|s| s.contains("hidden")));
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
        let result = super::preview(
            &source,
            &rims,
            &included,
            Options {
                strategy: Strategy::Quads,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap();
        assert_eq!(result.sealed, 0, "{:?}", result.outcomes);
        assert_eq!(result.mesh, source);
        assert!(result.outcomes.iter().any(|s| s.contains("intersect")));
        assert!(
            super::preview(
                &source,
                &rims,
                &included,
                Options {
                    strategy: Strategy::Quads,
                    ..Default::default()
                },
                &|| true
            )
            .is_err()
        );
    }
    #[test]
    fn sculpt_quad_solver_grid_interior_interpolates_attributes_and_preserves_uvs() {
        let mut source = even_curved();
        source.materials = vec![
            crate::sculpt::Material::from_srgb([0.3, 0.5, 0.7], 0.4, 0.);
            source.vertices.len()
        ];
        source.create_vertex_group("Rim".into(), 0., true).unwrap();
        source.creases = vec![[0, 1]];
        source.set_shading_seams(vec![[0, 1]]);
        source.uv.topology = source.triangles.clone();
        source.uv.corners = vec![[[0., 0.], [1., 0.], [0., 1.]]; source.triangles.len()];
        let result = quads(&source);
        assert_eq!(result.sealed, 1, "{:?}", result.outcomes);
        let out = result.mesh;
        assert!(out.vertices.len() > source.vertices.len());
        assert_eq!(&out.materials[..source.vertices.len()], &source.materials);
        assert!(
            out.materials
                .iter()
                .all(|m| (m.roughness - 0.4).abs() < 1e-5)
        );
        assert_eq!(out.creases, source.creases);
        assert_eq!(out.shading_edges(), source.shading_edges());
        assert_eq!(&out.mask[..source.vertices.len()], &source.mask);
        assert_eq!(
            &out.vertex_groups[0].weights[..source.vertices.len()],
            &source.vertex_groups[0].weights
        );
        assert!(out.uv.current(&out));
        assert_eq!(
            &out.uv.corners[..source.triangles.len()],
            &source.uv.corners
        );
        assert!((source.triangles.len()..out.triangles.len()).all(|f| !out.uv.mapped(f)));
        out.validate().unwrap();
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
            assert_rendered_patch_outward(&result.mesh, source.triangles.len());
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
