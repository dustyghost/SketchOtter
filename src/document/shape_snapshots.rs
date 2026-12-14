//! Per-submodel frozen shapes and the native-layer restore stroke.
use super::*;
use crate::sculpt::shape_snapshots::{self, ShapeSnapshot};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) enum ShapeCommand {
    Capture(String),
    SelectTarget(u64),
    Rename(u64, String),
    Delete(u64),
    DeleteOrphan(u64),
}

impl Document {
    pub(super) fn ensure_restore_shape_brush(&mut self) {
        if !self
            .brushes
            .iter()
            .any(|brush| brush.kind == Kind::RestoreShape)
        {
            self.brushes.push(Brush::new(Kind::RestoreShape));
        }
    }

    pub(crate) fn shape_snapshots(&self) -> impl Iterator<Item = &ShapeSnapshot> {
        let model = self.active_model_id();
        self.shape_snapshots
            .iter()
            .filter(move |shape| shape.model == model)
    }

    pub(crate) fn orphaned_shapes(&self) -> impl Iterator<Item = &ShapeSnapshot> {
        self.shape_snapshots
            .iter()
            .filter(|shape| !self.shape_model_exists(shape.model))
    }

    fn shape_model_exists(&self, model: u64) -> bool {
        (0..self.model_count())
            .filter_map(|index| self.model(index))
            .any(|entry| entry.metadata.model_id == model)
    }

    pub(crate) fn shape_target(&self) -> Option<u64> {
        self.shape_snapshots()
            .any(|shape| Some(shape.id) == self.restore_shape_target)
            .then_some(self.restore_shape_target)
            .flatten()
    }

    pub(crate) fn shape_snapshot_compatible(&self, shape: &ShapeSnapshot) -> bool {
        self.native_layers().is_some_and(|stack| {
            shape.same_stack(self.active_model_id(), stack, self.mesh().vertices.len())
        })
    }

