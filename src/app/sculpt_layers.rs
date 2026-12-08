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
    pub(super) fn route_native_layers(&mut self, command: &Command) -> bool {
        if let Command::SculptLayers(edit) = command {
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
            if let Err(error) = self.document.edit_native_layers(edit.clone()) {
                self.ui.status = error;
            }
            return true;
        }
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
        ) {
            return false;
        }
        self.ui.status =
            "This operation may change a layered model. Bake Visible in the Layers panel, or keep the layers and cancel.".into();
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
}
