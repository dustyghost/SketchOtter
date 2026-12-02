use super::*;
use std::cell::Cell;

pub(crate) fn plane(height: f32) -> Mesh {
    let mut mesh = Mesh {
        vertices: vec![
            Vec3(0., 0., height),
            Vec3(1., 0., height),
            Vec3(1., 1., height),
            Vec3(0., 1., height),
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        mask: vec![0.; 4],
        ..Default::default()
    };
    mesh.uv.corners = vec![
        [[0., 0.], [1., 0.], [1., 1.]],
        [[0., 0.], [1., 1.], [0., 1.]],
    ];
    mesh.uv.topology = mesh.triangles.clone();
    mesh
}

fn options() -> DetailBakeOptions {
    DetailBakeOptions {
        size: 16,
        inward: 0.5,
        outward: 0.25,
    }
}
fn bake(target: &Mesh, source: &Mesh) -> DetailMap {
    target
        .bake_detail_map(source, options(), &|| false, &|_| {})
        .unwrap()
}
fn assert_status(map: &DetailMap, status: SampleStatus) {
    assert!(
        map.samples.iter().all(|s| s.status == status),
        "Unexpected samples: {:?}",
        map.samples
            .iter()
            .filter(|s| s.status != status)
            .take(4)
            .collect::<Vec<_>>()
    );
}
fn combine(mut a: Mesh, b: Mesh) -> Mesh {
    let offset = a.vertices.len();
    a.vertices.extend(b.vertices);
    a.mask.extend(b.mask);
    a.triangles
        .extend(b.triangles.iter().map(|t| t.map(|i| i + offset)));
    a.uv = Default::default();
    a
}

#[test]
fn detail_bake_signed_height_and_independent_topology_match_analytic_plane() {
    let mut target = plane(0.);
    target.uv.textures.push(
        super::super::texture::Texture::new(
            super::super::texture::Channel::Color,
            16,
            &super::super::Material::default(),
        )
        .unwrap(),
    );
    for height in [-0.5, -0.125, 0., 0.125, 0.25] {
        let mut source = plane(height);
        // Opposite diagonal: correspondence cannot rely on matching indices.
        source.triangles = vec![[0, 1, 3], [1, 2, 3]];
        source.uv = Default::default();
        let before = (target.clone(), source.clone());
        let map = bake(&target, &source);
        assert_status(&map, SampleStatus::Valid);
        for sample in map.samples {
            assert!((sample.height - height).abs() < 1e-6);
            assert_eq!(sample.source_normal, Vec3(0., 0., 1.));
        }
        assert_eq!((&target, &source), (&before.0, &before.1));
    }
}

#[test]
fn detail_bake_slope_has_correct_height_normals_and_image_origin() {
    let target = plane(0.);
    let mut source = plane(0.);
    for v in &mut source.vertices {
        v.2 = 0.1 * v.0 + 0.1 * v.1;
    }
    let map = bake(&target, &source);
    assert_status(&map, SampleStatus::Valid);
    let expected_normal = Vec3(-0.1, -0.1, 1.).norm();
    for y in 0..16 {
        for x in 0..16 {
            let sample = map.samples[y * 16 + x];
            let expected_height = 0.1 * ((x as f32 + 0.5) / 16. + 1. - (y as f32 + 0.5) / 16.);
            assert!((sample.height - expected_height).abs() < 1e-6);
            assert!((sample.source_normal - expected_normal).len() < 1e-6);
        }
    }
}

#[test]
fn detail_bake_asymmetric_bounds_and_nearer_opposing_sheet() {
    let target = plane(0.);
    assert_status(&bake(&target, &plane(0.26)), SampleStatus::Missed);
    assert_status(&bake(&target, &plane(-0.51)), SampleStatus::Missed);
    let mut opposed = plane(0.05);
    for t in &mut opposed.triangles {
        t.swap(1, 2);
    }
    opposed.uv = Default::default();
    assert_status(&bake(&target, &opposed), SampleStatus::Opposed);
    assert_status(
        &bake(&target, &combine(opposed, plane(0.2))),
        SampleStatus::Opposed,
    );
    let map = target
        .bake_detail_map(
            &plane(-0.125),
            DetailBakeOptions {
                inward: 0.,
                ..options()
            },
            &|| false,
            &|_| {},
        )
        .unwrap();
    assert_status(&map, SampleStatus::Missed);
}

#[test]
fn detail_bake_distinct_and_coincident_sheets_are_ambiguous() {
    let target = plane(0.);
    assert_status(
        &bake(&target, &combine(plane(0.1), plane(0.2))),
        SampleStatus::Ambiguous,
    );
    assert_status(
        &bake(&target, &combine(plane(0.1), plane(0.1))),
        SampleStatus::Ambiguous,
    );
    // Also reject folds in a single connected component, not just other objects.
    let mut source = combine(plane(0.1), plane(0.2));
    source.triangles.extend([[0, 4, 5], [0, 5, 1]]);
    assert_status(&bake(&target, &source), SampleStatus::Ambiguous);
    let mut coincident = combine(plane(0.1), plane(0.1));
    coincident.triangles.extend([[0, 4, 5], [0, 5, 1]]);
    assert_status(&bake(&target, &coincident), SampleStatus::Ambiguous);
}

#[test]
fn detail_bake_hidden_faces_unmapped_uvs_and_masks_have_explicit_semantics() {
    let mut target = plane(0.);
    let source = plane(0.1);
    target.mask.fill(1.);
    assert_status(&bake(&target, &source), SampleStatus::Valid);
    target.hidden_faces = vec![true, false];
    let map = bake(&target, &source);
    assert!(
        map.samples
            .iter()
            .any(|s| s.status == SampleStatus::Uncovered)
    );
    assert!(map.samples.iter().any(|s| s.status == SampleStatus::Valid));
    assert!(
        map.samples
            .iter()
            .all(|s| matches!(s.status, SampleStatus::Valid | SampleStatus::Uncovered))
    );
    target.hidden_faces.clear();
    target.uv.removed = vec![true, false];
    assert_eq!(bake(&target, &source), map);
    let mut source = source;
    source.hidden_faces = vec![true, false];
    let map = bake(&plane(0.), &source);
    assert!(map.samples.iter().any(|s| s.status == SampleStatus::Missed));
    source.hidden_faces.fill(true);
    assert!(
        plane(0.)
            .bake_detail_map(&source, options(), &|| false, &|_| {})
            .is_err()
    );
}

#[test]
fn detail_bake_overlapping_uvs_are_invalid_and_mirrored_winding_is_supported() {
    let target = plane(0.);
    let mut mirrored = target.clone();
    for uv in &mut mirrored.uv.corners {
        for p in uv {
            p[0] = 1. - p[0];
        }
    }
    assert_status(&bake(&mirrored, &plane(0.1)), SampleStatus::Valid);
    let mut overlap = combine(target.clone(), target.clone());
    overlap.uv.corners = target.uv.corners.repeat(2);
    overlap.uv.topology = overlap.triangles.clone();
    let map = bake(&overlap, &plane(0.1));
    assert_status(&map, SampleStatus::OverlappingUv);
    assert!(
        map.samples
            .iter()
            .all(|s| s.height == 0. && s.source_normal == Vec3::default())
    );
}

#[test]
fn detail_bake_cancellation_and_invalid_inputs_do_not_publish_a_result() {
    let target = plane(0.);
    let source = plane(0.1);
    let cancelled = Cell::new(false);
    let progress = Cell::new(0.);
    let result = target.bake_detail_map(&source, options(), &|| cancelled.get(), &|p| {
        assert!(p >= progress.get());
        progress.set(p);
        if p > 0. {
            cancelled.set(true);
        }
    });
    assert!(result.unwrap_err().contains("cancelled"));
    assert!(progress.get() < 1.);
    assert!(
        target
            .bake_detail_map(&source, options(), &|| true, &|_| panic!(
                "progress after cancellation"
            ))
            .is_err()
    );
    for invalid in [
        DetailBakeOptions {
            size: 0,
            ..options()
        },
        DetailBakeOptions {
            inward: f32::NAN,
            ..options()
        },
        DetailBakeOptions {
            inward: 0.,
            outward: 0.,
            ..options()
        },
    ] {
        assert!(
            target
                .bake_detail_map(&source, invalid, &|| false, &|_| {})
                .is_err()
        );
    }
    let mut stale = target.clone();
    stale.uv.topology.swap(0, 1);
    assert!(
        stale
            .bake_detail_map(&source, options(), &|| false, &|_| {})
            .is_err()
    );
    let mut outside = target.clone();
    outside.uv.corners[0][0][0] = 1.5;
    assert!(
        outside
            .bake_detail_map(&source, options(), &|| false, &|_| {})
            .is_err()
    );
    let mut degenerate = target.clone();
    degenerate.uv.corners[0] = [[0.; 2]; 3];
    assert!(
        degenerate
            .bake_detail_map(&source, options(), &|| false, &|_| {})
            .is_err()
    );
}

#[test]
fn detail_bake_integer_height_encoding_roundtrip_and_range_rejection() {
    let encoding = HeightEncoding {
        midlevel: 0.5,
        scale: 4.,
    };
    for height in [-2., -0.5, 0., 0.5, 2.] {
        let sample = encoding.encode(height).unwrap();
        let stored = (sample * 65535.).round() / 65535.;
        assert!((encoding.decode(stored).unwrap() - height).abs() <= 4. / 65535.);
    }
    assert!(encoding.encode(-2.1).is_err());
    assert!(encoding.encode(2.1).is_err());
    assert!(encoding.encode(f32::NAN).is_err());
    assert!(encoding.decode(f32::INFINITY).is_err());
    assert!(
        HeightEncoding {
            scale: 0.,
            ..encoding
        }
        .encode(0.)
        .is_err()
    );
}

#[test]
fn detail_bake_bvh_matches_analytic_surface_across_model_scales() {
    // 72 triangles exercise internal BVH nodes and intersections on shared edges.
    let mut source = Mesh::default();
    for y in 0..=6 {
        for x in 0..=6 {
            source
                .vertices
                .push(Vec3(x as f32 / 6., y as f32 / 6., 0.125));
            source.mask.push(0.);
        }
    }
    for y in 0..6 {
        for x in 0..6 {
            let i = y * 7 + x;
            source
                .triangles
                .extend([[i, i + 1, i + 8], [i, i + 8, i + 7]]);
        }
    }
    for scale in [0.01, 1., 100.] {
        let mut target = plane(0.);
        let mut source = source.clone();
        for mesh in [&mut target, &mut source] {
            for v in &mut mesh.vertices {
                *v = *v * scale;
            }
        }
        let map = target
            .bake_detail_map(
                &source,
                DetailBakeOptions {
                    inward: 0.5 * scale,
                    outward: 0.25 * scale,
                    ..options()
                },
                &|| false,
                &|_| {},
            )
            .unwrap();
        assert_status(&map, SampleStatus::Valid);
        let report = map.report();
        assert_eq!(report.valid, 256);
        let [lo, hi] = report.height_range.unwrap();
        assert!((lo - 0.125 * scale).abs() < 1e-6 * scale);
        assert!((hi - 0.125 * scale).abs() < 1e-6 * scale);
    }
}

#[test]
fn detail_bake_work_limit_and_search_cancellation_fail_explicitly() {
    let source = plane(0.1);
    let surface = Surface::new(&source, &|| false).unwrap();
    let mut work = 0;
    assert!(
        surface
            .bake_hit(
                Vec3(0.5, 0.5, 0.),
                Vec3(0., 0., 1.),
                0.5,
                0.25,
                &mut work,
                &|| false
            )
            .is_err()
    );
    let mut work = 257;
    assert!(
        surface
            .bake_hit(
                Vec3(0.5, 0.5, 0.),
                Vec3(0., 0., 1.),
                0.5,
                0.25,
                &mut work,
                &|| true
            )
            .is_err()
    );
}
