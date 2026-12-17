//! Focused contracts for the shared Divide action and editable smooth levels.
use super::*;
use crate::sculpt::{Geometry, Mesh, Primitive, PrimitiveKind, Transform, Vec3};

fn cube() -> Mesh {
    let mut p = Primitive::for_kind(PrimitiveKind::Cube);
    p.divisions = [1; 3];
    let mut mesh = p.mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.01, &|| false).unwrap();
    mesh.uv.textures.push(
        crate::sculpt::texture::Texture::new(
            crate::sculpt::texture::Channel::Color,
            16,
            &Default::default(),
        )
        .unwrap(),
    );
    mesh
}
fn finish(app: &mut App) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while app.mesh_job.is_some() {
        assert!(std::time::Instant::now() < deadline, "{}", app.ui.status);
        app.poll_mesh_job();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}
fn bits(mesh: &Mesh) -> Vec<[u32; 3]> {
    mesh.vertices
        .iter()
        .map(|p| [p.0.to_bits(), p.1.to_bits(), p.2.to_bits()])
        .collect()
}
#[test]
fn unified_divide_dispatch_legacy_alias_and_shortcut_share_the_smooth_setting() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.document
        .replace_geometry(Geometry::new(cube()))
        .unwrap();
    assert!(!app.ui.preferences.smooth_divide);
    assert_eq!(
        Action::ALL
            .iter()
            .filter(|action| action.label() == "Divide")
            .count(),
        1
    );
    let before = app.document.geometry_snapshot();
    let count = app.document.history_counts();
    app.dispatch(Command::Action(Action::SmoothSubdivide), &ctx);
    finish(&mut app);
    assert_eq!(app.document.mesh_settings().levels(), 2);
    assert!(app.document.mesh_settings().smooth_levels.is_empty());
    assert_eq!(app.document.history_counts().0, count.0 + 1);
    app.document.undo();
    assert_eq!(app.document.geometry_snapshot(), before);
    app.ui.preferences.smooth_divide = true;
    let _ = ctx.run(
        egui::RawInput {
            modifiers: egui::Modifiers::CTRL,
            events: vec![egui::Event::Key {
                key: egui::Key::D,
                physical_key: Some(egui::Key::D),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL,
            }],
            ..Default::default()
        },
        |ctx| app.shortcuts(ctx),
    );
    finish(&mut app);
    assert_eq!(
        app.document.mesh_settings().levels(),
        2,
        "{}",
        app.ui.status
    );
    assert!(app.document.mesh_settings().smooth_levels[0].is_some());
    let after = app.document.geometry_snapshot();
    app.document.undo();
    assert_eq!(app.document.geometry_snapshot(), before);
    app.document.redo();
    assert_eq!(app.document.geometry_snapshot(), after);
    let saved = serde_json::to_value(&app.ui.preferences).unwrap();
    let loaded: Preferences = serde_json::from_value(saved.clone()).unwrap();
    assert!(loaded.smooth_divide);
    loaded.validate().unwrap();
    let mut old = saved;
    old.as_object_mut().unwrap().remove("smooth_divide");
    let legacy: Preferences = serde_json::from_value(old).unwrap();
    assert!(!legacy.smooth_divide);
}
#[test]
fn unified_divide_project_history_trimming_and_mode_changes_keep_references_valid() {
    let mut g = Geometry::new(cube());
    g.divide(1.).unwrap();
    g.divide(0.).unwrap();
    let mut doc = Document::default();
    doc.replace_geometry(g).unwrap();
    let project = doc.project();
    assert_eq!(project.version, 13);
    project.validate().unwrap();
    let bytes = serde_json::to_vec(&project).unwrap();
    let loaded: crate::sculpt::Project = serde_json::from_slice(&bytes).unwrap();
    let mut restored = Document::default();
    restored
        .replace_project(loaded, "smooth-levels.clay")
        .unwrap();
    assert_eq!(restored.geometry_snapshot(), doc.geometry_snapshot());
    let mut incompatible = project;
    incompatible.version = 12;
    assert!(incompatible.validate().unwrap_err().contains("format 13"));
    let mut stripped = doc.geometry_snapshot();
    stripped.settings.smooth_levels.clear();
    let bytes_with = crate::history::geometry_bytes(&doc.geometry_snapshot());
    let bytes_without = crate::history::geometry_bytes(&stripped);
    assert!(bytes_with >= bytes_without + doc.mesh_settings().smooth_reference_bytes());
    doc.set_mesh_level(2).unwrap();
    let before = doc.geometry_snapshot();
    doc.delete_mesh_levels(true).unwrap();
    assert_eq!(doc.mesh_settings().level(), 1);
    doc.mesh_settings().validate(doc.mesh()).unwrap();
    assert!(doc.mesh_settings().smooth_levels.is_empty());
    doc.undo();
    assert_eq!(doc.geometry_snapshot(), before);
    doc.delete_mesh_levels(false).unwrap();
    assert_eq!(doc.mesh_settings().levels(), 2);
    assert_eq!(doc.mesh_settings().smooth_levels.len(), 1);
    doc.mesh_settings().validate(doc.mesh()).unwrap();
    doc.undo();
    assert_eq!(doc.geometry_snapshot(), before);
    doc.set_dynamic_mesh(true).unwrap();
    assert!(doc.mesh_settings().smooth_levels.is_empty());
    assert_eq!(doc.mesh_settings().levels(), 1);
    doc.undo();
    assert_eq!(doc.geometry_snapshot(), before);
    let mut settings = doc.mesh_settings().adaptive.clone();
    settings.enabled = true;
    doc.set_adaptive(settings).unwrap();
    assert!(doc.mesh_settings().smooth_levels.is_empty());
    doc.mesh_settings().validate(doc.mesh()).unwrap();
}
#[test]
fn unified_divide_masked_transforms_preserve_both_cages_and_high_detail() {
    for active in [1, 2] {
        for respect in [false, true] {
            let mut mesh = cube();
            mesh.mask = (0..mesh.vertices.len())
                .map(|i| i as f32 / mesh.vertices.len() as f32)
                .collect();
            let mut g = Geometry::new(mesh);
            g.divide(1.).unwrap();
            g.mesh.vertices.last_mut().unwrap().2 += 0.03;
            g.set_level(active).unwrap();
            let mut doc = Document::default();
            doc.replace_geometry(g).unwrap();
            let transform = Transform {
                translation: Vec3(0.2, -0.1, 0.3),
                scale: Vec3(1.1, 0.8, 1.2),
                ..Default::default()
            };
            doc.apply_transform(transform, respect).unwrap();
            let transformed = doc.geometry_snapshot();
            let low = transformed
                .settings
                .snapshot_level(&transformed.mesh, 1)
                .unwrap();
            let high = transformed
                .settings
                .snapshot_level(&transformed.mesh, 2)
                .unwrap();
            for _ in 0..8 {
                doc.set_mesh_level(1).unwrap();
                assert_eq!(bits(doc.mesh()), bits(&low));
                doc.set_mesh_level(2).unwrap();
                assert_eq!(bits(doc.mesh()), bits(&high));
            }
        }
    }
}
#[test]
fn unified_divide_worker_cancel_keeps_geometry_history_and_dirty_state() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.document
        .replace_geometry(Geometry::new(cube()))
        .unwrap();
    app.ui.preferences.smooth_divide = true;
    let before = app.document.geometry_snapshot();
    let count = app.document.history_counts();
    let dirty = app.document.is_dirty();
    app.dispatch(Command::Subdivide, &ctx);
    app.dispatch(Command::CancelMeshJob, &ctx);
    finish(&mut app);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), count);
    assert_eq!(app.document.is_dirty(), dirty);
}

