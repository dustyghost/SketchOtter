#[cfg(target_os = "linux")]
use super::ui_capture::{Headless, UiCapture};
use super::*;
use crate::sculpt::{Geometry, Primitive, PrimitiveKind};
#[cfg(target_os = "linux")]
use crate::{camera::Camera, sculpt::Transform};

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; verifies instance preview commitment preserves pixels without buffer rebuilds"]
fn gpu_instance_commit_reuses_preview_display_and_preserves_pixels() {
    use crate::sculpt::instances::{Layout, Placement, Set, Transform};
    let headless = Headless::new();
    let mut renderer = Renderer::new(&headless.state).unwrap();
    let mut document = Document::default();
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [1; 3];
    document
        .replace_geometry(Geometry::new(cube.mesh().unwrap()))
        .unwrap();
    let piece = document.instance_piece(0).unwrap();
    let set = Set {
        id: 1,
        name: "Click".into(),
        visible: true,
        layout: Layout::Manual(vec![Placement {
            piece,
            transform: Transform {
                origin: Vec3(1.3, 0., 0.),
                scale: 0.3,
                ..Default::default()
            },
        }]),
        adjustments: Vec::new(),
    };
    document.preview_instance_set(set.clone()).unwrap();
    let preview = renderer.geometry(&document);
    let revision = document.display_revision();
    let geometry_revision = document.geometry_display_revision();
    document.preview_instance_set(set).unwrap();
    assert_eq!(
        document.display_revision(),
        revision,
        "an unchanged release preview is a no-op"
    );
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256., 256.));
    let camera = Camera::default();
    let (right, up, view) = camera.basis();
    let params = Params::new(
        rect,
        right,
        up,
        view,
        60.,
        rect.center(),
        preview.depth_extent,
    );
    let before = {
        let mut gpu = renderer.gpu.lock().unwrap();
        gpu.upload(&preview);
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        gpu.read()
    };
    document.apply_instance_preview().unwrap();
    assert_ne!(
        document.display_revision(),
        revision,
        "committing still invalidates edit tokens"
    );
    assert_eq!(document.geometry_display_revision(), geometry_revision);
    let committed = renderer.geometry(&document);
    assert!(preview.shares_geometry(&committed));
    {
        let mut gpu = renderer.gpu.lock().unwrap();
        gpu.upload(&committed);
        assert_eq!(gpu.vertex_pack_count, 0);
        assert_eq!(gpu.vertex_write_bytes, 0);
        assert_eq!(gpu.face_write_bytes, [0; 3]);
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        assert_eq!(gpu.read(), before);
    }
    document.undo();
    let undone = renderer.geometry(&document);
    assert!(!committed.shares_geometry(&undone));
    assert_eq!(undone.mesh.triangles.len(), document.mesh().triangles.len());
    document.redo();
    let redone = renderer.geometry(&document);
    assert_eq!(redone.mesh, committed.mesh);
    renderer.destroy();
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; compare footprint pixels with exhaustive surface picks"]
fn gpu_footprint_bins_match_exhaustive_overlay_pixels() {
    use crate::sculpt::{Alpha, Brush, Kind, Mesh};
    let mut capture = UiCapture::new([256, 256]);
    let context = egui::Context::default();
    let mut renderer = Renderer::new(&capture.state).unwrap();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256., 256.));
    let mut frames = Vec::new();
    // Keep one document so its revisions also invalidate the renderer cache
    // when the fixture changes from a whole sphere to a hidden-face cut.
    let mut doc = Document::default();
    for hidden in [false, true] {
        let mut mesh = Mesh::starting_sphere();
        if hidden {
            mesh.hidden_faces = mesh
                .triangles
                .iter()
                .map(|t| t.iter().all(|&i| mesh.vertices[i].0 > 0.1))
                .collect();
        }
        assert_eq!(mesh.has_hidden_faces(), hidden);
        let visible_faces = mesh.triangles.len() - mesh.hidden_face_count();
        doc.replace_geometry(Geometry::new(mesh)).unwrap();
        for perspective in [false, true] {
            let camera = Camera {
                perspective,
                roll: 0.2,
                ..Default::default()
            };
            for image_alpha in [false, true] {
                let mut brush = Brush::new(Kind::Standard);
                brush.inner_radius = 0.35;
                if image_alpha {
                    brush.alpha = Alpha::Image {
                        width: 2,
                        height: 2,
                        pixels: vec![0., 1., 0.7, 0.2].into(),
                    };
                }
                let mut render = |mode| {
                    let output = context.run(
                        egui::RawInput {
                            screen_rect: Some(rect),
                            ..Default::default()
                        },
                        |ctx| {
                            let painter = ctx.layer_painter(egui::LayerId::background());
                            let scene = Scene::paint_with_renderer(
                                &painter,
                                rect,
                                &doc,
                                &camera,
                                false,
                                WireMode::Visible,
                                false,
                                Some(&mut renderer),
                            );
                            assert_eq!(scene.geometry.mesh.triangles.len(), visible_faces);
                            let pos = rect.center() + egui::vec2(-15., 0.);
                            let hit = if mode == 1 {
                                scene.reference_brush_cursor(
                                    &painter,
                                    pos,
                                    55.,
                                    &brush,
                                    egui::Color32::YELLOW,
                                )
                            } else {
                                scene.brush_cursor_with_footprint(
                                    &painter,
                                    pos,
                                    55.,
                                    &brush,
                                    egui::Color32::YELLOW,
                                    mode == 2,
                                )
                            };
                            assert!(hit);
                        },
                    );
                    capture.render(&context, output)
                };
                let bare = render(0);
                let expected = render(1);
                let actual = render(2);
                assert_ne!(bare, actual, "the footprint must add visible pixels");
                assert_eq!(
                    actual, expected,
                    "hidden={hidden}, perspective={perspective}, image={image_alpha}"
                );
                frames.push(actual);
            }
        }
    }
    if let Ok(path) = std::env::var("CLAY_FOOTPRINT_PREVIEW") {
        let mut pixels = Vec::new();
        for y in (0..256).rev() {
            for frame in &frames {
                pixels.extend_from_slice(&frame[y * 256 * 4..(y + 1) * 256 * 4]);
            }
        }
        image::save_buffer(
            path,
            &pixels,
            256 * frames.len() as u32,
            256,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
    renderer.destroy();
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; float pixels retain HDR range through the GPU and exposure preview"]
fn gpu_float_texture_hdr_values_survive_upload_and_filtering() {
    use crate::sculpt::texture::{Channel, Pixels, Precision, Texture};
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    let mut gpu = renderer.gpu.lock().unwrap();
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    let mut texture =
        Texture::new_with_precision(Channel::Color, 16, &Default::default(), Precision::Float32)
            .unwrap();
    texture.pixels = Pixels::Float32(Arc::new([4., 0.05, 0.01, 1.].repeat(256)));
    mesh.uv.textures.push(texture);
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(mesh)).unwrap();
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    assert!(!gpu.basic_surface_eligible(&Preview::default()));
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(128.));
    let params = Params::new(
        rect,
        Vec3(1., 0., 0.),
        Vec3(0., 1., 0.),
        Vec3(0., 0., 1.),
        45.,
        rect.center(),
        3.,
    );
    let preview = Preview {
        texture_exposure: -4.,
        ..Default::default()
    };
    gpu.paint(
        &params,
        [128, 128],
        false,
        WireMode::Visible,
        false,
        &preview,
    );
    let hdr = gpu.read();
    let mut texture = doc.mesh().uv.textures[0].clone();
    texture.pixels = Pixels::Float32(Arc::new([1., 0.05, 0.01, 1.].repeat(256)));
    doc.assign_texture(texture).unwrap();
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    gpu.paint(
        &params,
        [128, 128],
        false,
        WireMode::Visible,
        false,
        &preview,
    );
    let clipped = gpu.read();
    let center = (64 * 128 + 64) * 4;
    assert!(
        hdr[center] > clipped[center] + 20,
        "float RGB above one reaches the shader intact"
    );
    assert!(hdr[center] > hdr[center + 1] * 2);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; validates three 4K channels, painting, history and persistence"]
fn gpu_4k_texture_workflow_keeps_precision_and_bounded_buffers() {
    use crate::sculpt::{
        Brush, Kind, Material,
        texture::{Channel, Precision, Texture},
    };
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    let mut gpu = renderer.gpu.lock().unwrap();
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    let material = Material::from_srgb([0.05, 0.1, 0.2], 0.7, 0.);
    // Three 4K images fill the existing 48M unique-pixel budget.
    // All five paint channels are exercised at smaller sizes separately.
    for channel in [Channel::Color, Channel::Roughness, Channel::Metallic] {
        mesh.uv.textures.push(
            Texture::new_with_precision(
                channel,
                4096,
                &material,
                if channel == Channel::Color {
                    Precision::Float32
                } else {
                    Precision::U16
                },
            )
            .unwrap(),
        );
    }
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(mesh)).unwrap();
    let history = doc.history_counts();
    assert!(
        doc.assign_texture(Texture::new(Channel::Opacity, 16, &material).unwrap())
            .unwrap_err()
            .contains("Texture budget exceeded")
    );
    assert_eq!(doc.mesh().uv.textures.len(), 3);
    assert_eq!(
        doc.history_counts(),
        history,
        "rejected extra image does not change history"
    );
    doc.texture_paint = Some(Channel::Color);
    doc.set_symmetry(crate::sculpt::Symmetry {
        enabled: false,
        ..Default::default()
    })
    .unwrap();
    let before = doc.mesh().uv.textures[0].pixels.clone();
    let mut brush = Brush::new(Kind::Paint);
    brush.material = Material::from_srgb([1., 0., 0.], 0.7, 0.);
    brush.strength = 1.;
    brush.pressure = false;
    let mut dab = crate::sculpt::texture::tests::dab();
    dab.radius = 0.2;
    assert!(doc.apply_dab(&brush, dab));
    doc.end_stroke();
    let painted = doc.mesh().uv.textures[0].pixels.clone();
    assert_ne!(painted, before);
    doc.undo();
    assert_eq!(
        doc.mesh().uv.textures[0].pixels,
        before,
        "default retention keeps a 4K stroke undoable"
    );
    doc.redo();
    assert_eq!(doc.mesh().uv.textures[0].pixels, painted);
    drop(before);
    drop(painted);
    let path = std::env::temp_dir().join("clay-4k-workflow.clay");
    crate::persistence::save_project(path.to_str().unwrap(), &doc.project()).unwrap();
    let reopened = crate::persistence::load_project(path.to_str().unwrap()).unwrap();
    assert_eq!(reopened.mesh.uv, doc.mesh().uv);
    assert!(
        std::fs::metadata(&path).unwrap().len()
            < doc
                .mesh()
                .uv
                .textures
                .iter()
                .map(|t| t.pixels.byte_len() as u64)
                .sum::<u64>()
                / 16,
        "native texture pixels compress to less than one sixteenth of raw storage; atlas packing changes painted pixel counts"
    );
    drop(reopened);
    let exchange = std::env::temp_dir().join("clay-4k-workflow.exr");
    crate::persistence::texture::save(&exchange, &doc.mesh().uv.textures[0]).unwrap();
    let imported =
        crate::persistence::texture::load(exchange.to_str().unwrap(), Channel::Color).unwrap();
    assert_eq!(imported.pixels, doc.mesh().uv.textures[0].pixels);
    drop(imported);
    let display = Arc::new(DisplayMesh::new(&doc));
    gpu.upload(&display);
    assert_eq!(gpu.texture_pixels.depth_or_array_layers(), 64);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(256.));
    let params = Params::new(
        rect,
        Vec3(1., 0., 0.),
        Vec3(0., 1., 0.),
        Vec3(0., 0., 1.),
        90.,
        rect.center(),
        3.,
    );
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    let pixels = gpu.read();
    let center = (128 * 256 + 128) * 4;
    assert!(
        pixels[center] > pixels[center + 1] * 2,
        "4K stroke is visible on the model"
    );
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(exchange);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; verifies image pixels, checker and UV buffer batching"]
fn gpu_uv_texture_pixels_and_checker_survive_batching() {
    use crate::sculpt::{
        Material,
        texture::{Channel, Texture},
    };
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    let mut gpu = renderer.gpu.lock().unwrap();
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    let red = Material::from_srgb([0.8, 0.02, 0.01], 0.85, 0.);
    mesh.uv
        .textures
        .push(Texture::new(Channel::Color, 16, &red).unwrap());
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(mesh)).unwrap();
    let display = Arc::new(DisplayMesh::new(&doc));
    gpu.upload(&display);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(256.));
    let (right, up, view) = (Vec3(1., 0., 0.), Vec3(0., 1., 0.), Vec3(0., 0., 1.));
    let params = Params::new(rect, right, up, view, 90., rect.center(), 3.);
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    let rgba = gpu.read();
    let center = (128 * 256 + 128) * 4;
    assert!(
        rgba[center] > rgba[center + 1] * 2,
        "texture must colour actual surface fragments"
    );
    gpu.upload_meshes(&display, 1024);
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    assert_eq!(gpu.read(), rgba);
    let preview = Preview {
        uv_checker: true,
        ..Default::default()
    };
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &preview,
    );
    let checker = gpu.read();
    assert_ne!(checker, rgba);
    assert_eq!(
        checker[center],
        checker[center + 1],
        "checker overrides painted colour"
    );

    doc.edit_uv("Remove UV mapping", |uv| {
        uv.remove_islands(&(0..uv.corners.len()).collect::<Vec<_>>())
    })
    .unwrap();
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    let unmapped = gpu.read();
    assert_ne!(unmapped, rgba, "removed UVs stop sampling the texture");
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &preview,
    );
    assert_eq!(
        gpu.read(),
        unmapped,
        "unmapped faces also bypass the UV checker"
    );
    doc.undo();
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    assert_eq!(gpu.read(), rgba, "Undo restores texture sampling");

    // Paint across a geometric edge whose two UV copies are far apart in the atlas.
    // Compare rendered fragments across the seam, not only rasterized UV coverage.
    let mut seam = crate::sculpt::texture::tests::sheets();
    seam.vertices.truncate(4);
    seam.mask.truncate(4);
    seam.triangles.truncate(2);
    seam.uv.topology = seam.triangles.clone();
    seam.uv.corners = vec![
        [[0.05, 0.05], [0.45, 0.05], [0.45, 0.95]],
        [[0.55, 0.05], [0.95, 0.95], [0.55, 0.95]],
    ];
    seam.uv.textures[0] = Texture::new(Channel::Color, 256, &Material::default()).unwrap();
    let mut brush = crate::sculpt::Brush::new(crate::sculpt::Kind::Paint);
    brush.material = red;
    brush.strength = 1.;
    brush.pressure = false;
    assert!(seam.paint_texture(
        Channel::Color,
        &brush,
        &[crate::sculpt::texture::tests::dab()],
        &[],
        &[],
    ));
    seam.pad_texture(Channel::Color);
    crate::persistence::texture::save(
        std::path::Path::new("/tmp/clay-painted-seam-atlas.png"),
        &seam.uv.textures[0],
    )
    .unwrap();
    doc.replace_geometry(Geometry::new(seam)).unwrap();
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    let seam_pixels = gpu.read();
    for y in 118..138 {
        for x in 118..138 {
            let i = (y * 256 + x) * 4;
            assert!(
                seam_pixels[i] > seam_pixels[i + 1] * 2,
                "paint covers both sides of the UV seam"
            );
            assert!(
                seam_pixels[i].abs_diff(seam_pixels[center]) < 12,
                "no dark filtering line at the UV seam"
            );
        }
    }
    image::save_buffer(
        "/tmp/clay-painted-seam.png",
        &seam_pixels,
        256,
        256,
        image::ColorType::Rgba8,
    )
    .unwrap();
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; checks material pixels, interpolation, masks and buffer batching"]
fn gpu_material_channels_match_linear_reference_and_survive_batching() {
    use crate::sculpt::{Material, Vec3};
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    let handle = renderer.gpu.clone();
    let mut gpu = handle.lock().unwrap();
    let mut document = Document::default();
    let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
    plane.divisions = [4, 4, 1];
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(256.));
    let (right, up, view) = (Vec3(1., 0., 0.), Vec3(0., 1., 0.), Vec3(0., 0., 1.));
    let mut params = Params::new(rect, right, up, view, 90., rect.center(), 3.);
    // This reference measures the fixed material-swatch light, independent of
    // the artist-facing default studio rig.
    params.lighting = crate::lighting::Lighting {
        lights: vec![crate::lighting::Light::default()],
        fill: 1.,
        ..Default::default()
    };
    let center = (128 * 256 + 128) * 4;
    let mut samples = Vec::new();
    let mut layered = Material::from_srgb([0.1, 0.2, 0.3], 0.6, 0.2);
    layered.ior = 1.8;
    layered.specular = 0.8;
    layered.emission = [0.1, 0.02, 0.03];
    layered.emission_strength = 0.3;
    layered.layers[0].weight = 0.35;
    layered.layers[0].surface = Material::examples()[4].1.surface();
    layered.layers[1].weight = 0.2;
    layered.layers[1].add = 1.;
    layered.layers[1].surface.emission = [0.1, 0.4, 0.2];
    layered.layers[1].surface.emission_strength = 0.6;
    for (name, material) in Material::examples()
        .into_iter()
        .chain(std::iter::once(("Layered surface", layered)))
    {
        let mut mesh = plane.mesh().unwrap();
        mesh.materials = vec![material.clone(); mesh.vertices.len()];
        document.replace_geometry(Geometry::new(mesh)).unwrap();
        let display = Arc::new(DisplayMesh::new(&document));
        gpu.upload(&display);
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        let rgba = gpu.read();
        let expected = material.studio_color(view, view, (view + up * 0.7 - right * 0.5).norm());
        for (i, expected) in expected.into_iter().enumerate() {
            assert!(
                (rgba[center + i] as f32 - expected.clamp(0., 1.) * 255.).abs() <= 2.,
                "{name} channel {i}: {} vs {expected}",
                rgba[center + i]
            );
        }
        if material.needs_extended_shading() {
            assert!(!gpu.basic_surface_eligible(&Preview::default()));
            assert_eq!(
                gpu.vertex_stride,
                crate::sculpt::material::layers::VERTEX_STRIDE
            );
            gpu.upload_meshes(&display, 1024);
            gpu.paint(
                &params,
                [256, 256],
                false,
                WireMode::Visible,
                false,
                &Preview::default(),
            );
            assert_eq!(
                gpu.read(),
                rgba,
                "Layered channels survive batch boundaries"
            );
        } else {
            assert_eq!(gpu.vertex_stride, 12);
            assert!(gpu.basic_surface_eligible(&Preview::default()));
        }
        samples.push(rgba[center..center + 3].to_vec());
    }
    assert!(samples.windows(2).all(|s| s[0] != s[1]));
    let mut mesh = plane.mesh().unwrap();
    mesh.materials = mesh
        .vertices
        .iter()
        .map(|p| Material {
            base_color: [(p.0 + 1.) * 0.5, 0.1, 0.2],
            roughness: 0.45,
            metallic: 0.3,
            ..Default::default()
        })
        .collect();
    mesh.mask.fill(0.5);
    document.replace_geometry(Geometry::new(mesh)).unwrap();
    let display = Arc::new(DisplayMesh::new(&document));
    gpu.upload(&display);
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    let single = gpu.read();
    let material = Material {
        base_color: [0.5, 0.1, 0.2],
        roughness: 0.45,
        metallic: 0.3,
        ..Default::default()
    };
    for (i, expected) in material
        .studio_color(view, view, (view + up * 0.7 - right * 0.5).norm())
        .into_iter()
        .enumerate()
    {
        assert!(
            (single[center + i] as f32 - expected * 255. * 0.625).abs() <= 2.,
            "interpolated colour and mask channel {i}"
        );
    }
    gpu.upload_meshes(&display, 1024);
    assert!(gpu.meshes.len() > 1);
    gpu.paint(
        &params,
        [256, 256],
        false,
        WireMode::Visible,
        false,
        &Preview::default(),
    );
    assert_eq!(
        gpu.read(),
        single,
        "material packing must survive buffer batch boundaries"
    );
}

