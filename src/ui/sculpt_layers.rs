//! A per-submodel Layers section in the ordinary docked sidebar.
use super::*;
use crate::document::LayerCommand;

impl UiState {
    pub(super) fn sculpt_layer_panel(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        ui.collapsing("Sculpt Layers", |ui| {
            let model = document.active_model_id();
            let key = ui.id().with(("new_sculpt_layer", model));
            let mut name = ui
                .ctx()
                .data_mut(|data| data.get_temp::<String>(key))
                .unwrap_or_default();
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(115.)
                        .hint_text("Layer name"),
                );
                if ui
                    .add_enabled(!name.trim().is_empty(), egui::Button::new("New layer"))
                    .clicked()
                {
                    commands.push(Command::SculptLayers(LayerCommand::Create(name.clone())));
                    name.clear();
                }
            });
            ui.ctx().data_mut(|data| data.insert_temp(key, name));
            let Some(stack) = document.native_layers() else {
                ui.weak("Requires a fixed-topology, single-level sculpt mesh.");
                return;
            };
            let armed = document.native_layer_armed();
            for (row, layer) in stack.layers().iter().enumerate() {
                ui.push_id(row, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(layer.name());
                        let mut visible = layer.visible();
                        if ui.checkbox(&mut visible, "Show").changed() {
                            commands
                                .push(Command::SculptLayers(LayerCommand::Visible(row, visible)));
                        }
                        if ui.selectable_label(armed == Some(row), "Record").clicked() {
                            let target = (armed != Some(row)).then_some(row);
                            commands.push(Command::SculptLayers(LayerCommand::Arm(target)));
                        }
                    });
                    let key = ui.id().with(("layer_strength", model));
                    let mut strength = ui
                        .ctx()
                        .data_mut(|data| data.get_temp::<f32>(key))
                        .unwrap_or(layer.strength());
                    let slider =
                        ui.add(egui::Slider::new(&mut strength, 0. ..=1.).text("Strength"));
                    if slider.dragged() {
                        ui.ctx().data_mut(|data| data.insert_temp(key, strength));
                        commands.push(Command::SculptLayers(LayerCommand::PreviewStrength(
                            row, strength,
                        )));
                    }
                    if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                        ui.ctx().data_mut(|data| data.remove::<f32>(key));
                        commands.push(Command::SculptLayers(LayerCommand::FinishStrength(
                            row, strength,
                        )));
                    }
                });
            }
            ui.weak(if armed.is_some() {
                "Recording to the marked layer."
            } else {
                "Arm a layer before sculpting this model."
            });
            let confirm = ui.id().with(("bake_layers_confirm", model));
            if ui.button("Bake Visible…").clicked() {
                ui.ctx().data_mut(|data| data.insert_temp(confirm, true));
            }
            if ui
                .ctx()
                .data_mut(|data| data.get_temp::<bool>(confirm))
                .unwrap_or(false)
            {
                ui.label(
                    "Flatten visible detail into this model? Undo restores the editable stack.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        ui.ctx().data_mut(|data| data.remove::<bool>(confirm));
                    }
                    if ui.button("Bake Visible").clicked() {
                        ui.ctx().data_mut(|data| data.remove::<bool>(confirm));
                        commands.push(Command::SculptLayers(LayerCommand::BakeVisible));
                    }
                });
            }
        });
    }
}
