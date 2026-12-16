//! Native per-model sculpt layers. The ordinary sculpt stroke changes the
//! live mesh; only a completed, validated stroke reaches history and recovery.
use super::*;
use crate::sculpt::sculpt_layers::{
    MAX_SCULPT_LAYERS, SculptLayer, SculptLayerStack, topology_key,
};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) enum LayerCommand {
    Create(String),
    Arm(Option<usize>),
    Delete(usize),
    ShowSubmodel,
    Visible(usize, bool),
    Strength(usize, f32),
    PreviewStrength(usize, f32),
    FinishStrength(usize, f32),
    BakeVisible,
}

pub(super) struct StrengthDraft {
    pub(super) before: Geometry,
    model: u64,
    row: usize,
}

impl Document {
    pub(crate) fn native_layers(&self) -> Option<&SculptLayerStack> {
        self.mesh_settings().sculpt_layers.as_ref()
    }

    pub(crate) fn has_native_layers(&self) -> bool {
        (0..self.model_count()).any(|i| {
            self.model(i)
                .is_some_and(|model| model.settings.sculpt_layers.is_some())
        })
    }

    pub(crate) fn native_layer_armed(&self) -> Option<usize> {
        self.layer_record_target
            .filter(|(model, _)| *model == self.active_model_id())
            .map(|(_, row)| row)
    }

    /// A hidden or zero-strength selection pauses recording.
    pub(crate) fn recording_layer(&self) -> Option<usize> {
        self.native_layer_armed().filter(|&row| {
            self.native_layers()
                .and_then(|stack| stack.layers.get(row))
                .is_some_and(|layer| layer.visible && layer.strength >= 0.001)
        })
    }

    pub(crate) fn edit_native_layers(&mut self, cmd: LayerCommand) -> Result<(), String> {
        match &cmd {
            LayerCommand::PreviewStrength(row, strength) => {
                return self.preview_native_strength(*row, *strength);
            }
            LayerCommand::FinishStrength(row, strength) => {
                self.cancel_native_layer_strength();
                return self.edit_native_layers(LayerCommand::Strength(*row, *strength));
            }
            _ => {}
        }
        if self.edit_in_progress() {
            return Err("Finish the current edit before changing Sculpt Layers".into());
        }
        self.restore_shape_noop = false;
        if let LayerCommand::Arm(row) = cmd {
            if let Some(row) = row {
                let layer = self
                    .native_layers()
                    .and_then(|stack| stack.layers.get(row))
                    .ok_or("Layer no longer exists")?;
                if !layer.visible || layer.strength < 0.001 {
                    return Err("Show this layer and raise its strength before recording".into());
                }
            }
            self.layer_record_target = row.map(|row| (self.active_model_id(), row));
            return Ok(());
        }
        let creating = matches!(&cmd, LayerCommand::Create(_));
        let deleting = if let LayerCommand::Delete(row) = &cmd {
            Some(*row)
        } else {
            None
        };
        let mut next = self.geometry_snapshot();
        let label = match cmd {
            LayerCommand::Create(name) => {
                SculptLayerStack::require_fixed(&next.settings, &next.mesh)?;
                let stack = next
                    .settings
                    .sculpt_layers
                    .get_or_insert_with(|| SculptLayerStack {
                        lineage: 0,
                        base: next.mesh.vertices.clone().into(),
                        topology: topology_key(&next.mesh),
                        layers: Vec::new(),
                        active: None,
                    });
                if stack.layers.len() >= MAX_SCULPT_LAYERS {
                    return Err("Keep up to 16 sculpt layers per model".into());
                }
                stack.layers.push(SculptLayer {
                    id: self.next_layer_identity()?,
                    name: name.trim().into(),
                    visible: true,
                    strength: 1.,
                    offsets: Arc::default(),
                });
                stack.active = Some(stack.layers.len() - 1);
                "Add sculpt layer"
            }
            LayerCommand::Visible(row, visible) => {
                let stack = next
                    .settings
                    .sculpt_layers
                    .as_mut()
                    .ok_or("No sculpt layers")?;
                stack
                    .layers
                    .get_mut(row)
                    .ok_or("Layer no longer exists")?
                    .visible = visible;
                stack.compose(&mut next.mesh.vertices);
                "Set sculpt layer visibility"
            }
            LayerCommand::Strength(row, strength) => {
                if !strength.is_finite() || !(0. ..=1.).contains(&strength) {
                    return Err("Sculpt layer strength must be between 0 and 100%".into());
                }
                let stack = next
                    .settings
                    .sculpt_layers
                    .as_mut()
                    .ok_or("No sculpt layers")?;
                stack
                    .layers
                    .get_mut(row)
                    .ok_or("Layer no longer exists")?
                    .strength = strength;
                stack.compose(&mut next.mesh.vertices);
                "Set sculpt layer strength"
            }
            LayerCommand::ShowSubmodel => {
                next.scene.active_metadata.visible = true;
                "Show restore submodel"
            }
            LayerCommand::Delete(row) => {
                let stack = next
                    .settings
                    .sculpt_layers
                    .as_mut()
                    .ok_or("No sculpt layers")?;
                if row >= stack.layers.len() {
                    return Err("Layer no longer exists".into());
                }
                stack.lineage = stack.lineage();
                stack.layers.remove(row);
                stack.active = None;
                stack.compose(&mut next.mesh.vertices);
                "Delete sculpt layer"
            }
            LayerCommand::BakeVisible => {
                if next.settings.sculpt_layers.take().is_none() {
                    return Ok(());
                }
                "Bake visible sculpt layers"
            }
            LayerCommand::Arm(_)
            | LayerCommand::PreviewStrength(..)
            | LayerCommand::FinishStrength(..) => unreachable!(),
        };
        let arm = if creating {
            next.settings
                .sculpt_layers
                .as_ref()
                .and_then(|stack| stack.active)
        } else {
            self.native_layer_armed().and_then(|armed| match deleting {
                Some(row) if row == armed => None,
                Some(row) if row < armed => Some(armed - 1),
                _ => Some(armed),
            })
        };
        self.replace_native_layer_geometry(next, label, None)?;
        self.layer_record_target = arm.and_then(|row| {
            self.native_layers()
                .and_then(|s| s.layers.get(row))
                .map(|_| (self.active_model_id(), row))
        });
        Ok(())
    }

