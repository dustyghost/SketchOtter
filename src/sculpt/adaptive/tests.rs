use super::refinement::{retain_split_candidates, valence_flip_improves};
use super::*;
use crate::sculpt::AdaptivePhase::{AfterDeformation, BeforeDeformation};
#[test]
fn reactor_relief_sampling_error() {
    let mut brush = Brush::new(Kind::Standard);
    brush.stroke_mode = super::super::StrokeMode::DragRect;
    brush.radius = 252.10057;
    brush.rotation = 55.801712;
    brush.alpha = super::super::alpha::builtins()
        .iter()
        .find(|a| a.name == "Reactor rings")
        .unwrap()
        .image
        .clone();
    let d = Dab {
        center: Vec3(-0.18910993, 0.22439388, 0.9556),
        normal: Vec3(-0.18930681, 0.22462495, 0.955_88),
        radius: 0.8365707,
        ..dab()
    };
    let settings = AdaptiveSettings {
        enabled: true,
        ..Default::default()
    };
    let mut mesh = Mesh::sphere();
    let original = mesh.clone();
    let mut budget = Budget::default();
    mesh.adapt(&brush, &[d], &settings, &mut budget, BeforeDeformation);
    mesh.prepare_drag_stamp(&brush, &[d], &settings);
    assert!(mesh.vertices.len() <= original.vertices.len() + 256 + 16384);
    let surface = mesh.clone();
    assert!(
        mesh.stamp_many(&brush, &[d]),
        "refinement must not make the guard reject the stamp"
    );
    let mut errors = Vec::new();
    for (fi, &t) in surface.triangles.iter().enumerate() {
        if !surface.in_patch(fi, t, &brush, &[d], &[]) {
            continue;
        }
        let [a, b, c] = t.map(|i| surface.vertices[i]);
        let [x, y, z] = t.map(|i| mesh.vertices[i]);
        let lengths = [(b - a).len(), (c - b).len(), (a - c).len()];
        let quality = 2. * 3_f32.sqrt() * (b - a).cross(c - a).len()
            / lengths.map(|v| v * v).into_iter().sum::<f32>();
        assert!(quality > 0.05, "refinement generated a sliver: {quality}");
        // Independent seventh-spaced samples cover triangle interiors and
        // edges, not just the midpoint/quarters/centroid used for sizing.
        for i in 0..=7 {
            for j in 0..=7 - i {
                let u = i as f32 / 7.;
                let v = j as f32 / 7.;
                let w = 1. - u - v;
                let p = a * u + b * v + c * w;
                let offset = p - d.center;
                let height = brush
                    .weight(offset.dot(d.right) / d.radius, offset.dot(d.up) / d.radius)
                    * brush.strength
                    * d.radius
                    * 0.6;
                let expected = p + d.normal * height;
                let actual = x * u + y * v + z * w;
                errors.push((expected - actual).len() * brush.radius / d.radius);
            }
        }
    }
    errors.sort_by(f32::total_cmp);
    let worst = *errors.last().unwrap();
    let p95 = errors[errors.len() * 95 / 100];
    eprintln!(
        "Reactor rings: {} vertices, sampled error pixels p95 {p95}, max {worst}",
        mesh.vertices.len()
    );
    assert!(worst < 1., "unresolved relief between vertices: {worst} px");
    assert!(p95 < 0.35, "roughness across the footprint: {p95} px");
    mesh.validate_closed().unwrap();
}
#[test]
fn reactor_ring_stamp_preserves_steep_relief_on_adaptive_sphere() {
    use super::super::StrokeMode;
    // Reproduce the reported 298 px Reactor rings stamp on the seed sphere.
    // The inner ring is steep enough to turn past the old surface normal,
    // but remains a height field in the stamp direction.
    let mut mesh = Mesh::sphere();
    let mut brush = Brush::new(Kind::Standard);
    brush.stroke_mode = StrokeMode::DragRect;
    brush.radius = 298.28677;
    brush.rotation = 59.30068;
    brush.alpha = super::super::alpha::builtins()
        .iter()
        .find(|a| a.name == "Reactor rings")
        .unwrap()
        .image
        .clone();
    let d = Dab {
        center: Vec3(-0.0591254, 0.07994466, 0.9947),
        normal: Vec3(-0.05919629, 0.08001776, 0.99503415),
        radius: 0.98983807,
        ..dab()
    };
    let settings = AdaptiveSettings {
        enabled: true,
        ..Default::default()
    };
    let mut budget = Budget::default();
    mesh.adapt(&brush, &[d], &settings, &mut budget, BeforeDeformation);
    mesh.prepare_drag_stamp(&brush, &[d], &settings);
    assert!(mesh.vertices.len() > 10_000);
    let normals = mesh.normals();
    for mode in [StrokeMode::DragRect, StrokeMode::DragDot] {
        brush.stroke_mode = mode;
        for invert in [false, true] {
            let d = Dab { invert, ..d };
            let mut stamped = mesh.clone();
            assert!(stamped.stamp_many(&brush, &[d]));
            let mut steep_faces = 0;
            for &t in &mesh.triangles {
                let [a, b, c] = t.map(|i| mesh.vertices[i]);
                let [x, y, z] = t.map(|i| stamped.vertices[i]);
                let old = (b - a).cross(c - a);
                let new = (y - x).cross(z - x);
                steep_faces += usize::from(old.dot(new) < 0.);
                if old.dot(d.normal) > old.len() * 0.1 {
                    assert!(new.dot(d.normal) >= old.dot(d.normal) * 0.999);
                }
            }
            assert!(steep_faces > 100, "exercise the old false fold detection");
            for (i, &p) in mesh.vertices.iter().enumerate() {
                let offset = p - d.center;
                let weight = if offset.len() <= d.radius * 1.5 && normals[i].dot(d.normal) >= 0.1 {
                    brush.weight(offset.dot(d.right) / d.radius, offset.dot(d.up) / d.radius)
                } else {
                    0.
                };
                let sign = if invert { -1. } else { 1. };
                let expected = p + d.normal * (d.radius * 0.6 * brush.strength * weight * sign);
                assert!(
                    (stamped.vertices[i] - expected).len() < 1e-5,
                    "{mode:?}, invert {invert}: vertex {i} was clipped unevenly"
                );
            }
            stamped.validate_closed().unwrap();
        }
    }
}
fn dab() -> Dab {
    Dab {
        center: Vec3(0., 0., 1.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 0.35,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    }
}
#[test]
fn batched_patch_candidates_match_ordered_single_dab_union() {
    let mesh = Mesh::sphere();
    let brush = Brush::new(Kind::Standard);
    let mut dabs = vec![
        Dab {
            center: Vec3(30., 0., 1.),
            ..dab()
        };
        8
    ];
    dabs.extend([
        Dab {
            center: Vec3(-0.1, 0., 1.),
            ..dab()
        },
        Dab {
            center: Vec3(0.1, 0., 1.),
            ..dab()
        },
        Dab {
            center: Vec3(0., 0., -1.),
            pressure: 0.,
            ..dab()
        },
        dab(),
        dab(),
        dab(),
        dab(),
        dab(),
        dab(),
    ]);
    dabs.push(dab());
    let mut expected: Vec<_> = dabs
        .iter()
        .flat_map(|dab| mesh.patch_candidates(&brush, std::slice::from_ref(dab)))
        .collect();
    expected.sort_unstable();
    expected.dedup();
    assert!(!expected.is_empty());

    let mut blocks = CollapseFaceBlocks::default();
    let candidates = mesh.patch_candidates_impl(&brush, &dabs, Some(&mut blocks));
    assert_eq!(candidates, expected);
    assert_eq!(
        blocks.bounds.len(),
        mesh.triangles.len().div_ceil(COLLAPSE_FACE_BLOCK)
    );
}

#[test]
fn adaptive_patch_broad_phase_matches_precise_membership() {
    use crate::sculpt::{StrokeMode, Symmetry, alpha::Frame};
    let mut primitive = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Icosphere);
    primitive.subdivisions = 1;
    let mut mesh = primitive.mesh().unwrap();
    let stencil = Projection {
        image: Alpha::Image {
            width: 2,
            height: 1,
            pixels: vec![0., 1.].into(),
        },
        frame: Frame {
            origin: Vec3::default(),
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
        },
        view: Vec3(0., 0., 1.),
        distance: 0.,
        position: [0., 0.],
        size: [1., 1.],
        rotation: 20.,
    };
    let symmetry = Symmetry {
        enabled: true,
        mirror: [true, true, false],
        ..Default::default()
    };
    let stencils = stencil.copies(&symmetry);
    let mut accepted = 0;
    let mut rejected = 0;
    for protection in 0..3 {
        mesh.hidden_faces = vec![false; mesh.triangles.len()];
        mesh.mask.fill(0.);
        if protection == 1 {
            mesh.hidden_faces
                .iter_mut()
                .step_by(3)
                .for_each(|v| *v = true);
        }
        if protection == 2 {
            mesh.mask.iter_mut().step_by(2).for_each(|v| *v = 1.);
        }
        for kind in [Kind::Detail, Kind::Standard, Kind::Snake] {
            for stroke_mode in [
                StrokeMode::Freehand,
                StrokeMode::DragDot,
                StrokeMode::DragRect,
            ] {
                let brush = Brush {
                    stroke_mode,
                    ..Brush::new(kind)
                };
                for center in [Vec3(0.2, 0.1, 1.), Vec3(2., -0.2, 0.), Vec3(0., 0., 0.)] {
                    for radius in [0.05, 0.35, 2.] {
                        let dabs = symmetry.dabs(Dab {
                            center,
                            radius,
                            ..dab()
                        });
                        let candidates = mesh.patch_candidates(&brush, &dabs);
                        for projected in [&[][..], stencils.as_slice()] {
                            for (face, &t) in mesh.triangles.iter().enumerate() {
                                let precise =
                                    mesh.in_patch_impl::<false>(face, t, &brush, &dabs, projected);
                                assert_eq!(
                                    candidates.binary_search(&face).is_ok()
                                        && mesh.in_patch(face, t, &brush, &dabs, projected),
                                    precise
                                );
                                accepted += usize::from(precise);
                                rejected += usize::from(!precise);
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(accepted > 0 && rejected > 0);
}

#[test]
fn adaptive_patch_broad_phase_preserves_reach_boundaries_and_translations() {
    use crate::sculpt::StrokeMode;
    for shift in [Vec3::default(), Vec3(10000., -10000., 10000.)] {
        let mesh = Mesh {
            vertices: vec![
                Vec3(-1., -1., 0.) + shift,
                Vec3(1., -1., 0.) + shift,
                Vec3(0., 1., 0.) + shift,
            ],
            triangles: vec![[0, 1, 2]],
            mask: vec![0.; 3],
            ..Default::default()
        };
        for stroke_mode in [StrokeMode::Freehand, StrokeMode::DragDot] {
            let brush = Brush {
                alpha: Alpha::Hard,
                stroke_mode,
                ..Brush::new(Kind::Standard)
            };
            let reach = if stroke_mode == StrokeMode::Freehand {
                1.
            } else {
                1.5
            };
            for delta in [-0.001, -f32::EPSILON, 0., f32::EPSILON, 0.001] {
                for pressure in [0., 1.] {
                    let d = Dab {
                        center: Vec3(0., 0., 0.35 * reach + delta) + shift,
                        pressure,
                        ..dab()
                    };
                    assert_eq!(
                        !mesh.patch_candidates(&brush, &[d]).is_empty()
                            && mesh.in_patch(0, [0, 1, 2], &brush, &[d], &[]),
                        mesh.in_patch_impl::<false>(0, [0, 1, 2], &brush, &[d], &[])
                    );
                }
            }
        }
    }
}

#[test]
fn partial_split_selection_matches_full_sort_including_ratio_ties() {
    let candidates: Vec<_> = (0..257)
        .rev()
        .map(|i| {
            (
                (i, i + 1),
                if i % 31 == 0 {
                    f32::INFINITY
                } else {
                    (i % 7) as f32
                },
            )
        })
        .collect();
    for capacity in [0, 1, 23, 64, 256, 257, 300] {
        let mut expected = candidates.clone();
        expected.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
        expected.truncate(capacity);
        expected.sort_by_key(|(edge, _)| *edge);
        let mut actual = candidates.clone();
        retain_split_candidates(&mut actual, capacity);
        actual.sort_by_key(|(edge, _)| *edge);
        assert_eq!(actual, expected);
    }
}

#[test]
fn local_relaxation_safety_matches_full_face_passes() {
    let mesh = Mesh::sphere();
    for scale in [0., 0.01, 0.2, 2.] {
        let moves: Vec<_> = mesh
            .vertices
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if p.2 < 0.3 {
                    Vec3::default()
                } else {
                    Vec3((i % 3) as f32 - 1., 0.3, -1.) * scale
                }
            })
            .collect();
        let mut expected = moves.clone();
        mesh.constrain_surface_moves::<false>(&mut expected);
        let mut actual = moves;
        mesh.constrain_surface_moves::<true>(&mut actual);
        assert_eq!(actual, expected);
    }
}

#[test]
fn active_relaxation_neighborhood_matches_full_accumulation_exactly() {
    let mesh = Mesh::sphere();
    let normals = mesh.normals();
    let mut sums = vec![Vec3::default(); mesh.vertices.len()];
    let mut counts = vec![0.; mesh.vertices.len()];
    for &[a, b, c] in &mesh.triangles {
        for (i, j, k) in [(a, b, c), (b, c, a), (c, a, b)] {
            sums[i] = sums[i] + mesh.vertices[j] + mesh.vertices[k];
            counts[i] += 2.;
        }
    }
    for divisor in [1, 7, 23] {
        let active: Vec<_> = (0..mesh.vertices.len()).map(|i| i % divisor == 0).collect();
        let (local_normals, local_sums, local_counts) =
            mesh.relaxation_neighborhood(&active, false);
        for i in 0..active.len() {
            if active[i] {
                assert_eq!(local_normals[i], normals[i]);
                assert_eq!(local_sums[i], sums[i]);
                assert_eq!(local_counts[i], counts[i]);
            } else {
                assert_eq!(local_normals[i], Vec3::default());
                assert_eq!(local_sums[i], Vec3::default());
                assert_eq!(local_counts[i], 0.);
            }
        }
    }
}

#[test]
fn valence_flip_objective_moves_toward_regular_triangle_valence() {
    assert!(valence_flip_improves(&[7, 7, 5, 5], [0, 1, 2, 3]));
    assert!(!valence_flip_improves(&[5, 5, 7, 7], [0, 1, 2, 3]));
    assert!(!valence_flip_improves(&[6, 6, 6, 6], [0, 1, 2, 3]));
}

#[test]
fn smooth_tangential_rebalance_reduces_uneven_vertex_area() {
    let n = 24;
    let mut mesh = Mesh::default();
    for y in 0..=n {
        for x in 0..=n {
            let u = (x as f32 / n as f32).powf(1.6) * 2. - 1.;
            let v = y as f32 / n as f32 * 2. - 1.;
            mesh.vertices.push(Vec3(u, v, 1.));
            mesh.mask.push(0.);
        }
    }
    for y in 0..n {
        for x in 0..n {
            let a = y * (n + 1) + x;
            mesh.triangles
                .extend([[a, a + 1, a + n + 2], [a, a + n + 2, a + n + 1]]);
        }
    }
    let dab = Dab {
        center: Vec3(0., 0., 1.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 0.8,
        ..dab()
    };
    let brush = Brush::new(Kind::Smooth);
    let center = Vec3(0., 0., 1.);
    let local_areas = |mesh: &Mesh| {
        let mut areas = vec![0.; mesh.vertices.len()];
        for &[a, b, c] in &mesh.triangles {
            let area = (mesh.vertices[b] - mesh.vertices[a])
                .cross(mesh.vertices[c] - mesh.vertices[a])
                .len()
                / 6.;
            for i in [a, b, c] {
                areas[i] += area;
            }
        }
        areas
            .into_iter()
            .zip(&mesh.vertices)
            .filter(|(_, p)| (**p - center).len() < 0.3)
            .map(|(area, _)| area)
            .collect::<Vec<_>>()
    };
    let variance = |values: &[f32]| {
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32
    };
    let before = local_areas(&mesh);
    let original_positions = mesh.vertices.clone();
    assert!(mesh.relax_surface(&brush, &[dab], &[], 0.1, false));
    let after = local_areas(&mesh);
    assert!(
        variance(&after) < variance(&before),
        "area-weighted tangential redistribution should reduce clustering"
    );
    for (before, after) in original_positions.iter().zip(&mesh.vertices) {
        assert_eq!(
            before.2, after.2,
            "tangential relaxation must keep a plane flat"
        );
    }
}

#[test]
fn candidate_collapse_adjacency_includes_every_incident_face() {
    let mesh = Mesh::sphere();
    let mut neighbors = vec![Vec::new(); mesh.vertices.len()];
    let mut incident = vec![Vec::new(); mesh.vertices.len()];
    for (face, &[a, b, c]) in mesh.triangles.iter().enumerate() {
        for (i, j, k) in [(a, b, c), (b, c, a), (c, a, b)] {
            neighbors[i].extend([j, k]);
            incident[i].push(face);
        }
    }
    for ns in &mut neighbors {
        ns.sort_unstable();
        ns.dedup();
    }
    let relevant: Vec<_> = mesh.vertices.iter().map(|p| p.2 > 0.7).collect();
    let brush = Brush::new(Kind::Standard);
    let mut blocks = CollapseFaceBlocks::default();
    mesh.patch_candidates_impl(&brush, &[dab()], Some(&mut blocks));
    assert!(blocks.bounds.len() > 1);
    let local = mesh.collapse_adjacency(&relevant, &blocks);
    for i in 0..relevant.len() {
        if relevant[i] {
            assert_eq!(local.neighbors(i), neighbors[i].as_slice());
            assert_eq!(local.incident(i), incident[i].as_slice());
        } else {
            assert!(local.neighbors(i).is_empty());
            assert!(local.incident(i).is_empty());
        }
    }
    assert!(
        local.neighbors.iter().flatten().any(|&i| !relevant[i]),
        "candidate neighborhoods must include off-patch neighbors"
    );
}

#[test]
fn flat_flip_records_match_ordered_map_geometry() {
    let original = Mesh {
        vertices: vec![
            Vec3(0., 0., 1.),
            Vec3(0.6, 0., 1.),
            Vec3(0.6, 0.2, 1.),
            Vec3(0., 0.4, 1.),
        ],
        triangles: vec![[0, 1, 3], [1, 2, 3]],
        mask: vec![0.; 4],
        ..Default::default()
    };
    let brush = Brush::new(Kind::Detail);
    let d = Dab {
        radius: 2.,
        ..dab()
    };
    let mut actual = original.clone();
    let mut expected = original.clone();
    let count = actual.improve_edges_impl::<true>(&brush, &[d], &[], 64, false, false);
    assert_eq!(
        count,
        expected.improve_edges_impl::<false>(&brush, &[d], &[], 64, false, false)
    );
    assert_eq!(
        count, 1,
        "fixture must exercise a successful diagonal replacement"
    );
    assert_eq!(actual, expected);

    let mut original = Mesh::sphere();
    original.split_local(&brush, &[dab()], &[], 0.02, 64, false);
    for protected in [false, true] {
        let mut actual = original.clone();
        if protected {
            actual.mask.iter_mut().step_by(7).for_each(|m| *m = 1.);
        }
        let mut expected = actual.clone();
        for limit in [1, 16, 64] {
            assert_eq!(
                actual.improve_edges_impl::<true>(&brush, &[dab()], &[], limit, false, false),
                expected.improve_edges_impl::<false>(&brush, &[dab()], &[], limit, false, false)
            );
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn split_endpoint_filter_preserves_exact_mesh_and_attributes() {
    let mut original = Mesh::sphere();
    original
        .create_vertex_group("Surface".into(), 0.5, true)
        .unwrap();
    original.mask.iter_mut().step_by(7).for_each(|m| *m = 0.4);
    let brush = Brush::new(Kind::Detail);
    let mut actual = original.clone();
    let mut expected = original;
    for limit in [1, 23, 64] {
        assert_eq!(
            actual.split_local_impl::<true>(
                &brush,
                &[dab()],
                &[],
                0.02,
                limit,
                SplitOptions::default()
            ),
            expected.split_local_impl::<false>(
                &brush,
                &[dab()],
                &[],
                0.02,
                limit,
                SplitOptions::default()
            )
        );
        assert_eq!(actual, expected);
    }
}

#[test]
fn local_edge_membership_still_finds_a_diagonal_in_a_remote_face() {
    // The first two faces propose diagonal (2,3). Its existing face has a
    // remote third vertex and is not among the local oriented-face pairs.
    let mesh = Mesh {
        vertices: vec![Vec3::default(); 6],
        triangles: vec![[0, 1, 2], [1, 0, 3], [2, 3, 4], [3, 4, 5]],
        mask: vec![0.; 6],
        ..Default::default()
    };
    let local = [true, true, true, true, false, false];
    let filtered = mesh.existing_patch_edges(&local);
    let all: HashSet<_> = mesh
        .triangles
        .iter()
        .flat_map(|&[a, b, c]| [edge(a, b), edge(b, c), edge(c, a)])
        .collect();
    assert!(filtered.contains(&edge(2, 3)));
    for a in 0..4 {
        for b in a + 1..4 {
            assert_eq!(filtered.contains(&edge(a, b)), all.contains(&edge(a, b)));
        }
    }
    assert!(!filtered.contains(&edge(4, 5)));
}

#[test]
fn drag_stamp_refines_alpha_boundary_before_displacement_and_preserves_protection() {
    for alpha in [
        Alpha::Hard,
        Alpha::Square,
        Alpha::Image {
            width: 2,
            height: 2,
            pixels: vec![0., 1., 0., 1.].into(),
        },
    ] {
        let mut mesh = Mesh::sphere();
        let original = mesh.clone();
        let mut brush = Brush::new(Kind::Standard);
        brush.stroke_mode = super::super::StrokeMode::DragRect;
        brush.radius = 180.;
        brush.alpha = alpha;
        let settings = AdaptiveSettings {
            enabled: true,
            detail: 8.,
            simplify: false,
            ..Default::default()
        };
        let d = Dab {
            radius: 0.7,
            ..dab()
        };
        assert!(mesh.prepare_drag_stamp(&brush, &[d], &settings));
        let added = mesh.vertices.len() - original.vertices.len();
        assert!(
            added > 256,
            "a large stamp needs more than one freehand frame: {added}"
        );
        assert!(added <= 8192);
        assert_eq!(
            &mesh.vertices[..original.vertices.len()],
            &original.vertices
        );
        mesh.validate_closed().unwrap();
        assert!(
            !mesh.prepare_drag_stamp(&brush, &[d], &settings),
            "this footprint should converge in one stamp budget"
        );
        let target = settings.edge_length(&brush, d);
        let mut boundary_edges = 0;
        for (fi, &t) in mesh.triangles.iter().enumerate() {
            if !mesh.in_patch(fi, t, &brush, &[d], &[]) {
                continue;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let weights = [
                    mesh.vertices[a],
                    mesh.vertices[b],
                    (mesh.vertices[a] + mesh.vertices[b]) * 0.5,
                ]
                .map(|p| {
                    let v = p - d.center;
                    brush.weight(v.dot(d.right) / d.radius, v.dot(d.up) / d.radius)
                });
                if weights.into_iter().fold(0_f32, f32::max)
                    - weights.into_iter().fold(f32::INFINITY, f32::min)
                    > 0.15
                {
                    boundary_edges += 1;
                    assert!(
                        (mesh.vertices[a] - mesh.vertices[b]).len() <= target * 0.501,
                        "alpha boundary must receive finer edges before deformation"
                    );
                }
            }
        }
        if !matches!(brush.alpha, Alpha::Image { .. }) {
            assert!(boundary_edges > 0);
        }
        let mut protected = original.clone();
        protected.mask.fill(1.);
        let before = protected.clone();
        assert!(!protected.prepare_drag_stamp(&brush, &[d], &settings));
        assert_eq!(protected, before);
        brush.alpha = Alpha::Image {
            width: 1,
            height: 1,
            pixels: vec![0.].into(),
        };
        let mut black = original.clone();
        assert!(!black.prepare_drag_stamp(&brush, &[d], &settings));
        assert_eq!(black, original);
    }
}

#[test]
fn local_refinement_is_conforming_preserves_masks_and_obeys_work_budget() {
    let mut mesh = Mesh::sphere();
    mesh.mask.iter_mut().for_each(|m| *m = 0.4);
    let original = mesh.clone();
    let settings = AdaptiveSettings {
        enabled: true,
        detail: 2.,
        simplify: false,
        ..Default::default()
    };
    let mut budget = Budget {
        splits: 23,
        collapses: 0,
        // Isolate the split budget; quality flips have their own budget.
        flips: 0,
        ..Default::default()
    };
    assert!(mesh.adapt(
        &Brush::new(Kind::Standard),
        &[dab()],
        &settings,
        &mut budget,
        AfterDeformation
    ));
    assert_eq!(mesh.vertices.len(), original.vertices.len() + 23);
    assert_eq!(mesh.triangles.len(), original.triangles.len() + 46);
    assert_eq!(
        &mesh.vertices[..original.vertices.len()],
        &original.vertices
    );
    assert!(
        mesh.vertices[original.vertices.len()..]
            .iter()
            .all(|v| v.2 > 0.7)
    );
    assert!(mesh.mask.iter().all(|m| (*m - 0.4).abs() < 1e-6));
    mesh.validate_closed().unwrap();
    assert!(!mesh.adapt(
        &Brush::new(Kind::Standard),
        &[dab()],
        &settings,
        &mut budget,
        AfterDeformation
    ));
}
#[test]
fn dense_decimation_has_a_useful_bounded_frame_budget() {
    let mut mesh = Mesh::sphere().subdivide().unwrap();
    let before = mesh.vertices.len();
    let brush = Brush::new(Kind::Decimate);
    let settings = AdaptiveSettings {
        enabled: true,
        detail: 16.,
        refine: false,
        ..Default::default()
    };
    let dab = Dab {
        radius: 0.8,
        ..dab()
    };
    let mut budget = Budget::default();
    let start = std::time::Instant::now();
    mesh.adapt(&brush, &[dab], &settings, &mut budget, BeforeDeformation);
    let removed = before - mesh.vertices.len();
    eprintln!(
        "Dense cleanup: {before} vertices, {removed} removed in {:?}",
        start.elapsed()
    );
    assert!((33..=256).contains(&removed));
    mesh.validate_closed().unwrap();
    let once = mesh.clone();
    mesh.adapt(&brush, &[dab], &settings, &mut budget, BeforeDeformation);
    assert_eq!(mesh, once, "interpolated dabs must share the frame budget");
}

#[test]
fn dense_patch_simplification_preserves_closed_manifold_and_distant_surface() {
    let mut mesh = Mesh::sphere();
    let before = mesh.clone();
    let settings = AdaptiveSettings {
        enabled: true,
        detail: 32.,
        refine: false,
        collapse_ratio: 0.8,
        ..Default::default()
    };
    let mut budget = Budget::default();
    assert!(mesh.adapt(
        &Brush::new(Kind::Decimate),
        &[dab()],
        &settings,
        &mut budget,
        BeforeDeformation
    ));
    assert!(mesh.vertices.len() < before.vertices.len());
    mesh.validate_closed().unwrap();
    for v in before.vertices.iter().filter(|v| v.2 < 0.5) {
        assert!(mesh.vertices.contains(v));
    }
    assert!(
        mesh.vertices
            .iter()
            .all(|v| v.len() > 0.98 && v.len() < 1.001)
    );
}
#[test]
fn adaptive_smooth_collapses_only_after_smoothing_and_never_refines() {
    let original = Mesh::sphere().subdivide().unwrap();
    for simplify in [false, true] {
        let settings = AdaptiveSettings {
            enabled: true,
            detail: 16.,
            simplify,
            ..Default::default()
        };
        let mut mesh = original.clone();
        let brush = Brush::new(Kind::Smooth);
        mesh.adapt(
            &brush,
            &[dab()],
            &settings,
            &mut Budget::default(),
            BeforeDeformation,
        );
        assert_eq!(mesh, original, "Smooth must not collapse before relaxing");
        mesh.stamp(&brush, dab());
        let relaxed = mesh.clone();
        let changed = mesh.adapt(
            &brush,
            &[dab()],
            &settings,
            &mut Budget::default(),
            AfterDeformation,
        );
        if simplify {
            assert!(changed);
            assert!(mesh.vertices.len() < relaxed.vertices.len());
        } else {
            assert!(!changed);
            assert_eq!(mesh, relaxed);
        }
        assert!(mesh.vertices.len() <= relaxed.vertices.len());
        mesh.validate_closed().unwrap();

        mesh.adapt(
            &Brush::new(Kind::Decimate),
            &[dab()],
            &settings,
            &mut Budget::default(),
            BeforeDeformation,
        );
        assert!(mesh.vertices.len() <= original.vertices.len());
        mesh.validate_closed().unwrap();
    }
}
#[test]
fn adaptive_smooth_splits_a_pinched_vertex_into_closed_fans() {
    let mut first = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Icosphere);
    first.subdivisions = 1;
    let mut mesh = first.mesh().unwrap();
    let shared = 0;
    let offset = mesh.vertices.len();
    let mut second = mesh.clone();
    for face in &mut second.triangles {
        *face = face.map(|v| if v == shared { shared } else { v + offset });
    }
    mesh.vertices.extend(second.vertices.iter().copied());
    mesh.mask.extend(second.mask.iter().copied());
    mesh.triangles.extend(second.triangles);
    mesh.polygroups.clear();
    mesh.hidden_faces.clear();
    let before_vertices = mesh.vertices.len();
    mesh.validate_closed().unwrap();

    let normal = mesh.normals()[shared];
    let dab = Dab {
        center: mesh.vertices[shared],
        normal,
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 0.35,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    let brush = Brush::new(Kind::Smooth);
    assert_eq!(
        mesh.split_disconnected_fans(&brush, &[dab], &[], 4, false),
        1
    );
    assert_eq!(mesh.vertices.len(), before_vertices + 1);
    assert_eq!(mesh.vertices[before_vertices], mesh.vertices[shared]);
    mesh.validate_closed().unwrap();

    let duplicate = before_vertices;
    let first_star: Vec<_> = mesh
        .triangles
        .iter()
        .filter(|face| face.contains(&shared))
        .collect();
    let second_star: Vec<_> = mesh
        .triangles
        .iter()
        .filter(|face| face.contains(&duplicate))
        .collect();
    assert!(!first_star.is_empty());
    assert!(!second_star.is_empty());
    assert!(first_star.iter().all(|face| !face.contains(&duplicate)));
    assert!(second_star.iter().all(|face| !face.contains(&shared)));
}
#[test]
fn adaptive_smooth_splits_a_closed_neck_at_the_detail_scale() {
    let around = 8;
    let levels = [(-2., 1.), (-1., 1.), (0., 0.03), (1., 1.), (2., 1.)];
    let mut mesh = Mesh::default();
    for (z, radius) in levels {
        for i in 0..around {
            let angle = std::f32::consts::TAU * i as f32 / around as f32;
            mesh.vertices
                .push(Vec3(radius * angle.cos(), radius * angle.sin(), z));
        }
    }
    for level in 0..levels.len() - 1 {
        for i in 0..around {
            let next = (i + 1) % around;
            let a = level * around + i;
            let b = level * around + next;
            let c = (level + 1) * around + next;
            let d = (level + 1) * around + i;
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    let bottom = mesh.vertices.len();
    mesh.vertices.push(Vec3(0., 0., -3.));
    let top = mesh.vertices.len();
    mesh.vertices.push(Vec3(0., 0., 3.));
    for i in 0..around {
        let next = (i + 1) % around;
        mesh.triangles.push([bottom, next, i]);
        let upper = (levels.len() - 1) * around;
        mesh.triangles.push([upper + i, upper + next, top]);
    }
    mesh.mask = vec![0.; mesh.vertices.len()];
    mesh.validate_closed().unwrap();

    let dab = Dab {
        center: Vec3::default(),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 1.1,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    let brush = Brush::new(Kind::Smooth);
    assert_eq!(mesh.edge_connected_face_components(), 1);
    let mut adapted = mesh.clone();
    let settings = AdaptiveSettings {
        enabled: true,
        detail: 32.,
        refine: false,
        ..Default::default()
    };
    let mut brush = brush;
    brush.radius = 50.;
    assert!(adapted.adapt(
        &brush,
        &[dab],
        &settings,
        &mut Budget::default(),
        AfterDeformation
    ));
    assert_eq!(adapted.edge_connected_face_components(), 2);
    adapted.validate_closed().unwrap();

    assert_eq!(
        mesh.collapse_short_detail_cycles(&brush, &[dab], &[], 0.1, 1, false),
        1
    );
    assert_eq!(mesh.edge_connected_face_components(), 2);
    mesh.validate_closed().unwrap();
}
#[test]
fn adaptive_smooth_collapses_a_sub_detail_terminal_loop_without_opening_surface() {
    let around = 8;
    let levels = [(-2., 1.), (-1., 1.), (0., 1.), (1., 1.), (2., 0.03)];
    let mut mesh = Mesh::default();
    for (z, radius) in levels {
        for i in 0..around {
            let angle = std::f32::consts::TAU * i as f32 / around as f32;
            mesh.vertices
                .push(Vec3(radius * angle.cos(), radius * angle.sin(), z));
        }
    }
    for level in 0..levels.len() - 1 {
        for i in 0..around {
            let next = (i + 1) % around;
            let a = level * around + i;
            let b = level * around + next;
            let c = (level + 1) * around + next;
            let d = (level + 1) * around + i;
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    let bottom = mesh.vertices.len();
    mesh.vertices.push(Vec3(0., 0., -3.));
    let top = mesh.vertices.len();
    mesh.vertices.push(Vec3(0., 0., 3.));
    for i in 0..around {
        let next = (i + 1) % around;
        mesh.triangles.push([bottom, next, i]);
        let upper = (levels.len() - 1) * around;
        mesh.triangles.push([upper + i, upper + next, top]);
    }
    mesh.mask = vec![0.; mesh.vertices.len()];
    mesh.validate_closed().unwrap();
    let before_vertices = mesh.vertices.len();

    let dab = Dab {
        center: Vec3(0., 0., 2.5),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 1.1,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    assert_eq!(mesh.edge_connected_face_components(), 1);
    assert_eq!(
        mesh.collapse_short_detail_cycles(&Brush::new(Kind::Smooth), &[dab], &[], 0.1, 1, false),
        1
    );
    assert!(mesh.vertices.len() < before_vertices);
    assert_eq!(mesh.edge_connected_face_components(), 1);
    mesh.validate_closed().unwrap();
}
#[test]
fn adaptive_smooth_removes_only_a_fully_covered_sub_detail_component() {
    let mut primitive = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Icosphere);
    primitive.subdivisions = 1;
    let mut small = primitive.mesh().unwrap();
    for point in &mut small.vertices {
        *point = *point * 0.01;
    }
    let pinch = small.vertices[0];
    let mut large = primitive.mesh().unwrap();
    let offset = small.vertices.len();
    for point in &mut large.vertices {
        *point = *point + Vec3(10., 0., 0.);
    }
    small.vertices.extend(large.vertices);
    small.mask.extend(large.mask);
    small.triangles.extend(
        large
            .triangles
            .into_iter()
            .map(|face| face.map(|v| v + offset)),
    );
    let mut mesh = small;
    mesh.validate_closed().unwrap();
    assert_eq!(mesh.edge_connected_face_components(), 2);

    let dab = Dab {
        center: Vec3(5., 0., 0.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 20.,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    let brush = Brush::new(Kind::Smooth);
    let before = mesh.clone();
    assert!(!mesh.remove_sub_detail_pinched_component(pinch, 0.001, &brush, &[dab], &[],));
    assert_eq!(
        mesh, before,
        "sub-detail pruning must follow the detail scale"
    );
    assert!(mesh.remove_sub_detail_pinched_component(pinch, 0.1, &brush, &[dab], &[],));
    assert_eq!(mesh.edge_connected_face_components(), 1);
    mesh.validate_closed().unwrap();
}
#[test]
fn protected_zero_alpha_and_mask_brush_leave_topology_unchanged() {
    let settings = AdaptiveSettings {
        enabled: true,
        detail: 1.,
        ..Default::default()
    };
    let mut mesh = Mesh::sphere();
    mesh.mask.fill(1.);
    let before = mesh.clone();
    assert!(!mesh.adapt(
        &Brush::new(Kind::Snake),
        &[dab()],
        &settings,
        &mut Budget::default(),
        BeforeDeformation
    ));
    assert_eq!(mesh, before);
    mesh.mask.fill(0.);
    let before = mesh.clone();
    assert!(!mesh.adapt(
        &Brush::new(Kind::Mask),
        &[dab()],
        &settings,
        &mut Budget::default(),
        BeforeDeformation
    ));
    let mut brush = Brush::new(Kind::Snake);
    brush.alpha = Alpha::Image {
        width: 1,
        height: 1,
        pixels: vec![0.].into(),
    };
    assert!(!mesh.adapt(
        &brush,
        &[dab()],
        &settings,
        &mut Budget::default(),
        BeforeDeformation
    ));
    assert_eq!(mesh, before);
}
#[test]
fn decimation_respects_zero_pressure_strength_and_masks() {
    let original = Mesh::sphere();
    for mode in 0..4 {
        let mut mesh = original.clone();
        let mut brush = Brush::new(Kind::Decimate);
        let mut d = dab();
        let mut settings = AdaptiveSettings {
            enabled: true,
            detail: 32.,
            ..Default::default()
        };
        match mode {
            0 => d.pressure = 0.,
            1 => brush.strength = 0.,
            2 => mesh.mask.fill(1.),
            _ => settings.enabled = false,
        }
        let before = mesh.clone();
        assert!(!mesh.adapt(
            &brush,
            &[d],
            &settings,
            &mut Budget::default(),
            BeforeDeformation
        ));
        assert!(!mesh.stamp_many(&brush, &[d]));
        assert_eq!(mesh, before);
    }
}
#[test]
fn density_scales_with_view_and_relative_brush_size() {
    let mut settings = AdaptiveSettings::default();
    let brush = Brush::new(Kind::Standard);
    let d = dab();
    let mut closer = d;
    closer.radius *= 0.5;
    assert!(
        (settings.edge_length(&brush, closer) * 2. - settings.edge_length(&brush, d)).abs() < 1e-6
    );
    settings.relative = true;
    assert!((settings.edge_length(&brush, d) - d.radius * settings.detail / 100.).abs() < 1e-6);
    settings.detail = f32::NAN;
    assert!(settings.validate().is_err());
}
