//! Manage frozen shapes for the currently selected submodel.
use super::*;
use crate::document::ShapeCommand;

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
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        ui.collapsing("Shape Snapshots", |ui| {
            ui.weak("This submodel only. Save its current shape, then paint that shape back onto an armed layer.");
            let key = ui.id().with(("shape_snapshot_form", document.active_model_id()));
            let project = document.layer_snapshot_form_session();
            let mut form = ui.ctx().data_mut(|data| data.get_temp::<Form>(key))
                .filter(|form| form.project == project)
                .unwrap_or(Form { project, ..Default::default() });
            let shapes: Vec<_> = document.shape_snapshots().collect();
            ui.add(egui::TextEdit::singleline(&mut form.capture_name)
                .desired_width(ui.available_width()).hint_text("Shape name"));
            let name = form.capture_name.trim();
            let capture_ready = document.native_layers().is_some()
                && document.active_visible()
                && crate::sculpt::layer_snapshots::validate_name(name).is_ok()
                && !shapes.iter().any(|shape| shape.name == name);
            if ui.add_enabled(capture_ready, egui::Button::new("Capture Shape")).clicked() {
                form.pending = Some(name.to_owned());
                commands.push(Command::ShapeSnapshot(ShapeCommand::Capture(name.into())));
            }
            if document.native_layers().is_none() {
                ui.weak("Add a Sculpt Layer before capturing a shape.");
            }
            let mut captured = false;
            if let Some(name) = &form.pending
                && let Some(shape) = shapes.iter().find(|shape| &shape.name == name)
            {
                form.selected = Some(shape.id);
                form.pending = None;
                form.capture_name.clear();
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
                let actions = ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(compatible, egui::Button::new("Use Restore Shape")).clicked() {
                        form.detail = None;
                        commands.push(Command::ShapeSnapshot(ShapeCommand::SelectTarget(selected.id)));
                    }
                    if ui.button("Rename…").clicked() {
                        focus_rename = true;
                        form.detail = Some(Detail::Rename(selected.name.clone()));
                    }
                    if ui.button("Delete…").clicked() {
                        form.detail = Some(Detail::Delete);
                    }
                });
                if captured { actions.response.scroll_to_me(Some(egui::Align::Center)); }
                if !compatible {
                    ui.weak("Unavailable: the original topology or layer stack is no longer active.");
                } else if document.shape_target() == Some(selected.id) {
                    match document.restore_shape_readiness() {
                        Ok(()) => { ui.weak("Brush target selected. Paint on the armed layer."); }
                        Err(message) => { ui.weak(message); }
                    }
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
                if close { form.detail = None; }
            } else {
                ui.weak("No frozen shapes for this submodel.");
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
    }
}
