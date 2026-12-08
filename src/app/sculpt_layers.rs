//! Experimental desktop workspace. While active, ordinary commands and the
//! mutable viewport are unreachable. Only the layer session receives dabs.
use super::*;
use crate::{
    document::{LayerWorkspaceDecision, SculptLayerWorkspace},
    sculpt::{Brush, Kind},
    viewport::sculpt_layers::LayerCanvas,
};

mod recovery;

#[derive(Default)]
pub(super) struct State {
    recovery: recovery::Recovery,
    pub(super) enabled: bool,
    workspace: Option<SculptLayerWorkspace>,
    camera: Camera,
    canvas: LayerCanvas,
    brush: Option<Brush>,
    path: String,
    saved_path: Option<String>,
    new_layer: String,
    dirty: bool,
    confirm_bake: bool,
    status: String,
}

impl State {
    pub(super) fn configure_recovery(&mut self, directory: std::path::PathBuf) {
        self.recovery.configure(directory);
    }
    pub(super) fn active(&self) -> bool {
        self.workspace.is_some()
    }

    pub(super) fn block_ordinary(&mut self) -> bool {
        if !self.active() {
            return false;
        }
        self.canvas.cancel();
        self.status =
            "Save editable layers or bake visible layers before using ordinary commands.".into();
        true
    }

    fn save(&mut self) -> Result<(), String> {
        if self.recovery.running() {
            return Err("Wait for the recovery checkpoint to finish.".into());
        }
        let path = self.path.trim();
        if self.saved_path.as_deref() != Some(path) && std::fs::symlink_metadata(path).is_ok() {
            return Err("That file already exists. Choose a new path or open it first.".into());
        }
        let Some(workspace) = &self.workspace else {
            return Err("No Sculpt Layers workspace is open".into());
        };
        workspace.save_editable(path)?;
        self.saved_path = Some(path.into());
        self.dirty = false;
        self.recovery.retire_saved();
        self.status = "Editable layers saved.".into();
        Ok(())
    }
}

impl App {
    fn layer_entry_allowed(&self) -> bool {
        self.native_project_dialog.is_none()
            && self.mesh_job.is_none()
            && self.export_job.is_none()
            && self.texture_exchange.is_none()
            && !self.detail_bake.busy()
            && !self.document.edit_in_progress()
            && self.ui.pending.is_none()
            && self.ui.file_picker.is_none()
            && !self.ui.projection.open
            && !self.ui.fusion.open
            && !self.ui.boolean_enabled
            && !self.ui.uv.open
            && !self.viewport.paths.active
    }

    fn open_layer_workspace(&mut self, from_file: bool) -> Result<(), String> {
        if !self.layer_entry_allowed() || self.sculpt_layers.active() {
            return Err("Finish the active workspace operation first".into());
        }
        let layers = &mut self.sculpt_layers;
        let workspace = if from_file {
            if self.document.is_dirty() {
                return Err(
                    "Save the ordinary project before opening an editable layer file".into(),
                );
            }
            let path = layers.path.trim();
            let workspace = SculptLayerWorkspace::open_saved(path)?;
            layers.saved_path = Some(path.into());
            workspace
        } else {
            layers.path.clear();
            layers.saved_path = None;
            SculptLayerWorkspace::begin(&self.document)?
        };
        layers.recovery.new_workspace();
        layers.workspace = Some(workspace);
        layers.canvas = LayerCanvas::default();
        layers.camera = self.camera;
        layers.brush = Some(Brush::new(Kind::Inflate));
        layers.new_layer.clear();
        layers.dirty = false;
        layers.confirm_bake = false;
        layers.status = "Create or select a layer, then sculpt on the model.".into();
        Ok(())
    }

