use super::*;
use crate::sculpt::detail_bake::{normals::NormalBakeOptions, tests::plane};
#[cfg(target_os = "linux")]
fn slope_scene(mirrored: bool, orientation: NormalOrientation) -> Arc<Scene> {
    let mut target = plane(0.);
    let mut source = plane(0.);
    if mirrored {
        for uv in target.uv.corners.iter_mut().flatten() {
            uv[0] = 1. - uv[0];
        }
    }
    for p in &mut source.vertices {
        p.2 = 0.15 * p.0 + 0.25 * p.1;
    }
    let options = NormalBakeOptions {
        capture: crate::sculpt::detail_bake::DetailBakeOptions {
            size: 64,
            inward: 0.5,
            outward: 0.5,
        },
        orientation,
        padding: 4,
        ..Default::default()
    };
    let map = Arc::new(
        target
            .bake_normal_map(&source, options, &|| false, &|_| {})
            .unwrap(),
    );
    Arc::new(Scene::new(&target, &source, map, &|| false).unwrap())
}
#[test]
fn detail_bake_3d_snapshots_preserve_geometry_share_bounds_and_cancel() {
    let target = plane(0.);
    let source = plane(0.1);
    let before = (target.clone(), source.clone());
    let options = NormalBakeOptions {
        capture: crate::sculpt::detail_bake::DetailBakeOptions {
            size: 16,
            inward: 0.5,
            outward: 0.5,
        },
        ..Default::default()
    };
    let map = Arc::new(
        target
            .bake_normal_map(&source, options, &|| false, &|_| {})
            .unwrap(),
    );
    let scene = Scene::new(&target, &source, map.clone(), &|| false).unwrap();
    assert_eq!(scene.source.len(), 6);
    assert_eq!(scene.target.len(), 6);
    assert!(scene.source.iter().all(|v| v.position[2] == 0.1));
    assert!(scene.target.iter().all(|v| v.position[2] == 0.));
    assert_eq!(scene.centre, Vec3(0.5, 0.5, 0.05));
    assert!(scene.source.iter().chain(&scene.target).all(|v| {
        (Vec3(v.position[0], v.position[1], v.position[2]) - scene.centre).len() <= scene.radius
    }));
    assert!(Scene::new(&target, &source, map.clone(), &|| true).is_err());
    let mut changed = target.clone();
    changed.vertices[0].2 = 0.01;
    assert!(Scene::new(&changed, &source, map, &|| false).is_err());
    assert_eq!((target, source), before);
}

#[test]
fn detail_bake_3d_resolution_cap_preserves_camera_aspect() {
    assert_eq!(bounded_size([900, 420]), [900, 420]);
    for size in [[3840, 2160], [8000, 1000], [1000, 5000]] {
        let limited = bounded_size(size);
        assert!(limited[0] <= 3072 && limited[1] <= 1536);
        let before = size[0] as f32 / size[1] as f32;
        let after = limited[0] as f32 / limited[1] as f32;
        assert!((before - after).abs() / before < 0.002);
    }
    assert_eq!(bounded_size([0, 0]), [3, 1]);
}

