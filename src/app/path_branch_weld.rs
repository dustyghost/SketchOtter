//! Optional Tube junction welding; preview and cancellation are session-only.
use super::*;
use crate::{background_job::BackgroundJob, sculpt::ValidatedGeometry, viewport::JoinDisplay};

struct PreparedWeld {
    geometry: ValidatedGeometry,
    display: JoinDisplay,
}

#[derive(Default)]
pub(super) struct TubeJunctionWeld {
    revision: Option<u64>,
    job: Option<BackgroundJob<PreparedWeld>>,
    prepared: Option<PreparedWeld>,
    original: bool,
    source_count: usize,
    notice: String,
    rejected: bool,
}

impl TubeJunctionWeld {
    pub(super) fn active(&self) -> bool {
        self.revision.is_some()
    }

    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }
}

impl App {
    pub(super) fn preview_tube_junction_weld(&mut self, junction_id: u64) -> Result<(), String> {
        if self.tube_junction_weld.active() {
            return Err("Finish or cancel the current Tube junction preview first".into());
        }
        if self.paths.busy()
            || self.paths.has_preview()
            || self.viewport.paths.dirty(&self.document)
        {
            return Err("Save or discard path edits and close other path previews first".into());
        }
        if self.background_work_pending()
            || self.ui.fusion.open
            || self.ui.projection.open
            || self.ui.boolean_enabled
            || self.viewport.session.gesture.is_some()
            || self.document.stroke_active()
        {
            return Err("Finish or cancel the other mesh operation first".into());
        }
        let input = self.document.tube_junction_weld_input(junction_id)?;
        let source_count = input.source_count();
        let job = BackgroundJob::start("sketchotter-tube-junction-weld", move |cancel| {
            let geometry = input.weld(cancel)?;
            if cancel() {
                return Err("Operation cancelled".into());
            }
            // Match the normal scene display, including untouched submodels and
            // the visibility of the retained live Tube sources.
            let mut preview = Document::default();
            preview.replace_geometry_named(geometry.geometry().clone(), "Review Tube junction")?;
            let display = JoinDisplay::new(&preview);
            Ok(PreparedWeld { geometry, display })
        })?;
        self.viewport.cancel(&mut self.document);
        self.viewport.wait_for_release();
        self.tube_junction_weld = TubeJunctionWeld {
            revision: Some(self.document.display_revision()),
            job: Some(job),
            source_count,
            notice: "Building weld preview…".into(),
            ..Default::default()
        };
        Ok(())
    }

    pub(super) fn cancel_tube_junction_weld(&mut self) {
        if self.tube_junction_weld.active() {
            self.tube_junction_weld = Default::default();
            self.viewport.set_tube_weld_preview(None);
            self.viewport.wait_for_release();
        }
    }

    fn apply_tube_junction_weld(&mut self) -> Result<(), String> {
        if self.tube_junction_weld.revision != Some(self.document.display_revision()) {
            return Err("The scene changed. Preview the Tube junction again.".into());
        }
        let prepared = self
            .tube_junction_weld
            .prepared
            .take()
            .ok_or("Build a successful Tube junction preview first")?;
        self.document
            .commit_validated_geometry(prepared.geometry, "Weld Tube junction", None)?;
        // Leave tube authoring so the new active submodel is directly sculptable.
        let _ = self.dispatch_path(crate::command::PathCommand::Close);
        self.cancel_tube_junction_weld();
        self.ui.status = "Tube junction welded. Live source Tubes were hidden, not deleted.".into();
        Ok(())
    }

    pub(super) fn show_tube_junction_weld(&mut self, ctx: &egui::Context) {
        let Some(revision) = self.tube_junction_weld.revision else {
            return;
        };
        if revision != self.document.display_revision() {
            self.cancel_tube_junction_weld();
            self.ui.status = "The scene changed. Preview the Tube junction again.".into();
            return;
        }
        if ctx.input(|input| input.viewport().close_requested())
            || ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.cancel_tube_junction_weld();
            return;
        }

        let state = &mut self.tube_junction_weld;
        if let Some(result) = state.job.as_mut().and_then(BackgroundJob::poll) {
            state.job = None;
            match result {
                Ok(prepared) => {
                    state.notice = format!(
                        "Preview ready · {} source Tubes · {} triangles",
                        state.source_count,
                        prepared.geometry.geometry().mesh.triangles.len()
                    );
                    state.prepared = Some(prepared);
                }
                Err(error) => {
                    state.notice = error;
                    state.rejected = true;
                }
            }
        }
        let mut apply = false;
        let mut cancel = false;
        let mut open = true;
        egui::Window::new("Weld Tube junction")
            .id(egui::Id::new("tube_junction_weld_preview"))
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if state.busy() {
                        ui.spinner();
                    }
                    if state.rejected {
                        ui.colored_label(ui.visuals().error_fg_color, &state.notice);
                    } else {
                        ui.label(&state.notice);
                    }
                });
                if state.prepared.is_some() {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut state.original, true, "Original");
                        ui.selectable_value(&mut state.original, false, "Welded preview");
                    });
                    ui.weak("Apply adds one sculptable submodel and hides the live Tubes. Undo restores their visibility.");
                }
                ui.horizontal(|ui| {
                    apply = ui
                        .add_enabled(state.prepared.is_some(), egui::Button::new("Apply weld"))
                        .clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
        if cancel || !open {
            self.cancel_tube_junction_weld();
            return;
        }
        if apply {
            if let Err(error) = self.apply_tube_junction_weld() {
                self.ui.status = error;
                self.cancel_tube_junction_weld();
            }
            return;
        }
        let display = state
            .prepared
            .as_ref()
            .filter(|_| !state.original)
            .map(|p| p.display.clone());
        self.viewport.set_tube_weld_preview(display);
    }
}
