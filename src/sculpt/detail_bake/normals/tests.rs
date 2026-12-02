use super::super::tests::plane;
use super::*;

fn options() -> NormalBakeOptions {
    NormalBakeOptions {
        capture: DetailBakeOptions {
            size: 16,
            inward: 0.5,
            outward: 0.5,
        },
        padding: 0,
        ..Default::default()
    }
}
fn slope() -> Mesh {
    let mut source = plane(0.);
    for p in &mut source.vertices {
        p.2 = 0.1 * p.0 + 0.2 * p.1;
    }
    source
}
#[test]
fn normal_bake_conventions_mirrors_and_quantization_match_analytic_slope() {
    for mirrored in [false, true] {
        let mut target = plane(0.);
        if mirrored {
            for uv in target.uv.corners.iter_mut().flatten() {
                uv[0] = 1. - uv[0];
            }
        }
        for orientation in [NormalOrientation::OpenGl, NormalOrientation::DirectX] {
            let map = target
                .bake_normal_map(
                    &slope(),
                    NormalBakeOptions {
                        orientation,
                        ..options()
                    },
                    &|| false,
                    &|_| {},
                )
                .unwrap();
            assert_eq!(map.report.valid, 256);
            let n = Vec3(-0.1, -0.2, 1.).norm();
            for pixel in &map.pixels {
                let decoded = pixel.map(|v| v as f32 / 65535. * 2. - 1.);
                let expected_x = if mirrored { -n.0 } else { n.0 };
                assert!((decoded[0] - expected_x).abs() < 0.00004);
                assert!((decoded[1] - n.1 * orientation.sign()).abs() < 0.00004);
                assert!((decoded[2] - n.2).abs() < 0.00004);
            }
            assert!(map.max_normal_error < 0.0001);
        }
    }
}
#[test]
fn normal_bake_padding_preserves_failures_and_cancellation() {
    let mut target = plane(0.);
    for uv in target.uv.corners.iter_mut().flatten() {
        uv[0] = 0.25 + uv[0] * 0.5;
        uv[1] = 0.25 + uv[1] * 0.5;
    }
    let map = target
        .bake_normal_map(
            &slope(),
            NormalBakeOptions {
                padding: 2,
                ..options()
            },
            &|| false,
            &|_| {},
        )
        .unwrap();
    assert_eq!(map.report.valid, 64);
    assert!(map.padded > 0);
    assert_eq!(map.padding_mask.iter().filter(|&&v| v).count(), map.padded);
    assert!(
        map.padding_mask
            .iter()
            .zip(&map.status)
            .all(|(&padding, status)| !padding || *status == SampleStatus::Uncovered)
    );
    for (p, s) in map.pixels.iter().zip(&map.status) {
        assert_eq!(p[3] == 65535, *s == SampleStatus::Valid);
    }
    let missed = target
        .bake_normal_map(
            &plane(2.),
            NormalBakeOptions {
                padding: 2,
                ..options()
            },
            &|| false,
            &|_| {},
        )
        .unwrap();
    assert_eq!(missed.report.missed, 64);
    assert_eq!(missed.padded, 0);
    assert!(
        target
            .bake_normal_map(&slope(), options(), &|| true, &|_| {})
            .is_err()
    );
    let cancel = std::cell::Cell::new(false);
    assert!(
        target
            .bake_normal_map(&slope(), options(), &|| cancel.get(), &|_| cancel.set(true))
            .is_err()
    );
}
#[test]
fn normal_bake_export_roundtrip_and_no_overwrite() {
    let target = plane(0.);
    let map = target
        .bake_normal_map(&slope(), options(), &|| false, &|_| {})
        .unwrap();
    let dir = std::env::temp_dir().join(format!(
        "sketchotter-normal-export-{}-{}",
        std::process::id(),
        crate::sculpt::texture::Texture::new_id()
    ));
    crate::persistence::detail_bake::export_normal_candidate(
        &dir,
        &target,
        &map,
        "analytic slope",
        &|| false,
    )
    .unwrap();
    let image = image::open(dir.join("normal.png")).unwrap().into_rgba16();
    assert_eq!(
        image.as_raw().as_slice(),
        bytemuck::cast_slice::<[u16; 4], u16>(map.pixels.as_slice())
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("bake.json")).unwrap()).unwrap();
    assert_eq!(metadata["complete"], true);
    let original = std::fs::read(dir.join("bake.json")).unwrap();
    assert!(
        crate::persistence::detail_bake::export_normal_candidate(
            &dir,
            &target,
            &map,
            "overwrite",
            &|| false
        )
        .is_err()
    );
    assert_eq!(std::fs::read(dir.join("bake.json")).unwrap(), original);
    let obj = std::fs::read_to_string(dir.join("target.obj")).unwrap();
    assert_eq!(obj.lines().filter(|s| s.starts_with("f ")).count(), 2);
    assert_eq!(obj.lines().filter(|s| s.starts_with("vn ")).count(), 6);
    let mut changed = target.clone();
    changed.vertices[0].2 += 0.01;
    let mismatch = dir.with_extension("mismatch");
    assert!(
        crate::persistence::detail_bake::export_normal_candidate(
            &mismatch,
            &changed,
            &map,
            "wrong target",
            &|| false
        )
        .is_err()
    );
    assert!(!mismatch.exists());
    let cancelled = dir.with_extension("cancelled");
    let polls = std::cell::Cell::new(0);
    assert!(
        crate::persistence::detail_bake::export_normal_candidate(
            &cancelled,
            &target,
            &map,
            "cancelled",
            &|| {
                polls.set(polls.get() + 1);
                polls.get() >= 4
            }
        )
        .is_err()
    );
    assert!(!cancelled.exists());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn normal_bake_inverse_handles_nonorthogonal_interpolated_basis() {
    let t = Vec3(1., 0., 0.2);
    let b = Vec3(0.1, 1., 0.);
    let n = Vec3(0., 0.1, 0.9);
    let source = Vec3(-0.3, 0.2, 1.).norm();
    let local = Vec3(
        source.dot(b.cross(n)),
        source.dot(n.cross(t)),
        source.dot(t.cross(b)),
    ) * t.dot(b.cross(n)).signum();
    let local = local.norm();
    assert!(((t * local.0 + b * local.1 + n * local.2).norm() - source).len() < 1e-6);
}
