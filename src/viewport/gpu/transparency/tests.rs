use super::*;
use crate::sculpt::{Geometry, Material, Mesh, OpacityMode, Vec3};
fn planes(layers: &[(f32, [f32; 3], f32)]) -> Mesh {
    let mut m = Mesh::default();
    for &(z, colour, opacity) in layers {
        let i = m.vertices.len();
        m.vertices.extend([
            Vec3(-1., -1., z),
            Vec3(1., -1., z),
            Vec3(1., 1., z),
            Vec3(-1., 1., z),
        ]);
        m.triangles.extend([[i, i + 1, i + 2], [i, i + 2, i + 3]]);
        m.quads.push([i, i + 1, i + 2, i + 3]);
        m.mask.extend([0.; 4]);
        m.materials.extend([0; 4].map(|_| Material {
            base_color: colour,
            opacity,
            ..Default::default()
        }));
    }
    m
}
fn mode(doc: &mut Document, mode: OpacityMode) {
    let index = doc.active_model_index();
    let model = doc.model(index).unwrap();
    let mut meta = model.metadata.clone();
    meta.opacity_mode = mode;
    let name = model.name.to_owned();
    doc.set_model_metadata(index, name, meta).unwrap();
}
#[test]
fn opacity_mode_history_and_format_remain_backward_compatible() {
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(planes(&[(0., [0.3, 0.5, 0.7], 0.4)])))
        .unwrap();
    let before = doc.geometry_snapshot();
    let history = doc.history_counts();
    let version = doc.project().version;
    let old = serde_json::to_value(doc.model(0).unwrap().metadata).unwrap();
    let decoded: crate::sculpt::ModelMetadata = serde_json::from_value(old).unwrap();
    assert_eq!(decoded.opacity_mode, OpacityMode::Cutout);
    mode(&mut doc, OpacityMode::Transparent);
    let after = doc.geometry_snapshot();
    assert_eq!(doc.mesh(), &before.mesh);
    assert_eq!(doc.history_counts().0, history.0 + 1);
    assert_eq!(doc.project().version, 14);
    doc.undo();
    assert_eq!(doc.geometry_snapshot(), before);
    assert_eq!(doc.project().version, version);
    doc.redo();
    assert_eq!(doc.geometry_snapshot(), after);
    let encoded = serde_json::to_vec(&doc.project()).unwrap();
    let loaded: crate::sculpt::Project = serde_json::from_slice(&encoded).unwrap();
    loaded.validate().unwrap();
    let mut wrong = loaded.clone();
    wrong.version = 13;
    assert!(wrong.validate().unwrap_err().contains("format 14"));
    let mut reopened = Document::default();
    reopened.replace_project(loaded, "opacity.clay").unwrap();
    assert_eq!(reopened.geometry_snapshot(), after);
}
#[test]
fn opacity_face_flags_follow_model_ownership_without_losing_vertex_opacity() {
    let mut geometry = Geometry::new(planes(&[(0.4, [1., 0., 0.], 0.25)]));
    geometry.scene.active_metadata.opacity_mode = OpacityMode::Transparent;
    geometry.submodels.push(crate::sculpt::Submodel {
        name: "Background".into(),
        metadata: Default::default(),
        mesh: planes(&[(0., [0., 0., 1.], 0.75)]),
        mesh_settings: Default::default(),
    });
    let mut doc = Document::default();
    doc.replace_geometry(geometry).unwrap();
    for active in [0, 1] {
        doc.select_submodel(active).unwrap();
        let display = DisplayMesh::new(&doc);
        assert!(display.has_transparency());
        for (colour, &owner) in display.poly_colors.iter().zip(display.owners.iter()) {
            let packed = display::packed_face_colour(colour);
            assert_eq!(packed[3] >= 2., owner == 0);
            assert_eq!(packed[3] % 2., 0.);
        }
        let packed = display.vertices(display.vertex_stride());
        for (fan, &(vertex, _)) in display.shading.vertices.iter().enumerate() {
            assert_eq!(
                packed[fan * display.vertex_stride() + 77],
                display.mesh.material(vertex).opacity
            );
        }
    }
    assert_eq!(display::packed_face_colour(&[12, 34, 56, 191])[3], 3.);
    assert_eq!(display::packed_face_colour(&[12, 34, 56, 255])[3], 1.);
}
#[test]
fn opacity_render_target_respects_fixed_memory_and_device_bounds() {
    assert_eq!(bounded_size([3840, 2160], 8192), [3840, 2160]);
    for size in [[16384, 16384], [u32::MAX, 100], [8000, 16000]] {
        let bounded = bounded_size(size, 8192);
        assert!(bounded.iter().all(|&x| x > 0 && x <= 8192));
        assert!(u64::from(bounded[0]) * u64::from(bounded[1]) <= MAX_PIXELS as u64);
    }
}
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; bounded opacity/depth/order/linear-light pixel campaign"]
fn opacity_gpu_blending_matches_linear_pixels_and_retains_cutout() {
    use super::super::ui_capture::Headless;
    use crate::sculpt::texture::{Channel, Texture};
    let headless = Headless::new();
    let mut gpu = Gpu::new(&headless.state.device, &headless.state.queue, COLOR);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(96., 96.));
    let mut params = Params::new(
        rect,
        Vec3(1., 0., 0.),
        Vec3(0., 1., 0.),
        Vec3(0., 0., 1.),
        32.,
        rect.center(),
        3.,
    );
    params.background = [0; 3];
    let preview = Preview {
        inspection: InspectionMode::Color,
        ..Default::default()
    };
    let mut render =
        |mesh: Mesh, mode_value: OpacityMode, wire: bool, back: f32, size: [u32; 2]| {
            let mut doc = Document::default();
            doc.replace_geometry(Geometry::new(mesh)).unwrap();
            mode(&mut doc, mode_value);
            gpu.upload(&Arc::new(DisplayMesh::new(&doc)));
            let p = Preview {
                backface_opacity: back,
                ..Preview {
                    inspection: InspectionMode::Color,
                    ..Default::default()
                }
            };
            gpu.paint(&params, size, wire, WireMode::Visible, false, &p);
            gpu.read()
        };
    let pixel = |image: &[u8]| {
        <[u8; 4]>::try_from(&image[(48 * 96 + 48) * 4..(48 * 96 + 48) * 4 + 4]).unwrap()
    };
    let close = |actual: [u8; 4], expected: [u8; 3]| {
        for c in 0..3 {
            assert!(
                (i16::from(actual[c]) - i16::from(expected[c])).abs() <= 2,
                "{actual:?} != {expected:?}"
            );
        }
    };
    let mut captures = Vec::new();
    for alpha in [0., 0.5, 1.] {
        let mesh = planes(&[(0., [1.; 3], alpha)]);
        let opaque = render(mesh.clone(), OpacityMode::Cutout, false, 0., [96; 2]);
        let transparent = render(mesh, OpacityMode::Transparent, false, 0., [96; 2]);
        close(
            pixel(&transparent),
            [if alpha == 0. {
                0
            } else if alpha == 1. {
                255
            } else {
                188
            }; 3],
        );
        if alpha != 0.5 {
            assert_eq!(opaque, transparent, "endpoint parity");
        } else {
            close(pixel(&opaque), [255; 3]);
            captures.push(("half", transparent));
        }
    }
    let behind = render(
        planes(&[(0.4, [1., 0., 0.], 0.5), (0., [0., 0., 1.], 1.)]),
        OpacityMode::Transparent,
        false,
        0.,
        [96; 2],
    );
    close(pixel(&behind), [188, 0, 188]);
    captures.push(("opaque-behind", behind));
    let front = render(
        planes(&[(0.4, [0., 1., 0.], 1.), (0., [1., 0., 0.], 0.5)]),
        OpacityMode::Transparent,
        false,
        0.,
        [96; 2],
    );
    close(pixel(&front), [0, 255, 0]);
    captures.push(("opaque-front", front));
    let overlap = planes(&[(0.4, [1., 0., 0.], 0.5), (0., [0., 0., 1.], 0.5)]);
    let a = render(
        overlap.clone(),
        OpacityMode::Transparent,
        false,
        0.,
        [96; 2],
    );
    let mut reversed = overlap;
    reversed.triangles.reverse();
    let b = render(reversed, OpacityMode::Transparent, false, 0., [96; 2]);
    assert!(a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 2));
    let p = pixel(&a);
    assert!(p[0] > p[2] && p[2] > 0);
    captures.push(("overlap", a));
    let mut image = planes(&[(0., [1.; 3], 0.)]);
    image.uv = image.unwrap_uv(true, 0.01, &|| false).unwrap();
    image.uv.textures.push(
        Texture::new(
            Channel::Opacity,
            16,
            &Material {
                opacity: 0.5,
                ..Default::default()
            },
        )
        .unwrap(),
    );
    close(
        pixel(&render(
            image.clone(),
            OpacityMode::Transparent,
            false,
            0.,
            [96; 2],
        )),
        [188; 3],
    );
    image.materials.iter_mut().for_each(|m| m.opacity = 1.);
    for i in 0..256 {
        image.uv.textures[0]
            .pixels
            .set_pixel(i, [0.5, 0.5, 0.5, 0.25]);
    }
    close(
        pixel(&render(image, OpacityMode::Transparent, false, 0., [96; 2])),
        [240; 3],
    );
    close(
        pixel(&render(
            planes(&[(0., [1.; 3], 0.5)]),
            OpacityMode::Transparent,
            true,
            0.,
            [96; 2],
        )),
        [188; 3],
    );
    for (alpha, expected) in [(0.5, 124), (1., 170)] {
        let mut back = planes(&[(0., [1.; 3], alpha)]);
        for t in &mut back.triangles {
            t.swap(1, 2);
        }
        back.quads.clear();
        close(
            pixel(&render(back, OpacityMode::Transparent, false, 0.4, [96; 2])),
            [expected; 3],
        );
    }
    render(
        planes(&[(0., [1.; 3], 0.5)]),
        OpacityMode::Transparent,
        false,
        0.,
        [128, 64],
    );
    assert_eq!(gpu.target.as_ref().unwrap().size, [128, 64]);
    assert!(gpu.target.as_ref().unwrap().transparency.is_some());
    gpu.upload(&Arc::new(DisplayMesh::new(&{
        let mut doc = Document::default();
        doc.replace_geometry(Geometry::new(planes(&[(0., [1.; 3], 1.)])))
            .unwrap();
        doc
    })));
    gpu.paint(&params, [96; 2], false, WireMode::Visible, false, &preview);
    assert!(gpu.target.as_ref().unwrap().transparency.is_none());
    assert!(gpu.basic_surface_eligible(&preview));
    if let Some(path) = std::env::var_os("CLAY_OPACITY_REVIEW") {
        let path = std::path::PathBuf::from(path);
        std::fs::create_dir_all(&path).unwrap();
        for (name, pixels) in captures {
            image::save_buffer(
                path.join(format!("{name}.png")),
                &pixels,
                96,
                96,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
}

#[test]
fn xray_flags_follow_parts_and_leave_the_project_untouched() {
    let mut geometry = Geometry::new(planes(&[(0.4, [1.; 3], 0.75)]));
    geometry.scene.active_metadata.opacity_mode = OpacityMode::Transparent;
    for visible in [true, false] {
        geometry.submodels.push(crate::sculpt::Submodel {
            name: geometry.name.clone(),
            metadata: crate::sculpt::ModelMetadata {
                visible,
                ..Default::default()
            },
            mesh: planes(&[(0., [1.; 3], 1.)]),
            mesh_settings: Default::default(),
        });
    }
    let mut doc = Document::default();
    doc.replace_geometry(geometry).unwrap();
    doc.mark_saved("test.clay");
    let before = serde_json::to_vec(&doc.project()).unwrap();
    let history = doc.undo_label();
    let flags = |doc: &Document| {
        let display = DisplayMesh::new(doc);
        let mut modes = [None; 3];
        for (colour, &owner) in display.poly_colors.iter().zip(display.owners.iter()) {
            modes[owner] = Some(display::packed_face_colour(colour)[3] as u8);
        }
        modes
    };
    assert_eq!(flags(&doc), [Some(2), Some(0), None]);
    doc.toggle_xray(Some(1));
    assert_eq!(doc.active_model_index(), 0);
    assert_eq!(flags(&doc), [Some(2), Some(4), None]);
    doc.toggle_xray(None);
    assert_eq!(flags(&doc), [Some(6), Some(4), None]);
    assert_eq!(before, serde_json::to_vec(&doc.project()).unwrap());
    assert_eq!(history, doc.undo_label());
    assert!(!doc.is_dirty());
    doc.reorder_model(1, 0).unwrap();
    doc.toggle_xray(None);
    assert_eq!(flags(&doc), [Some(4), Some(2), None]);
    doc.undo();
    assert_eq!(flags(&doc), [Some(2), Some(4), None]);
    doc.toggle_xray(None);
    doc.replace_project(doc.project(), "test.clay").unwrap();
    assert_eq!(flags(&doc), [Some(2), Some(0), None]);
}

#[test]
fn xray_duplicate_starts_independent_of_source() {
    let mut doc = Document::default();
    doc.toggle_xray(Some(0));
    doc.duplicate_model(false).unwrap();
    assert!(!doc.xray_part(doc.model(0).unwrap().metadata));
    assert!(doc.xray_part(doc.model(1).unwrap().metadata));
    doc.toggle_xray(Some(0));
    doc.toggle_xray(Some(1));
    assert!(doc.xray_part(doc.model(0).unwrap().metadata));
    assert!(!doc.xray_part(doc.model(1).unwrap().metadata));
}
