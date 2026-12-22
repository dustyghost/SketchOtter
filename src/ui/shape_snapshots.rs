//! Manage frozen shapes for the currently selected submodel.
use super::sculpt_layers::unique_layer_name;
use super::*;
use crate::document::{LayerCommand, ShapeCommand};

#[derive(Clone, Default)]
struct Form {
    project: u64,
    capture_name: String,
    pending: Option<String>,
    selected: Option<u64>,
    detail: Option<Detail>,
    orphan_confirm: Option<u64>,
}

#[derive(Clone)]
enum Detail {
    Rename(String),
    Delete,
}

impl UiState {
    pub(super) fn shape_snapshot_panel(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let reveal_key = egui::Id::new("reveal_shape_snapshots");
        let reveal = ui
            .ctx()
            .data_mut(|data| data.remove_temp::<bool>(reveal_key))
            .unwrap_or(false);
        let header = egui::CollapsingHeader::new("Shape Snapshots")
            .open(reveal.then_some(true)).show(ui, |ui| {
            let key = egui::Id::new(("shape_snapshot_form", document.active_model_id()));
            let project = document.layer_snapshot_form_session();
            let mut form = ui.ctx().data_mut(|data| data.get_temp::<Form>(key))
                .filter(|form| form.project == project)
                .unwrap_or_else(|| Form { project, capture_name: unique_layer_name("Shape Snapshot", document.shape_snapshots().map(|s| s.name.as_str())), ..Default::default() });
            let shapes: Vec<_> = document.shape_snapshots().collect();
            if form.capture_name.trim().is_empty() || shapes.iter().any(|s| s.name == form.capture_name) {
                form.capture_name = unique_layer_name("Shape Snapshot", shapes.iter().map(|s| s.name.as_str()));
            }
            ui.add(egui::TextEdit::singleline(&mut form.capture_name)
                .desired_width(ui.available_width()).hint_text("Shape name"));
            let name = form.capture_name.trim();
            let capture_reason = document.shape_capture_readiness(name).err();
            if design::workflow_action(ui,Glyph::Save,"Capture Shape",capture_reason.is_none(),false).clicked() {
                form.pending = Some(name.to_owned());
                commands.push(Command::ShapeSnapshot(ShapeCommand::Capture(name.into())));
            }
            if name.is_empty() {
                ui.weak("Enter a shape name to capture.");
            } else if let Some(reason) = capture_reason {
                ui.weak(reason);
            }
            ui.weak("Save the visible shape of this submodel, including strokes made with recording off. Use it as a source for the Restore Shape brush.");
            Self::restore_shape_status(ui, document);
            let mut captured = false;
            if let Some(name) = &form.pending
                && let Some(shape) = shapes.iter().find(|shape| &shape.name == name)
            {
                form.selected = Some(shape.id);
                form.pending = None;
                form.capture_name = unique_layer_name("Shape Snapshot", document.shape_snapshots().map(|s| s.name.as_str()));
                form.detail = None;
                captured = true;
            }
            if !shapes.iter().any(|shape| Some(shape.id) == form.selected) {
                form.selected = document.shape_target().or_else(|| shapes.first().map(|shape| shape.id));
                form.detail = None;
            }
            let selected = shapes.iter().find(|shape| Some(shape.id) == form.selected);
            if let Some(selected) = selected {
                let before = form.selected;
                egui::ComboBox::from_id_salt("shape_snapshot_choice")
                    .selected_text(&selected.name).truncate().width(ui.available_width().clamp(96., 152.))
                    .show_ui(ui, |ui| {
                        for shape in &shapes {
                            if ui.add(egui::Button::selectable(Some(shape.id) == form.selected, &shape.name).truncate())
                                .on_hover_text(&shape.name).clicked()
                            {
                                form.selected = Some(shape.id);
                                ui.close();
                            }
                        }
                    }).response.on_hover_text(&selected.name);
                if before != form.selected {
                    form.detail = None;
                }
            }
            if let Some(selected) = shapes.iter().find(|shape| Some(shape.id) == form.selected) {
                let compatible = document.shape_snapshot_compatible(selected);
                let mut focus_rename = false;
                let mut reveal_detail = false;
                let actions = ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(compatible, egui::Button::new("Use Restore Shape"))
                        .on_hover_text("Select this source and open the Restore Shape brush settings. Then paint in the viewport. Strokes edit the base sculpt when recording is off.")
                        .on_disabled_hover_text("The saved topology or an older layer stack is no longer active.").clicked() {
                        form.detail = None;
                        commands.push(Command::ShapeSnapshot(ShapeCommand::SelectTarget(selected.id)));
                        self.reveal_shape_workflow(ui.ctx(), Tool::Brush);
                    }
                    if ui.button("Rename…").clicked() {
                        focus_rename = true;
                        reveal_detail = true;
                        form.detail = Some(Detail::Rename(selected.name.clone()));
                    }
                    if ui.button("Delete…").clicked() {
                        form.detail = Some(Detail::Delete);
                        reveal_detail = true;
                    }
                });
                if captured { actions.response.scroll_to_me_animation(Some(egui::Align::Center), egui::style::ScrollAnimation::none()); }
                if !compatible {
                    ui.weak("Unavailable: the saved topology or an older layer stack is no longer active.");
                }
                let mut close = false;
                match &mut form.detail {
                    Some(Detail::Rename(name)) => {
                        let edit = ui.add(egui::TextEdit::singleline(name)
                            .desired_width(ui.available_width()).hint_text("New shape name"));
                        if focus_rename { edit.request_focus(); }
                        ui.horizontal_wrapped(|ui| {
                            close |= ui.button("Cancel").clicked();
                            let valid = crate::sculpt::layer_snapshots::validate_name(name.trim()).is_ok()
                                && !shapes.iter().any(|other| other.id != selected.id && other.name == name.trim());
                            if ui.add_enabled(valid, egui::Button::new("Save name")).clicked() {
                                close = true;
                                commands.push(Command::ShapeSnapshot(ShapeCommand::Rename(selected.id, name.clone())));
                            }
                        });
                    }
                    Some(Detail::Delete) => {
                        ui.label(format!("Delete “{}”? The current sculpt stays as it is.", selected.name));
                        ui.horizontal_wrapped(|ui| {
                            close |= ui.button("Cancel").clicked();
                            if ui.button("Delete shape").clicked() {
                                close = true;
                                commands.push(Command::ShapeSnapshot(ShapeCommand::Delete(selected.id)));
                            }
                        });
                    }
                    None => {}
                }
                if reveal_detail {
                    ui.scroll_to_cursor_animation(Some(egui::Align::Max), egui::style::ScrollAnimation::none());
                }
                if close {
                    actions.response.scroll_to_me_animation(Some(egui::Align::Center), egui::style::ScrollAnimation::none());
                    form.detail = None;
                }
            } else {
                ui.weak("No saved shapes for this submodel.");
            }
            let missing: Vec<_> = document.orphaned_shapes().collect();
            if !missing.iter().any(|shape| Some(shape.id) == form.orphan_confirm) {
                form.orphan_confirm = None;
            }
            if !missing.is_empty() {
                ui.collapsing(format!("Unavailable shapes ({})", missing.len()), |ui| {
                    ui.weak("These submodels are absent. Undo may bring them back.");
                    for shape in missing {
                        ui.push_id(shape.id, |ui| {
                            ui.label(&shape.name);
                            if form.orphan_confirm == Some(shape.id) {
                                ui.label("Remove this saved shape permanently?");
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Cancel").clicked() {
                                        form.orphan_confirm = None;
                                    }
                                    if ui.button("Remove saved shape").clicked() {
                                        commands.push(Command::ShapeSnapshot(ShapeCommand::DeleteOrphan(shape.id)));
                                        form.orphan_confirm = None;
                                    }
                                });
                            } else if ui.button("Remove…").clicked() {
                                form.orphan_confirm = Some(shape.id);
                            }
                        });
                    }
                });
            }
            ui.ctx().data_mut(|data| data.insert_temp(key, form));
        });
        if reveal || (header.header_response.clicked()) {
            header.header_response.scroll_to_me_animation(
                Some(egui::Align::Min),
                egui::style::ScrollAnimation::none(),
            );
        }
    }

    pub(super) fn restore_shape_status(ui: &mut egui::Ui, document: &Document) {
        let source = document
            .shape_snapshots()
            .find(|shape| Some(shape.id) == document.shape_target());
        ui.label(format!(
            "Restore source: {}",
            source.map_or("None selected", |shape| shape.name.as_str())
        ));
        if let Err(reason) = document.restore_shape_readiness() {
            ui.weak(reason);
        } else {
            ui.weak("Ready: paint in the viewport to restore toward this source.");
        }
    }

    pub(super) fn restore_shape_workflow(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        ui.group(|ui| {
            ui.strong("1. Restore from");
            egui::ComboBox::from_id_salt("restore_source")
                .selected_text(
                    document
                        .shape_snapshots()
                        .find(|s| Some(s.id) == document.shape_target())
                        .map_or("Choose Shape Snapshot", |s| s.name.as_str()),
                )
                .width(ui.available_width().min(220.))
                .show_ui(ui, |ui| {
                    for shape in document.shape_snapshots() {
                        if ui
                            .add_enabled(
                                document.shape_snapshot_compatible(shape),
                                egui::Button::selectable(
                                    Some(shape.id) == document.shape_target(),
                                    &shape.name,
                                ),
                            )
                            .clicked()
                        {
                            commands
                                .push(Command::ShapeSnapshot(ShapeCommand::SelectTarget(shape.id)));
                        }
                    }
                });
            let key = ui.id().with((
                "restore_capture",
                document.layer_snapshot_form_session(),
                document.active_model_id(),
            ));
            let mut name = ui
                .ctx()
                .data_mut(|d| d.get_temp::<String>(key))
                .unwrap_or_default();
            if name.trim().is_empty() || document.shape_snapshots().any(|s| s.name == name) {
                name = unique_layer_name(
                    "Shape Snapshot",
                    document.shape_snapshots().map(|s| s.name.as_str()),
                );
            }
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(ui.available_width()));
            let reason = document.shape_capture_readiness(&name).err();
            if ui
                .add_enabled(reason.is_none(), egui::Button::new("Capture current shape"))
                .clicked()
            {
                commands.push(Command::ShapeSnapshot(ShapeCommand::Capture(name.clone())));
            }
            if let Some(reason) = reason {
                ui.weak(reason);
            }
            ui.ctx().data_mut(|d| d.insert_temp(key, name));
            ui.strong("2. Paint onto");
            let armed = document.native_layer_armed();
            if let Some(layer) = document
                .recording_layer()
                .and_then(|row| document.native_layers()?.layers().get(row))
            {
                ui.label(format!("Recording into {}", layer.name()));
            } else {
                ui.label("Base sculpt");
                ui.weak(if armed.is_some() {
                    "Recording paused"
                } else {
                    "Recording off"
                });
            }
            if armed.is_some() && ui.button("Stop recording").clicked() {
                commands.push(Command::SculptLayers(LayerCommand::Arm(None)));
            }
            let key = ui.id().with((
                "restore_layer_name",
                document.layer_snapshot_form_session(),
                document.active_model_id(),
            ));
            let mut name = ui
                .ctx()
                .data_mut(|d| d.get_temp::<String>(key))
                .unwrap_or_default();
            let layers = || {
                document
                    .native_layers()
                    .into_iter()
                    .flat_map(|s| s.layers())
            };
            if name.trim().is_empty() || layers().any(|l| l.name() == name) {
                name = unique_layer_name("Restore", layers().map(|l| l.name()));
            }
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(ui.available_width()));
            if ui.button("New restore layer").clicked() {
                commands.push(Command::SculptLayers(LayerCommand::Create(name.clone())));
            }
            ui.ctx().data_mut(|d| d.insert_temp(key, name));
            egui::ComboBox::from_id_salt("restore_destination")
                .selected_text("Record on existing layer…")
                .width(ui.available_width().min(220.))
                .show_ui(ui, |ui| {
                    for (row, layer) in layers().enumerate() {
                        if ui
                            .add_enabled(
                                layer.visible() && layer.strength() >= 0.001,
                                egui::Button::selectable(armed == Some(row), layer.name()),
                            )
                            .clicked()
                        {
                            commands.push(Command::SculptLayers(LayerCommand::Arm(Some(row))));
                        }
                    }
                });
            if let Some(row) = armed
                && let Some(layer) = document.native_layers().and_then(|s| s.layers().get(row))
            {
                if !layer.visible() && ui.button("Show recording layer").clicked() {
                    commands.push(Command::SculptLayers(LayerCommand::Visible(row, true)));
                }
                if layer.strength() < 0.001 && ui.button("Set recording strength to 100%").clicked()
                {
                    commands.push(Command::SculptLayers(LayerCommand::Strength(row, 1.)));
                }
            }
            if !document.active_visible() && ui.button("Show submodel").clicked() {
                commands.push(Command::SculptLayers(LayerCommand::ShowSubmodel));
            }
            if let Err(reason) = document.restore_shape_readiness() {
                ui.weak(reason);
            } else if document.restore_shape_noop {
                ui.weak("Painted vertices already match this Shape Snapshot.");
            } else {
                ui.weak("Ready: paint in the viewport.");
            }
            if ui.button("Manage shapes and layers").clicked() {
                self.reveal_shape_workflow(ui.ctx(), Tool::Submodels);
            }
        });
    }

    // Follow the user's dock and order; only reveal the relevant panel.
    pub(super) fn reveal_shape_workflow(&mut self, ctx: &egui::Context, tool: Tool) {
        if let Some(panel) = self
            .preferences
            .panels
            .iter_mut()
            .find(|panel| panel.tool == tool)
        {
            panel.open = true;
            if panel.dock == Dock::Hidden {
                panel.dock = Dock::Floating;
            }
            if matches!(panel.dock, Dock::Left | Dock::Right) {
                self.narrow_panel = Some(panel.dock);
            }
        }
        if tool == Tool::Submodels {
            ctx.data_mut(|data| data.insert_temp(egui::Id::new("reveal_shape_snapshots"), true));
        } else {
            ctx.data_mut(|data| data.insert_temp(egui::Id::new("reveal_restore_brush"), true));
        }
    }
}