#[test]
fn display_cache_inputs_keep_quad_edges_and_model_ownership() {
    let mut document = Document::default();
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [1; 3];
    document
        .replace_geometry(Geometry::new(cube.mesh().unwrap()))
        .unwrap();
    let display = DisplayMesh::new(&document);
    assert_eq!(display.edges(false, false).len() / 24, 12);
    assert_eq!(display.edges(true, false).len() / 24, 18);
    assert_eq!(display.active_vertices, 8);
    document.duplicate_model(false).unwrap();
    let display = DisplayMesh::new(&document);
    assert_eq!(display.mesh.vertices.len(), 16);
    assert!(display.owners.contains(&0) && display.owners.contains(&1));
}

#[test]
fn similarly_named_groups_display_distinct_muted_colors_and_renames_keep_them() {
    let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
    plane.divisions = [2, 1, 1];
    let mut mesh = plane.mesh().unwrap();
    mesh.create_vertex_group("Group 1".into(), 0.5, true)
        .unwrap();
    mesh.mask = mesh
        .vertices
        .iter()
        .map(|p| if p.0 >= 0. { 1. } else { 0. })
        .collect();
    mesh.create_vertex_group("Group 2".into(), 0.5, false)
        .unwrap();
    let mut document = Document::default();
    document.replace_geometry(Geometry::new(mesh)).unwrap();
    let before = DisplayMesh::new(&document).poly_colors.clone();
    let distinct: std::collections::HashSet<_> = before.iter().copied().collect();
    assert_eq!(
        distinct.len(),
        2,
        "separate groups need separate face colors"
    );
    let mut colors = distinct.into_iter();
    let a = colors.next().unwrap();
    let b = colors.next().unwrap();
    assert!(
        a[..3]
            .iter()
            .zip(&b[..3])
            .map(|(&a, &b)| (a as f32 - b as f32).powi(2))
            .sum::<f32>()
            .sqrt()
            > 60.
    );
    document.rename_vertex_group(0, "Renamed".into()).unwrap();
    assert_eq!(DisplayMesh::new(&document).poly_colors, before);
}

