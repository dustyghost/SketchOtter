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

#[test]
fn detail_bake_antialiasing_preserves_linear_height_and_rejects_partial_misses() {
    let mut opts = options();
    opts.antialiasing = 2;
    let map = plane(0.)
        .bake_normal_map(&slope(), opts, &|| false, &|_| {})
        .unwrap();
    assert_eq!(map.report.valid, 256);
    for y in 0..16 {
        for x in 0..16 {
            let expected = 0.1 * (x as f32 + 0.5) / 16. + 0.2 * (1. - (y as f32 + 0.5) / 16.);
            assert!((map.heights[y * 16 + x] - expected).abs() < 1e-6);
        }
    }
    let mut narrow = plane(0.1);
    for p in &mut narrow.vertices {
        p.0 *= 0.54;
    }
    let central = plane(0.)
        .bake_normal_map(&narrow, options(), &|| false, &|_| {})
        .unwrap();
    let aa = plane(0.)
        .bake_normal_map(&narrow, opts, &|| false, &|_| {})
        .unwrap();
    assert_eq!(central.status[8 * 16 + 8], SampleStatus::Valid);
    assert_eq!(aa.status[8 * 16 + 8], SampleStatus::Missed);
    assert_eq!(aa.pixels[8 * 16 + 8][3], 0);
}
#[test]
fn detail_bake_smooth_source_changes_shading_without_changing_height() {
    let target = plane(0.);
    let mut source = plane(0.);
    source.vertices[2].2 = 0.2;
    let geometric = target
        .bake_normal_map(
            &source,
            NormalBakeOptions {
                source_normals: SourceNormals::Geometric,
                ..options()
            },
            &|| false,
            &|_| {},
        )
        .unwrap();
    let smooth = target
        .bake_normal_map(
            &source,
            NormalBakeOptions {
                source_normals: SourceNormals::Smooth,
                ..options()
            },
            &|| false,
            &|_| {},
        )
        .unwrap();
    assert_eq!(geometric.heights, smooth.heights);
    assert_eq!(geometric.status, smooth.status);
    assert_ne!(geometric.pixels, smooth.pixels);
    assert!(smooth.max_normal_error < 0.0001);
}
#[test]
fn detail_bake_custom_cage_bounds_and_normal_component_are_explicit() {
    let target = plane(0.);
    let source = plane(0.2);
    let cage = plane(0.3);
    let opts = NormalBakeOptions {
        capture: DetailBakeOptions {
            outward: 0.01,
            ..options().capture
        },
        ..options()
    };
    assert_eq!(
        target
            .bake_normal_map(&source, opts, &|| false, &|_| {})
            .unwrap()
            .report
            .missed,
        256
    );
    let map = target
        .bake_normal_map_with_cage(&source, Some(&cage), opts, &|| false, &|_| {})
        .unwrap();
    assert_eq!(map.report.valid, 256);
    assert!(map.heights.iter().all(|h| (*h - 0.2).abs() < 1e-6));
    let mut angled = cage.clone();
    for p in &mut angled.vertices {
        p.0 += 0.1;
    }
    let map = target
        .bake_normal_map_with_cage(&source, Some(&angled), opts, &|| false, &|_| {})
        .unwrap();
    assert!(map.report.valid > 0);
    assert!(
        map.heights
            .iter()
            .zip(&map.status)
            .all(|(h, s)| *s != SampleStatus::Valid || (*h - 0.2).abs() < 1e-6)
    );
    let mut wrong = cage.clone();
    wrong.triangles.swap(0, 1);
    assert!(
        target
            .bake_normal_map_with_cage(&source, Some(&wrong), opts, &|| false, &|_| {})
            .is_err()
    );
    let mut folded = cage.clone();
    folded.vertices.swap(0, 1);
    assert!(
        target
            .bake_normal_map_with_cage(&source, Some(&folded), opts, &|| false, &|_| {})
            .is_err()
    );
    assert!(
        target
            .bake_normal_map_with_cage(&source, Some(&plane(-0.1)), opts, &|| false, &|_| {})
            .is_err()
    );
}

#[test]
fn detail_bake_memory_preflight_is_bounded_without_allocating_large_meshes() {
    let opts = NormalBakeOptions::default();
    assert!(opts.working_bytes(10_000, 20_000, 100_000, 200_000) < 768 * 1024 * 1024);
    assert!(opts.working_bytes(300_000, 100_000, 16_000_000, 32_000_000) > 768 * 1024 * 1024);
    assert!(
        NormalBakeOptions {
            source_normals: SourceNormals::Geometric,
            ..opts
        }
        .working_bytes(10_000, 20_000, 100_000, 200_000)
            < opts.working_bytes(10_000, 20_000, 100_000, 200_000)
    );
}

