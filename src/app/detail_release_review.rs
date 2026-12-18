use super::*;
#[cfg(target_os = "linux")]
#[test]
#[ignore = "manual saved-model shading comparison; requires CLAY_DETAIL_BUNDLE and Vulkan"]
fn detail_release_saved_model_review() {
    let root = std::path::PathBuf::from(
        std::env::var("CLAY_DETAIL_BUNDLE").expect("diagnostic bundle copy"),
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let camera = &manifest["current_settings"]["view_input"]["camera"];
    for (mode, label) in [(3, "legacy"), (0, "fixed")] {
        crate::sculpt::DETAIL_REVIEW_MODE.set(mode);
        let mut app = App::default();
        let project =
            crate::persistence::load_project(root.join("stage-001.clay").to_str().unwrap())
                .unwrap();

        app.document
            .replace_project(project, "diagnostic-copy.clay")
            .unwrap();
        let before = app.document.geometry_snapshot();
        app.camera.yaw = camera["yaw"].as_f64().unwrap() as f32;
        app.camera.pitch = camera["pitch"].as_f64().unwrap() as f32;
        app.camera.roll = camera["roll"].as_f64().unwrap() as f32;
        app.camera.zoom = camera["zoom"].as_f64().unwrap() as f32;
        let size = [1000, 900];
        let mut capture = crate::viewport::UiCapture::new(size);
        app.viewport.initialize_renderer(&capture.state).unwrap();
        let ctx = egui::Context::default();
        for frame in 0..2 {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(size[0] as f32, size[1] as f32),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
            let pixels = capture.render(&ctx, out);
            if frame == 1 {
                capture.save(
                    root.parent().unwrap().join(format!("detail-{label}.png")),
                    &pixels,
                );
            }
        }
        assert_eq!(app.document.geometry_snapshot(), before);
        app.viewport.destroy_renderer();
    }
    crate::sculpt::DETAIL_REVIEW_MODE.set(0);
}

#[test]
fn detail_release_contract_migrates_only_known_smooth_levels_and_preserves_history() {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind};
    let mut p = Primitive::for_kind(PrimitiveKind::Cube);
    p.divisions = [1; 3];
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(p.mesh().unwrap()))
        .unwrap();
    let original = doc.geometry_snapshot();
    let mut rounded = original.clone();
    rounded.divide(1.).unwrap();
    rounded.divide(0.).unwrap();
    doc.replace_geometry(rounded.clone()).unwrap();
    doc.undo();
    assert_eq!(doc.geometry_snapshot(), original);
    doc.redo();
    assert_eq!(doc.geometry_snapshot(), rounded);
    let expected = doc.project();
    let mut old = expected.clone();
    old.mesh.shading_seams = None;
    for mesh in &mut old.mesh_settings.lower {
        mesh.shading_seams = None;
    }
    let legacy_source = old.clone();
    let mut loaded = Document::default();
    loaded.replace_project(old, "legacy-smooth.clay").unwrap();
    assert_eq!(loaded.geometry_snapshot(), rounded);
    assert_eq!(legacy_source.mesh.vertices, loaded.mesh().vertices);
    assert!(!loaded.mesh_settings().lower[0].has_smooth_shading());
    assert!(loaded.mesh_settings().lower[1].has_smooth_shading());
    let serialized = serde_json::to_vec(&loaded.project()).unwrap();
    let decoded = serde_json::from_slice(&serialized).unwrap();
    loaded.replace_project(decoded, "roundtrip.clay").unwrap();
    assert_eq!(loaded.geometry_snapshot(), rounded);
    let path = std::env::temp_dir().join(format!("detail-release-{}.clay", std::process::id()));
    crate::persistence::save_project(path.to_str().unwrap(), &legacy_source).unwrap();
    let from_disk = crate::persistence::load_project(path.to_str().unwrap()).unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(from_disk.mesh.has_smooth_shading());
    assert_eq!(from_disk.mesh.vertices, legacy_source.mesh.vertices);
}
