use super::*;
use crate::sculpt::{Primitive, PrimitiveKind, Vec3};

fn projected_dab() -> Dab {
    Dab {
        center: Vec3(0., 0., 1.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 0.27,
        pressure: 0.6,
        delta: Vec3::default(),
        invert: false,
    }
}

fn capture(doc: &mut Document, name: &str) -> u64 {
    doc.edit_shape_snapshots(ShapeCommand::Capture(name.into()))
        .unwrap();
    doc.shape_snapshots().last().unwrap().id
}

#[test]
fn restore_shape_snapshots_build_toward_the_target_on_only_the_armed_layer() {
    let mut doc = Document::default();
    doc.edit_native_layers(LayerCommand::Create("Source".into()))
        .unwrap();
    let dab = projected_dab();
    let sculpt = Brush::new(Kind::Inflate);
    for _ in 0..4 {
        assert!(doc.apply_dab(&sculpt, dab));
    }
    doc.end_stroke();
    let frozen = doc.mesh().vertices.clone();
    let target = capture(&mut doc, "Original detail");
    assert_eq!(doc.project().version, Project::VERSION);
    doc.edit_native_layers(LayerCommand::Visible(0, false))
        .unwrap();
    doc.edit_native_layers(LayerCommand::Create("Restore paint".into()))
        .unwrap();

    let before = doc.geometry_snapshot();
    let unchanged_source = doc.native_layers().unwrap().layers[0].clone();
    let history = doc.history_counts().0;
    doc.edit_shape_snapshots(ShapeCommand::SelectTarget(target))
        .unwrap();
    let brush = Brush::new(Kind::RestoreShape);
    let near = before
        .mesh
        .vertices
        .iter()
        .position(|&p| p == Vec3(0., 0., 1.))
        .unwrap_or_else(|| {
            before
                .mesh
                .vertices
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.2.total_cmp(&b.2))
                .unwrap()
                .0
        });
    let far = before
        .mesh
        .vertices
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.2.total_cmp(&b.2))
        .unwrap()
        .0;
    let mut error = (doc.mesh().vertices[near] - frozen[near]).len();
    assert!(error > 0.);
    for _ in 0..5 {
        assert!(doc.apply_dab(&brush, dab));
        let new_error = (doc.mesh().vertices[near] - frozen[near]).len();
        assert!(new_error > 0. && new_error < error);
        assert_eq!(doc.mesh().vertices[far], before.mesh.vertices[far]);
        error = new_error;
    }
    assert_eq!(
        doc.project().mesh.vertices,
        before.mesh.vertices,
        "recovery sees only the completed layer"
    );
    doc.end_stroke();
    assert_eq!(doc.history_counts().0, history + 1);
    assert_eq!(doc.native_layers().unwrap().layers[0], unchanged_source);
    assert!(!doc.native_layers().unwrap().layers[1].offsets.is_empty());
    assert_eq!(doc.mesh().triangles, before.mesh.triangles);
    assert_eq!(doc.mesh().quads, before.mesh.quads);
    doc.undo();
    assert!(doc.geometry_snapshot() == before);
    assert_eq!(doc.shape_snapshots().count(), 1);
}

#[test]
fn restore_shape_snapshots_masks_hide_faces_and_pressure_bound_the_dab() {
    let mut p = Primitive::for_kind(PrimitiveKind::Plane);
    p.divisions = [8, 8, 1];
    let mut mesh = p.mesh().unwrap();
    let original = mesh.vertices.clone();
    let normal = mesh.normals()[0];
    let tangent = (original[1] - original[0]).norm();
    let mut dab = Dab {
        center: Vec3::default(),
        normal,
        right: tangent,
        up: normal.cross(tangent),
        radius: 5.,
        pressure: 1.,
        delta: Vec3::default(),
        invert: true,
    };
    let mut brush = Brush::new(Kind::RestoreShape);
    brush.strength = 8.; // Synthetic input: the core still clamps oversize influence.
    mesh.mask[0] = 1.;
    mesh.hidden_faces = vec![false; mesh.triangles.len()];
    mesh.hidden_faces[0] = true;
    let hidden = mesh.triangles[0];
    let visible = mesh.sculptable_vertices();
    let target: Vec<_> = original.iter().map(|&p| p + normal * 0.05).collect();
    dab.pressure = 0.;
    assert!(!mesh.restore_shape_dabs(&target, &brush, &[dab], &[]).0);
    dab.pressure = 1.;
    assert!(mesh.restore_shape_dabs(&target, &brush, &[dab], &[]).0);
    assert_eq!(mesh.vertices[0], original[0]);
    for i in hidden {
        assert_eq!(mesh.vertices[i], original[i]);
    }
    assert!(
        mesh.vertices
            .iter()
            .enumerate()
            .any(|(i, &p)| visible[i] && i != 0 && p == target[i])
    );
    for (i, &point) in mesh.vertices.iter().enumerate() {
        assert!((point - original[i]).dot(normal) <= 0.050_001);
    }
}

