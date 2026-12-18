//! Native Sculpt Layers and the conservative compatibility gate for alpha.
use super::*;

pub(super) fn layer_action_allowed(action: &Action) -> bool {
    matches!(
        action,
        Action::SelectBrush(_)
            | Action::BrushAdd
            | Action::BrushSubtract
            | Action::BrushSize
            | Action::BrushStrength
            | Action::BrushInnerRadius
            | Action::Search
            | Action::ToggleZen
            | Action::SavedCameras
            | Action::ShowPanel(_)
            | Action::Wireframe
            | Action::Export
            | Action::Symmetry
            | Action::ZoomIn
            | Action::ZoomOut
            | Action::ResetZoom
            | Action::ResetView
            | Action::ResetRoll
            | Action::Save
            | Action::SaveAs
            | Action::Open
            | Action::New
            | Action::Undo
            | Action::Redo
            | Action::SaveRecovery
    )
}

impl App {
    pub(super) fn warn_incompatible_layer_operation(&mut self) {
        if self.document.native_layers().is_some()
            && !self.document.edit_in_progress()
            && self.ui.pending.is_none()
            && self.ui.file_picker.is_none()
            && self.native_project_dialog.is_none()
            && !self.ui.search_open()
        {
            self.pending_native_layer_bake = Some(self.document.active_model_id());
        } else {
            self.ui.status = "This operation may change a layered model. Select the affected model and use Bake Visible, or keep the layers and cancel.".into();
        }
    }

