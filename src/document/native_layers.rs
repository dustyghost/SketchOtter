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
    Visible(usize, bool),
    Strength(usize, f32),
    BakeVisible,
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

    pub(crate) fn edit_native_layers(&mut self, cmd: LayerCommand) -> Result<(), String> {
        if self.edit_in_progress() {
            return Err("Finish the current edit before changing Sculpt Layers".into());
        }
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
        let mut next = self.geometry_snapshot();
        let label = match cmd {
            LayerCommand::Create(name) => {
                SculptLayerStack::require_fixed(&next.settings, &next.mesh)?;
                let stack = next
                    .settings
                    .sculpt_layers
                    .get_or_insert_with(|| SculptLayerStack {
                        base: next.mesh.vertices.clone().into(),
                        topology: topology_key(&next.mesh),
                        layers: Vec::new(),
                        active: None,
                    });
                if stack.layers.len() >= MAX_SCULPT_LAYERS {
                    return Err("Keep up to 16 sculpt layers per model".into());
                }
                stack.layers.push(SculptLayer {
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
            LayerCommand::BakeVisible => {
                if next.settings.sculpt_layers.take().is_none() {
                    return Ok(());
                }
                "Bake visible sculpt layers"
            }
            LayerCommand::Arm(_) => unreachable!(),
        };
        let arm = if creating {
            next.settings
                .sculpt_layers
                .as_ref()
                .and_then(|stack| stack.active)
        } else {
            self.native_layer_armed()
        };
        self.replace_geometry_named(next, label)?;
        self.layer_record_target = arm.and_then(|row| {
            self.native_layers()
                .and_then(|s| s.layers.get(row))
                .filter(|layer| layer.visible && layer.strength >= 0.001)
                .map(|_| (self.active_model_id(), row))
        });
        Ok(())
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
        ) && brush.effective_stroke_mode() == crate::sculpt::StrokeMode::Freehand
    }

    pub(crate) fn native_layer_stroke_active(&self) -> bool {
        self.layer_stroke_dirty_before.is_some()
    }

    pub(super) fn start_native_layer_dab(&mut self, brush: &Brush) -> bool {
        if !Self::native_layer_brush_supported(brush) {
            return false;
        }
        let Some(row) = self.native_layer_armed() else {
            return false;
        };
        if !self
            .native_layers()
            .and_then(|stack| stack.layers.get(row))
            .is_some_and(|layer| layer.visible && layer.strength >= 0.001)
        {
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
        let result = self.materialize_native_layer_stroke(&before);
        match result {
            Ok(()) if self.geometry.mesh.vertices != before.mesh.vertices => {
                self.history
                    .record_owned(before, "Sculpt layer stroke", None);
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

    fn materialize_native_layer_stroke(&mut self, before: &Geometry) -> Result<(), String> {
        let row = self.native_layer_armed().ok_or("No layer is armed")?;
        let mesh = &mut self.geometry.mesh;
        if mesh.vertices.len() != before.mesh.vertices.len() {
            return Err("Layer stroke changed topology".into());
        }
        let positions = std::mem::replace(&mut mesh.vertices, before.mesh.vertices.clone());
        if *mesh != before.mesh {
            return Err("Layer stroke changed mesh attributes".into());
        }
        let stack = self
            .geometry
            .settings
            .sculpt_layers
            .as_mut()
            .ok_or("No layers")?;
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
        stack.compose(&mut mesh.vertices);
        // Validate the bounded stack, exact composition, and full project budget
        // (without serializing or snapshotting the preview on every dab).
        self.geometry.settings.validate(&self.geometry.mesh)?;
        self.project().validate_sculpt_layer_budget()
    }
}