#[test]
fn unified_divide_smooth_levels_keep_both_paint_conversion_directions_and_the_cage() {
    use crate::app::textures::TextureCommand;
    use crate::sculpt::texture::{Channel, Precision};
    let base = cube();
    let mut g = Geometry::new(base.clone());
    g.divide(1.).unwrap();
    let high = g.mesh.clone();
    let mut app = App::default();
    app.document.replace_geometry(g).unwrap();
    app.texture_command(TextureCommand::ApplyToVertices(Channel::Color))
        .unwrap();
    app.finish_texture_exchange_for_test(&egui::Context::default());
    assert!(
        app.ui
            .status
            .starts_with("Texture applied to vertex paint."),
        "{}",
        app.ui.status
    );
    assert!(app.document.mesh().uv.textures.is_empty());
    assert_eq!(bits(app.document.mesh()), bits(&high));
    app.document.set_mesh_level(1).unwrap();
    assert_eq!(bits(app.document.mesh()), bits(&base));
    app.document.set_mesh_level(2).unwrap();
    assert_eq!(bits(app.document.mesh()), bits(&high));
    app.texture_command(TextureCommand::Capture(
        Channel::Color,
        32,
        Precision::Float32,
    ))
    .unwrap();
    app.finish_texture_exchange_for_test(&egui::Context::default());
    assert!(
        app.ui.status.starts_with("Texture capture complete."),
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.mesh().uv.textures.len(), 1);
    let image = app.document.mesh().uv.textures[0].clone();
    app.document.set_mesh_level(1).unwrap();
    assert_eq!(bits(app.document.mesh()), bits(&base));
    assert_eq!(app.document.mesh().uv.textures[0], image);
    app.document.set_mesh_level(2).unwrap();
    assert_eq!(bits(app.document.mesh()), bits(&high));
    let project = app.document.project();
    project.validate().unwrap();
    let mut restored = Document::default();
    restored
        .replace_project(
            serde_json::from_slice(&serde_json::to_vec(&project).unwrap()).unwrap(),
            "smooth-paint.clay",
        )
        .unwrap();
    assert_eq!(
        restored.geometry_snapshot(),
        app.document.geometry_snapshot()
    );
}