#[cfg(target_os = "linux")]
fn frame(
    capture: &mut crate::viewport::UiCapture,
    canvas: &Canvas,
    scene: Arc<Scene>,
    camera: Camera,
) -> Vec<u8> {
    let ctx = egui::Context::default();
    ctx.style_mut(|s| s.animation_time = 0.);
    let mut camera = camera;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900., 420.),
            )),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| canvas.show(ui, scene.clone(), &mut camera));
        },
    );
    capture.render(&ctx, output)
}
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; numerically checks decoded normals and coverage in the 3D comparison"]
fn normal_bake_comparison_pixels() {
    let mut capture = crate::viewport::UiCapture::new([900, 420]);
    let mut canvas = Canvas::default();
    canvas.initialize(capture.state.target_format);
    let camera = Camera {
        yaw: 0.,
        pitch: 0.,
        light: 0.2,
        ..Default::default()
    };
    let sample = |pixels: &[u8], x: usize| -> [u8; 3] {
        pixels[(210 * 900 + x) * 4..(210 * 900 + x) * 4 + 3]
            .try_into()
            .unwrap()
    };
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb,
    ] {
        if capture.state.target_format != format {
            capture = crate::viewport::UiCapture::with_format([900, 420], format);
        }
        canvas.initialize(format);
        for mirrored in [false, true] {
            for orientation in [NormalOrientation::OpenGl, NormalOrientation::DirectX] {
                let pixels = frame(
                    &mut capture,
                    &canvas,
                    slope_scene(mirrored, orientation),
                    camera,
                );
                let source = sample(&pixels, 150);
                let target = sample(&pixels, 450);
                let baked = sample(&pixels, 750);
                for k in 0..3 {
                    assert!(
                        (i16::from(source[k]) - i16::from(baked[k])).abs() <= 2,
                        "source {source:?}, baked {baked:?}, mirrored {mirrored}, {orientation:?}"
                    );
                }
                assert!(
                    source
                        .iter()
                        .zip(target)
                        .any(|(s, t)| (i16::from(*s) - i16::from(t)).abs() > 10),
                    "baked shading must visibly differ from the unmodified target"
                );
            }
        }
    }
    // Isolate the padding support path: RGB is usable, raw coverage stays uncovered.
    let mut padded = slope_scene(false, NormalOrientation::OpenGl);
    let map = Arc::get_mut(&mut Arc::get_mut(&mut padded).unwrap().map).unwrap();
    map.status
        .fill(crate::sculpt::detail_bake::SampleStatus::Uncovered);
    map.padding_mask.fill(true);
    for pixel in &mut map.pixels {
        pixel[3] = 0;
    }
    let pixels = frame(&mut capture, &canvas, padded.clone(), camera);
    let source = sample(&pixels, 150);
    let baked = sample(&pixels, 750);
    assert!(
        source
            .iter()
            .zip(baked)
            .all(|(s, b)| (i16::from(*s) - i16::from(b)).abs() <= 2)
    );
    let pixels = frame(
        &mut capture,
        &canvas,
        padded,
        Camera {
            coverage: true,
            ..camera
        },
    );
    let raw = sample(&pixels, 750);
    assert!(
        raw[0] > raw[1] && raw[1] < 70,
        "padding never becomes green valid coverage: {raw:?}"
    );
    let scene = slope_scene(false, NormalOrientation::OpenGl);
    let pixels = frame(
        &mut capture,
        &canvas,
        scene,
        Camera {
            coverage: true,
            ..camera
        },
    );
    let coverage = sample(&pixels, 750);
    assert!(
        coverage[1] > 150 && coverage[0] < 80,
        "valid samples are green: {coverage:?}"
    );
    let target = plane(0.);
    let source = plane(2.);
    let options = NormalBakeOptions {
        capture: crate::sculpt::detail_bake::DetailBakeOptions {
            size: 64,
            inward: 0.1,
            outward: 0.1,
        },
        ..Default::default()
    };
    let map = Arc::new(
        target
            .bake_normal_map(&source, options, &|| false, &|_| {})
            .unwrap(),
    );
    let missed = Arc::new(Scene::new(&target, &source, map, &|| false).unwrap());
    let pixels = frame(&mut capture, &canvas, missed, camera);
    let miss = sample(&pixels, 750);
    assert!(
        miss[0] > 200 && miss[1] < 80,
        "misses stay red in the baked 3D view: {miss:?}"
    );
    let scene = slope_scene(false, NormalOrientation::OpenGl);
    let wire = frame(
        &mut capture,
        &canvas,
        scene,
        Camera {
            bounds: true,
            ..Default::default()
        },
    );
    let cyan = wire
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] < 100 && p[1] > 150 && p[2] > 200)
        .count();
    assert!(
        cyan > 20,
        "outward bounds/cage wire must be visible: {cyan}"
    );
    let scene = slope_scene(false, NormalOrientation::OpenGl);
    let marker = frame(
        &mut capture,
        &canvas,
        scene,
        Camera {
            marker: Some(Vec3(0.5, 0.5, 0.)),
            focus: Some(Vec3(0.5, 0.5, 0.)),
            ..Default::default()
        },
    );
    let magenta = marker
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 200 && p[1] < 110 && p[2] > 120)
        .count();
    assert!(
        magenta > 10,
        "target location marker must be visible: {magenta}"
    );
    // A constant height changes position only in displacement mode. Bump must not move the silhouette.
    let target = plane(0.);
    let source = plane(0.25);
    let options = NormalBakeOptions {
        capture: crate::sculpt::detail_bake::DetailBakeOptions {
            size: 64,
            inward: 0.5,
            outward: 0.5,
        },
        ..Default::default()
    };
    let map = Arc::new(
        target
            .bake_normal_map(&source, options, &|| false, &|_| {})
            .unwrap(),
    );
    let scene = Arc::new(Scene::new(&target, &source, map, &|| false).unwrap());
    let camera = Camera {
        yaw: 0.7,
        pitch: 0.2,
        light: 0.7,
        ..Default::default()
    };
    let centroid = |pixels: &[u8], pane: usize| -> f32 {
        let mut total = 0.;
        let mut count = 0.;
        for y in 20..380 {
            for x in 10..290 {
                let index = (y * 900 + pane * 300 + x) * 4;
                if pixels[index] > 40 || pixels[index + 1] > 40 || pixels[index + 2] > 45 {
                    total += x as f32;
                    count += 1.;
                }
            }
        }
        assert!(count > 100.);
        total / count
    };
    let bump = frame(
        &mut capture,
        &canvas,
        scene.clone(),
        Camera {
            effect: Effect::Bump,
            ..camera
        },
    );
    assert!(
        (centroid(&bump, 1) - centroid(&bump, 2)).abs() < 0.1,
        "bump cannot move target geometry"
    );
    let displaced = frame(
        &mut capture,
        &canvas,
        scene,
        Camera {
            effect: Effect::Displacement,
            ..camera
        },
    );
    assert!(
        (centroid(&displaced, 0) - centroid(&displaced, 2)).abs() < 1.,
        "displaced target must move to the source"
    );
    assert!(
        (centroid(&displaced, 1) - centroid(&displaced, 2)).abs() > 5.,
        "true displacement must move the silhouette"
    );
    canvas.clear();
    assert!(
        canvas.gpu.lock().unwrap().is_none(),
        "discard releases GPU snapshots"
    );
    if let Some(directory) = std::env::var_os("SKETCHOTTER_BAKE_3D_REVIEW_DIR") {
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).unwrap();
        let target = grid(12, false);
        let source = grid(72, true);
        let options = NormalBakeOptions {
            capture: crate::sculpt::detail_bake::DetailBakeOptions {
                size: 256,
                inward: 0.3,
                outward: 0.3,
            },
            padding: 8,
            ..Default::default()
        };
        let map = Arc::new(
            target
                .bake_normal_map(&source, options, &|| false, &|_| {})
                .unwrap(),
        );
        let scene = Arc::new(Scene::new(&target, &source, map, &|| false).unwrap());
        let pixels = frame(&mut capture, &canvas, scene.clone(), Camera::default());
        capture.save(directory.join("curved-seamed-comparison.png"), &pixels);
        let pixels = frame(
            &mut capture,
            &canvas,
            scene,
            Camera {
                coverage: true,
                ..Default::default()
            },
        );
        capture.save(directory.join("curved-seamed-coverage.png"), &pixels);
        let mut target = grid(12, false);
        for p in &mut target.vertices {
            p.2 = 0.;
        }
        let mut source = grid(72, false);
        for p in &mut source.vertices {
            p.2 = 0.45 * (-4. * (p.0 * p.0 + p.1 * p.1)).exp();
        }
        let options = NormalBakeOptions {
            capture: crate::sculpt::detail_bake::DetailBakeOptions {
                size: 256,
                inward: 0.2,
                outward: 0.6,
            },
            padding: 8,
            ..Default::default()
        };
        let map = Arc::new(
            target
                .bake_normal_map(&source, options, &|| false, &|_| {})
                .unwrap(),
        );
        use crate::sculpt::detail_bake::displacement::{Precision, Settings};
        for precision in [Precision::Full, Precision::Half, Precision::Integer16] {
            let settings = Settings {
                precision,
                refinement: 8,
                ..Default::default()
            };
            let name = match precision {
                Precision::Full => "dome-full",
                Precision::Half => "dome-half",
                Precision::Integer16 => "dome-integer",
            };
            crate::persistence::detail_bake::export_candidate(
                &directory.join(name),
                &target,
                &map,
                settings,
                "analytic dome: z=0.45*exp(-4*(x*x+y*y))",
                &|| false,
            )
            .unwrap();
        }
        let scene = Arc::new(Scene::new(&target, &source, map, &|| false).unwrap());
        for effect in [Effect::Normal, Effect::Bump, Effect::Displacement] {
            let pixels = frame(
                &mut capture,
                &canvas,
                scene.clone(),
                Camera {
                    effect,
                    yaw: 1.25,
                    pitch: 0.1,
                    ..Default::default()
                },
            );
            let name = match effect {
                Effect::Normal => "normal-dome.png",
                Effect::Bump => "bump-dome.png",
                Effect::Displacement => "displacement-dome.png",
            };
            capture.save(directory.join(name), &pixels);
        }
    }
}

