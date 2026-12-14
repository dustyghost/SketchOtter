//! A per-submodel Layers section in the ordinary docked sidebar.
use super::*;
use crate::document::{LayerCommand, SnapshotCommand};

pub(super) fn unique_layer_name<'a>(base: &str, names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<_> = names.collect();
    if !names.contains(&base) {
        return base.into();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !names.contains(&name.as_str()))
        .unwrap()
}

impl UiState {
    pub(super) fn sculpt_layer_panel(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let selected_name = document.model(document.active_model_index()).unwrap().name;
        ui.label(format!("Selected submodel: {selected_name}"));
        let header = ui.collapsing("Sculpt Layers", |ui| {
            let model = document.active_model_id();
            let key = ui.id().with(("new_sculpt_layer", model, document.layer_snapshot_form_session()));
            let mut name = ui
                .ctx()
                .data_mut(|data| data.get_temp::<String>(key))
                .unwrap_or_else(|| unique_layer_name("Sculpt Layer", document.native_layers().into_iter().flat_map(|s| s.layers()).map(|l| l.name())));
            if name.trim().is_empty() || document.native_layers().is_some_and(|s| s.layers().iter().any(|l| l.name() == name)) { name = unique_layer_name("Sculpt Layer", document.native_layers().into_iter().flat_map(|s| s.layers()).map(|l| l.name())); }
            ui.horizontal_wrapped(|ui| {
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
            ui.weak("Record chooses the layer that receives brush strokes, including Restore Shape. Shape Snapshots provide the saved source.");
            let armed = document.native_layer_armed();
            for (row, layer) in stack.layers().iter().enumerate() {
                ui.push_id((model, layer.id), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Label::new(layer.name()).wrap());
                        let mut visible = layer.visible();
                        if ui.checkbox(&mut visible, "Show").changed() {
                            commands
                                .push(Command::SculptLayers(LayerCommand::Visible(row, visible)));
                        }
                        if ui.selectable_label(armed == Some(row), "Record")
                            .on_hover_text("Record brush strokes into this layer. This is the destination, not a saved shape.").clicked() {
                            let target = (armed != Some(row)).then_some(row);
                            commands.push(Command::SculptLayers(LayerCommand::Arm(target)));
                        }
                        if ui.button("Delete Layer").on_hover_text("Remove this layer’s contribution. Undo restores it.").clicked() {
                            commands.push(Command::SculptLayers(LayerCommand::Delete(row)));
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
            if stack.layers().is_empty() {
                ui.weak("Empty stack: create a layer to record, or Bake Visible to return to base editing. Shape Snapshots keep their original lineage until baking.");
            }
            ui.weak(if armed.is_some() {
                "Recording to the marked layer."
            } else {
                "Choose Record on a layer before sculpting this model."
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
        if header.header_response.clicked() {
            header.header_response.scroll_to_me_animation(
                Some(egui::Align::Min),
                egui::style::ScrollAnimation::none(),
            );
        }
        self.shape_snapshot_panel(ui, document, commands);
        ui.separator();
        ui.weak("Whole project");
        Self::show_layer_snapshots(ui, document, commands);
    }

    fn show_layer_snapshots(ui: &mut egui::Ui, document: &Document, commands: &mut Vec<Command>) {
        let header = ui.collapsing("Layer Presets", |ui| {
            ui.weak("Whole project: saves strength and visibility, not sculpt strokes.");
            let key = ui.id().with("layer_snapshot_form");
            let session = document.layer_snapshot_form_session();
            let mut state = ui
                .ctx()
                .data_mut(|data| data.get_temp::<SnapshotForm>(key))
                .filter(|state| state.session == session)
                .unwrap_or(SnapshotForm {
                    session,
                    new_name: unique_layer_name(
                        "Layer Preset",
                        document.layer_snapshots().iter().map(|p| p.name.as_str()),
                    ),
                    ..Default::default()
                });
            if state.new_name.trim().is_empty()
                || document
                    .layer_snapshots()
                    .iter()
                    .any(|p| p.name == state.new_name)
            {
                state.new_name = unique_layer_name(
                    "Layer Preset",
                    document.layer_snapshots().iter().map(|p| p.name.as_str()),
                );
            }
            ui.add(
                egui::TextEdit::singleline(&mut state.new_name)
                    .desired_width(ui.available_width())
                    .hint_text("Preset name"),
            );
            ui.horizontal_wrapped(|ui| {
                let clean_name = state.new_name.trim();
                let can_capture = (0..document.model_count())
                    .filter_map(|i| document.model(i))
                    .any(|m| {
                        m.settings
                            .sculpt_layers
                            .as_ref()
                            .is_some_and(|s| !s.layers().is_empty())
                    })
                    && crate::sculpt::layer_snapshots::validate_name(clean_name).is_ok()
                    && !document
                        .layer_snapshots()
                        .iter()
                        .any(|preset| preset.name == clean_name)
                    && document.layer_snapshots().len()
                        < crate::sculpt::layer_snapshots::MAX_SNAPSHOTS;
                if ui
                    .add_enabled(can_capture, egui::Button::new("Capture"))
                    .clicked()
                {
                    state.pending_capture = Some(clean_name.to_owned());
                    commands.push(Command::LayerSnapshot(SnapshotCommand::Capture(
                        clean_name.into(),
                    )));
                }
            });
            let snapshots = document.layer_snapshots();
            let mut captured = false;
            if let Some(name) = &state.pending_capture
                && let Some(preset) = snapshots.iter().find(|preset| &preset.name == name)
            {
                state.pending_capture = None;
                state.new_name =
                    unique_layer_name("Layer Preset", snapshots.iter().map(|p| p.name.as_str()));
                captured = true;
                state.selected = Some(preset.id);
                state.detail = None;
            }
            if snapshots.is_empty() {
                ui.weak("No layer presets saved.");
            } else {
                if !snapshots
                    .iter()
                    .any(|preset| Some(preset.id) == state.selected)
                {
                    state.selected = snapshots.first().map(|preset| preset.id);
                    state.detail = None;
                }
                let previous = state.selected;
                let selected_name = snapshots
                    .iter()
                    .find(|preset| Some(preset.id) == state.selected)
                    .map_or("Choose a preset", |preset| preset.name.as_str());
                egui::ComboBox::from_id_salt("layer_snapshot_choice")
                    .selected_text(selected_name)
                    .width(ui.available_width().clamp(96., 152.))
                    .truncate()
                    .show_ui(ui, |ui| {
                        for preset in snapshots {
                            if ui
                                .add(
                                    egui::Button::selectable(
                                        state.selected == Some(preset.id),
                                        &preset.name,
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&preset.name)
                                .clicked()
                            {
                                state.selected = Some(preset.id);
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(selected_name);
                if previous != state.selected {
                    state.detail = None;
                }
                if let Some(preset) = snapshots
                    .iter()
                    .find(|preset| Some(preset.id) == state.selected)
                {
                    let mut focus_rename = false;
                    let mut reveal_detail = false;
                    let actions = ui.horizontal_wrapped(|ui| {
                        if ui
                            .button("Recall")
                            .on_hover_text("Apply to all matching layers in one Undo step")
                            .clicked()
                        {
                            commands
                                .push(Command::LayerSnapshot(SnapshotCommand::Apply(preset.id)));
                            state.detail = None;
                        }
                        if ui.button("Rename…").clicked() {
                            state.detail = Some(SnapshotDetail::Rename(preset.name.clone()));
                            focus_rename = true;
                            reveal_detail = true;
                        }
                        if ui.button("Delete…").clicked() {
                            state.detail = Some(SnapshotDetail::Delete);
                            reveal_detail = true;
                        }
                    });
                    if captured {
                        actions.response.scroll_to_me_animation(
                            Some(egui::Align::Center),
                            egui::style::ScrollAnimation::none(),
                        );
                    }
                    let mut close = false;
                    match &mut state.detail {
                        Some(SnapshotDetail::Rename(name)) => {
                            let editor = ui.add(
                                egui::TextEdit::singleline(name)
                                    .desired_width(ui.available_width())
                                    .hint_text("New preset name"),
                            );
                            if focus_rename {
                                editor.request_focus();
                            }
                            ui.horizontal(|ui| {
                                if ui.button("Cancel").clicked() {
                                    close = true;
                                }
                                let valid =
                                    crate::sculpt::layer_snapshots::validate_name(name.trim())
                                        .is_ok()
                                        && !snapshots.iter().any(|other| {
                                            other.id != preset.id && other.name == name.trim()
                                        });
                                if ui
                                    .add_enabled(valid, egui::Button::new("Save name"))
                                    .clicked()
                                {
                                    close = true;
                                    commands.push(Command::LayerSnapshot(SnapshotCommand::Rename(
                                        preset.id,
                                        name.clone(),
                                    )));
                                }
                            });
                        }
                        Some(SnapshotDetail::Delete) => {
                            ui.label(format!(
                                "Delete “{}”? The current sculpt stays as it is.",
                                preset.name
                            ));
                            ui.horizontal(|ui| {
                                if ui.button("Cancel").clicked() {
                                    close = true;
                                }
                                if ui.button("Delete preset").clicked() {
                                    close = true;
                                    commands.push(Command::LayerSnapshot(SnapshotCommand::Delete(
                                        preset.id,
                                    )));
                                }
                            });
                        }
                        None => {}
                    }
                    if reveal_detail {
                        ui.scroll_to_cursor_animation(
                            Some(egui::Align::Max),
                            egui::style::ScrollAnimation::none(),
                        );
                    }
                    if close {
                        actions.response.scroll_to_me_animation(
                            Some(egui::Align::Center),
                            egui::style::ScrollAnimation::none(),
                        );
                        state.detail = None;
                    }
                }
            }
            ui.ctx().data_mut(|data| data.insert_temp(key, state));
        });
        if header.header_response.clicked() {
            header.header_response.scroll_to_me_animation(
                Some(egui::Align::Min),
                egui::style::ScrollAnimation::none(),
            );
        }
    }
}

#[derive(Clone, Default)]
struct SnapshotForm {
    session: u64,
    new_name: String,
    pending_capture: Option<String>,
    selected: Option<u64>,
    detail: Option<SnapshotDetail>,
}

#[derive(Clone)]
enum SnapshotDetail {
    Rename(String),
    Delete,
}

#[cfg(test)]
mod naming_tests {
    use super::unique_layer_name;

    #[test]
    fn layer_workflow_suggestions_handle_empty_removed_and_existing_names() {
        for base in ["Sculpt Layer", "Restore", "Shape Snapshot", "Layer Preset"] {
            assert_eq!(unique_layer_name(base, [].into_iter()), base);
            assert_eq!(
                unique_layer_name(base, [base, &format!("{base} 2")].into_iter()),
                format!("{base} 3")
            );
            assert_eq!(
                unique_layer_name(base, [format!("{base} 2")].iter().map(String::as_str)),
                base
            );
        }
    }
}