    pub(super) fn show_native_layer_bake(&mut self, ctx: &egui::Context) {
        let Some(model) = self.pending_native_layer_bake else {
            return;
        };
        if model != self.document.active_model_id() || self.document.native_layers().is_none() {
            self.pending_native_layer_bake = None;
            return;
        }
        // The workbench owns this confirmation from the frame it opens.
        // Egui's backdrop interaction/layer ordering can settle a frame
        // later, so take Escape before painting or dispatching other tools.
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.pending_native_layer_bake = None;
            self.viewport.wait_for_release();
            return;
        }
        let mut bake = false;
        let mut cancel = false;
        let response = egui::Modal::new(egui::Id::new("native_layer_topology_bake")).show(ctx, |ui| {
            ui.heading("Keep or bake sculpt layers?");
            ui.label("This operation cannot edit an active layer stack. Bake Visible flattens only the visible result. It is undoable; run the operation again when ready.");
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                bake = ui.button("Bake Visible").clicked();
            });
        });
        if cancel || response.should_close() {
            self.pending_native_layer_bake = None;
            self.viewport.wait_for_release();
        } else if bake {
            self.pending_native_layer_bake = None;
            self.dispatch(
                Command::SculptLayers(crate::document::LayerCommand::BakeVisible),
                ctx,
            );
            self.viewport.wait_for_release();
        }
    }

    pub(super) fn route_native_layers(&mut self, command: &Command) -> bool {
        if matches!(
            command,
            Command::SculptLayers(_) | Command::LayerSnapshot(_) | Command::ShapeSnapshot(_)
        ) {
            if self.layer_ignore_strength_release
                && matches!(
                    command,
                    Command::SculptLayers(
                        crate::document::LayerCommand::PreviewStrength(..)
                            | crate::document::LayerCommand::FinishStrength(..)
                    )
                )
            {
                return true;
            }
            if self.mesh_job.is_some()
                || self.detail_bake.busy()
                || self.ui.projection.open
                || self.ui.fusion.open
                || self.ui.modeling.active
                || self.ui.boolean_enabled
                || self.viewport.paths.active
                || self.viewport.object_brush.is_some()
                || self.ui.transform_mode != crate::viewport::TransformMode::Sculpt
                || self.ui.edges.selecting
                || self.document.instance_preview_active()
            {
                self.ui.status = "Finish the active tool and return to Sculpt mode first.".into();
                return true;
            }
            match command {
                Command::SculptLayers(edit) => {
                    if let Err(error) = self.document.edit_native_layers(edit.clone()) {
                        self.ui.status = error;
                    }
                }
                Command::LayerSnapshot(edit) => {
                    self.ui.status = self
                        .document
                        .edit_layer_snapshot(edit.clone())
                        .unwrap_or_else(|error| error);
                }
                Command::ShapeSnapshot(edit) => {
                    let result = self.document.edit_shape_snapshots(edit.clone());
                    if result.is_ok()
                        && matches!(edit, crate::document::ShapeCommand::SelectTarget(_))
                        && let Some(index) = self
                            .document
                            .brushes()
                            .iter()
                            .position(|brush| brush.kind == crate::sculpt::Kind::RestoreShape)
                    {
                        self.ui.select_brush(index, &self.document);
                    }
                    self.ui.status = result.unwrap_or_else(|error| error);
                }
                _ => unreachable!(),
            }
            return true;
        }
        self.document.cancel_native_layer_strength();
        if !self.document.has_native_layers() {
            return false;
        }
        if matches!(
            command,
            Command::Action(_)
                | Command::Request(_)
                | Command::Save
                | Command::BrowseProject(_)
                | Command::NavigateProjectFiles(_)
                | Command::AcceptProjectFile(_)
                | Command::CancelProjectFile
                | Command::SaveAndContinue
                | Command::DiscardAndContinue
                | Command::CancelPending
                | Command::Undo
                | Command::Redo
                | Command::SelectSubmodel(_)
                | Command::SetSymmetry(_)
                | Command::UpdateBrush(..)
                | Command::UseAlpha(..)
                | Command::ResetView
                | Command::Camera(_)
                | Command::SetPerspective(_)
                | Command::SetFieldOfView(_)
                | Command::SetZoom(_)
                | Command::ZoomIn
                | Command::ZoomOut
                | Command::CancelMeshJob
                | Command::CancelExport
                | Command::Export
                | Command::BrowseExport(_)
                | Command::BrowseTextureExportFolder(_)
                | Command::ExportTextureMaps(..)
                | Command::CancelTextureMapsExport
                | Command::Texture(
                    crate::app::textures::TextureCommand::ExportSet(_)
                        | crate::app::textures::TextureCommand::CancelExportSet
                )
        ) {
            return false;
        }
        self.warn_incompatible_layer_operation();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::LayerCommand;

    #[test]
    fn native_sculpt_layers_use_the_ordinary_viewport_and_undo() {
        let mut app = App::default();
        let ctx = egui::Context::default();
        app.dispatch(
            Command::SculptLayers(LayerCommand::Create("Forms".into())),
            &ctx,
        );
        assert_eq!(
            app.document.native_layer_armed(),
            Some(0),
            "{}",
            app.ui.status
        );
        let original = app.document.mesh().vertices.clone();
        let input = |app: &mut App, frame, events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000., 800.),
                    )),
                    time: Some(frame),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
        };
        let start = egui::pos2(460., 400.);
        let end = egui::pos2(540., 408.);
        let click = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        input(&mut app, 0., vec![]);
        input(
            &mut app,
            0.1,
            vec![egui::Event::PointerMoved(start), click(start, true)],
        );
        input(&mut app, 0.2, vec![egui::Event::PointerMoved(end)]);
        assert!(
            app.document.mesh().vertices != original,
            "{}",
            app.ui.status
        );
        assert_eq!(
            app.document.project().mesh.vertices,
            original,
            "mid-stroke persistence sees the committed surface"
        );
        input(
            &mut app,
            0.3,
            vec![click(end, false), egui::Event::PointerGone],
        );
        assert_eq!(app.document.undo_label(), Some("Sculpt layer stroke"));
        let sculpted = app.document.mesh().vertices.clone();
        assert!(sculpted != original);
        app.dispatch(Command::Subdivide, &ctx);
        assert_eq!(app.document.mesh().vertices, sculpted);
        assert!(app.document.native_layers().is_some());
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.mesh().vertices, original);
        assert!(app.document.native_layers().is_some());
    }
    #[test]
    fn native_sculpt_layers_prompt_cancel_keeps_document_and_ordinary_open_flushes_gate() {
        let mut app = App::default();
        let ctx = egui::Context::default();
        app.dispatch(
            Command::SculptLayers(LayerCommand::Create("Detail".into())),
            &ctx,
        );
        let before = app.document.project();
        app.dispatch(Command::Remesh, &ctx);
        assert_eq!(
            app.pending_native_layer_bake,
            Some(app.document.active_model_id())
        );
        assert!(app.mesh_job.is_none());
        // Escape cancels the modal without submitting the previously blocked operation.
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| app.show_native_layer_bake(ctx),
        );
        assert!(app.pending_native_layer_bake.is_none());
        assert!(app.document.project() == before);
        assert!(app.mesh_job.is_none());

        let directory =
            std::env::temp_dir().join(format!("native-layer-ordinary-open-{}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        let file = directory.join("ordinary.clay");
        let path = file.to_str().unwrap();
        crate::persistence::save_project(path, &Document::default().project()).unwrap();
        app.dispatch(Command::Remesh, &ctx);
        assert!(app.pending_native_layer_bake.is_some());
        app.request(PendingAction::Open(path.into()), &ctx);
        assert!(
            app.pending_native_layer_bake.is_none(),
            "ordinary file prompt takes ownership"
        );
        assert!(
            app.ui.pending.is_some(),
            "ordinary Open still prompts about a dirty layered project"
        );
        app.dispatch(Command::DiscardAndContinue, &ctx);
        assert!(!app.document.has_native_layers());
        assert_eq!(
            app.document.project().version,
            crate::sculpt::Project::UNLAYERED_VERSION
        );
        assert_eq!(app.document.current_path(), path);
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn native_sculpt_layers_titlebar_close_can_cancel_discard_or_save() {
        let ctx = egui::Context::default();
        let dir = std::env::temp_dir().join(format!(
            "native-layers-titlebar-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("saved.clay");
        let path = file.to_str().unwrap();
        let mut app = App::default();
        assert!(app.save_to(path));
        let saved_bytes = std::fs::read(&file).unwrap();
        let close = |app: &mut App| {
            let mut input = egui::RawInput::default();
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .events
                .push(egui::ViewportEvent::Close);
            let output = ctx.run(input, |ctx| app.handle_native_close_request(ctx));
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::CancelClose)
            );
            assert!(matches!(app.ui.pending, Some(PendingAction::Quit)));
        };
        app.dispatch(
            Command::SculptLayers(LayerCommand::Create("Detail".into())),
            &ctx,
        );
        let layered = app.document.project();
        let undo = app.document.undo_label();
        close(&mut app);
        app.dispatch(Command::CancelPending, &ctx);
        assert!(!app.closing);
        assert!(app.ui.pending.is_none());
        assert!(app.document.project() == layered);
        assert_eq!(app.document.undo_label(), undo);

        close(&mut app);
        app.dispatch(Command::DiscardAndContinue, &ctx);
        assert!(app.closing);
        assert_eq!(std::fs::read(&file).unwrap(), saved_bytes);

        let mut app = App::default();
        app.document
            .replace_project(crate::persistence::load_project(path).unwrap(), path)
            .unwrap();
        app.dispatch(
            Command::SculptLayers(LayerCommand::Create("Saved detail".into())),
            &ctx,
        );
        let layered = app.document.project();
        close(&mut app);
        app.dispatch(Command::SaveAndContinue, &ctx);
        assert!(app.closing);
        assert!(!app.document.is_dirty());
        let saved = crate::persistence::load_project(path).unwrap();
        assert!(saved == layered);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    use crate::document::{LayerCommand, ShapeCommand};
    use crate::sculpt::{Brush, Dab, Kind, Vec3};

    #[test]
    fn restore_shape_snapshots_work_with_the_ordinary_viewport_stroke() {
        let mut app = App::default();
        let ctx = egui::Context::default();
        let layer = |app: &mut App, cmd| app.dispatch(Command::SculptLayers(cmd), &ctx);
        layer(&mut app, LayerCommand::Create("Detail".into()));
        let dab = Dab {
            center: Vec3(0., 0., 1.),
            normal: Vec3(0., 0., 1.),
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
            radius: 0.55,
            pressure: 1.,
            delta: Vec3::default(),
            invert: false,
        };
        for _ in 0..4 {
            assert!(app.document.apply_dab(&Brush::new(Kind::Inflate), dab));
        }
        app.document.end_stroke();
        app.dispatch(
            Command::ShapeSnapshot(ShapeCommand::Capture("Details".into())),
            &ctx,
        );
        let shape = app.document.shape_snapshots().next().unwrap().id;
        layer(&mut app, LayerCommand::Visible(0, false));
        layer(&mut app, LayerCommand::Create("Restore paint".into()));
        app.dispatch(
            Command::ShapeSnapshot(ShapeCommand::SelectTarget(shape)),
            &ctx,
        );
        assert_eq!(
            app.document.brushes()[app.ui.selected].kind,
            Kind::RestoreShape
        );
        let before = app.document.mesh().vertices.clone();
        let history = app.document.history_counts().0;
        let frame = |app: &mut App, time, events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000., 800.),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
        };
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let start = egui::pos2(475., 400.);
        let end = egui::pos2(525., 405.);
        frame(&mut app, 0., vec![]);
        frame(
            &mut app,
            0.1,
            vec![egui::Event::PointerMoved(start), pointer(start, true)],
        );
        frame(&mut app, 0.2, vec![egui::Event::PointerMoved(end)]);
        frame(
            &mut app,
            0.3,
            vec![pointer(end, false), egui::Event::PointerGone],
        );
        assert!(app.document.mesh().vertices != before, "{}", app.ui.status);
        assert_eq!(app.document.history_counts().0, history + 1);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.mesh().vertices, before);
    }
}