    fn restore_layer_checkpoint(&mut self) -> Result<(), String> {
        if !self.layer_entry_allowed() || self.sculpt_layers.active() || self.document.is_dirty() {
            return Err(
                "Save the ordinary project and finish active edits before restoring layers".into(),
            );
        }
        let layers = &mut self.sculpt_layers;
        let path = layers
            .recovery
            .latest
            .clone()
            .ok_or("No editable layers checkpoint")?;
        let workspace = SculptLayerWorkspace::restore_checkpoint(
            path.to_str()
                .ok_or("Sculpt Layers recovery path is not UTF-8")?,
        )?;
        layers.recovery.restored(path);
        layers.workspace = Some(workspace);
        layers.canvas = LayerCanvas::default();
        layers.camera = self.camera;
        layers.brush = Some(Brush::new(Kind::Inflate));
        layers.path.clear();
        layers.saved_path = None;
        layers.new_layer.clear();
        layers.dirty = true;
        layers.confirm_bake = false;
        layers.status = "Restored editable layers. Save to a new .claylayers file.".into();
        Ok(())
    }

    /// Returns true only while the exclusive mini-workspace owns the frame.
    pub(super) fn layer_workspace_frame(&mut self, ctx: &egui::Context) -> bool {
        if !self.sculpt_layers.enabled {
            return false;
        }
        if !self.sculpt_layers.active() {
            let mut begin = false;
            let mut open = false;
            let mut restore = false;
            let available = self.layer_entry_allowed();
            egui::TopBottomPanel::top("experimental_sculpt_layers_entry").show(ctx, |ui| {
                ui.add_enabled_ui(available, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        begin = ui.button("Try Sculpt Layers (experimental)").clicked();
                        ui.add(
                            egui::TextEdit::singleline(&mut self.sculpt_layers.path)
                                .hint_text("Path to a .claylayers file"),
                        );
                        open = ui.button("Open editable layers").clicked();
                        if self.sculpt_layers.recovery.latest.is_some() {
                            restore = ui.button("Restore latest layer checkpoint").clicked();
                        }
                    });
                });
                if !self.sculpt_layers.status.is_empty() {
                    ui.label(&self.sculpt_layers.status);
                }
            });
            if restore && let Err(error) = self.restore_layer_checkpoint() {
                self.sculpt_layers.status = error;
            }
            if (begin || open)
                && let Err(error) = self.open_layer_workspace(open)
            {
                self.sculpt_layers.status = error;
            }
            return self.sculpt_layers.active();
        }

        let state = &mut self.sculpt_layers;
        let checkpoint_running = state.recovery.running();
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            state.canvas.cancel();
            state.status =
                "Save editable layers and return to the ordinary editor before closing.".into();
        }

        let mut save = false;
        let mut return_to_source = false;
        let mut bake = false;
        let Some(workspace) = &mut state.workspace else {
            return false;
        };
        let Some(session) = workspace.session_mut() else {
            return false;
        };
        let brush = state
            .brush
            .as_mut()
            .expect("workspace needs a fixed-topology brush");
        egui::SidePanel::left("experimental_sculpt_layers")
            .default_width(268.)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Sculpt Layers · experimental");
                    ui.label("Fixed topology. Preview while drawing; edits commit on release.");
                    ui.label("Right drag to orbit · middle drag to pan · scroll to zoom");
                    ui.separator();

                    let document = session.document();
                    let active = document.active_model_index();
                    let mut chosen = active;
                    egui::ComboBox::from_label("Model")
                        .selected_text(document.model(active).map_or("Model", |model| model.name))
                        .show_ui(ui, |ui| {
                            for i in 0..document.model_count() {
                                if let Some(model) = document.model(i) {
                                    ui.selectable_value(&mut chosen, i, model.name);
                                }
                            }
                        });
                    if chosen != active {
                        state.canvas.cancel();
                        match session.select_model(chosen) {
                            Ok(()) => state.dirty = true,
                            Err(error) => state.status = error,
                        }
                    }
                    let mut selection = None;
                    let mut visibility = None;
                    let mut strength = None;
                    if let Some(stack) = session.layers() {
                        if ui
                            .selectable_label(stack.active_layer().is_none(), "Base")
                            .clicked()
                        {
                            selection = Some(None);
                        }
                        for (i, layer) in stack.layers().iter().enumerate() {
                            let mut visible = layer.visible();
                            let mut opacity = layer.strength();
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut visible, "").changed() {
                                    visibility = Some((i, visible));
                                }
                                if ui
                                    .selectable_label(stack.active_layer() == Some(i), layer.name())
                                    .clicked()
                                {
                                    selection = Some(Some(i));
                                }
                            });
                            if stack.active_layer() == Some(i)
                                && ui
                                    .add(egui::Slider::new(&mut opacity, 0. ..=1.).text("Strength"))
                                    .changed()
                            {
                                strength = Some((i, opacity));
                            }
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_layer)
                                .desired_width(115.)
                                .hint_text("Layer name"),
                        );
                        if ui.button("Create").clicked() {
                            state.canvas.cancel();
                            match session.create_layer(&state.new_layer) {
                                Ok(_) => {
                                    state.dirty = true;
                                    state.new_layer.clear();
                                }
                                Err(error) => state.status = error,
                            }
                        }
                    });
                    for result in [
                        selection.map(|index| session.select_layer(index)),
                        visibility.map(|(index, value)| session.set_layer_visible(index, value)),
                        strength.map(|(index, value)| session.set_layer_strength(index, value)),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        state.canvas.cancel();
                        match result {
                            Ok(()) => state.dirty = true,
                            Err(error) => state.status = error,
                        }
                    }
                    let (shortcut_undo, shortcut_redo) = if ctx.wants_keyboard_input() {
                        (false, false)
                    } else {
                        ui.input(|input| {
                            let undo = input.modifiers.command && input.key_pressed(egui::Key::Z);
                            let redo = input.modifiers.command && input.key_pressed(egui::Key::Y);
                            (
                                undo && !input.modifiers.shift,
                                redo || undo && input.modifiers.shift,
                            )
                        })
                    };
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(session.document().can_undo(), egui::Button::new("Undo"))
                            .clicked()
                            || shortcut_undo && session.document().can_undo()
                        {
                            state.canvas.cancel();
                            session.undo();
                            state.dirty = true;
                        }
                        if ui
                            .add_enabled(session.document().can_redo(), egui::Button::new("Redo"))
                            .clicked()
                            || shortcut_redo && session.document().can_redo()
                        {
                            state.canvas.cancel();
                            session.redo();
                            state.dirty = true;
                        }
                    });
                    ui.separator();
                    ui.add(
                        egui::Slider::new(&mut brush.radius, 4. ..=160.).text("Brush radius (px)"),
                    );
                    ui.add(
                        egui::Slider::new(&mut brush.strength, 0.01..=1.).text("Brush strength"),
                    );
                    ui.separator();
                    ui.add(
                        egui::TextEdit::singleline(&mut state.path)
                            .hint_text("Path to a .claylayers file"),
                    );
                    save = ui
                        .add_enabled(
                            !checkpoint_running,
                            egui::Button::new("Save editable layers"),
                        )
                        .clicked();
                    return_to_source = ui
                        .add_enabled(
                            !state.dirty && !checkpoint_running,
                            egui::Button::new("Return to ordinary editor"),
                        )
                        .clicked();
                    if state.dirty {
                        ui.label("Save editable layers before returning.");
                    }
                    if ui
                        .add_enabled(
                            !checkpoint_running,
                            egui::Button::new("Bake visible layers…"),
                        )
                        .clicked()
                    {
                        state.canvas.cancel();
                        state.confirm_bake = true;
                    }
                    ui.label(&state.status);
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let sculptable = session.layers().is_some() && !state.confirm_bake;
            if let Some(dabs) = state.canvas.show(
                ui,
                session,
                &mut state.camera,
                brush,
                self.pressure,
                sculptable,
            ) {
                match session.record_stroke(brush, &dabs) {
                    Ok(true) => {
                        state.dirty = true;
                        ctx.request_repaint();
                    }
                    Ok(false) => {}
                    Err(error) => state.status = error,
                }
            }
        });
        if state.confirm_bake {
            egui::Modal::new(egui::Id::new("bake_sculpt_layers_confirm")).show(ctx, |ui| {
                ui.heading("Bake visible layers?");
                ui.label("This opens a new untitled .clay document. Hidden layer detail and layer editing are not transferred. Save editable layers first if you want to keep them.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        state.confirm_bake = false;
                    }
                    bake = ui.button("Bake Visible").clicked();
                });
            });
        }
        if save && let Err(error) = state.save() {
            state.status = error;
        }
        let mut did_bake = false;
        if bake {
            match state
                .workspace
                .as_mut()
                .expect("workspace remains active")
                .handoff_into(LayerWorkspaceDecision::BakeVisible, &mut self.document)
            {
                Ok(true) => {
                    self.camera = state.camera;
                    self.ui.path = self.document.current_path().into();
                    self.ui.status = "Baked visible sculpt layers into an unsaved project.".into();
                    state.workspace = None;
                    state.status.clear();
                    did_bake = true;
                }
                Ok(false) => {}
                Err(error) => state.status = error,
            }
        } else if return_to_source {
            state.workspace = None;
            state.status.clear();
        }
        if let Some(workspace) = &state.workspace {
            let settings = &self.ui.preferences.recovery;
            let ready = settings.enabled
                && state.dirty
                && !state.confirm_bake
                && !state.canvas.recording()
                && !ctx.input(|i| i.pointer.any_down());
            let interval =
                std::time::Duration::from_secs(u64::from(settings.interval_minutes) * 60);
            if let Err(error) = state.recovery.tick(ctx, workspace, ready, interval) {
                state.status = format!("Could not checkpoint editable layers: {error}");
            }
        } else {
            state.recovery.refresh();
        }
        if did_bake {
            self.reset_detail_bake_scene_inputs();
        }
        // Do not let the same release/close event leak into ordinary UI.
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculpt_layers_desktop_owns_pointer_undo_and_blocks_topology_commands() {
        let mut app = App::default();
        let ctx = egui::Context::default();
        assert!(!app.layer_workspace_frame(&ctx), "desktop must opt in");
        app.sculpt_layers.enabled = true;
        app.open_layer_workspace(false).unwrap();
        let original = app.document.mesh().vertices.clone();
        let state = &mut app.sculpt_layers;
        let session = state.workspace.as_mut().unwrap().session_mut().unwrap();
        session.create_layer("Detail").unwrap();

        let advance = |app: &mut App, time, events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::Vec2::new(900., 700.),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| assert!(app.layer_workspace_frame(ctx)),
            );
        };
        advance(&mut app, 0., vec![]);
        let center = app.sculpt_layers.canvas.rect.unwrap().center();
        let click = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        advance(&mut app, 0.1, vec![egui::Event::PointerMoved(center)]);
        advance(&mut app, 0.2, vec![click(center, true)]);
        let state = &app.sculpt_layers;
        assert!(
            state.canvas.preview_rendered,
            "eligible surface should draw a live brush preview"
        );
        assert!(!state.dirty, "a preview must not alter checkpoint state");
        let preview_session = state.workspace.as_ref().unwrap().session().unwrap();
        assert_eq!(preview_session.document().mesh().vertices, original);
        assert_eq!(
            preview_session.document().undo_label(),
            Some("Add sculpt layer")
        );
        // An orphaned contact must discard the visual preview and leave history untouched.
        advance(&mut app, 0.22, vec![egui::Event::PointerGone]);
        assert!(!app.sculpt_layers.canvas.preview_rendered);
        assert!(!app.sculpt_layers.canvas.recording());
        assert!(!app.sculpt_layers.dirty);
        advance(&mut app, 0.24, vec![click(center, false)]);
        advance(&mut app, 0.25, vec![egui::Event::PointerMoved(center)]);
        advance(&mut app, 0.26, vec![click(center, true)]);
        assert!(app.sculpt_layers.canvas.preview_rendered);

        let end = center + egui::vec2(15., 0.);
        advance(&mut app, 0.3, vec![egui::Event::PointerMoved(end)]);
        advance(
            &mut app,
            0.4,
            vec![click(end, false), egui::Event::PointerGone],
        );
        let workspace = app.sculpt_layers.workspace.as_ref().unwrap();
        let sculpt = workspace
            .session()
            .unwrap()
            .document()
            .mesh()
            .vertices
            .clone();
        assert!(
            sculpt != original,
            "pointer stroke did not deform geometry: {}",
            app.sculpt_layers.status
        );
        assert_eq!(app.document.mesh().vertices, original);
        assert!(app.sculpt_layers.dirty);

        app.dispatch(Command::Subdivide, &ctx);
        app.dispatch(Command::SetDynamicMesh(true), &ctx);
        app.request(PendingAction::New, &ctx);
        assert!(app.ui.pending.is_none());
        assert!(!app.document.mesh_settings().dynamic);
        assert_eq!(app.document.mesh().vertices, original);
        let workspace = app.sculpt_layers.workspace.as_mut().unwrap();
        assert_eq!(
            workspace.session().unwrap().document().mesh().vertices,
            sculpt
        );
        assert!(
            workspace
                .handoff(LayerWorkspaceDecision::Cancel)
                .unwrap()
                .is_none()
        );
        workspace.session_mut().unwrap().undo();
        assert_eq!(
            workspace.session().unwrap().document().mesh().vertices,
            original
        );
        workspace.session_mut().unwrap().redo();
        let old_revision = app.document.display_revision();
        assert!(
            workspace
                .handoff_into(LayerWorkspaceDecision::BakeVisible, &mut app.document)
                .unwrap()
        );
        assert_ne!(app.document.display_revision(), old_revision);
        assert_eq!(app.document.mesh().vertices, sculpt);
        assert!(app.document.is_dirty());
        assert!(!app.document.has_saved_path());
    }
    #[test]
    fn sculpt_layers_desktop_checkpoints_only_completed_edits_and_restores_explicitly() {
        let unique = format!(
            "sketchotter-layer-desktop-recovery-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let directory = std::env::temp_dir().join(unique);
        let mut app = App::default();
        app.sculpt_layers.enabled = true;
        app.sculpt_layers.configure_recovery(directory.clone());
        app.open_layer_workspace(false).unwrap();
        let state = &mut app.sculpt_layers;
        let workspace = state.workspace.as_mut().unwrap();
        workspace
            .session_mut()
            .unwrap()
            .create_layer("Recover editable")
            .unwrap();
        state.dirty = true;
        let ctx = egui::Context::default();
        state
            .recovery
            .tick(&ctx, workspace, false, std::time::Duration::ZERO)
            .unwrap();
        assert!(!directory.exists(), "unready edits must not write");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            state
                .recovery
                .tick(&ctx, workspace, true, std::time::Duration::ZERO)
                .unwrap();
            if !state.recovery.running() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "recovery worker timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let checkpoint = state.recovery.latest.clone().unwrap();
        assert!(checkpoint.exists());
        assert!(crate::persistence::load_project(checkpoint.to_str().unwrap()).is_err());
        drop(app); // Simulate losing the in-memory working copy.

        let mut app = App::default();
        let ordinary = app.document.project();
        app.sculpt_layers.enabled = true;
        app.sculpt_layers.configure_recovery(directory.clone());
        assert!(
            !app.sculpt_layers.active(),
            "startup must not restore automatically"
        );
        app.restore_layer_checkpoint().unwrap();
        assert!(app.sculpt_layers.dirty);
        let state = &mut app.sculpt_layers;
        let layers = state
            .workspace
            .as_ref()
            .unwrap()
            .session()
            .unwrap()
            .layers()
            .unwrap();
        assert_eq!(layers.layers()[0].name(), "Recover editable");
        assert!(app.document.project() == ordinary);
        assert!(
            checkpoint.exists(),
            "restoring must not delete the crash copy"
        );
        let path = directory.join("explicit-save.claylayers");
        state.path = path.to_str().unwrap().to_owned();
        state.save().unwrap();
        assert!(path.exists());
        assert!(!state.dirty);
        assert!(checkpoint.exists());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