    pub(crate) fn restore_shape_readiness(&self) -> Result<(), &'static str> {
        let snapshot = self
            .shape_snapshots()
            .find(|shape| Some(shape.id) == self.restore_shape_target)
            .ok_or("Choose a Shape Snapshot for this submodel first.")?;
        if !self.shape_snapshot_compatible(snapshot) {
            return Err("This shape belongs to a different topology or layer stack.");
        }
        if !self.active_visible() {
            return Err("The submodel is hidden. Show it before painting.");
        }
        let stack = self
            .native_layers()
            .ok_or("Create a new restore layer before painting.")?;
        if stack.layers.is_empty() {
            return Err("No Sculpt Layer. Create a new restore layer before painting.");
        }
        let row = self
            .native_layer_armed()
            .ok_or("Recording is off. Choose an existing layer or create a new restore layer.")?;
        let layer = stack
            .layers
            .get(row)
            .ok_or("The recording layer was removed. Choose a destination.")?;
        if !layer.visible {
            return Err("The recording layer is hidden. Show the recording layer.");
        }
        if layer.strength < 0.001 {
            return Err("The recording layer has zero strength. Raise its strength.");
        }
        Ok(())
    }

    /// Use the same capture gates for the action and its UI explanation.
    pub(crate) fn shape_capture_readiness(&self, name: &str) -> Result<(), String> {
        if self.edit_in_progress() {
            return Err("Finish the current edit before changing Shape Snapshots".into());
        }
        self.check_shape_name(name, None)?;
        crate::sculpt::sculpt_layers::SculptLayerStack::require_fixed(
            self.mesh_settings(),
            self.mesh(),
        )?;
        if !self.active_visible() {
            return Err("Show the submodel before capturing its visible shape".into());
        }
        let count = self.mesh().vertices.len();
        if count > shape_snapshots::MAX_SHAPE_VERTICES {
            return Err("Shape capture supports up to 250,000 vertices per submodel".into());
        }
        if self.shape_snapshots.len() >= shape_snapshots::MAX_SHAPES {
            return Err("Keep up to 32 shape snapshots per project".into());
        }
        if self
            .shape_snapshots
            .iter()
            .map(|s| s.positions.len())
            .sum::<usize>()
            + count
            > shape_snapshots::MAX_TOTAL_VERTICES
        {
            return Err("Shape snapshots exceed the 1,000,000 saved vertex budget".into());
        }
        Ok(())
    }

    pub(crate) fn edit_shape_snapshots(&mut self, command: ShapeCommand) -> Result<String, String> {
        self.restore_shape_noop = false;
        if self.edit_in_progress() {
            return Err("Finish the current edit before changing Shape Snapshots".into());
        }
        let model = self.active_model_id();
        match command {
            ShapeCommand::Capture(name) => {
                self.shape_capture_readiness(&name)?;
                let name = self.check_shape_name(&name, None)?;
                if self.native_layers().is_none() {
                    let mut next = self.geometry_snapshot();
                    next.settings.sculpt_layers =
                        Some(crate::sculpt::sculpt_layers::SculptLayerStack {
                            lineage: self.next_layer_identity()?,
                            base: next.mesh.vertices.clone().into(),
                            topology: crate::sculpt::sculpt_layers::topology_key(&next.mesh),
                            layers: Vec::new(),
                            active: None,
                        });
                    self.replace_native_layer_geometry(next, "Initialize shape stack", None)?;
                }
                let stack = self.native_layers().unwrap();
                let snapshot = ShapeSnapshot {
                    id: 0,
                    name,
                    model: self.active_model_id(),
                    stack_anchor: stack.lineage(),
                    topology: stack.topology,
                    positions: self.mesh().vertices.clone().into(),
                };
                let id = self.next_layer_identity()?;
                self.shape_snapshots.push(ShapeSnapshot { id, ..snapshot });
                self.restore_shape_target = Some(id);
                self.ensure_restore_shape_brush();
                self.dirty = true;
                Ok("Captured the composed shape of this submodel".into())
            }
            ShapeCommand::SelectTarget(id) => {
                let shape = self
                    .shape_snapshots()
                    .find(|shape| shape.id == id)
                    .ok_or("Shape snapshot no longer exists on this submodel")?;
                if !self.shape_snapshot_compatible(shape) {
                    return Err("Cannot target this shape: the original topology or layer stack has changed".into());
                }
                self.restore_shape_target = Some(id);
                Ok(self
                    .restore_shape_readiness()
                    .err()
                    .unwrap_or(
                        "Restore Shape is ready. Brush over the area you want to bring back.",
                    )
                    .into())
            }
            ShapeCommand::Rename(id, name) => {
                let name = self.check_shape_name(&name, Some(id))?;
                let shape = self
                    .shape_snapshots
                    .iter_mut()
                    .find(|shape| shape.model == model && shape.id == id)
                    .ok_or("Shape snapshot no longer exists on this submodel")?;
                if shape.name != name {
                    shape.name = name;
                    self.dirty = true;
                }
                Ok("Shape renamed".into())
            }
            ShapeCommand::Delete(id) | ShapeCommand::DeleteOrphan(id) => {
                let index = self
                    .shape_snapshots
                    .iter()
                    .position(|shape| {
                        shape.id == id
                            && if matches!(command, ShapeCommand::DeleteOrphan(_)) {
                                !self.shape_model_exists(shape.model)
                            } else {
                                shape.model == model
                            }
                    })
                    .ok_or("Shape snapshot no longer exists or its submodel has returned")?;
                self.shape_snapshots.remove(index);
                if self.restore_shape_target == Some(id) {
                    self.restore_shape_target = None;
                }
                self.dirty = true;
                Ok("Shape deleted; the current sculpt is unchanged".into())
            }
        }
    }

    fn check_shape_name(&self, name: &str, except: Option<u64>) -> Result<String, String> {
        let name = name.trim();
        crate::sculpt::layer_snapshots::validate_name(name)?;
        if self
            .shape_snapshots()
            .any(|shape| Some(shape.id) != except && shape.name == name)
        {
            return Err("This submodel already has a shape with that name".into());
        }
        Ok(name.into())
    }

    pub(super) fn apply_restore_shape(
        &mut self,
        brush: &Brush,
        dab: Dab,
        stencil: Option<&crate::sculpt::alpha::Projection>,
    ) -> bool {
        self.restore_shape_noop = false;
        if self.restore_shape_readiness().is_err() {
            return false;
        }
        let Some(snapshot) = self
            .shape_snapshots()
            .find(|shape| Some(shape.id) == self.restore_shape_target)
        else {
            return false;
        };
        // Validate actual connectivity once at the first painted dab. A
        // native layer stroke cannot change connectivity, and each later
        // sample still checks the live model, stack, layer and point count.
        if !self.native_layer_stroke_active()
            && crate::sculpt::sculpt_layers::topology_key(self.mesh()) != snapshot.topology
        {
            return false;
        }
        let target = Arc::clone(&snapshot.positions);
        if !self.start_native_layer_dab(brush) {
            return false;
        }
        let dabs = self.symmetry.dabs(dab);
        let stencils = stencil.map_or_else(Vec::new, |stencil| stencil.copies(&self.symmetry));
        let (changed, already_match) = self
            .geometry
            .mesh
            .restore_shape_dabs(&target, brush, &dabs, &stencils);
        self.restore_shape_noop = already_match;
        self.stroke_deformed |= changed;
        if changed {
            self.display_changed();
        }
        changed
    }
}

#[cfg(test)]
mod tests;