    pub(super) fn replace_native_layer_geometry(
        &mut self,
        mut next: Geometry,
        label: &'static str,
        settings: Option<crate::diagnostics::EditSettings>,
    ) -> Result<(), String> {
        if next.settings.sculpt_layers.is_some() {
            self.ensure_active_model_identity(&mut next)?;
        }
        let count: usize = std::iter::once(&next.settings)
            .chain(next.submodels.iter().map(|model| &model.mesh_settings))
            .filter_map(|s| s.sculpt_layers.as_ref())
            .map(SculptLayerStack::position_count)
            .sum();
        if count > crate::sculpt::sculpt_layers::MAX_LAYER_POSITIONS {
            return Err("Sculpt layers exceed the project position budget".into());
        }
        let checked = crate::sculpt::ValidatedGeometry::new(next, &|| false)?;
        self.commit_geometry(checked.into_geometry(), label, settings);
        Ok(())
    }

    pub(super) fn require_native_layer_preservation(&self, next: &Geometry) -> Result<(), String> {
        for source in (0..self.model_count()).filter_map(|index| self.model(index)) {
            let Some(stack) = source.settings.sculpt_layers.as_ref() else {
                continue;
            };
            let id = source.metadata.model_id;
            let candidate = if id == next.scene.active_metadata.model_id {
                Some((&next.mesh, &next.settings))
            } else {
                next.submodels
                    .iter()
                    .find(|entry| entry.metadata.model_id == id)
                    .map(|entry| (&entry.mesh, &entry.mesh_settings))
            };
            if !candidate.is_some_and(|(mesh, settings)| {
                settings.sculpt_layers.as_ref() == Some(stack)
                    && mesh.vertices == source.mesh.vertices
                    && topology_key(mesh) == stack.topology
            }) {
                return Err("This operation would change or remove editable sculpt layers. Bake Visible first, or cancel.".into());
            }
        }
        Ok(())
    }