/// Real shader compilation and framebuffer readback, without opening a window.
/// Uses the installed Vulkan implementation; run explicitly on Linux graphics hosts.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a Vulkan adapter (software lavapipe supported)"]
fn gpu_offscreen_depth_wireframe_and_cache() {
    {
        let headless = Headless::new();

        let mut renderer = Renderer::new(&headless.state).unwrap();
        let mut document = Document::default();
        let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
        plane.divisions = [1; 3];
        document
            .replace_geometry(Geometry::new(plane.mesh().unwrap()))
            .unwrap();
        let first = renderer.geometry(&document);
        assert!(Arc::ptr_eq(&first, &renderer.geometry(&document)));
        let mut brush = document.brushes()[0].clone();
        brush.rotation = 45.;
        document.update_brush(0, brush).unwrap();
        assert!(
            Arc::ptr_eq(&first, &renderer.geometry(&document)),
            "brush edits must not upload mesh buffers"
        );
        document.duplicate_model(false).unwrap();
        document
            .apply_transform(
                Transform {
                    translation: Vec3(0., 0., 0.4),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        document.end_stroke();
        document.select_submodel(1).unwrap();
        let display = renderer.geometry(&document);
        assert!(!Arc::ptr_eq(&first, &display));
        let camera = Camera::default();
        let (right, up, view) = camera.basis();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(256.));
        let mut params = Params::new(
            rect,
            right,
            up,
            view,
            89.6,
            rect.center(),
            display.depth_extent,
        );
        let handle = renderer.gpu.clone();
        let mut gpu = handle.lock().unwrap();
        gpu.upload(&display);
        let read = |gpu: &Gpu| gpu.read();
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        let solid = read(&gpu);
        let center = (128 * 256 + 128) * 4;
        assert!(
            solid[center + 2] > solid[center],
            "inactive foreground must occlude clay behind it"
        );
        assert_eq!(&solid[..4], &[23, 26, 31, 255]);
        params.background = [190, 197, 205];
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        let light_background = read(&gpu);
        assert_eq!(&light_background[..4], &[190, 197, 205, 255]);
        assert_eq!(
            &light_background[center..center + 4],
            &solid[center..center + 4],
            "workspace background must not change mesh shading"
        );
        params.background = [23, 26, 31];
        let uploaded = gpu.uploaded.clone().unwrap();
        gpu.upload(&display);
        assert!(Arc::ptr_eq(&uploaded, gpu.uploaded.as_ref().unwrap()));
        gpu.paint(
            &params,
            [256, 256],
            true,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        let visible = read(&gpu);
        gpu.paint(
            &params,
            [256, 256],
            true,
            WireMode::Front,
            false,
            &Preview::default(),
        );
        let front = read(&gpu);
        assert!(
            visible != front,
            "visible mode rejects the occluded rear edges; front mode draws them"
        );
        gpu.paint(
            &params,
            [256, 256],
            true,
            WireMode::Transparent,
            false,
            &Preview::default(),
        );
        let transparent = read(&gpu);
        assert_eq!(
            &transparent[center..center + 4],
            &[23, 26, 31, 255],
            "transparent wireframe has no surface fill"
        );
        assert!(
            transparent
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| *p != [23, 26, 31, 255])
        );
        let make_preview = |alpha: Alpha| Preview {
            uv_checker: false,
            inspection: InspectionMode::Lit,
            texture_exposure: 0.,
            show_polygroups: false,
            backface_opacity: 0.,
            brush: Some(BrushPreview {
                center: Vec3(0., 0., 0.),
                normal: Vec3(0., 0., 1.),
                radius: 0.5,
                brush: {
                    let mut b = Brush::new(crate::sculpt::Kind::Standard);
                    b.alpha = alpha;
                    b
                },
                color: [0.2, 0.8, 1.],
            }),
            symmetry: None,
        };
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &make_preview(Alpha::Hard),
        );
        assert!(
            read(&gpu) == solid,
            "alpha must not paint inactive foreground models"
        );
        document.select_submodel(0).unwrap();
        let active = renderer.geometry(&document);
        gpu.upload(&active);
        let mut preview = make_preview(Alpha::Hard);
        preview.brush.as_mut().unwrap().center.2 = 0.4;
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        let active_solid = read(&gpu);
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &preview,
        );
        assert!(
            read(&gpu)[center + 2] > active_solid[center + 2],
            "hard alpha changes active surface shading"
        );
        preview.brush.as_mut().unwrap().brush.alpha = Alpha::Image {
            width: 2,
            height: 2,
            pixels: vec![0.; 4].into(),
        };
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &preview,
        );
        assert!(
            read(&gpu) == active_solid,
            "black image alpha must preserve shading"
        );
        preview.brush.as_mut().unwrap().brush.alpha = Alpha::Image {
            width: 2,
            height: 2,
            pixels: vec![1.; 4].into(),
        };
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &preview,
        );
        assert!(
            read(&gpu)[center + 2] > active_solid[center + 2],
            "replacement alpha texture must upload"
        );
        // Compare shader alpha against CPU sculpt weights at an actual pixel,
        // including the display-only contrast boost for image alpha ghosts.
        for alpha in [
            Alpha::Soft,
            Alpha::Hard,
            Alpha::Square,
            Alpha::Image {
                width: 2,
                height: 2,
                pixels: vec![1., 0., 0., 0.].into(),
            },
        ] {
            let mut preview = make_preview(alpha);
            let b = preview.brush.as_mut().unwrap();
            b.center.2 = 0.4;
            b.brush.inner_radius = 0.35;
            b.brush.rotation = 35.;
            let q = 0.5 / 89.6 / b.radius;
            let weight = b.brush.weight(q, q);
            let opacity = if matches!(b.brush.alpha, Alpha::Image { .. }) {
                weight.clamp(0., 1.).sqrt() * 0.75
            } else {
                weight * (90. / 255.)
            };
            let tint = b.color;
            gpu.paint(
                &params,
                [256, 256],
                false,
                WireMode::Visible,
                false,
                &preview,
            );
            let rgba = read(&gpu);
            for channel in 0..3 {
                let expected = active_solid[center + channel] as f32 * (1. - opacity)
                    + tint[channel] * opacity * 255.;
                assert!(
                    (rgba[center + channel] as f32 - expected).abs() < 2.,
                    "GPU ghost must match sculpt weights with preview opacity"
                );
            }
        }
        let symmetry = Symmetry {
            enabled: true,
            ..Default::default()
        };
        let preview = Preview {
            uv_checker: false,
            inspection: InspectionMode::Lit,
            texture_exposure: 0.,
            show_polygroups: false,
            backface_opacity: 0.,
            brush: None,
            symmetry: Some((symmetry, 1.)),
        };
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &preview,
        );
        assert!(
            read(&gpu)[center] > active_solid[center],
            "mirror guide appears on the surface"
        );
        document
            .create_vertex_group("GPU color".into(), true)
            .unwrap();
        let grouped = renderer.geometry(&document);
        gpu.upload(&grouped);
        let colored = Preview {
            uv_checker: false,
            inspection: InspectionMode::Lit,
            texture_exposure: 0.,
            show_polygroups: true,
            ..Default::default()
        };
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &colored,
        );
        assert_ne!(
            &read(&gpu)[center..center + 3],
            &active_solid[center..center + 3],
            "polygroup color must reach the framebuffer"
        );
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        assert_eq!(
            read(&gpu),
            active_solid,
            "hiding colors restores original shading"
        );
        document.set_vertex_group_visible(0, false).unwrap();
        let hidden = renderer.geometry(&document);
        assert_eq!(
            hidden.mesh.triangles.len(),
            grouped.mesh.triangles.len() - 2
        );
        gpu.upload(&hidden);
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        assert_ne!(
            &read(&gpu)[center..center + 3],
            &active_solid[center..center + 3],
            "hiding the foreground group reveals the surface behind it"
        );
        document.set_vertex_group_visible(0, true).unwrap();
        gpu.upload(&renderer.geometry(&document));
        gpu.paint(
            &params,
            [256, 256],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        assert_eq!(read(&gpu), active_solid);
        gpu.paint(
            &params,
            [128, 128],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        assert_eq!(gpu.target.as_ref().unwrap().size, [128, 128]);
        let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
        plane.divisions = [2, 2, 1];
        let mut geometry = Geometry::new(plane.mesh().unwrap());
        geometry.settings.primitive = Some(plane);
        document.replace_geometry(geometry).unwrap();
        gpu.upload(&renderer.geometry(&document));
        gpu.paint(
            &params,
            [256, 256],
            true,
            WireMode::Transparent,
            false,
            &Preview::default(),
        );
        let wire = read(&gpu);
        for axis in [0, 1] {
            let color = super::super::controls::AXES[axis];
            assert!(
                wire.as_chunks::<4>().0.iter().any(|p| p[..3]
                    .iter()
                    .zip([color.r(), color.g(), color.b()])
                    .all(|(&a, b)| a.abs_diff(b) <= 1)),
                "axis color must reach the wireframe framebuffer"
            );
        }

        let mut tilted = Primitive::for_kind(PrimitiveKind::Plane);
        tilted.divisions = [2, 2, 1];
        tilted.basis[1] = Vec3(0., 0.8, 0.6);
        let mut geometry = Geometry::new(tilted.mesh().unwrap());
        geometry.settings.primitive = Some(tilted);
        document.replace_geometry(geometry).unwrap();
        gpu.upload(&renderer.geometry(&document));
        gpu.paint(
            &params,
            [256, 256],
            true,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        let wire = read(&gpu);
        let green = super::super::controls::AXES[1];
        let covered = (44..212)
            .filter(|&x| {
                (126..130).any(|y| {
                    let pixel = &wire[(y * 256 + x) * 4..(y * 256 + x) * 4 + 3];
                    pixel
                        .iter()
                        .zip([green.r(), green.g(), green.b()])
                        .all(|(&a, b)| a.abs_diff(b) <= 1)
                })
            })
            .count();
        assert!(
            covered >= 160,
            "tilted-face cut lines must remain continuous, got {covered} columns"
        );
        gpu.clear();
        gpu.clear(); // shutdown is safe even when a callback retains the handle
        drop(gpu);
        drop(renderer);
        let mut capture = UiCapture::new([256, 256]);
        let mut renderer = Renderer::new(&capture.state).unwrap();
        let document = Document::default();
        let mut camera = Camera::default();
        camera.orbit(egui::vec2(50., 20.));
        let ctx = egui::Context::default();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                let model_rect = rect.shrink(24.);
                let scene = Scene::paint_with_renderer(
                    &painter,
                    model_rect,
                    &document,
                    &camera,
                    false,
                    WireMode::Visible,
                    false,
                    Some(&mut renderer),
                );
                let brush = Brush::new(crate::sculpt::Kind::Standard);
                renderer.set_brush(
                    &scene,
                    egui::pos2(155., 128.),
                    45.,
                    &brush,
                    egui::Color32::from_rgb(125, 210, 245),
                );
                renderer.set_guides(
                    &Symmetry {
                        enabled: true,
                        ..Default::default()
                    },
                    1.,
                );
                painter.rect_filled(
                    egui::Rect::from_min_max(egui::pos2(30., 30.), egui::pos2(42., 42.)),
                    0.,
                    egui::Color32::RED,
                );
                painter.text(
                    egui::pos2(30., 216.),
                    egui::Align2::LEFT_TOP,
                    "GPU viewport",
                    egui::FontId::proportional(14.),
                    egui::Color32::WHITE,
                );
            },
        );
        let captured = capture.render(&ctx, output);
        let rgba = captured;
        let overlay = ((256 - 36) * 256 + 36) * 4;
        assert_eq!(
            &rgba[overlay..overlay + 4],
            &[255, 0, 0, 255],
            "egui overlays must survive the callback"
        );
        assert!(rgba[center] > 40, "model callback must render inside egui");
        if let Ok(path) = std::env::var("CLAY_GPU_PREVIEW") {
            let mut flipped = Vec::with_capacity(rgba.len());
            for row in rgba.as_chunks::<{ 256 * 4 }>().0.iter().rev() {
                flipped.extend_from_slice(row);
            }
            image::save_buffer(path, &flipped, 256, 256, image::ColorType::Rgba8).unwrap();
        }
        // Face-less primitive outlines are egui overlays and must be painted
        // after the GPU callback's background, not erased by it.
        let mut circle = Primitive::for_kind(PrimitiveKind::Circle);
        circle.filled = false;
        let mut document = Document::default();
        document
            .replace_geometry(Geometry::new(circle.mesh().unwrap()))
            .unwrap();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                Scene::paint_with_renderer(
                    &painter,
                    rect,
                    &document,
                    &Camera::default(),
                    false,
                    WireMode::Visible,
                    false,
                    Some(&mut renderer),
                );
            },
        );
        let captured = capture.render(&ctx, output);
        let rgba = captured;
        assert!(
            rgba.as_chunks::<4>().0.iter().filter(|p| p[0] > 80).count() > 100,
            "unfilled circle outline must remain visible"
        );
        let cache = renderer.geometry(&document);
        document.new_sphere();
        assert!(
            !Arc::ptr_eq(&cache, &renderer.geometry(&document)),
            "New must invalidate cached geometry"
        );
        let cache = renderer.geometry(&document);
        document.initialize_primitive().unwrap();
        document.undo();
        assert!(
            !Arc::ptr_eq(&cache, &renderer.geometry(&document)),
            "undo must invalidate cached geometry"
        );
        assert_eq!(
            *renderer.geometry(&document).mesh.vertices,
            document.mesh().vertices
        );
        document.invert_mask().unwrap();
        document.delete_masked().unwrap();
        let empty = renderer.geometry(&document);
        assert!(empty.mesh.vertices.is_empty());
        {
            let mut gpu = renderer.gpu.lock().unwrap();
            gpu.upload(&empty);
            for (wire, mode) in [
                (false, WireMode::Visible),
                (true, WireMode::Visible),
                (true, WireMode::Transparent),
            ] {
                gpu.paint(&params, [256, 256], wire, mode, false, &Preview::default());
            }
            let rgba = gpu.read();
            assert!(
                rgba.as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| *p == [23, 26, 31, 255]),
                "an empty model must render a clean background"
            );
        }
        // Temporary shells are display-only; picking keeps the original mesh.
        let plane = Primitive::for_kind(PrimitiveKind::Plane);
        document
            .replace_geometry(Geometry::new(plane.mesh().unwrap()))
            .unwrap();
        let original = document.mesh().clone();
        document.set_temporary_thickness(0.2).unwrap();
        let base = renderer.geometry(&document);
        let shell = renderer.render_geometry.as_ref().unwrap().clone();
        assert_eq!(base.mesh.to_mesh(), original);
        assert_eq!(shell.mesh.to_mesh(), original.solidify(0.2).unwrap());
        shell.mesh.to_mesh().validate_closed().unwrap();
        {
            let mut gpu = renderer.gpu.lock().unwrap();
            gpu.upload(&shell);
            gpu.paint(
                &params,
                [256, 256],
                false,
                WireMode::Visible,
                false,
                &Preview::default(),
            );
        }
        if let Ok(path) = std::env::var("CLAY_THICKNESS_PREVIEW") {
            let camera = Camera {
                yaw: 0.65,
                pitch: 0.4,
                ..Default::default()
            };
            let (right, up, view) = camera.basis();
            let params = Params::new(
                rect,
                right,
                up,
                view,
                89.6,
                rect.center(),
                shell.depth_extent,
            );
            let mut gpu = renderer.gpu.lock().unwrap();
            gpu.paint(
                &params,
                [256, 256],
                false,
                WireMode::Visible,
                false,
                &Preview::default(),
            );
            let mut pixels = vec![0; 256 * 256 * 4];
            pixels = gpu.read();
            let mut flipped = Vec::with_capacity(pixels.len());
            for row in pixels.as_chunks::<{ 256 * 4 }>().0.iter().rev() {
                flipped.extend_from_slice(row);
            }
            image::save_buffer(path, &flipped, 256, 256, image::ColorType::Rgba8).unwrap();
        }
        document.apply_thickness().unwrap();
        let baked = renderer.geometry(&document);
        assert_eq!(
            shell.mesh, baked.mesh,
            "Apply must match the preview exactly"
        );
        assert!(
            Arc::ptr_eq(&baked, renderer.render_geometry.as_ref().unwrap()),
            "baked geometry no longer needs a second display mesh"
        );
        let handle = renderer.gpu.clone();
        let mut viewport = super::super::Viewport {
            renderer: Some(renderer),
            ..Default::default()
        };
        viewport.cancel(&mut document);
        assert!(
            Arc::ptr_eq(&handle, &viewport.renderer.as_ref().unwrap().gpu),
            "gesture cancellation must keep wgpu resources"
        );
        let renderer = viewport.renderer.take().unwrap();
        renderer.destroy();
        drop(renderer);
        drop(headless);
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a Vulkan adapter (software lavapipe supported)"]
fn gpu_batches_preserve_face_colors_and_depth() {
    let headless = Headless::new();
    let document = Document::default();
    let display = Arc::new(DisplayMesh::new(&document));
    let mut gpu = Gpu::new(&headless.state.device, &headless.state.queue, COLOR);
    gpu.upload(&display);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(253., 189.));
    let (right, up, view) = Camera::default().basis();
    let params = Params::new(
        rect,
        right,
        up,
        view,
        70.,
        rect.center(),
        display.depth_extent,
    );
    let preview = Preview {
        uv_checker: false,
        inspection: InspectionMode::Lit,
        texture_exposure: 0.,
        show_polygroups: true,
        backface_opacity: 0.3,
        ..Default::default()
    };
    gpu.paint(
        &params,
        [253, 189],
        false,
        WireMode::Visible,
        false,
        &preview,
    );
    let original = gpu.read(); // Exercises padded readback rows as well.
    gpu.upload_meshes(&display, 16_384);
    assert!(gpu.meshes.len() > 1);
    assert!(gpu.meshes.iter().all(|m| m.vertices.size() <= 16_384));
    gpu.paint(
        &params,
        [253, 189],
        false,
        WireMode::Visible,
        false,
        &preview,
    );
    assert_eq!(
        original,
        gpu.read(),
        "batch boundaries must not change pixels or depth"
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a Vulkan adapter (software lavapipe supported)"]
fn gpu_composite_preserves_dpi_clipping_and_srgb() {
    let mut samples = Vec::new();
    for format in [COLOR, wgpu::TextureFormat::Rgba8UnormSrgb] {
        let mut capture = UiCapture::with_format([381, 285], format);
        let mut renderer = Renderer::new(&capture.state).unwrap();
        let document = Document::default();
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.5);
        let rect = egui::Rect::from_min_max(egui::pos2(10.3, 12.7), egui::pos2(243.7, 177.3));
        let clip = egui::Rect::from_min_max(egui::pos2(70., 40.), egui::pos2(190., 150.));
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(254., 190.),
                )),
                ..Default::default()
            },
            |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                painter.rect_filled(
                    egui::Rect::EVERYTHING,
                    0.,
                    egui::Color32::from_rgb(23, 26, 31),
                );
                let painter = painter.with_clip_rect(clip);
                Scene::paint_with_renderer(
                    &painter,
                    rect,
                    &document,
                    &Camera::default(),
                    false,
                    WireMode::Visible,
                    false,
                    Some(&mut renderer),
                );
            },
        );
        assert_eq!(output.pixels_per_point, 1.5);
        let rgba = capture.render(&ctx, output);
        let sample = |x: usize, y: usize| {
            let i = ((284 - y) * 381 + x) * 4;
            <[u8; 4]>::try_from(&rgba[i..i + 4]).unwrap()
        };
        assert_eq!(
            sample(90, 140),
            [23, 26, 31, 255],
            "outside the scissor must keep the background"
        );
        let center = sample(190, 142);
        assert!(
            center[0] > 40,
            "fractional-DPI viewport must paint inside the scissor"
        );
        let target = renderer.gpu.lock().unwrap().target.as_ref().unwrap().size;
        let viewport = egui::PaintCallbackInfo {
            viewport: rect,
            clip_rect: clip,
            pixels_per_point: 1.5,
            screen_size_px: [381, 285],
        }
        .viewport_in_pixels();
        assert_eq!(
            target,
            [viewport.width_px as u32, viewport.height_px as u32]
        );
        samples.push(center);
    }
    assert!(
        samples[0]
            .iter()
            .zip(samples[1])
            .all(|(&a, b)| a.abs_diff(b) <= 1),
        "sRGB output must preserve display RGB shading: {samples:?}"
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; validates movable directional/point lighting against the CPU model"]
fn gpu_lighting_types_colour_and_distance_match_cpu() {
    use crate::{
        lighting::{Light, LightKind, Lighting},
        sculpt::{Material, Vec3},
    };
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    let handle = renderer.gpu.clone();
    let mut gpu = handle.lock().unwrap();
    let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
    plane.divisions = [2, 2, 1];
    let mut mesh = plane.mesh().unwrap();
    let plain = Material::from_srgb([0.6, 0.5, 0.4], 0.6, 0.2);
    let mut layered = plain.clone();
    layered.emission = [0.02, 0.01, 0.03];
    layered.emission_strength = 1.;
    layered.subsurface = 0.3;
    layered.layers[0].weight = 0.3;
    layered.layers[0].surface.base_color = [0.2, 0.1, 0.1];
    layered.layers[0].surface.emission = [0.01, 0.02, 0.01];
    layered.layers[0].surface.emission_strength = 0.5;
    for material in [plain, layered] {
        mesh.materials = vec![material.clone(); mesh.vertices.len()];
        let mut doc = Document::default();
        doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
        gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(256.));
        let (right, up, view) = (Vec3(1., 0., 0.), Vec3(0., 1., 0.), Vec3(0., 0., 1.));
        let mut params = Params::new(rect, right, up, view, 90., rect.center(), 3.);
        let configurations = [
            Lighting::default(),
            Lighting {
                lights: vec![Light {
                    azimuth: 75.,
                    elevation: 15.,
                    ..Default::default()
                }],
                fill: 0.3,
                ..Default::default()
            },
            Lighting {
                lights: vec![Light {
                    kind: LightKind::Point,
                    distance: 3.,
                    colour: [0.2, 0.5, 1.],
                    ..Default::default()
                }],
                ..Default::default()
            },
            Lighting {
                lights: vec![Light {
                    kind: LightKind::Point,
                    distance: 6.,
                    colour: [0.2, 0.5, 1.],
                    ..Default::default()
                }],
                ..Default::default()
            },
            Lighting {
                lights: vec![
                    Light {
                        intensity: 0.6,
                        colour: [1., 0.1, 0.2],
                        azimuth: -65.,
                        ..Default::default()
                    },
                    Light {
                        kind: LightKind::Point,
                        distance: 4.,
                        intensity: 0.7,
                        colour: [0.1, 0.5, 1.],
                        azimuth: 45.,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            Lighting {
                lights: vec![],
                ..Default::default()
            },
            Lighting {
                lights: vec![
                    Light {
                        intensity: 0.,
                        ..Default::default()
                    };
                    2
                ],
                ..Default::default()
            },
            Lighting {
                lights: vec![],
                fill: 0.,
                ..Default::default()
            },
            Lighting {
                lights: (0..8)
                    .map(|i| Light {
                        azimuth: i as f32 * 40. - 160.,
                        intensity: 0.2,
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            },
            Lighting {
                lights: vec![
                    Light {
                        enabled: false,
                        ..Default::default()
                    },
                    Light {
                        enabled: false,
                        kind: LightKind::Point,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            Lighting {
                lights: vec![
                    Light {
                        azimuth: 75.,
                        elevation: 15.,
                        ..Default::default()
                    },
                    Light {
                        enabled: false,
                        kind: LightKind::Point,
                        ..Default::default()
                    },
                ],
                fill: 0.3,
                ..Default::default()
            },
        ];
        let mut samples = Vec::new();
        for lighting in configurations {
            params.lighting = lighting.clone();
            gpu.paint(
                &params,
                [256, 256],
                false,
                WireMode::Visible,
                false,
                &Preview::default(),
            );
            let rgba = gpu.read();
            let center = (128 * 256 + 128) * 4;
            let expected = material.lit_color_many(
                view,
                view,
                lighting.samples(Vec3::default(), right, up, view),
                lighting.fill,
            );
            for (i, c) in expected.into_iter().enumerate() {
                assert!(
                    (rgba[center + i] as f32 - c.clamp(0., 1.) * 255.).abs() < 3.,
                    "lighting {lighting:?}: channel {i}"
                );
            }
            samples.push(rgba[center..center + 3].to_vec());
        }
        assert_eq!(
            samples[5], samples[6],
            "Adding lights must not multiply ambient fill or emission"
        );
        assert_eq!(
            samples[5], samples[9],
            "All disabled lights leave ambient and emission intact"
        );
        assert_eq!(
            samples[1], samples[10],
            "Disabled point light adds no illumination"
        );
        assert_ne!(samples[4], samples[5], "Both light types contribute");
        assert!(
            samples[2][2] > samples[3][2],
            "Point illumination falls off with distance"
        );
    }
}

#[test]
fn dense_stroke_display_keeps_full_resolution_and_rejects_incompatible_topology() {
    use crate::sculpt::{Brush, Dab, Kind, Mesh, Vec3};
    let mut geometry = Geometry::new(Mesh::starting_sphere());
    for _ in 0..2 {
        geometry.subdivide().unwrap();
    }
    let mut doc = Document::default();
    doc.replace_geometry(geometry).unwrap();
    let mut previous = DisplayMesh::new(&doc);
    let dab = Dab {
        center: Vec3(0., 0., 1.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 0.3,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    for kind in [Kind::Paint, Kind::Standard, Kind::Clay] {
        let before = doc.geometry_snapshot();
        assert!(doc.apply_dab(&Brush::new(kind), dab));
        let preview = previous
            .during_stroke(&doc)
            .expect("dense fixed-topology stroke has a fast display path");
        assert_eq!(*preview.mesh.vertices, doc.mesh().vertices);
        assert_eq!(*preview.mesh.materials, doc.mesh().materials);
        assert_eq!(*preview.mesh.mask, doc.mesh().mask);
        assert_eq!(preview.shading.triangles, previous.shading.triangles);
        assert!(
            preview
                .shading
                .vertices
                .iter()
                .all(|(_, n)| n.0.is_finite() && n.1.is_finite() && n.2.is_finite())
        );
        if kind == Kind::Paint {
            assert_eq!(preview.shading.vertices, previous.shading.vertices);
        }
        doc.end_stroke();
        assert!(preview.during_stroke(&doc).is_none());
        doc.undo();
        assert_eq!(doc.geometry_snapshot(), before);
        doc.redo();
        previous = DisplayMesh::new(&doc);
    }
    doc.begin_stroke();
    let mut changed = doc.geometry_snapshot();
    changed.mesh.triangles.swap(0, 1);
    changed.settings.lower.clear();
    changed.settings.upper.clear();
    doc.replace_geometry(changed).unwrap();
    doc.begin_stroke();
    assert!(previous.during_stroke(&doc).is_none());
    doc.end_stroke();
    doc.select_face_region(|p| p.0 > 0., true).unwrap();
    doc.begin_stroke();
    assert!(previous.during_stroke(&doc).is_none());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; restores full-detail shading when a dense stroke finishes"]
fn gpu_dense_stroke_display_finishes_with_exact_shading() {
    use crate::sculpt::{Brush, Dab, Kind, Mesh, Vec3};
    let headless = Headless::new();
    let mut renderer = Renderer::new(&headless.state).unwrap();
    let mut geometry = Geometry::new(Mesh::starting_sphere());
    for _ in 0..2 {
        geometry.subdivide().unwrap();
    }
    let mut doc = Document::default();
    doc.replace_geometry(geometry).unwrap();
    let initial = renderer.geometry(&doc);
    doc.apply_dab(
        &Brush::new(Kind::Clay),
        Dab {
            center: Vec3(0., 0., 1.),
            normal: Vec3(0., 0., 1.),
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
            radius: 0.3,
            pressure: 1.,
            delta: Vec3::default(),
            invert: false,
        },
    );
    let preview = renderer.geometry(&doc);
    assert!(renderer.live_display);
    assert!(!Arc::ptr_eq(&initial, &preview));
    let revision = doc.display_revision();
    doc.end_stroke();
    assert_eq!(revision, doc.display_revision());
    let final_display = renderer.geometry(&doc);
    assert!(!renderer.live_display);
    assert!(!Arc::ptr_eq(&preview, &final_display));
    let expected = DisplayMesh::new(&doc);
    assert_eq!(final_display.shading.vertices, expected.shading.vertices);
    assert_eq!(final_display.shading.triangles, expected.shading.triangles);
    assert!(Arc::ptr_eq(&final_display, &renderer.geometry(&doc)));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; verifies paint inspection channels and incremental image uploads"]
fn gpu_paint_inspection_and_incremental_texture_upload_match_stored_channels() {
    use crate::sculpt::{
        Material,
        texture::{Channel, Precision, Texture},
    };
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    renderer.set_inspection_mode(InspectionMode::Roughness);
    renderer.set_uv_checker(true);
    renderer.set_texture_exposure(-2.);
    renderer.clear_preview();
    {
        let preview = renderer.preview.lock().unwrap();
        assert_eq!(preview.inspection, InspectionMode::Roughness);
        assert!(preview.uv_checker);
        assert_eq!(preview.texture_exposure, -2.);
    }
    let mut gpu = renderer.gpu.lock().unwrap();
    let material = Material {
        base_color: [0.04, 0.16, 0.36],
        roughness: 0.25,
        metallic: 0.75,
        ..Default::default()
    };
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.mask.fill(1.);
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    for channel in Channel::ALL {
        mesh.uv
            .textures
            .push(Texture::new_with_precision(channel, 16, &material, Precision::Float32).unwrap());
    }
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
    let display = Arc::new(DisplayMesh::new(&doc));
    gpu.upload(&display);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(128.));
    let params = Params::new(
        rect,
        Vec3(1., 0., 0.),
        Vec3(0., 1., 0.),
        Vec3(0., 0., 1.),
        45.,
        rect.center(),
        3.,
    );
    let center = (64 * 128 + 64) * 4;
    for (mode, expected) in [
        (
            InspectionMode::Color,
            material
                .base_color
                .map(|v| crate::sculpt::material::linear_to_srgb(v) * 255.),
        ),
        (InspectionMode::Roughness, [0.25 * 255.; 3]),
        (InspectionMode::Metallic, [0.75 * 255.; 3]),
    ] {
        gpu.paint(
            &params,
            [128, 128],
            false,
            WireMode::Visible,
            false,
            &Preview {
                inspection: mode,
                ..Default::default()
            },
        );
        let rgba = gpu.read();
        for (actual, expected) in rgba[center..center + 3].iter().zip(expected) {
            assert!(
                (*actual as f32 - expected).abs() <= 1.,
                "{mode:?}: {actual} != {expected}"
            );
        }
    }
    for i in 0..256 {
        mesh.uv.textures[0].pixels.set_pixel(i, [1., 0., 0., 1.]);
    }
    mesh.uv.textures[0].upload.record(0..256);
    doc.replace_geometry(Geometry::new(mesh)).unwrap();
    let next = Arc::new(display.with_texture_updates(&doc).unwrap());
    assert!(display.shares_geometry(&next));
    gpu.upload(&next);
    gpu.paint(
        &params,
        [128, 128],
        false,
        WireMode::Visible,
        false,
        &Preview {
            inspection: InspectionMode::Color,
            ..Default::default()
        },
    );
    assert_eq!(&gpu.read()[center..center + 4], &[255, 0, 0, 255]);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; verifies authored scalar maps in actual lit material rendering"]
fn gpu_scalar_texture_edits_change_lit_material_not_unlit_colour() {
    use crate::lighting::Light;
    use crate::sculpt::{
        Material,
        texture::{Channel, Precision, Texture},
    };
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    let mut gpu = renderer.gpu.lock().unwrap();
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    let material = Material {
        base_color: [0.5, 0.13, 0.035],
        roughness: 0.80,
        metallic: 0.,
        ..Default::default()
    };
    for channel in Channel::ALL {
        mesh.uv
            .textures
            .push(Texture::new_with_precision(channel, 16, &material, Precision::Float32).unwrap());
    }
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
    let display = Arc::new(DisplayMesh::new(&doc));
    gpu.upload(&display);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(128.));
    let mut params = Params::new(
        rect,
        Vec3(1., 0., 0.),
        Vec3(0., 1., 0.),
        Vec3(0., 0., 1.),
        45.,
        rect.center(),
        3.,
    );
    params.lighting.lights = vec![Light {
        azimuth: 0.,
        elevation: 0.,
        intensity: 0.45,
        ..Default::default()
    }];
    let render = |gpu: &mut Gpu, params: &Params, inspection| {
        gpu.paint(
            params,
            [128, 128],
            false,
            WireMode::Visible,
            false,
            &Preview {
                inspection,
                ..Default::default()
            },
        );
        gpu.read()
    };
    let colour_before = render(&mut gpu, &params, InspectionMode::Color);
    let center = (64 * 128 + 64) * 4;
    for (channel, value) in [(Channel::Roughness, 0.38), (Channel::Metallic, 1.)] {
        // A frontal key exposes the roughness highlight. An off-axis key
        // with weak fill exposes the metallic loss of diffuse reflection.
        if channel == Channel::Metallic {
            params.lighting.lights[0].azimuth = 30.;
            params.lighting.lights[0].intensity = 0.85;
            params.lighting.fill = 0.15;
        }
        gpu.upload(&display);
        let before = render(&mut gpu, &params, InspectionMode::Lit);
        let mut edited = mesh.clone();
        let image = &mut edited.uv.textures[channel.index()];
        for i in 0..256 {
            image.pixels.set_pixel(i, [value, value, value, 1.]);
        }
        image.upload.record(0..256);
        doc.replace_geometry(Geometry::new(edited)).unwrap();
        let updated = Arc::new(display.with_texture_updates(&doc).unwrap());
        gpu.upload(&updated);
        let after = render(&mut gpu, &params, InspectionMode::Lit);
        let delta = before[center..center + 3]
            .iter()
            .zip(&after[center..center + 3])
            .map(|(&a, &b)| u16::from(a.abs_diff(b)))
            .sum::<u16>();
        assert!(
            delta > 15,
            "{channel:?} only changed the lit pixel by {delta}"
        );
        assert_eq!(
            render(&mut gpu, &params, InspectionMode::Color),
            colour_before
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; verifies emission maps and independent opacity cutout"]
fn gpu_emission_opacity_maps_change_light_and_remove_fragments() {
    use crate::sculpt::{
        Material,
        texture::{Channel, Precision, Texture},
    };
    let headless = Headless::new();
    let renderer = Renderer::new(&headless.state).unwrap();
    let mut gpu = renderer.gpu.lock().unwrap();
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(128.));
    let params = Params::new(
        rect,
        Vec3(1., 0., 0.),
        Vec3(0., 1., 0.),
        Vec3(0., 0., 1.),
        45.,
        rect.center(),
        3.,
    );
    let render = |gpu: &mut Gpu| {
        gpu.paint(
            &params,
            [128, 128],
            false,
            WireMode::Visible,
            false,
            &Preview::default(),
        );
        gpu.read()
    };
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    let before = render(&mut gpu);
    let emissive = Material {
        emission: [1., 0., 0.],
        emission_strength: 4.,
        ..Default::default()
    };
    mesh.uv.textures.push(
        Texture::new_with_precision(Channel::Emission, 16, &emissive, Precision::Float32).unwrap(),
    );
    doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    let emitted = render(&mut gpu);
    let center = (64 * 128 + 64) * 4;
    assert!(
        emitted[center] > before[center] + 20,
        "emission must brighten red output"
    );
    let transparent = Material {
        opacity: 0.,
        ..Default::default()
    };
    mesh.uv
        .textures
        .push(Texture::new(Channel::Opacity, 16, &transparent).unwrap());
    doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
    gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
    let cut = render(&mut gpu);
    if let Some(directory) = std::env::var_os("CLAY_EMISSION_REVIEW") {
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).unwrap();
        for (name, pixels) in [
            ("before", &before),
            ("emission", &emitted),
            ("cutout", &cut),
        ] {
            image::save_buffer(
                directory.join(format!("viewport-{name}.png")),
                pixels,
                128,
                128,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
    assert_eq!(
        &cut[center..center + 3],
        &params.background,
        "cutout must leave the clear background"
    );
    assert_ne!(
        &cut[center..center + 3],
        &emitted[center..center + 3],
        "cutout removes surface fragments"
    );
    // Extended material inspections use the fast indexed vertex path too.
    // Test both opaque and fully cut-out vertex opacity with no image override.
    mesh.uv.textures.clear();
    for opacity in [0., 1.] {
        mesh.materials = vec![
            Material {
                opacity,
                ..emissive.clone()
            };
            mesh.vertices.len()
        ];
        doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
        gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
        for inspection in [
            InspectionMode::Color,
            InspectionMode::Roughness,
            InspectionMode::Metallic,
        ] {
            let mut expected = None;
            for general in [false, true] {
                gpu.force_general_surface = general;
                gpu.paint(
                    &params,
                    [128, 128],
                    false,
                    WireMode::Visible,
                    false,
                    &Preview {
                        inspection,
                        ..Default::default()
                    },
                );
                let pixels = gpu.read();
                assert_eq!(
                    pixels[center..center + 3] == params.background,
                    opacity == 0.,
                    "vertex opacity={opacity} inspection={inspection:?} general={general}"
                );
                if let Some(expected) = &expected {
                    assert_eq!(&pixels, expected, "indexed/general opacity must agree");
                } else {
                    expected = Some(pixels);
                }
            }
        }
    }
}