#[test]
#[ignore = "manual hard-edge/mirrored/cage exports for independent Blender validation"]
fn detail_bake_hard_edge_export_review() {
    use std::io::Write;
    let root = std::path::PathBuf::from(
        std::env::var("SKETCHOTTER_DISPLACEMENT_REVIEW_DIR").expect("set review directory"),
    );
    std::fs::create_dir_all(&root).unwrap();
    let mut target = Mesh {
        vertices: vec![
            Vec3(0., 0., 0.),
            Vec3(1., 0., 0.),
            Vec3(1., 1., 0.),
            Vec3(0., 1., 0.),
            Vec3(1., 0., 1.),
            Vec3(1., 1., 1.),
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]],
        mask: vec![0.; 6],
        ..Default::default()
    };
    target.uv.topology = target.triangles.clone();
    target.uv.corners = target
        .triangles
        .iter()
        .enumerate()
        .map(|(f, t)| {
            t.map(|v| {
                let p = target.vertices[v];
                [
                    if f < 2 {
                        0.05 + 0.4 * p.0
                    } else {
                        0.95 - 0.4 * p.2
                    },
                    0.05 + 0.9 * p.1,
                ]
            })
        })
        .collect();
    let directions = target.angle_weighted_normals();
    let mut source = target.clone();
    let mut cage = target.clone();
    for (i, n) in directions.into_iter().enumerate() {
        source.vertices[i] = source.vertices[i] + n * 0.05;
        cage.vertices[i] = cage.vertices[i] + n * 0.15;
    }
    for with_cage in [false, true] {
        for orientation in [NormalOrientation::OpenGl, NormalOrientation::DirectX] {
            let map = target
                .bake_normal_map_with_cage(
                    &source,
                    with_cage.then_some(&cage),
                    NormalBakeOptions {
                        capture: DetailBakeOptions {
                            size: 128,
                            inward: 0.1,
                            outward: 0.1,
                        },
                        antialiasing: 2,
                        orientation,
                        ..Default::default()
                    },
                    &|| false,
                    &|_| {},
                )
                .unwrap();
            assert!(map.report.valid > 10000);
            let dir = root.join(format!(
                "hard-{}-{}",
                if with_cage { "cage" } else { "uniform" },
                if orientation == NormalOrientation::OpenGl {
                    "opengl"
                } else {
                    "directx"
                }
            ));
            crate::persistence::detail_bake::export_normal_candidate(
                &dir,
                &target,
                &map,
                "hard corner with mirrored wall UV and welded-normal offset",
                &|| false,
            )
            .unwrap();
            let mut file = std::fs::File::create_new(dir.join("source-review.obj")).unwrap();
            for p in &source.vertices {
                writeln!(file, "v {} {} {}", p.0, p.1, p.2).unwrap();
            }
            for t in &source.triangles {
                writeln!(file, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1).unwrap();
            }
        }
    }
}

#[test]
fn detail_bake_antialiasing_does_not_mix_disjoint_charts_on_shared_geometry() {
    let mut target = plane(0.);
    let unit = 1. / 16.;
    target.uv.corners = vec![
        [[0., 0.], [0.5 * unit, 0.], [0., unit]],
        [[0.5 * unit, 0.], [unit, 0.], [unit, unit]],
    ];
    let map = target
        .bake_normal_map(
            &plane(0.),
            NormalBakeOptions {
                antialiasing: 2,
                ..options()
            },
            &|| false,
            &|_| {},
        )
        .unwrap();
    assert_eq!(map.status[15 * 16], SampleStatus::Ambiguous);
}

#[test]
fn high_resolution_bake_keeps_memory_and_display_bounded() {
    let mut opts = options();
    opts.capture.size = 4096;
    opts.validate().unwrap();
    opts.require_budget(&plane(0.), &slope()).unwrap();
    assert!(opts.working_bytes(4, 2, 4, 2) < 768 * 1024 * 1024);
    assert!(opts.working_bytes(4, 2, 500_000, 1_000_000) > 768 * 1024 * 1024);
    assert_eq!(review_index(4096, 1024, 0), 2 * 4096 + 2);
    assert_eq!(review_index(2048, 1024, 1024 * 1024 - 1), 2048 * 2048 - 1);
    for i in 0..256 {
        assert_eq!(review_index(16, 16, i), i);
    }
}