#[test]
fn restore_shape_snapshots_roundtrip_remain_scoped_and_reject_replacement() {
    let mut doc = Document::default();
    doc.edit_native_layers(LayerCommand::Create("First model".into()))
        .unwrap();
    let first = capture(&mut doc, "Pose");
    let mut scene = doc.geometry_snapshot();
    scene
        .import_mesh(Mesh::starting_sphere(), "Second")
        .unwrap();
    let scene = crate::sculpt::ValidatedGeometry::new(scene, &|| false).unwrap();
    doc.commit_validated_geometry(scene, "Test submodel", None)
        .unwrap();
    doc.edit_native_layers(LayerCommand::Create("Second model".into()))
        .unwrap();
    let second = capture(&mut doc, "Pose"); // Names are scoped by submodel.
    assert_ne!(first, second);
    assert!(
        doc.edit_shape_snapshots(ShapeCommand::SelectTarget(first))
            .is_err()
    );
    doc.edit_shape_snapshots(ShapeCommand::Rename(second, "Second pose".into()))
        .unwrap();
    let project = doc.project();
    let mut too_old = project.clone();
    too_old.version = Project::LAYER_SNAPSHOT_VERSION;
    assert!(too_old.validate().unwrap_err().contains("format 10"));
    let directory =
        std::env::temp_dir().join(format!("shape-snapshot-test-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("sculpt.clay");
    let path = path.to_str().unwrap();
    crate::persistence::save_project(path, &project).unwrap();
    let saved = crate::persistence::load_project(path).unwrap();
    assert!(saved == project);
    doc.replace_project(saved, path).unwrap();
    assert!(doc.shape_target().is_none() && doc.native_layer_armed().is_none());
    assert_eq!(doc.shape_snapshots().next().unwrap().name, "Second pose");
    doc.select_submodel(0).unwrap();
    assert_eq!(doc.shape_snapshots().next().unwrap().id, first);
    doc.edit_shape_snapshots(ShapeCommand::SelectTarget(first))
        .unwrap();
    assert!(
        doc.restore_shape_readiness().is_err(),
        "opening never arms recording"
    );
    doc.edit_native_layers(LayerCommand::Arm(Some(0))).unwrap();
    let mut wrong = doc.geometry.clone();
    wrong.mesh.triangles.swap(0, 1);
    let valid = std::mem::replace(&mut doc.geometry, wrong);
    assert!(!doc.apply_dab(&Brush::new(Kind::RestoreShape), projected_dab()));
    assert!(!doc.edit_in_progress());
    doc.geometry = valid;
    doc.edit_native_layers(LayerCommand::BakeVisible).unwrap();
    doc.edit_native_layers(LayerCommand::Create("Fresh stack".into()))
        .unwrap();
    assert!(
        doc.edit_shape_snapshots(ShapeCommand::SelectTarget(first))
            .is_err()
    );
    assert!(!doc.apply_dab(&Brush::new(Kind::RestoreShape), projected_dab()));
    doc.edit_shape_snapshots(ShapeCommand::Delete(first))
        .unwrap();
    assert_eq!(doc.shape_snapshots().count(), 0);
    doc.select_submodel(1).unwrap();
    assert_eq!(doc.shape_snapshots().next().unwrap().id, second);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn restore_shape_snapshots_cleanup_reopened_missing_model_without_pruning_undo() {
    let mut doc = Document::default();
    doc.edit_native_layers(LayerCommand::Create("Original".into()))
        .unwrap();
    let orphan = capture(&mut doc, "Stored sculpt");
    let vertices = doc.shape_snapshots().next().unwrap().positions.len();
    let mut geometry = doc.geometry_snapshot();
    geometry
        .import_mesh(Mesh::starting_sphere(), "Keep this model")
        .unwrap();
    let checked = crate::sculpt::ValidatedGeometry::new(geometry, &|| false).unwrap();
    doc.commit_validated_geometry(checked, "Add test model", None)
        .unwrap();
    doc.select_submodel(0).unwrap();
    assert!(doc.delete_submodel());
    assert_eq!(doc.orphaned_shapes().next().unwrap().id, orphan);
    doc.undo();
    assert!(doc.orphaned_shapes().next().is_none());
    assert!(
        doc.edit_shape_snapshots(ShapeCommand::DeleteOrphan(orphan))
            .is_err()
    );
    assert_eq!(doc.shape_snapshots().next().unwrap().id, orphan);
    doc.redo();
    let stored = serde_json::to_vec(&doc.project()).unwrap();
    doc.replace_project(serde_json::from_slice(&stored).unwrap(), "orphan.clay")
        .unwrap();
    assert_eq!(
        doc.orphaned_shapes().next().unwrap().positions.len(),
        vertices
    );
    doc.edit_shape_snapshots(ShapeCommand::DeleteOrphan(orphan))
        .unwrap();
    assert!(doc.is_dirty());
    assert!(doc.orphaned_shapes().next().is_none());
    assert!(
        doc.project().shape_snapshots.is_empty(),
        "explicit cleanup releases the entire saved payload"
    );
}

#[test]
fn restore_shape_snapshots_brush_settings_are_session_only_and_not_presets() {
    let mut doc = Document::default();
    assert!(
        !doc.brushes()
            .iter()
            .any(|brush| brush.kind == Kind::RestoreShape)
    );
    doc.edit_native_layers(LayerCommand::Create("Layer".into()))
        .unwrap();
    capture(&mut doc, "A");
    doc.mark_saved("shape.clay");
    let index = doc
        .brushes()
        .iter()
        .position(|brush| brush.kind == Kind::RestoreShape)
        .unwrap();
    let mut brush = doc.brushes()[index].clone();
    brush.radius = 127.;
    brush.strength = 0.73;
    doc.update_brush(index, brush.clone()).unwrap();
    assert_eq!(doc.brushes()[index].radius, 127.);
    assert_eq!(doc.brushes()[index].strength, 0.73);
    assert!(
        !doc.is_dirty(),
        "temporary tool settings are not saved project edits"
    );
    assert!(doc.duplicate_brush(index).is_err());
    assert!(crate::persistence::save_brush("should-not-exist.brush", &brush).is_err());
    let bytes = serde_json::to_vec(&doc.project()).unwrap();
    doc.replace_project(serde_json::from_slice(&bytes).unwrap(), "shape.clay")
        .unwrap();
    let restored = doc
        .brushes()
        .iter()
        .find(|brush| brush.kind == Kind::RestoreShape)
        .unwrap();
    assert_eq!(restored.radius, Brush::new(Kind::RestoreShape).radius);
    assert_eq!(restored.strength, Brush::new(Kind::RestoreShape).strength);
}

#[test]
fn restore_shape_snapshots_fresh_capture_empty_stack_and_noop_are_precise() {
    let mut doc = Document::default();
    let source = capture(&mut doc, "Fresh shape");
    assert_eq!(doc.shape_target(), Some(source));
    assert!(doc.active_model_id() != 0);
    assert!(doc.native_layers().unwrap().layers().is_empty());
    assert!(
        doc.restore_shape_readiness()
            .unwrap_err()
            .contains("No Sculpt Layer")
    );
    assert!(!doc.apply_dab(&Brush::new(Kind::Inflate), projected_dab()));
    doc.end_stroke();
    doc.edit_native_layers(LayerCommand::Create("Restore".into()))
        .unwrap();
    let history = doc.history_counts();
    assert!(!doc.apply_dab(&Brush::new(Kind::RestoreShape), projected_dab()));
    assert!(doc.restore_shape_noop);
    doc.end_stroke();
    assert_eq!(doc.history_counts(), history);
    doc.geometry.mesh.mask.fill(1.);
    assert!(!doc.apply_dab(&Brush::new(Kind::RestoreShape), projected_dab()));
    assert!(
        !doc.restore_shape_noop,
        "Masked vertices are not already-matching feedback"
    );
    doc.end_stroke();
    doc.geometry.mesh.mask.fill(0.);
    let mut miss = projected_dab();
    miss.center = Vec3(100., 100., 100.);
    assert!(!doc.apply_dab(&Brush::new(Kind::RestoreShape), miss));
    assert!(
        !doc.restore_shape_noop,
        "A missed footprint is not already-matching feedback"
    );
    doc.end_stroke();
    doc.edit_native_layers(LayerCommand::Visible(0, false))
        .unwrap();
    assert!(
        doc.restore_shape_readiness()
            .unwrap_err()
            .contains("hidden")
    );
    assert_eq!(doc.native_layer_armed(), Some(0));
    doc.edit_native_layers(LayerCommand::Visible(0, true))
        .unwrap();
    doc.edit_native_layers(LayerCommand::Strength(0, 0.))
        .unwrap();
    assert!(
        doc.restore_shape_readiness()
            .unwrap_err()
            .contains("zero strength")
    );
    doc.edit_native_layers(LayerCommand::Arm(None)).unwrap();
    assert!(
        doc.restore_shape_readiness()
            .unwrap_err()
            .contains("Recording is off")
    );
}

#[test]
fn restore_shape_snapshots_delete_first_final_rearm_undo_and_reopen() {
    let mut doc = Document::default();
    let base = doc.mesh().vertices.clone();
    doc.edit_native_layers(LayerCommand::Create("First".into()))
        .unwrap();
    assert!(doc.apply_dab(&Brush::new(Kind::Inflate), projected_dab()));
    doc.end_stroke();
    let source = capture(&mut doc, "Detail");
    let anchor = doc.native_layers().unwrap().lineage();
    doc.edit_layer_snapshot(SnapshotCommand::Capture("Original sliders".into()))
        .unwrap();
    let preset = doc.layer_snapshots()[0].id;
    doc.edit_native_layers(LayerCommand::Create("Second".into()))
        .unwrap();
    let second_id = doc.native_layers().unwrap().layers[1].id;
    doc.edit_native_layers(LayerCommand::Delete(0)).unwrap();
    assert_eq!(doc.native_layer_armed(), Some(0));
    assert_eq!(doc.native_layers().unwrap().layers[0].id, second_id);
    assert_eq!(doc.mesh().vertices, base);
    assert!(doc.shape_snapshot_compatible(doc.shape_snapshots().next().unwrap()));
    doc.edit_native_layers(LayerCommand::Delete(0)).unwrap();
    assert_eq!(doc.native_layer_armed(), None);
    assert_eq!(doc.native_layers().unwrap().lineage(), anchor);
    assert!(doc.native_layers().unwrap().layers().is_empty());
    assert_eq!(doc.undo_label(), Some("Delete sculpt layer"));
    let empty = doc.project();
    assert_eq!(empty.version, 11);
    doc.undo();
    assert_eq!(doc.native_layers().unwrap().layers.len(), 1);
    doc.redo();
    assert!(doc.project() == empty);
    // Exercise the actual JSON filesystem adapter, including an empty stack.
    let path = std::env::temp_dir().join(format!("restore-delete-{}.clay", std::process::id()));
    let path = path.to_str().unwrap();
    crate::persistence::save_project(path, &empty).unwrap();
    doc.replace_project(crate::persistence::load_project(path).unwrap(), path)
        .unwrap();
    doc.edit_shape_snapshots(ShapeCommand::SelectTarget(source))
        .unwrap();
    doc.edit_native_layers(LayerCommand::Create("First".into()))
        .unwrap();
    assert_ne!(doc.native_layers().unwrap().layers[0].id, anchor);
    doc.edit_native_layers(LayerCommand::Strength(0, 0.4))
        .unwrap();
    doc.edit_layer_snapshot(SnapshotCommand::Apply(preset))
        .unwrap();
    assert_eq!(
        doc.native_layers().unwrap().layers[0].strength(),
        0.4,
        "Presets must not bind a replacement with the same name"
    );
    let before = doc.mesh().vertices.clone();
    assert!(doc.apply_dab(&Brush::new(Kind::RestoreShape), projected_dab()));
    doc.end_stroke();
    let painted = doc.project();
    doc.undo();
    assert_eq!(doc.mesh().vertices, before);
    doc.redo();
    assert!(doc.project() == painted);
    crate::persistence::save_project(path, &painted).unwrap();
    doc.replace_project(crate::persistence::load_project(path).unwrap(), path)
        .unwrap();
    assert!(doc.project() == painted);
    assert!(doc.native_layer_armed().is_none());
    assert!(doc.shape_snapshot_compatible(doc.shape_snapshots().next().unwrap()));
    std::fs::remove_file(path).unwrap();
    doc.edit_native_layers(LayerCommand::BakeVisible).unwrap();
    doc.edit_native_layers(LayerCommand::Create("Replacement".into()))
        .unwrap();
    assert!(!doc.shape_snapshot_compatible(doc.shape_snapshots().next().unwrap()));
}

#[test]
fn restore_shape_snapshots_v10_json_remains_readable_and_migrates_on_delete() {
    let mut doc = Document::default();
    doc.edit_native_layers(LayerCommand::Create("Legacy".into()))
        .unwrap();
    let target = capture(&mut doc, "Legacy shape");
    let mut json = serde_json::to_value(doc.project()).unwrap();
    json["version"] = 10.into();
    assert!(
        json["mesh_settings"]["sculpt_layers"]
            .get("lineage")
            .is_none()
    );
    let legacy: Project = serde_json::from_value(json).unwrap();
    legacy.validate().unwrap();
    doc.replace_project(legacy, "v10.clay").unwrap();
    doc.edit_shape_snapshots(ShapeCommand::SelectTarget(target))
        .unwrap();
    doc.edit_native_layers(LayerCommand::Delete(0)).unwrap();
    let upgraded = doc.project();
    assert_eq!(upgraded.version, 11);
    let json = serde_json::to_value(&upgraded).unwrap();
    assert!(
        json["mesh_settings"]["sculpt_layers"]["lineage"]
            .as_u64()
            .unwrap()
            > 0
    );
    let mut wrong_version = upgraded.clone();
    wrong_version.version = 10;
    assert!(wrong_version.validate().unwrap_err().contains("format 11"));
    doc.replace_project(serde_json::from_value(json).unwrap(), "v11.clay")
        .unwrap();
    doc.edit_native_layers(LayerCommand::Create("New".into()))
        .unwrap();
    doc.edit_shape_snapshots(ShapeCommand::SelectTarget(target))
        .unwrap();
    assert!(doc.restore_shape_readiness().is_ok());
}

#[test]
fn restore_shape_snapshots_empty_stack_with_only_presets_saves_as_v11() {
    let mut doc = Document::default();
    doc.edit_native_layers(LayerCommand::Create("Only".into()))
        .unwrap();
    doc.edit_layer_snapshot(SnapshotCommand::Capture("Sliders".into()))
        .unwrap();
    doc.edit_native_layers(LayerCommand::Delete(0)).unwrap();
    assert!(doc.shape_snapshots().next().is_none());
    let saved = doc.project();
    assert_eq!(saved.version, 11);
    saved.validate().unwrap();
    doc.replace_project(
        serde_json::from_slice(&crate::persistence::json_bytes(&saved).unwrap()).unwrap(),
        "empty.clay",
    )
    .unwrap();
    assert!(doc.native_layers().unwrap().layers().is_empty());
    assert!(doc.set_dynamic_mesh(true).is_err());
    assert!(
        doc.replace_geometry_named(Geometry::new(Mesh::starting_sphere()), "Base edit")
            .is_err()
    );
    doc.edit_native_layers(LayerCommand::BakeVisible).unwrap();
    doc.set_dynamic_mesh(true).unwrap();
    doc.undo();
    doc.undo();
    assert!(doc.native_layers().unwrap().layers().is_empty());
}