    fn preview_native_strength(&mut self, row: usize, strength: f32) -> Result<(), String> {
        if !strength.is_finite() || !(0. ..=1.).contains(&strength) {
            return Err("Layer strength must be between 0 and 100%".into());
        }
        let model = self.active_model_id();
        if let Some(draft) = &self.layer_strength_before {
            if draft.row != row || draft.model != model {
                return Err("Finish the current layer strength adjustment first".into());
            }
        } else {
            if self.edit_in_progress()
                || self
                    .native_layers()
                    .and_then(|s| s.layers.get(row))
                    .is_none()
            {
                return Err("Finish the active edit before adjusting layer strength".into());
            }
            self.layer_strength_before = Some(StrengthDraft {
                before: self.geometry_snapshot(),
                model,
                row,
            });
        }
        if let Some(stack) = &mut self.geometry.settings.sculpt_layers {
            stack.layers[row].strength = strength;
            stack.compose(&mut self.geometry.mesh.vertices);
        }
        self.display_changed();
        Ok(())
    }

    pub(crate) fn cancel_native_layer_strength(&mut self) {
        if let Some(draft) = self.layer_strength_before.take() {
            self.geometry = draft.before;
            self.display_changed();
        }
    }

    pub(crate) fn native_layer_brush_supported(brush: &Brush) -> bool {
        matches!(
            brush.kind,
            Kind::Standard
                | Kind::Clay
                | Kind::Inflate
                | Kind::Smooth
                | Kind::Flatten
                | Kind::Polish
                | Kind::Pinch
                | Kind::Crease
                | Kind::RestoreShape
        ) && brush.effective_stroke_mode() == crate::sculpt::StrokeMode::Freehand
    }

    pub(crate) fn native_layer_stroke_active(&self) -> bool {
        self.layer_stroke_dirty_before.is_some()
    }

    pub(super) fn start_native_layer_dab(&mut self, brush: &Brush) -> bool {
        if !Self::native_layer_brush_supported(brush) {
            return false;
        }
        self.begin_stroke();
        self.layer_stroke_dirty_before.get_or_insert(self.dirty);
        true
    }

    pub(crate) fn cancel_native_layer_stroke(&mut self) {
        if let Some(dirty_before) = self.layer_stroke_dirty_before.take() {
            if let Some(before) = self.stroke_before.take() {
                self.geometry = before;
                self.dirty = dirty_before;
                self.display_changed();
            }
            self.stroke_active = false;
            self.stroke_deformed = false;
            self.stroke_flatten_planes.clear();
        }
    }

    pub(super) fn finish_native_layer_stroke(&mut self) {
        let Some(dirty_before) = self.layer_stroke_dirty_before.take() else {
            return;
        };
        let Some(before) = self.stroke_before.take() else {
            return;
        };
        if !self.stroke_deformed {
            return;
        }
        let destination = self.recording_layer();
        let result = self.materialize_native_layer_stroke(&before, destination);
        let label = match (destination, before.settings.sculpt_layers.is_some()) {
            (Some(_), _) => "Sculpt layer stroke",
            (None, true) => "Base sculpt stroke",
            (None, false) => "Restore Shape stroke",
        };
        match result {
            Ok(()) if self.geometry.mesh.vertices != before.mesh.vertices => {
                self.history.record_owned(before, label, None);
                self.dirty = true;
                self.display_changed();
            }
            _ => {
                self.geometry = before;
                self.dirty = dirty_before;
                self.display_changed();
            }
        }
    }