#[test]
fn unified_divide_hidden_face_policy_uses_effective_smoothing_amount() {
    let mut app = App::default();
    let mut mesh = cube();
    mesh.hidden_faces = vec![false; mesh.triangles.len()];
    mesh.hidden_faces[0] = true;
    app.document.replace_geometry(Geometry::new(mesh)).unwrap();
    app.ui.preferences.smooth_divide = true;
    app.ui.edges.smoothness = 1.;
    assert!(!app.ui.action_enabled(&Action::Subdivide, &app.document));
    app.ui.edges.smoothness = 0.;
    assert!(app.ui.action_enabled(&Action::Subdivide, &app.document));
    app.dispatch(Command::Subdivide, &egui::Context::default());
    finish(&mut app);
    assert_eq!(app.document.mesh_settings().levels(), 2);
    assert!(app.document.mesh_settings().smooth_levels.is_empty());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Vulkan; clicks Smooth and the shared Divide control, then inspects levels"]
fn unified_divide_controls_review() {
    use crate::preferences::{Dock, Tool};
    use egui::{Event, Pos2, Rect, Vec2};
    for size in [[1280, 900], [900, 700]] {
        let mut app = App::default();
        app.document
            .replace_geometry(Geometry::new(cube()))
            .unwrap();
        app.ui.wire = true;
        app.camera.yaw = 0.5;
        app.camera.pitch = 0.3;
        app.camera.zoom = 0.85;
        for panel in &mut app.ui.preferences.panels {
            panel.dock = if panel.tool == Tool::Mesh {
                Dock::Right
            } else {
                Dock::Hidden
            };
            panel.open = true;
        }
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        let mut capture = crate::viewport::UiCapture::new(size);
        app.viewport.initialize_renderer(&capture.state).unwrap();
        let frame = |app: &mut App, events: Vec<Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(size[0] as f32, size[1] as f32),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    for command in app.ui.toolbar(ctx, &app.document, &app.camera) {
                        app.dispatch(command, ctx);
                    }
                    for command in app
                        .ui
                        .brush_panel(ctx, &app.document, "QA", 1., &app.camera)
                    {
                        app.dispatch(command, ctx);
                    }
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            )
        };
        let point = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Text(text) = &shape.shape {
                        if text.galley.text() == label {
                            let p = text.pos + text.galley.size() * 0.5;
                            return shape.clip_rect.contains(p).then_some(p);
                        }
                    }
                    None
                })
                .max_by(|a, b| a.x.total_cmp(&b.x))
                .unwrap_or_else(|| panic!("Missing visible {label}"))
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut out = frame(&mut app, vec![]);
        capture.render(&ctx, out);
        for _ in 0..4 {
            out = frame(&mut app, vec![]);
            capture.render(&ctx, out);
        }
        out = frame(&mut app, vec![]);
        if size[0] < 960 {
            // Compact layouts intentionally hide sidebars until Panels reveals one.
            let pos = point(&out, "Panels");
            capture.render(&ctx, out);
            out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
            capture.render(&ctx, out);
            out = frame(&mut app, vec![button(pos, false)]);
            capture.render(&ctx, out);
            out = frame(&mut app, vec![]);
            let pos = point(&out, "Right sidebar");
            capture.render(&ctx, out);
            out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
            capture.render(&ctx, out);
            out = frame(&mut app, vec![button(pos, false)]);
            capture.render(&ctx, out);
            out = frame(&mut app, vec![]);
        }
        let pixels = capture.render(&ctx, out.clone());
        capture.save(
            std::env::temp_dir().join(format!("unified-divide-{}-initial.png", size[0])),
            &pixels,
        );
        assert_eq!(out.shapes.iter().filter(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.text()=="Divide")).count(),1);
        let before = app.document.geometry_snapshot();
        let count = app.document.history_counts();
        let pos = point(&out, "Smooth");
        capture.render(&ctx, out);
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        assert!(app.ui.preferences.smooth_divide);
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), count);
        let pixels = capture.render(&ctx, out.clone());
        capture.save(
            std::env::temp_dir().join(format!("unified-divide-{}-before.png", size[0])),
            &pixels,
        );
        let pos = point(&out, "Divide");
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        capture.render(&ctx, out);
        finish(&mut app);
        out = frame(&mut app, vec![]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![]);
        assert_eq!(app.document.mesh_settings().levels(), 2);
        assert_eq!(app.document.history_counts().0, count.0 + 1);
        let high = app.document.geometry_snapshot();
        let pixels = capture.render(&ctx, out.clone());
        capture.save(
            std::env::temp_dir().join(format!("unified-divide-{}-smooth.png", size[0])),
            &pixels,
        );
        let pos = point(&out, "Lower");
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![]);
        assert_eq!(bits(app.document.mesh()), bits(&before.mesh));
        let pixels = capture.render(&ctx, out.clone());
        capture.save(
            std::env::temp_dir().join(format!("unified-divide-{}-cage.png", size[0])),
            &pixels,
        );
        let pos = point(&out, "Higher");
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![]);
        assert_eq!(bits(app.document.mesh()), bits(&high.mesh));
        let pos = point(&out, "Smooth");
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        assert!(!app.ui.preferences.smooth_divide);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![]);
        let pos = point(&out, "Divide");
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        capture.render(&ctx, out);
        finish(&mut app);
        assert_eq!(app.document.mesh_settings().levels(), 3);
        assert!(app.document.mesh_settings().smooth_levels[1].is_none());
        assert_eq!(
            &app.document.mesh().vertices[..high.mesh.vertices.len()],
            high.mesh.vertices.as_slice()
        );
        out = frame(&mut app, vec![]);
        let pixels = capture.render(&ctx, out);
        capture.save(
            std::env::temp_dir().join(format!("unified-divide-{}-linear.png", size[0])),
            &pixels,
        );
    }
}