#[cfg(target_os = "linux")]
fn grid(divisions: usize, detailed: bool) -> Mesh {
    let mut mesh = Mesh::default();
    for y in 0..=divisions {
        for x in 0..=divisions {
            let a = x as f32 / divisions as f32 * 2. - 1.;
            let b = y as f32 / divisions as f32 * 2. - 1.;
            let detail = if detailed {
                0.045
                    * (a * std::f32::consts::PI * 5.).sin()
                    * (b * std::f32::consts::PI * 3.).sin()
            } else {
                0.
            };
            mesh.vertices.push(Vec3(a, b, 0.25 * (1. - a * a) + detail));
        }
    }
    mesh.mask = vec![0.; mesh.vertices.len()];
    for y in 0..divisions {
        for x in 0..divisions {
            let a = y * (divisions + 1) + x;
            let b = a + 1;
            let d = a + divisions + 1;
            let c = d + 1;
            let mirrored = x >= divisions / 2;
            for triangle in [[a, b, c], [a, c, d]] {
                mesh.triangles.push(triangle);
                mesh.uv.corners.push(triangle.map(|i| {
                    let u = (i % (divisions + 1)) as f32 / divisions as f32;
                    let v = (i / (divisions + 1)) as f32 / divisions as f32;
                    [
                        if mirrored {
                            0.95 - (u - 0.5) * 0.8
                        } else {
                            0.05 + u * 0.8
                        },
                        0.05 + v * 0.9,
                    ]
                }));
            }
        }
    }
    mesh.uv.topology = mesh.triangles.clone();
    mesh
}

#[test]
fn detail_bake_uv_problem_locations_preserve_distinct_overlapping_surfaces() {
    let target = plane(0.);
    let source = plane(0.1);
    let map = Arc::new(
        target
            .bake_normal_map(
                &source,
                NormalBakeOptions {
                    capture: crate::sculpt::detail_bake::DetailBakeOptions {
                        size: 16,
                        inward: 0.5,
                        outward: 0.5,
                    },
                    ..Default::default()
                },
                &|| false,
                &|_| {},
            )
            .unwrap(),
    );
    let mut scene = Scene::new(&target, &source, map, &|| false).unwrap();
    let points = scene.locate_uv([0.25, 0.75]);
    assert_eq!(points.len(), 1);
    assert!((points[0] - Vec3(0.25, 0.75, 0.)).len() < 1e-6);
    assert!(scene.locate_uv([2., 2.]).is_empty());
    let mut other = scene.target.clone();
    for v in &mut other {
        v.position[2] += 0.5;
    }
    scene.target.extend(other);
    assert_eq!(scene.locate_uv([0.25, 0.75]).len(), 2);
}