    fn materialize_native_layer_stroke(
        &mut self,
        before: &Geometry,
        destination: Option<usize>,
    ) -> Result<(), String> {
        let mesh = &mut self.geometry.mesh;
        if mesh.vertices.len() != before.mesh.vertices.len() {
            return Err("Sculpt stroke changed topology".into());
        }
        let positions = std::mem::replace(&mut mesh.vertices, before.mesh.vertices.clone());
        if *mesh != before.mesh {
            return Err("Sculpt stroke changed mesh attributes".into());
        }
        let Some(stack) = self.geometry.settings.sculpt_layers.as_mut() else {
            if !positions
                .iter()
                .copied()
                .all(crate::sculpt::sculpt_layers::finite)
            {
                return Err("Restore Shape produced invalid positions".into());
            }
            mesh.vertices = positions;
            return Ok(());
        };
        if let Some(row) = destination {
            let layer = stack.layers.get_mut(row).ok_or("Layer disappeared")?;
            let offsets = Arc::make_mut(&mut layer.offsets);
            for (vertex, (&old, &new)) in before.mesh.vertices.iter().zip(&positions).enumerate() {
                if old != new {
                    let value = offsets.entry(vertex).or_default();
                    *value = *value + (new - old) * (1. / layer.strength);
                    if *value == crate::sculpt::Vec3::default() {
                        offsets.remove(&vertex);
                    }
                }
            }
        } else {
            let base = Arc::make_mut(&mut stack.base);
            for ((point, &old), &new) in base.iter_mut().zip(&before.mesh.vertices).zip(&positions)
            {
                if old != new {
                    *point = *point + (new - old);
                }
            }
        }
        stack.compose(&mut mesh.vertices);
        // Validate the bounded stack, exact composition, and full project budget
        // (without serializing or snapshotting the preview on every dab).
        self.geometry.settings.validate(&self.geometry.mesh)?;
        self.project().validate_sculpt_layer_budget()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_sculpt_layers_normal_project_and_guarded_bake() {
        let mut doc = Document::default();
        let original = doc.mesh().vertices.clone();
        doc.edit_native_layers(LayerCommand::Create("Expression".into()))
            .unwrap();
        let brush = Brush::new(Kind::Inflate);
        let dab = |center: crate::sculpt::Vec3| Dab {
            center,
            normal: center,
            right: crate::sculpt::Vec3(1., 0., 0.),
            up: crate::sculpt::Vec3(0., 1., 0.),
            radius: 0.24,
            pressure: 1.,
            delta: crate::sculpt::Vec3::default(),
            invert: false,
        };
        assert!(doc.apply_dab(&brush, dab(crate::sculpt::Vec3(0., 0., 1.))));
        doc.end_stroke();
        doc.edit_native_layers(LayerCommand::Strength(0, 0.5))
            .unwrap();
        let half = doc.mesh().vertices.clone();
        doc.edit_native_layers(LayerCommand::Create("Texture".into()))
            .unwrap();
        assert!(doc.apply_dab(&brush, dab(crate::sculpt::Vec3(0., 1., 0.))));
        doc.end_stroke();
        doc.edit_native_layers(LayerCommand::Visible(1, false))
            .unwrap();
        assert_eq!(doc.mesh().vertices, half);
        let layered = doc.project();
        assert_eq!(layered.version, Project::LAYER_SNAPSHOT_VERSION);
        let file = std::env::temp_dir().join(format!(
            "native-layer-roundtrip-{}-{}.clay",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = file.to_str().unwrap();
        crate::persistence::save_project(path, &layered).unwrap();
        let mut loaded = Document::default();
        loaded
            .replace_project(crate::persistence::load_project(path).unwrap(), path)
            .unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(loaded.project() == layered);
        let directory = file.with_extension("recovery");
        let mut recovery = crate::recovery::Recovery::new(directory.clone()).unwrap();
        recovery.save(layered.clone(), path.into(), 2).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while recovery.needs_poll() {
            for completion in recovery.poll() {
                completion.result.unwrap();
                assert!(completion.written);
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let saved = crate::recovery::entries(&directory).unwrap();
        let (recovered, _) = crate::recovery::load(&saved[0]).unwrap();
        assert!(recovered == layered);
        drop(recovery);
        std::fs::remove_dir_all(directory).unwrap();

        assert_eq!(
            loaded.native_layer_armed(),
            None,
            "Opening should never arm recording"
        );
        assert!(loaded.set_dynamic_mesh(true).is_err());
        assert!(
            loaded
                .replace_geometry_named(
                    Geometry::new(Mesh::starting_sphere()),
                    "Unrelated geometry",
                )
                .is_err()
        );
        assert!(loaded.project() == layered);

        // Same append/import model path used by non-fused Make Tube Sculptable:
        // former active moves to an inactive slot with its entire stack.
        let layered_model = loaded.active_model_id();
        let mut next = loaded.geometry_snapshot();
        next.import_mesh(Mesh::starting_sphere(), "Separate geometry")
            .unwrap();
        let validated = crate::sculpt::ValidatedGeometry::new(next, &|| false).unwrap();
        loaded
            .commit_validated_geometry(validated, "Separate geometry", None)
            .unwrap();
        assert_ne!(loaded.active_model_id(), layered_model);
        assert!(loaded.native_layers().is_none());
        let old = (0..loaded.model_count())
            .find(|&i| loaded.model(i).unwrap().metadata.model_id == layered_model)
            .unwrap();
        loaded.select_submodel(old).unwrap();
        assert_eq!(
            loaded.native_layers().unwrap().layers()[1].name(),
            "Texture"
        );
        assert_eq!(loaded.mesh().vertices, half);

        loaded
            .edit_native_layers(LayerCommand::Strength(0, 0.))
            .unwrap();
        loaded
            .edit_native_layers(LayerCommand::Strength(1, 0.))
            .unwrap();
        assert_eq!(loaded.mesh().vertices, original);
        loaded
            .edit_native_layers(LayerCommand::BakeVisible)
            .unwrap();
        assert_eq!(loaded.project().version, Project::UNLAYERED_VERSION);
        loaded.undo();
        assert!(
            loaded.native_layers().is_some(),
            "Explicit Bake Visible must be undoable"
        );
    }
    #[test]
    fn native_sculpt_layers_strength_preview_is_reversible_and_commits_once() {
        let mut doc = Document::default();
        doc.edit_native_layers(LayerCommand::Create("Expression".into()))
            .unwrap();
        let p = crate::sculpt::Vec3(0., 0., 1.);
        let dab = Dab {
            center: p,
            normal: p,
            right: crate::sculpt::Vec3(1., 0., 0.),
            up: crate::sculpt::Vec3(0., 1., 0.),
            radius: 0.25,
            pressure: 1.,
            delta: crate::sculpt::Vec3::default(),
            invert: false,
        };
        assert!(doc.apply_dab(&Brush::new(Kind::Inflate), dab));
        doc.end_stroke();
        doc.mark_saved("current.clay");
        let before = doc.project();
        let history = doc.history_counts();
        doc.edit_native_layers(LayerCommand::PreviewStrength(0, 0.75))
            .unwrap();
        let preview = doc.mesh().vertices.clone();
        doc.edit_native_layers(LayerCommand::PreviewStrength(0, 0.25))
            .unwrap();
        assert_ne!(doc.mesh().vertices, preview);
        assert!(
            doc.project() == before,
            "ordinary recovery must not include a slider preview"
        );
        assert!(!doc.is_dirty());
        assert_eq!(doc.history_counts(), history);
        doc.cancel_native_layer_strength();
        assert_eq!(doc.mesh().vertices, before.mesh.vertices);
        doc.edit_native_layers(LayerCommand::PreviewStrength(0, 0.35))
            .unwrap();
        doc.edit_native_layers(LayerCommand::FinishStrength(0, 0.35))
            .unwrap();
        assert_eq!(doc.history_counts(), (history.0 + 1, 0));
        assert!(doc.is_dirty());
        doc.undo();
        assert!(doc.project() == before);
    }
    #[test]
    fn native_sculpt_layers_reject_invalid_native_files_without_replacing_document() {
        let mut source = Document::default();
        source
            .edit_native_layers(LayerCommand::Create("Keep".into()))
            .unwrap();
        let original = source.project();
        let mut bad = original.clone();
        bad.mesh.vertices[0].0 += 0.1;
        assert!(
            source
                .replace_project(bad, "bad.clay")
                .unwrap_err()
                .contains("composition")
        );
        let mut bad = original.clone();
        bad.mesh.triangles.swap(0, 1);
        assert!(
            source
                .replace_project(bad, "bad.clay")
                .unwrap_err()
                .contains("layer stack")
        );
        let mut bad = original.clone();
        bad.version = Project::UNLAYERED_VERSION;
        assert!(source.replace_project(bad, "bad.clay").is_err());
        assert!(source.project() == original);
    }
}