/// Runs the real capture, tangent conversion, padding and transactional export.
/// Keep this opt-in: one full 4K pass traces 16,777,216 independent rays.
#[test]
#[ignore = "manual native-resolution bake/export with measured runtime and RSS"]
fn native_resolution_detail_bake_and_export() {
    use crate::sculpt::detail_bake::displacement::{Precision, Settings};
    let size: u32 = std::env::var("SKETCHOTTER_BAKE_SIZE")
        .unwrap()
        .parse()
        .unwrap();
    assert!([1024, 2048, 4096].contains(&size));
    let directory = std::path::PathBuf::from(std::env::var("SKETCHOTTER_BAKE_OUTPUT").unwrap());
    let target = plane(0.);
    let mut opts = options();
    opts.capture.size = size;
    opts.padding = 4;
    let start = std::time::Instant::now();
    let map = target
        .bake_normal_map(&slope(), opts, &|| false, &|_| {})
        .unwrap();
    let bake_time = start.elapsed();
    let count = (size as usize).pow(2);
    assert_eq!(map.report.valid, count);
    assert_eq!(map.pixels.len(), count);
    assert_eq!(map.heights.len(), count);
    assert_eq!(map.review.len(), 1024 * 1024);
    assert!(map.max_normal_error < 0.0001);
    for (i, h) in map.heights.iter().enumerate() {
        let x = (i % size as usize) as f32 + 0.5;
        let y = (i / size as usize) as f32 + 0.5;
        let expected = 0.1 * x / size as f32 + 0.2 * (1. - y / size as f32);
        assert!((h - expected).abs() < 1e-6, "texel {i}: {h} != {expected}");
        assert_eq!(map.status[i], SampleStatus::Valid);
        assert_eq!(map.pixels[i][3], 65535);
    }
    let settings = Settings {
        precision: Precision::Integer16,
        ..Default::default()
    };
    crate::persistence::detail_bake::export_candidate(
        &directory,
        &target,
        &map,
        settings,
        "analytic slope native bake",
        &|| false,
    )
    .unwrap();
    for file in ["normal.png", "height.png", "validity.png"] {
        assert_eq!(
            image::image_dimensions(directory.join(file)).unwrap(),
            (size, size)
        );
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("bake.json")).unwrap()).unwrap();
    assert_eq!(manifest["size"], size);
    assert_eq!(manifest["report"]["valid"], count);
    assert_eq!(manifest["complete"], true);
    let cancelled = directory.with_extension("cancelled");
    let calls = std::cell::Cell::new(0usize);
    let error = crate::persistence::detail_bake::export_candidate(
        &cancelled,
        &target,
        &map,
        settings,
        "cancel after normal PNG",
        &|| {
            calls.set(calls.get() + 1);
            calls.get() >= 5
        },
    )
    .unwrap_err();
    assert!(error.contains("cancelled"), "{error}");
    assert!(!cancelled.exists());
    let cancel = std::cell::Cell::new(false);
    let error = target
        .bake_normal_map(&slope(), opts, &|| cancel.get(), &|p| {
            if p > 0.01 {
                cancel.set(true);
            }
        })
        .err()
        .unwrap();
    assert!(error.contains("cancelled"));
    println!(
        "native {size}²: bake={bake_time:?}, total including export and cancellation={:?}, estimate={} MiB, valid={count}, output={}",
        start.elapsed(),
        opts.working_bytes(4, 2, 4, 2) / (1024 * 1024),
        directory.display()
    );
}

#[test]
fn ambient_occlusion_compares_open_plane_nearby_object_distance_and_self_crease() {
    let target = plane(0.);
    let source = plane(0.);
    let occluder = plane(0.12);
    let options = NormalBakeOptions {
        // The occluder is not a projection input, even if it lies within the
        // normal projection range. Keep the valid capture unchanged.
        ambient: ambient::Settings {
            resolution: 0,
            enabled: true,
            distance: 0.5,
            samples: 32,
            include_others: false,
        },
        ..options()
    };
    let bake = |src: &Mesh, others: &[Mesh], options| {
        target
            .bake_detail_bundle(src, None, others, options, &|| false, &|_| {})
            .unwrap()
    };
    let open = bake(&source, std::slice::from_ref(&occluder), options);
    let visible = NormalBakeOptions {
        ambient: ambient::Settings {
            include_others: true,
            ..options.ambient
        },
        ..options
    };
    let occluded = bake(&source, std::slice::from_ref(&occluder), visible);
    let short = bake(
        &source,
        std::slice::from_ref(&occluder),
        NormalBakeOptions {
            ambient: ambient::Settings {
                distance: 0.05,
                ..visible.ambient
            },
            ..visible
        },
    );
    let mut hidden = occluder.clone();
    hidden.hidden_faces = vec![true; 2];
    let hidden = bake(&source, &[hidden], visible);
    let centre = 8 * 16 + 8;
    for map in [&open, &short, &hidden] {
        assert_eq!(map.ambient.as_ref().unwrap().pixels, vec![u16::MAX; 256]);
    }
    let shadow = occluded.ambient.as_ref().unwrap();
    assert_eq!(open.ambient.as_ref().unwrap().other_meshes, 0);
    assert_eq!(hidden.ambient.as_ref().unwrap().other_meshes, 0);
    assert_eq!(shadow.other_meshes, 1);
    assert!(shadow.pixels[centre] < u16::MAX / 4);
    assert_eq!(open.pixels, occluded.pixels);
    assert_eq!(open.heights, occluded.heights);
    assert_eq!(open.status, occluded.status);
    let again = bake(&source, &[occluder], visible);
    assert_eq!(again.ambient.unwrap().pixels, shadow.pixels);

    // The low-poly target sees the floor only; detailed source contains the
    // connected wall and must occlude even without any other model.
    let mut crease = source.clone();
    crease
        .vertices
        .extend([Vec3(0., 0., 0.7), Vec3(0., 1., 0.7)]);
    crease.mask.extend([0., 0.]);
    crease.triangles.extend([[0, 4, 5], [0, 5, 3]]);
    crease.uv = Default::default();
    let crease = bake(&crease, &[], options);
    let values = crease.ambient.unwrap().pixels;
    assert!(values[8 * 16] < 49151);
    assert_eq!(values[8 * 16 + 15], u16::MAX);
    assert_eq!(crease.report.valid, 256);
}

