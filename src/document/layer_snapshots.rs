//! Project metadata owns preset definitions; geometry history owns recall.
use super::*;
use crate::sculpt::layer_snapshots::{self, LayerSnapshot, LayerState};
use std::collections::HashMap;

#[derive(Clone)]
pub(crate) enum SnapshotCommand {
    Capture(Option<u64>, String),
    Apply(u64),
    Rename(u64, String),
    Delete(u64),
}

impl Document {
    pub(super) fn next_layer_identity(&mut self) -> Result<u64, String> {
        self.layer_identity_high_water = self
            .layer_identity_high_water
            .checked_add(1)
            .ok_or("Sculpt layer identity limit reached")?;
        Ok(self.layer_identity_high_water)
    }

    pub(super) fn initialize_layer_identities(project: &mut Project) -> Result<u64, String> {
        let mut high = project
            .layer_snapshots
            .iter()
            .flat_map(|snapshot| {
                std::iter::once(snapshot.id).chain(snapshot.states.iter().map(|state| state.layer))
            })
            .chain(
                project
                    .shape_snapshots
                    .iter()
                    .flat_map(|snapshot| [snapshot.id, snapshot.stack_anchor]),
            )
            .max()
            .unwrap_or(0);

        let mut model_high = std::iter::once(project.scene.active_metadata.model_id)
            .chain(
                project
                    .submodels
                    .iter()
                    .map(|model| model.metadata.model_id),
            )
            .chain(project.paths.iter().map(|path| path.target))
            .chain(project.shape_snapshots.iter().map(|shape| shape.model))
            .chain(
                project
                    .layer_snapshots
                    .iter()
                    .flat_map(|preset| preset.states.iter().map(|state| state.model)),
            )
            .max()
            .unwrap_or(0);
        for (meta, settings) in std::iter::once((
            &mut project.scene.active_metadata,
            &mut project.mesh_settings,
        ))
        .chain(
            project
                .submodels
                .iter_mut()
                .map(|model| (&mut model.metadata, &mut model.mesh_settings)),
        ) {
            let Some(stack) = &mut settings.sculpt_layers else {
                continue;
            };
            high = high.max(stack.lineage);
            // Valid v8 projects had no layer IDs. Assign once before the
            // first edit so all future history entries keep those identities.
            if meta.model_id == 0 {
                model_high = model_high
                    .checked_add(1)
                    .ok_or("Model identity limit reached")?;
                meta.model_id = model_high;
            }
            for layer in &mut stack.layers {
                if layer.id == 0 {
                    high = high
                        .checked_add(1)
                        .ok_or("Sculpt layer identity limit reached")?;
                    layer.id = high;
                } else {
                    high = high.max(layer.id);
                }
            }
        }
        Ok(high)
    }

