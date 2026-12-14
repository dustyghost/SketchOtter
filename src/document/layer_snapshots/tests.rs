use super::*;
use crate::sculpt::Vec3;

fn layer(doc: &mut Document, name: &str, p: Vec3) {
    doc.edit_native_layers(LayerCommand::Create(name.into()))
        .unwrap();
    assert!(doc.apply_dab(
        &Brush::new(Kind::Inflate),
        Dab {
            center: p,
            normal: p,
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
            radius: 0.25,
            pressure: 1.,
            delta: Vec3::default(),
            invert: false,
        }
    ));
    doc.end_stroke();
}

fn capture(doc: &mut Document, name: &str) -> u64 {
    doc.edit_layer_snapshot(SnapshotCommand::Capture(None, name.into()))
        .unwrap();
    doc.layer_snapshots.last().unwrap().id
}

#[test]
fn layer_snapshots_roundtrip_preview_two_submodels_with_single_undo() {
    let mut doc = Document::default();
    layer(&mut doc, "Horns", Vec3(0., 0., 1.));
    let mut second = doc.geometry_snapshot();
    second.import_mesh(Mesh::starting_sphere(), "Tail").unwrap();
    let checked = crate::sculpt::ValidatedGeometry::new(second, &|| false).unwrap();
    doc.commit_validated_geometry(checked, "Import tail", None)
        .unwrap();
    layer(&mut doc, "Details", Vec3(0., 1., 0.));
    let full = doc.geometry_snapshot();
    let full_id = capture(&mut doc, "Both full");
    let before_duplicate = doc.project();
    let undo_before_duplicate = doc.history_counts();
    assert!(
        doc.duplicate_model(false)
            .unwrap_err()
            .contains("Bake Visible")
    );
    assert!(doc.project() == before_duplicate);
    assert_eq!(doc.history_counts(), undo_before_duplicate);
    assert_eq!(doc.native_layer_armed(), Some(0));
    doc.edit_native_layers(LayerCommand::Strength(0, 0.2))
        .unwrap();
    doc.select_submodel(0).unwrap();
    doc.edit_native_layers(LayerCommand::Visible(0, false))
        .unwrap();
    doc.select_submodel(1).unwrap();
    let alternate = doc.geometry_snapshot();
    let alternate_id = capture(&mut doc, "Soft tail");

    let directory = std::env::temp_dir().join(format!("layer-snapshots-{}", std::process::id()));
    std::fs::create_dir(&directory).unwrap();
    let file = directory.join("snapshots.clay");
    let saved_path = file.to_str().unwrap();
    let project = doc.project();
    assert_eq!(project.version, Project::LAYER_SNAPSHOT_VERSION);
    crate::persistence::save_project(saved_path, &project).unwrap();
    let opened = crate::persistence::load_project(saved_path).unwrap();
    assert_eq!(opened.layer_snapshots, project.layer_snapshots);
    doc.replace_project(opened, saved_path).unwrap();
    assert!(!doc.is_dirty());

    // A metadata-only rename uses ordinary dirty Save/Recovery state.
    doc.edit_layer_snapshot(SnapshotCommand::Rename(full_id, "Full detail".into()))
        .unwrap();
    assert!(doc.is_dirty());
    let mut recovery = crate::recovery::Recovery::new(directory.join("recovery")).unwrap();
    recovery.save(doc.project(), saved_path.into(), 2).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while recovery.needs_poll() {
        for completion in recovery.poll() {
            assert!(completion.result.is_ok() && completion.written);
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let entries = crate::recovery::entries(&directory.join("recovery")).unwrap();
    let (recovered, _) = crate::recovery::load(&entries[0]).unwrap();
    assert_eq!(recovered.layer_snapshots[0].name, "Full detail");
    assert!(recovered.mesh == alternate.mesh);
    drop(recovery);

    let history = doc.history_counts();
    doc.edit_native_layers(LayerCommand::Arm(Some(0))).unwrap();
    doc.edit_layer_snapshot(SnapshotCommand::Apply(full_id))
        .unwrap();
    assert!(doc.geometry_snapshot() == full);
    assert_eq!(doc.history_counts(), (history.0 + 1, 0));
    assert_eq!(doc.native_layer_armed(), Some(0));
    doc.undo();
    assert!(doc.geometry_snapshot() == alternate);
    assert_eq!(doc.layer_snapshots.len(), 2);
    assert_eq!(doc.layer_snapshots[0].name, "Full detail");
    doc.redo();
    assert!(doc.geometry_snapshot() == full);
    doc.edit_layer_snapshot(SnapshotCommand::Apply(alternate_id))
        .unwrap();
    let history = doc.history_counts();
    assert!(doc.geometry_snapshot() == alternate);
    doc.edit_layer_snapshot(SnapshotCommand::Apply(alternate_id))
        .unwrap();
    assert_eq!(
        doc.history_counts(),
        history,
        "unchanged recall must not add Undo"
    );
    doc.edit_layer_snapshot(SnapshotCommand::Delete(alternate_id))
        .unwrap();
    assert!(doc.geometry_snapshot() == alternate);
    assert_eq!(doc.history_counts(), history);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn layer_snapshots_skip_replaced_identity_and_preserve_new_layers() {
    let mut doc = Document::default();
    layer(&mut doc, "Original", Vec3(0., 0., 1.));
    doc.edit_native_layers(LayerCommand::Strength(0, 0.))
        .unwrap();
    let old = capture(&mut doc, "Old hidden look");
    let old_id = doc.native_layers().unwrap().layers[0].id;

    doc.edit_native_layers(LayerCommand::BakeVisible).unwrap();
    // Persist after the old layer has disappeared. A new layer can occupy
    // the same row, use the same name and share the same model ID.
    let saved = doc.project();
    doc.replace_project(saved, "layers.clay").unwrap();
    layer(&mut doc, "Original", Vec3(0., 0., 1.));
    assert_ne!(doc.native_layers().unwrap().layers[0].id, old_id);
    let before = doc.geometry_snapshot();
    let status = doc
        .edit_layer_snapshot(SnapshotCommand::Apply(old))
        .unwrap();
    assert!(status.contains("no remaining layers"));
    assert!(doc.geometry_snapshot() == before);
    assert_eq!(doc.native_layer_armed(), Some(0));

    // Undo an addition, then recreate it: history must not recycle the ID.
    let first_new = capture(&mut doc, "First replacement");
    let first_new_layer = doc.native_layers().unwrap().layers[0].id;
    doc.undo(); // undo stroke
    doc.undo(); // undo layer creation
    layer(&mut doc, "Original", Vec3(0., 0., 1.));
    assert_ne!(doc.native_layers().unwrap().layers[0].id, first_new_layer);
    assert!(
        doc.edit_layer_snapshot(SnapshotCommand::Apply(first_new))
            .unwrap()
            .contains("no remaining layers")
    );

    doc.edit_native_layers(LayerCommand::Visible(0, false))
        .unwrap();
    let hidden = capture(&mut doc, "Hidden");
    doc.edit_native_layers(LayerCommand::Visible(0, true))
        .unwrap();
    layer(&mut doc, "Added after capture", Vec3(0., 1., 0.));
    doc.edit_native_layers(LayerCommand::Strength(1, 0.37))
        .unwrap();
    doc.edit_native_layers(LayerCommand::Arm(Some(0))).unwrap();
    doc.edit_layer_snapshot(SnapshotCommand::Apply(hidden))
        .unwrap();
    assert_eq!(doc.native_layer_armed(), Some(0));
    assert_eq!(doc.recording_layer(), None);
    assert!(!doc.native_layers().unwrap().layers[0].visible);
    assert_eq!(doc.native_layers().unwrap().layers[1].strength, 0.37);
    assert!(doc.native_layers().unwrap().layers[1].visible);
}

#[test]
fn layer_snapshots_accept_legacy_v7_and_v8_then_upgrade_safely() {
    let mut doc = Document::default();
    assert_eq!(doc.project().version, 7);
    layer(&mut doc, "Legacy", Vec3(0., 0., 1.));
    let mut legacy = doc.project();
    legacy.version = 8;
    legacy.mesh_settings.sculpt_layers.as_mut().unwrap().layers[0].id = 0;
    let expected_mesh = legacy.mesh.clone();
    let encoded = serde_json::to_vec(&legacy).unwrap();
    assert!(!String::from_utf8_lossy(&encoded).contains("layer_snapshots"));
    doc.replace_project(serde_json::from_slice(&encoded).unwrap(), "legacy.clay")
        .unwrap();
    assert!(!doc.is_dirty());
    assert!(doc.mesh() == &expected_mesh);
    assert!(doc.layer_snapshots.is_empty());
    capture(&mut doc, "Upgraded");
    let mut malformed = doc.project();
    malformed.layer_snapshots[0].states[0].strength = -1.;
    assert!(doc.replace_project(malformed, "malformed.clay").is_err());
    assert_eq!(doc.layer_snapshots[0].name, "Upgraded");
    assert_eq!(doc.project().version, 9);
}

#[test]
fn layer_snapshots_preserve_base_strokes_and_recall_only_their_scope() {
    let mut doc = Document::default();
    layer(&mut doc, "Pose", Vec3(0., 0., 1.));
    let first = doc.active_model_id();
    let full = doc.mesh().vertices.clone();
    doc.edit_layer_snapshot(SnapshotCommand::Capture(Some(first), "Pose".into()))
        .unwrap();
    let posed = doc.layer_snapshots(Some(first)).next().unwrap().id;

    let mut scene = doc.geometry_snapshot();
    scene
        .import_mesh(Mesh::starting_sphere(), "Second")
        .unwrap();
    doc.commit_validated_geometry(
        crate::sculpt::ValidatedGeometry::new(scene, &|| false).unwrap(),
        "Add second submodel",
        None,
    )
    .unwrap();
    layer(&mut doc, "Second pose", Vec3(0., 0., 1.));
    let project_pose = capture(&mut doc, "Pose");
    doc.edit_native_layers(LayerCommand::Strength(0, 0.4))
        .unwrap();
    assert!(
        doc.edit_layer_snapshot(SnapshotCommand::Apply(posed))
            .is_err()
    );

    doc.select_submodel(0).unwrap();
    doc.edit_native_layers(LayerCommand::Arm(None)).unwrap();
    doc.edit_native_layers(LayerCommand::Strength(0, 0.))
        .unwrap();
    doc.edit_layer_snapshot(SnapshotCommand::Capture(Some(first), "Rest".into()))
        .unwrap();
    let rest = doc.layer_snapshots(Some(first)).last().unwrap().id;
    let before_detail = doc.mesh().vertices.clone();
    let dab = Dab {
        center: Vec3(0., 0., 1.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 0.25,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    let layer_before = doc.native_layers().unwrap().layers[0].clone();
    assert!(doc.apply_dab(&Brush::new(Kind::Inflate), dab));
    assert_eq!(doc.project().mesh.vertices, before_detail);
    doc.end_stroke();
    let detailed = doc.mesh().vertices.clone();
    assert_ne!(detailed, before_detail);
    assert_eq!(doc.native_layers().unwrap().layers[0], layer_before);
    assert_eq!(doc.undo_label(), Some("Base sculpt stroke"));
    doc.undo();
    assert_eq!(doc.mesh().vertices, before_detail);
    doc.redo();
    assert_eq!(doc.mesh().vertices, detailed);

    let saved = crate::persistence::json_bytes(&doc.project()).unwrap();
    let saved: Project = serde_json::from_slice(&saved).unwrap();
    assert_eq!(saved.version, Project::INDEPENDENT_SNAPSHOT_VERSION);
    doc.replace_project(saved, "scoped-presets.clay").unwrap();
    doc.edit_layer_snapshot(SnapshotCommand::Apply(posed))
        .unwrap();
    for (((&actual, &bare), &detail), &base) in doc
        .mesh()
        .vertices
        .iter()
        .zip(&full)
        .zip(&detailed)
        .zip(&before_detail)
    {
        assert!((actual - bare - (detail - base)).len() < 1e-6);
    }
    let strength = |doc: &Document, model| {
        doc.model(model)
            .unwrap()
            .settings
            .sculpt_layers
            .as_ref()
            .unwrap()
            .layers[0]
            .strength
    };
    assert_eq!(strength(&doc, 1), 0.4);
    doc.edit_layer_snapshot(SnapshotCommand::Apply(project_pose))
        .unwrap();
    assert_eq!(strength(&doc, 1), 1.);
    doc.edit_native_layers(LayerCommand::Strength(0, 0.25))
        .unwrap();
    assert_eq!(strength(&doc, 0), 0.25);
    doc.edit_layer_snapshot(SnapshotCommand::Apply(rest))
        .unwrap();
    assert_eq!(doc.mesh().vertices, detailed);
    assert_eq!(strength(&doc, 1), 1.);

    doc.edit_shape_snapshots(crate::document::ShapeCommand::Capture(
        "Rest with detail".into(),
    ))
    .unwrap();
    let target = doc.shape_snapshots().next().unwrap();
    assert_eq!(&*target.positions, &detailed);
    let target_id = target.id;
    let mut opposite = Brush::new(Kind::Inflate);
    opposite.strength = 0.4;
    assert!(doc.apply_dab(
        &opposite,
        Dab {
            invert: true,
            ..dab
        }
    ));
    doc.end_stroke();
    let error = |doc: &Document| {
        doc.mesh()
            .vertices
            .iter()
            .zip(&detailed)
            .map(|(&point, &target)| (point - target).len())
            .sum::<f32>()
    };
    let before_restore = error(&doc);
    doc.edit_shape_snapshots(crate::document::ShapeCommand::SelectTarget(target_id))
        .unwrap();
    assert!(doc.apply_dab(&Brush::new(Kind::RestoreShape), dab));
    doc.end_stroke();
    assert!(error(&doc) < before_restore);
    assert_eq!(doc.native_layers().unwrap().layers[0], layer_before);
    assert!(doc.recording_layer().is_none());
}