#[test]
fn ambient_occlusion_respects_cancel_padding_and_linear_png_export() {
    let mut target = plane(0.);
    target
        .uv
        .corners
        .iter_mut()
        .flatten()
        .for_each(|p| p[0] *= 0.5);
    let source = plane(0.);
    let occluder = plane(0.05);
    let options = NormalBakeOptions {
        ambient: ambient::Settings {
            resolution: 0,
            enabled: true,
            distance: 0.5,
            samples: 16,
            include_others: true,
        },
        padding: 2,
        ..options()
    };
    let start = std::cell::Cell::new(false);
    let cancel = || start.get();
    let result = target.bake_detail_bundle(
        &source,
        None,
        std::slice::from_ref(&occluder),
        options,
        &cancel,
        &|_| start.set(true),
    );
    assert!(result.err().unwrap().contains("cancelled"));

    let map = target
        .bake_detail_bundle(&source, None, &[occluder], options, &|| false, &|_| {})
        .unwrap();
    let ambient = map.ambient.as_ref().unwrap();
    assert_eq!(map.report.valid, 128);
    assert!(map.padded > 0);
    let padded = 8 * 16 + 8;
    assert!(map.padding_mask[padded]);
    assert_eq!(map.status[padded], SampleStatus::Uncovered);
    assert_eq!(ambient.pixels[padded], ambient.pixels[padded - 1]);
    assert_eq!(ambient.pixels[padded + 4], u16::MAX);
    let directory = std::env::temp_dir().join(format!(
        "sketchotter-ambient-{}",
        crate::sculpt::texture::Texture::new_id()
    ));
    crate::persistence::detail_bake::export_candidate(
        &directory,
        &target,
        &map,
        Default::default(),
        "AO regression fixture",
        &|| false,
    )
    .unwrap();
    let decoded = image::open(directory.join("ambient-occlusion.png"))
        .unwrap()
        .into_luma16();
    assert_eq!(decoded.into_raw(), ambient.pixels);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("bake.json")).unwrap()).unwrap();
    assert_eq!(manifest["ambient_occlusion"]["distance"], 0.5);
    assert_eq!(manifest["ambient_occlusion"]["include_other_models"], true);
    assert_eq!(manifest["ambient_occlusion"]["occluder_models"], 1);
    assert_eq!(manifest["ambient_occlusion"]["rays_per_subpixel"], 16);
    assert_eq!(manifest["normal"]["orientation"], "OpenGL (+Y)");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn independent_ao_resolution_keeps_main_capture_and_native_ao_dimensions() {
    let target = plane(0.);
    let source = plane(0.05);
    let mut opts = options();
    opts.capture.size = 32;
    opts.ambient.enabled = true;
    opts.ambient.resolution = 16;
    opts.ambient.samples = 8;
    let map = target
        .bake_normal_map(&source, opts, &|| false, &|_| {})
        .unwrap();
    assert_eq!(map.pixels.len(), 1024);
    let ao = map.ambient.as_ref().unwrap();
    assert_eq!(ao.size, 16);
    assert_eq!(ao.pixels.len(), 256);
    assert_eq!(map.options, opts);
    assert_eq!(ao.sample(1023, 32), ao.pixels[255]);
    let selection = crate::sculpt::texture::baked::Selection {
        normal: false,
        displacement: false,
        ambient_occlusion: true,
        curvature: false,
        thickness: false,
    };
    let assets = crate::sculpt::texture::baked::images(
        &map,
        Default::default(),
        "Target",
        "Source",
        selection,
    )
    .unwrap();
    assert_eq!(assets[0].width, 16);
}