    /// Saved snapshots reserve the original submodel ID even after deletion.
    pub(super) fn snapshot_model_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.shape_snapshots.iter().map(|shape| shape.model).chain(
            self.layer_snapshots
                .iter()
                .flat_map(|preset| preset.states.iter().map(|state| state.model)),
        )
    }

    pub(crate) fn layer_snapshot_form_session(&self) -> u64 {
        self.project_session
    }

    pub(crate) fn layer_snapshots(
        &self,
        model: Option<u64>,
    ) -> impl Iterator<Item = &LayerSnapshot> {
        self.layer_snapshots
            .iter()
            .filter(move |preset| preset.model == model)
    }

    pub(crate) fn orphaned_layer_presets(&self) -> impl Iterator<Item = &LayerSnapshot> {
        self.layer_snapshots.iter().filter(|preset| {
            preset
                .model
                .is_some_and(|id| !self.snapshot_model_exists(id))
        })
    }

    pub(crate) fn layer_snapshot_count(&self) -> usize {
        self.layer_snapshots.len()
    }

    pub(super) fn snapshot_format_version(&self) -> u32 {
        Project::version_for_snapshots(&self.layer_snapshots, &self.shape_snapshots)
    }

    pub(crate) fn edit_layer_snapshot(&mut self, cmd: SnapshotCommand) -> Result<String, String> {
        if self.edit_in_progress() {
            return Err("Finish the current edit before changing Sculpt Layer Snapshots".into());
        }
        match cmd {
            SnapshotCommand::Capture(scope, name) => {
                if scope.is_some_and(|id| id != self.active_model_id()) {
                    return Err("Select the submodel before capturing its layer settings".into());
                }
                let name = self.check_snapshot_name(&name, scope, None)?;
                if self.layer_snapshots.len() >= layer_snapshots::MAX_SNAPSHOTS {
                    return Err("Keep up to 32 layer snapshots".into());
                }
                let mut states = Vec::new();
                for model in (0..self.model_count()).filter_map(|index| self.model(index)) {
                    if scope.is_none_or(|id| id == model.metadata.model_id)
                        && let Some(stack) = &model.settings.sculpt_layers
                    {
                        states.extend(stack.layers.iter().map(|layer| LayerState {
                            model: model.metadata.model_id,
                            layer: layer.id,
                            strength: layer.strength,
                            visible: layer.visible,
                        }));
                    }
                }
                if states.is_empty() {
                    return Err("Add a sculpt layer before capturing a snapshot".into());
                }
                let id = self.next_layer_identity()?;
                self.layer_snapshots.push(LayerSnapshot {
                    id,
                    name,
                    model: scope,
                    states,
                });
                self.dirty = true;
                Ok(if scope.is_some() {
                    "Captured layer settings for this submodel"
                } else {
                    "Captured layer settings across the project"
                }
                .into())
            }
            SnapshotCommand::Rename(id, name) => {
                let row = self
                    .layer_snapshots
                    .iter()
                    .position(|snapshot| snapshot.id == id)
                    .ok_or("Snapshot no longer exists")?;
                let name =
                    self.check_snapshot_name(&name, self.layer_snapshots[row].model, Some(id))?;
                let snapshot = &mut self.layer_snapshots[row];
                if snapshot.name != name {
                    snapshot.name = name;
                    self.dirty = true;
                }
                Ok("Snapshot renamed".into())
            }
            SnapshotCommand::Delete(id) => {
                let row = self
                    .layer_snapshots
                    .iter()
                    .position(|snapshot| snapshot.id == id)
                    .ok_or("Snapshot no longer exists")?;
                self.layer_snapshots.remove(row);
                self.dirty = true;
                Ok("Snapshot deleted; the current sculpt is unchanged".into())
            }
            SnapshotCommand::Apply(id) => self.apply_layer_snapshot(id),
        }
    }

    fn check_snapshot_name(
        &self,
        name: &str,
        scope: Option<u64>,
        ignore_id: Option<u64>,
    ) -> Result<String, String> {
        let name = name.trim();
        layer_snapshots::validate_name(name)?;
        if self
            .layer_snapshots(scope)
            .any(|snapshot| Some(snapshot.id) != ignore_id && snapshot.name == name)
        {
            return Err("A snapshot already has that name".into());
        }
        Ok(name.into())
    }

    fn apply_layer_snapshot(&mut self, id: u64) -> Result<String, String> {
        let snapshot = self
            .layer_snapshots
            .iter()
            .find(|snapshot| snapshot.id == id)
            .ok_or("Snapshot no longer exists")?;
        if snapshot
            .model
            .is_some_and(|model| model != self.active_model_id())
        {
            return Err("Select the submodel before recalling its layer settings".into());
        }
        self.restore_shape_noop = false;
        let name = snapshot.name.clone();
        let saved: HashMap<_, _> = snapshot
            .states
            .iter()
            .map(|state| ((state.model, state.layer), *state))
            .collect();
        let mut next = self.geometry_snapshot();
        let mut matched = 0;
        let mut changed = false;
        let active_model = next.scene.active_metadata.model_id;
        for (model, settings, mesh) in std::iter::once((
            next.scene.active_metadata.model_id,
            &mut next.settings,
            &mut next.mesh,
        ))
        .chain(next.submodels.iter_mut().map(|model| {
            (
                model.metadata.model_id,
                &mut model.mesh_settings,
                &mut model.mesh,
            )
        })) {
            let Some(stack) = &mut settings.sculpt_layers else {
                continue;
            };
            let mut model_changed = false;
            for layer in &mut stack.layers {
                if let Some(state) = saved.get(&(model, layer.id)) {
                    matched += 1;
                    if layer.strength != state.strength || layer.visible != state.visible {
                        layer.strength = state.strength;
                        layer.visible = state.visible;
                        model_changed = true;
                    }
                }
            }
            if model_changed {
                stack.compose(&mut mesh.vertices);
                // The shared commit validates the active mesh. Validate each
                // changed inactive mesh before any state becomes visible.
                if model != active_model {
                    settings.validate(mesh)?;
                }
                changed = true;
            }
        }
        if changed {
            self.replace_native_layer_geometry(next, "Apply sculpt layer snapshot", None)?;
        }
        let missing = saved.len() - matched;
        if matched == 0 {
            Ok(format!("“{name}” has no remaining layers in this project"))
        } else if missing > 0 {
            Ok(format!(
                "Recalled “{name}”; skipped {missing} missing layer(s)"
            ))
        } else if changed {
            Ok(format!("Recalled “{name}”"))
        } else {
            Ok(format!("“{name}” already matches its saved layers"))
        }
    }
}

#[cfg(test)]
mod tests;
