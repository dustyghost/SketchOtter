//! Cancellable brush previews and commands for the persistent path editor.
use super::*;
use crate::background_job::BackgroundJob;
use crate::{
    document::{PathStrokeOptions, PathStrokePreview},
    sculpt::{
        Mesh,
        paths::{PathMode, SurfacePath},
    },
};
use std::sync::Arc;

use crate::command::PathCommand;
struct Worker {
    job: BackgroundJob<PathStrokePreview>,
    auto_apply: bool,
}
pub(crate) struct TubeChartNotice {
    pub path: u64,
    pub message: String,
    pub offer_fit: bool,
}

pub(crate) struct PathState {
    worker: Option<Worker>,
    preview: Option<PathStrokePreview>,
    pub preview_mesh: Option<Arc<Mesh>>,
    pub options: PathStrokeOptions,
    pub use_brush_size: bool,
    pub viewport_size: Option<egui::Vec2>,
    pub brush_radius_world: Option<f32>,
    pub reproject_distance: f32,
    pub(crate) selected_path: Option<u64>,
    pub(crate) tube_chart_notice: Option<TubeChartNotice>,
    pub(crate) tube_end_error: Option<(u64, String)>,
    pub(crate) make_tube_sculptable: Option<u64>,
}
impl Default for PathState {
    fn default() -> Self {
        Self {
            worker: None,
            preview: None,
            preview_mesh: None,
            options: Default::default(),
            use_brush_size: true,
            viewport_size: None,
            brush_radius_world: None,
            reproject_distance: 0.2,
            selected_path: None,
            tube_chart_notice: None,
            tube_end_error: None,
            make_tube_sculptable: None,
        }
    }
}
impl PathState {
    pub(crate) fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub(crate) fn has_preview(&self) -> bool {
        self.preview.is_some()
    }
    pub(crate) fn applying_entire_path(&self) -> bool {
        self.worker.as_ref().is_some_and(|worker| worker.auto_apply)
    }
    fn cancel(&mut self) {
        self.worker = None;
        self.preview = None;
        self.preview_mesh = None;
    }
}
impl App {
    fn path_brush_radius(&self, path: &SurfacePath) -> Option<f32> {
        let size = self.paths.viewport_size?;
        if !size.is_finite() || size.x.min(size.y) <= 0. {
            return None;
        }
        // Freeze one model-space footprint for the whole operation. In perspective,
        // match the nearest side of the guide instead of a possibly hidden seam.
        let view = self.camera.basis().2;
        let point = path
            .dense_curve()
            .into_iter()
            .map(|point| point.position)
            .filter(|point| {
                self.camera.eye_distance() == 0.
                    || self.camera.eye_distance() - point.dot(view)
                        >= self.camera.eye_distance() * 0.001
            })
            .max_by(|a, b| a.dot(view).total_cmp(&b.dot(view)))?;
        let scale = self.camera.scale_at(size, point);
        (scale.is_finite() && scale > 0.).then(|| {
            (self.document.brushes()[self.ui.selected].radius / scale).clamp(0.00001, 1000.)
        })
    }
    fn automatic_path_options(&self, id: u64) -> Result<PathStrokeOptions, String> {
        let mut options = self.paths.options;
        if self.paths.use_brush_size {
            let path = self.document.path(id).ok_or("Select a saved path")?;
            options.radius = self
                .path_brush_radius(path)
                .ok_or("Show the path in the viewport before using the brush size")?;
        }
        Ok(options)
    }
    pub(crate) fn sync_path_brush_radius(&mut self) {
        if self.paths.busy() || self.paths.has_preview() {
            return;
        }
        self.paths.brush_radius_world = self
            .viewport
            .paths
            .draft
            .as_ref()
            .and_then(|path| self.path_brush_radius(path));
    }
    pub(super) fn sync_path_history_state(&mut self) {
        self.ui.paths_active = self.viewport.paths.active;
        self.ui.path_brush_active =
            self.viewport.paths.active && self.viewport.paths.brush.is_some();
        self.ui.topology_active = self.viewport.paths.topology.is_some();
        self.ui.topology_redo = self
            .viewport
            .paths
            .topology
            .as_ref()
            .is_some_and(|t| t.can_redo());
        self.ui.tube_brush_active = self.ui.path_brush_active && self.viewport.paths.tube.is_some();
        self.ui.paths_preview_active = self.paths.busy() || self.paths.has_preview();
        let editor = &self.viewport.paths;
        self.ui.paths_undo_draft = editor.active
            && !self.paths.busy()
            && editor.spiral.is_none()
            && (editor.tube_draft_undo_ready(&self.document)
                || editor.topology.as_ref().is_some_and(|t| t.can_undo()));
        self.ui.paths_history_reason = if !editor.active {
            None
        } else if editor.spiral.is_some() {
            Some("Apply or cancel the spiral preview before Undo or Redo")
        } else if editor.tube_history_busy() {
            Some("Finish the current tube gesture before Undo or Redo")
        } else if editor.dirty(&self.document)
            || (editor.tube.is_some() && editor.has_suspended_draft())
        {
            Some("Finish editing paths: save or discard the draft before Undo or Redo")
        } else if self.paths.busy() {
            Some("Cancel the running path stroke or wait for it to finish before Undo or Redo")
        } else {
            None
        };
        self.ui.paths_history_ready = self.ui.paths_history_reason.is_none();
    }
    pub(super) fn undo_tube_draft(&mut self) -> bool {
        if !self.ui.paths_undo_draft {
            return false;
        }
        let editor = &mut self.viewport.paths;
        if editor.dirty(&self.document) {
            let saved = editor
                .draft
                .as_ref()
                .and_then(|path| self.document.path(path.id));
            if let Some(saved) = saved {
                editor.accept_saved(saved.clone());
            } else {
                editor.clear_selection();
            }
        } else {
            editor.discard_suspended_draft();
        }
        editor.notice = None;
        self.paths.cancel();
        editor.frozen = false;
        self.refresh_path_after_history();
        self.ui.status = "Undid unsaved tube draft edits; earlier changes are unchanged".into();
        true
    }
    pub(super) fn prepare_path_history(&mut self) -> Result<(), String> {
        if !self.viewport.paths.active {
            return Ok(());
        }
        self.sync_path_history_state();
        super::policy::EditorPolicy::new(&self.ui, &self.document).history(false)?;
        // A private preview is not history. Drop it before restoring committed state.
        self.paths.cancel();
        self.viewport.paths.frozen = false;
        Ok(())
    }
    pub(super) fn refresh_path_after_history(&mut self) {
        if !self.viewport.paths.active {
            return;
        }
        let id = self
            .viewport
            .paths
            .draft
            .as_ref()
            .map(|path| path.id)
            .or(self.paths.selected_path);
        let selected = self.viewport.paths.selected;
        let path = id
            .and_then(|id| self.document.path(id))
            .filter(|path| path.target == self.document.active_model_id())
            .or_else(|| {
                self.document
                    .paths()
                    .iter()
                    .find(|path| path.target == self.document.active_model_id())
            })
            .cloned();
        if let Some(path) = path {
            let same_path = id == Some(path.id);
            self.paths.selected_path = Some(path.id);
            self.viewport.paths.select(path);
            self.viewport.paths.selected = selected.filter(|&index| {
                same_path && index < self.viewport.paths.draft.as_ref().unwrap().points.len()
            });
        } else {
            // Retain the identity so Redo can restore the just-undone path.
            self.paths.selected_path = id;
            self.viewport.paths.clear_selection();
        }
        self.viewport.paths.notice = None;
        self.sync_path_history_state();
    }
    pub(super) fn select_tube_silhouette(
        &mut self,
        id: Option<u64>,
        name: &str,
        alpha: &crate::sculpt::Alpha,
    ) -> Result<(), String> {
        let profile = crate::sculpt::instances::tube::alpha_source(name, alpha)?;
        self.apply_tube_silhouette_profile(id, profile)
    }

    pub(super) fn apply_tube_silhouette_profile(
        &mut self,
        id: Option<u64>,
        profile: crate::sculpt::instances::tube::ProfileSource,
    ) -> Result<(), String> {
        if self.viewport.paths.tube.is_none() {
            return Err("Activate the Tube tool before choosing a silhouette.".into());
        }
        if let Some(id) = id {
            if self
                .viewport
                .paths
                .draft
                .as_ref()
                .is_none_or(|path| path.id != id)
            {
                return Err("Select the tube again before changing its silhouette.".into());
            }
            self.document.change_tube_profile(id, profile.clone())?;
        }
        self.ui.status = format!("Tube profile: {}", profile.label());
        self.viewport.paths.tube.as_mut().unwrap().profile = profile;
        Ok(())
    }

    pub(super) fn edit_generated_topology(&mut self, target: u64) {
        self.ui.modeling.projection.enabled = true;
        self.ui.modeling.projection.target = Some(target);
        self.ui.wire = true;
        self.ui.wire_active_only = true;
        self.ui.modeling.active = true;
        self.ui.modeling.tool = crate::viewport::ModelTool::Select;
        self.ui.modeling.projection.brush = crate::sculpt::manual::Brush::Off;
        self.viewport.modeling.sync(&self.document);
    }
    pub(super) fn commit_path_gesture(&mut self, ctx: &egui::Context) {
        if self
            .viewport
            .paths
            .topology
            .as_mut()
            .is_some_and(|t| std::mem::take(&mut t.keep))
        {
            self.dispatch(Command::Path(PathCommand::KeepTopology), ctx);
            ctx.request_repaint();
            return;
        }
        if self
            .viewport
            .paths
            .topology
            .as_mut()
            .is_some_and(|t| std::mem::take(&mut t.generate))
        {
            self.dispatch(Command::Path(PathCommand::GenerateTopology), ctx);
            ctx.request_repaint();
            return;
        }
        if std::mem::take(&mut self.viewport.paths.use_as_guide) {
            self.dispatch(Command::Path(PathCommand::UseAsGuide), ctx);
            return;
        }
        if std::mem::take(&mut self.viewport.paths.exit_brush) {
            self.dispatch(Command::Path(PathCommand::Close), ctx);
            return;
        }
        if self
            .viewport
            .paths
            .tube
            .as_mut()
            .is_some_and(|tube| std::mem::take(&mut tube.apply))
        {
            self.dispatch(Command::Path(PathCommand::ApplyTube), ctx);
            if self
                .viewport
                .paths
                .draft
                .as_ref()
                .is_some_and(|path| path.id == 0)
            {
                // A rejected draw-on-lift is now an edit, not a continuing
                // freehand stroke. Leave its curve available for recovery.
                self.viewport.paths.tool = crate::viewport::paths::PathTool::Move;
                self.ui
                    .status
                    .push_str(" The stroke ended; edit it or discard it.");
            }
            ctx.request_repaint();
        }
        if let Some((id, radius)) = self
            .viewport
            .paths
            .tube
            .as_mut()
            .and_then(|tube| tube.resize.take())
        {
            if let Err(error) = self.document.resize_tube(id, radius) {
                self.ui.status = error;
            } else {
                self.ui.status = "Tube radius updated".into();
            }
            ctx.request_repaint();
        }
        if let Some((id, fraction, factor)) = self
            .viewport
            .paths
            .tube
            .as_mut()
            .and_then(|tube| tube.edit_thickness.take())
        {
            if let Err(error) = self.document.edit_tube_thickness(id, fraction, factor) {
                self.ui.status = error;
            } else {
                self.ui.status = "Tube point thickness updated".into();
            }
            ctx.request_repaint();
        }
        if let Some((id, profile)) = self
            .viewport
            .paths
            .tube
            .as_mut()
            .and_then(|tube| tube.change_profile.take())
        {
            if let Err(error) = self.document.change_tube_profile(id, profile) {
                self.ui.status = error;
            } else {
                if let Some(tube) = self.viewport.paths.tube.as_mut() {
                    tube.profile = profile.into();
                }
                self.ui.status = format!("Tube profile: {}", profile.label());
            }
            ctx.request_repaint();
        }
        if let Some(id) = self
            .viewport
            .paths
            .tube
            .as_mut()
            .and_then(|tube| tube.browse_silhouette.take())
        {
            self.dispatch(
                Command::BrowseAsset(crate::command::AssetKind::TubeSilhouette(
                    (id != 0).then_some(id),
                )),
                ctx,
            );
            ctx.request_repaint();
        }
        if let Some(id) = self
            .viewport
            .paths
            .tube
            .as_mut()
            .and_then(|tube| tube.browse_alpha_library.take())
        {
            self.ui.alphas.open_tube_picker((id != 0).then_some(id));
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.viewport.paths.commit_gesture)
            && self.viewport.paths.dirty(&self.document)
        {
            self.dispatch(Command::Path(PathCommand::Save), ctx);
            if self.viewport.paths.tube.is_some() {
                ctx.request_repaint();
            }
        }
        if self.viewport.paths.brush.is_some()
            && let Some(path) = self
                .viewport
                .paths
                .draft
                .as_ref()
                .filter(|path| path.id != 0)
        {
            self.paths.selected_path = Some(path.id);
        }
    }

    pub(super) fn show_paths(&mut self, viewport: &mut egui::Ui) {
        let ctx = &viewport.ctx().clone();
        self.sync_path_history_state();
        if self.viewport.paths.active
            && (self.paths.busy() || self.paths.has_preview())
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && !ctx.wants_keyboard_input()
        {
            self.paths.cancel();
        }
        self.viewport.paths.frozen =
            self.paths.busy() || self.paths.has_preview() || self.viewport.paths.spiral.is_some();
        let commands = crate::ui::paths::show(
            viewport,
            &mut self.viewport.paths,
            &mut self.paths,
            &self.document,
            &self.camera,
            &mut self.ui.selected,
        );
        for command in commands {
            self.dispatch(command, ctx);
        }
        if let Some(notice) = self.viewport.paths.notice.take() {
            self.ui.status = notice;
        }
        self.sync_path_history_state();
    }
    pub(super) fn dispatch_path(&mut self, command: PathCommand) -> Result<(), String> {
        if matches!(command, PathCommand::Close) {
            self.cancel_tube_junction_weld();
            self.paths.cancel();
            self.paths.make_tube_sculptable = None;
            self.viewport.paths = Default::default();
            self.ui.paths_active = false;
            self.viewport.wait_for_release();
            return Ok(());
        }
        self.sync_path_history_state();
        super::policy::EditorPolicy::new(&self.ui, &self.document).path()?;
        if !matches!(
            command,
            PathCommand::Open
                | PathCommand::ActivateTopology
                | PathCommand::ActivateBrush
                | PathCommand::ActivateTube
                | PathCommand::New(_)
                | PathCommand::NewRing
        ) && !self.viewport.paths.active
        {
            if matches!(command, PathCommand::StrokeEntirePath) {
                let valid_selection = self
                    .paths
                    .selected_path
                    .and_then(|id| self.document.path(id))
                    .is_some_and(|path| path.target == self.document.active_model_id());
                if !valid_selection {
                    self.paths.selected_path = self
                        .document
                        .paths()
                        .iter()
                        .find(|path| {
                            path.target == self.document.active_model_id()
                                && path.mode == PathMode::Surface
                        })
                        .map(|path| path.id);
                }
                self.dispatch_path(PathCommand::Open)?;
            } else {
                return Err("Open Editable paths first".into());
            }
        }
        if (self.paths.busy() || self.paths.has_preview())
            && !matches!(
                command,
                PathCommand::Apply | PathCommand::CancelPreview | PathCommand::Close
            )
        {
            return Err("Apply or cancel the brush preview first".into());
        }
        if self.viewport.paths.spiral.is_some()
            && !matches!(
                command,
                PathCommand::ApplySpiral | PathCommand::CancelSpiral
            )
        {
            return Err("Apply or cancel the spiral preview first".into());
        }
        if self.viewport.paths.topology.is_some()
            && !matches!(
                command,
                PathCommand::GenerateTopology | PathCommand::KeepTopology
            )
        {
            if matches!(command, PathCommand::ActivateTopology) {
                return Ok(());
            }
            if self.viewport.paths.has_unfinished(&self.document) {
                return Err(
                    "Create the topology or close the brush and discard its strokes first.".into(),
                );
            }
            self.dispatch_path(PathCommand::Close)?;
            return self.dispatch_path(command);
        }
        match command {
            PathCommand::ActivateTopology => {
                self.document.require_modeling()?;
                if self.viewport.paths.has_unfinished(&self.document)
                    || self.viewport.paths.gesture_active()
                {
                    return Err(
                        "Finish or discard the current path before using Topology Brush.".into(),
                    );
                }
                if self.viewport.paths.active {
                    self.dispatch_path(PathCommand::Close)?;
                }
                let saved = self.document.topology_drawing();
                let stale = saved.as_ref().err().cloned();
                let saved = saved.ok().flatten().cloned().unwrap_or_default();
                self.dispatch_path(PathCommand::Open)?;
                let editor = &mut self.viewport.paths;
                editor.clear_selection();
                editor.panel = false;
                editor.brush = Some(crate::viewport::paths::PathBrush::Surface);
                let mut draft = crate::viewport::paths::topology::Draft::new(&self.document, saved);
                draft.stale = stale;
                editor.topology = Some(draft);
                self.viewport.wait_for_release();
                self.ui.status =
                    "Topology Brush · Draw two lines and cross them with two more.".into();
            }
            PathCommand::KeepTopology => {
                let draft = self
                    .viewport
                    .paths
                    .topology
                    .as_ref()
                    .ok_or("Open Topology Brush first")?;
                if draft.stale.is_some() || draft.dragging() || !draft.current(&self.document) {
                    return Err("Finish the stroke on the current sculpt first.".into());
                }
                self.document.keep_topology(draft.recipe.clone())?;
                self.dispatch_path(PathCommand::Close)?;
                self.ui.status =
                    "Strokes kept on the sculpt. Save the project to keep them on disk.".into();
            }
            PathCommand::GenerateTopology => {
                let draft = self
                    .viewport
                    .paths
                    .topology
                    .as_ref()
                    .ok_or("Select Topology Brush first")?;
                let mesh = draft.mesh(&self.document)?;
                let edit = crate::history::TopologyEdit {
                    recipe: draft.recipe.clone(),
                    wire: self.ui.wire,
                    active_only: self.ui.wire_active_only,
                    projecting: self.ui.modeling.projection.enabled,
                    target: self.ui.modeling.projection.target,
                };
                let target = self.document.install_ink(mesh, edit)?;
                self.dispatch_path(PathCommand::Close)?;
                self.edit_generated_topology(target);
                self.ui.status = "Topology created. Undo to continue drawing on this patch.".into();
            }
            PathCommand::NewSpiral => {
                let editor = &mut self.viewport.paths;
                if editor.has_unfinished(&self.document) || editor.gesture_active() {
                    return Err(
                        "Finish or discard the current path edits before starting a spiral".into(),
                    );
                }
                editor.spiral = Some(crate::viewport::paths::SpiralDraft::for_active_model(
                    &self.document,
                ));
                editor.frozen = true;
            }
            PathCommand::ApplySpiral => {
                use crate::viewport::paths::{PathBrush, PathEditor, PathTool};
                let spiral = self
                    .viewport
                    .paths
                    .spiral
                    .as_ref()
                    .ok_or("Start a spiral first")?;
                if spiral.target != self.document.active_model_id() {
                    return Err("The active model changed. Start a new spiral.".into());
                }
                let mut path = PathEditor::new_draft(&self.document, PathMode::Free);
                path.name = format!("Spiral {}", self.document.paths().len() + 1);
                path.points = spiral.settings.points(spiral.centre)?;
                path.smoothing = 1.;
                let id = self.document.create_path_draft(path)?;
                let editor = &mut self.viewport.paths;
                editor.spiral = None;
                editor.frozen = false;
                if editor.brush.is_some() {
                    editor.brush = Some(PathBrush::Free);
                }
                editor.select(self.document.path(id).unwrap().clone());
                editor.tool = PathTool::Move;
                self.paths.selected_path = Some(id);
                self.ui.status = "Spiral saved as a free path. Edit its points, use Models Along Path, or turn it into a Tube.".into();
            }
            PathCommand::CancelSpiral => {
                self.viewport.paths.spiral = None;
                self.viewport.paths.frozen = false;
                self.ui.status = "Spiral cancelled. No changes made.".into();
            }
            PathCommand::ActivateTube => {
                use crate::viewport::paths::{PathBrush, PathEditor, PathTool, TubeDraft};
                if self.viewport.paths.tube.is_some() && self.viewport.paths.brush.is_some() {
                    self.viewport.paths.panel = true;
                    self.ui.reveal_tube_settings = true;
                    return Ok(());
                }
                if self.viewport.paths.has_unfinished(&self.document) {
                    return Err("Save or discard the open path draft before starting a tube".into());
                }
                self.ui.reveal_tube_settings = true;
                if self.viewport.paths.tube.is_some() {
                    self.viewport.paths.panel = true;
                    let selected = self.viewport.paths.draft.as_ref();
                    self.viewport.paths.brush = Some(
                        if selected.is_some_and(|path| path.mode == PathMode::Surface) {
                            PathBrush::Surface
                        } else {
                            PathBrush::Free
                        },
                    );
                    self.viewport.paths.tool = if selected.is_some_and(|path| path.id != 0) {
                        PathTool::Move
                    } else {
                        PathTool::Add
                    };
                    self.viewport.wait_for_release();
                    return Ok(());
                }
                let from_open_panel = self.viewport.paths.active && self.viewport.paths.panel;
                if !self.viewport.paths.active {
                    self.dispatch_path(PathCommand::Open)?;
                }
                // Starting from an open Editable paths panel preserves its selected route.
                let editor = &mut self.viewport.paths;
                let reuse =
                    from_open_panel && editor.draft.as_ref().is_some_and(|path| path.id != 0);
                editor.panel = true;
                if !reuse {
                    editor.select(PathEditor::new_draft(&self.document, PathMode::Free));
                }
                editor.tube = Some(TubeDraft::with_detail(self.ui.preferences.tube_detail));
                editor.brush = Some(
                    if editor
                        .draft
                        .as_ref()
                        .is_some_and(|p| p.mode == PathMode::Surface)
                    {
                        PathBrush::Surface
                    } else {
                        PathBrush::Free
                    },
                );
                editor.tool = if reuse { PathTool::Move } else { PathTool::Add };
                self.viewport.wait_for_release();
                self.ui.status = if reuse {
                    "Choose Tube from this path, or draw in a clear area for a new tube."
                } else {
                    "Draw a tube in one stroke. Lift to create it, then drag a point to reshape it."
                }
                .into();
            }
            PathCommand::LeaveTubeForPaths => {
                let editor = &mut self.viewport.paths;
                if editor.has_unfinished(&self.document) || editor.gesture_active() {
                    return Err("Finish or discard the current Tube edit first".into());
                }
                editor.tube = None;
                editor.brush = None;
                editor.clear_selection();
                editor.tool = crate::viewport::paths::PathTool::Add;
                editor.panel = true;
                self.paths.selected_path = None;
                self.ui.status = "General path tools active".into();
            }
            PathCommand::UnlinkMirrors(id) => {
                if self.viewport.paths.has_unfinished(&self.document)
                    || self.viewport.paths.tube_history_busy()
                {
                    return Err("Finish the current edit before unlinking mirrors".into());
                }
                self.document.unlink_tubes(id)?;
                self.ui.status =
                    "Mirrors unlinked. Edit either side independently. Undo restores the link."
                        .into();
            }
            PathCommand::SetTubeEnds(path, ends) => {
                self.paths.tube_end_error = None;
                let result = if self.viewport.paths.gesture_active()
                    || self.viewport.paths.has_unfinished(&self.document)
                {
                    Err("Finish the current curve edit before changing the tube ends".into())
                } else {
                    self.document.set_tube_ends(path, ends)
                };
                if let Err(error) = result {
                    self.paths.tube_end_error = Some((path, error.clone()));
                    return Err(error);
                }
                self.ui.status = "Tube ends updated".into();
            }
            PathCommand::SetTubeCurves {
                path,
                thickness,
                twist,
                fit_to_bends,
            } => {
                use crate::document::TubeCurveEdit;
                self.paths.tube_chart_notice = None;
                let result = if self.viewport.paths.gesture_active()
                    || self.viewport.paths.has_unfinished(&self.document)
                {
                    Err("Finish the current curve edit before applying the chart".into())
                } else {
                    self.document
                        .set_tube_curves(path, *thickness, *twist, fit_to_bends)
                };
                let (message, offer_fit) = match result {
                    Ok(TubeCurveEdit::Applied) => {
                        ("Tube thickness and rotation updated".into(), false)
                    }
                    Ok(TubeCurveEdit::NeedsFit { at }) => (
                        format!(
                            "Not applied: the requested thickness is too large for the bend at {:.0}%. Lower the chart values or fit them to the bends.",
                            at * 100.
                        ),
                        true,
                    ),
                    Ok(TubeCurveEdit::Fitted { scale }) => (
                        format!(
                            "Applied. Thickness adjusted to {:.0}% of the requested chart to fit the bends.",
                            scale * 100.
                        ),
                        false,
                    ),
                    Err(error) => (format!("Not applied: {error}"), false),
                };
                self.ui.status.clone_from(&message);
                self.paths.tube_chart_notice = Some(TubeChartNotice {
                    path,
                    message,
                    offer_fit,
                });
            }
            PathCommand::AddBranch => {
                self.viewport.paths.begin_branch(&self.document)?;
                self.ui.status = if self.viewport.paths.tube_draws_on_lift() {
                    "Start on the highlighted guide, drag out and lift to add a branch."
                } else {
                    "Tap the highlighted guide to set the branch start."
                }
                .into();
                self.viewport.wait_for_release();
            }
            PathCommand::CancelBranch => {
                self.viewport.paths.cancel_branch(&self.document);
                self.ui.status = "Branch cancelled. The saved path is unchanged.".into();
            }
            PathCommand::DetachJunction(path, point) => {
                if self.viewport.paths.has_unfinished(&self.document) {
                    return Err(
                        "Save or discard your path edit before detaching the junction".into(),
                    );
                }
                self.document.detach_path_junction(path, point)?;
                self.ui.status = "This point is no longer linked to the junction.".into();
            }
            PathCommand::PreviewJunctionWeld(id) => self.preview_tube_junction_weld(id)?,
            PathCommand::ApplyTube => {
                let editor = &mut self.viewport.paths;
                let freehand = editor
                    .tube
                    .as_mut()
                    .and_then(|tube| tube.pending_freehand.take());
                let mut path = editor.draft.clone().ok_or("Draw or select a path first")?;
                let tube = self
                    .viewport
                    .paths
                    .tube
                    .as_ref()
                    .ok_or("Choose Tube in the Brush Library")?;
                let is_branch = self.viewport.paths.branch_origin.is_some();
                let symmetry = self.document.symmetry();
                let mirror = tube.mirror_new
                    && crate::sculpt::instances::tube::mirror_eligible(
                        &path,
                        &tube.profile,
                        symmetry,
                    );
                if let Some(detail) = freehand
                    && let Some(prepared) = crate::sculpt::instances::tube::prepare_freehand(
                        &path,
                        tube.radius,
                        &tube.thickness,
                        detail,
                        is_branch,
                        (mirror && !is_branch).then_some(symmetry),
                    )
                {
                    path = prepared;
                }
                let detail =
                    freehand.unwrap_or(crate::sculpt::instances::tube::FreehandDetail::Off);
                let (id, copies) = if let Some(origin) = self.viewport.paths.branch_origin {
                    let (id, _) = self.document.apply_tube_branch(
                        origin,
                        detail,
                        path,
                        tube.radius,
                        tube.thickness.clone(),
                        tube.profile.clone(),
                    )?;
                    (id, 0)
                } else if mirror {
                    let (id, _, copies) = self.document.apply_tube_with_symmetry(
                        path,
                        tube.radius,
                        tube.thickness.clone(),
                        tube.profile.clone(),
                    )?;
                    (id, copies)
                } else {
                    let (id, _) = self.document.apply_tube_with_detail(
                        detail,
                        path,
                        tube.radius,
                        tube.thickness.clone(),
                        tube.profile.clone(),
                    )?;
                    (id, 0)
                };
                self.viewport
                    .paths
                    .select(self.document.path(id).unwrap().clone());
                self.viewport.paths.tool = crate::viewport::paths::PathTool::Move;
                self.viewport.paths.placing_more = self
                    .viewport
                    .paths
                    .tube
                    .as_ref()
                    .is_some_and(|t| t.place_points)
                    && !self.document.path(id).unwrap().closed;
                self.paths.selected_path = Some(id);
                // Creation already consumed this stroke's release. Do not
                // block the next pen contact when it starts on a curve point.
                self.ui.status = if self.viewport.paths.placing_more {
                    "Tube created. Tap to extend it. Esc stops placing points. Undo reverses each edit.".into()
                } else if is_branch {
                    "Branch added. Select a section to edit its Tube settings.".into()
                } else if copies > 0 {
                    format!(
                        "Tube created with {copies} mirrored {}. Edit any linked tube to update them together.",
                        if copies == 1 { "copy" } else { "copies" }
                    )
                } else {
                    "Tube created. Drag a point to reshape it, or draw another tube in a clear area.".into()
                };
            }
            PathCommand::ActivateBrush => {
                if self.viewport.paths.tube.is_some() {
                    if self.viewport.paths.has_unfinished(&self.document) {
                        return Err(
                            "Apply or cancel the current tube before switching tools".into()
                        );
                    }
                    self.viewport.paths.tube = None;
                }
                use crate::viewport::paths::{PathBrush, PathTool};
                if !self.viewport.paths.active {
                    self.dispatch_path(PathCommand::Open)?;
                    self.viewport.paths.panel = false;
                }
                self.viewport.paths.brush.get_or_insert(PathBrush::Surface);
                self.viewport.paths.tool = PathTool::Add;
                self.viewport.wait_for_release();
                self.ui.status = "Path Brush active".into();
            }
            PathCommand::Open => {
                self.viewport.paths.panel = true;
                if self.viewport.paths.active {
                    return Ok(());
                }
                self.viewport.cancel(&mut self.document);
                self.ui.modeling.active = false;
                self.ui.edges.selecting = false;
                self.ui.selection_tool = None;
                self.ui.slice_active = false;
                self.ui.arrange_references = false;
                self.ui.transform_mode = crate::viewport::TransformMode::Sculpt;
                self.viewport.paths.active = true;
                self.ui.paths_active = true;
                if let Some(path) = self
                    .paths
                    .selected_path
                    .and_then(|id| self.document.path(id))
                    .filter(|p| p.target == self.document.active_model_id())
                    .or_else(|| {
                        self.document
                            .paths()
                            .iter()
                            .find(|p| p.target == self.document.active_model_id())
                    })
                {
                    self.paths.selected_path = Some(path.id);
                    self.viewport.paths.select(path.clone());
                } else {
                    self.dispatch_path(PathCommand::New(PathMode::Surface))?;
                }
                self.ui.status = "Draw on the surface, or choose a path from the list".into();
            }
            PathCommand::NewRing => {
                self.dispatch_path(PathCommand::New(PathMode::Surface))?;
                self.viewport.paths.tool = crate::viewport::paths::PathTool::Ring;
            }
            PathCommand::New(mode) => {
                if self.viewport.paths.dirty(&self.document) {
                    return Err("Save or discard the current path before starting another".into());
                }
                if !self.viewport.paths.active {
                    self.dispatch_path(PathCommand::Open)?;
                }
                let draft = crate::viewport::paths::PathEditor::new_draft(&self.document, mode);
                self.viewport.paths.select(draft);
                self.viewport.paths.brush = None;
                self.viewport.paths.tool = crate::viewport::paths::PathTool::Add;
            }
            PathCommand::Select(id) => {
                if self.viewport.paths.branch_origin.is_some() {
                    return Err("Finish or cancel the branch before selecting another path".into());
                }
                let path = self
                    .document
                    .path(id)
                    .ok_or("Path no longer exists")?
                    .clone();
                if path.target != self.document.active_model_id() {
                    return Err("Select the path's target submodel first".into());
                }
                self.viewport.paths.select_for_edit(path, &self.document)?;
                self.paths.selected_path = Some(id);
            }
            PathCommand::UseAsGuide => {
                self.document.require_retopology_target()?;
                let editor = &self.viewport.paths;
                let draft = editor.draft.as_ref().ok_or("Draw a surface path first")?;
                if editor.has_suspended_draft() || editor.tube.is_some() || editor.gesture_active()
                {
                    return Err("Finish the other draft or gesture first".into());
                }
                if draft.mode != PathMode::Surface
                    || draft.target != self.document.active_model_id()
                    || (draft.id != 0 && draft.is_stale(self.document.mesh()))
                {
                    return Err("Reproject this path onto the active model first".into());
                }
                if editor.dirty(&self.document) {
                    self.dispatch_path(PathCommand::Save)?;
                }
                let id = self.viewport.paths.draft.as_ref().unwrap().id;
                self.dispatch_path(PathCommand::Close)?;
                self.open_retopology()?;
                self.ui.projection.select_guide(&self.document, id);
                self.ui.status = "Surface path selected in Guided retopology".into();
            }
            PathCommand::SaveAndNext => {
                let mode = self
                    .viewport
                    .paths
                    .draft
                    .as_ref()
                    .ok_or("Start a path first")?
                    .mode;
                let ring = self.viewport.paths.tool == crate::viewport::paths::PathTool::Ring;
                self.dispatch_path(PathCommand::Save)?;
                self.dispatch_path(if ring {
                    PathCommand::NewRing
                } else {
                    PathCommand::New(mode)
                })?;
                self.ui.status = "Path saved. Draw the next path on the model.".into();
            }
            PathCommand::SaveAndSculpt => {
                self.dispatch_path(PathCommand::Save)?;
                self.ui.guide_paths = true;
                self.dispatch_path(PathCommand::Close)?;
                self.ui.status = "Path saved. Start a brush stroke near the guide and draw along the section you want to sculpt.".into();
            }
            PathCommand::Save => {
                if self.viewport.paths.tube.is_some()
                    && self
                        .viewport
                        .paths
                        .draft
                        .as_ref()
                        .is_some_and(|p| p.id == 0)
                {
                    return self.dispatch_path(PathCommand::ApplyTube);
                }
                let mut path = self
                    .viewport
                    .paths
                    .draft
                    .clone()
                    .ok_or("Start a path first")?;
                let mut limited_corner = false;
                let id = if path.id == 0 {
                    // Opening a new loop at its chosen seam preserves that seam
                    // with create_path's canonical zero-index starting point.
                    if !path.corner_rounding.is_empty()
                        && path.corner_rounding.len() != path.points.len()
                    {
                        return Err("Corner rounding must match the path points".into());
                    }
                    if path.closed && !path.points.is_empty() {
                        let seam = path.seam.min(path.points.len() - 1);
                        path.points.rotate_left(seam);
                        if !path.corner_rounding.is_empty() {
                            path.corner_rounding.rotate_left(seam);
                        }
                        path.seam = 0;
                    }
                    if let Some((trunk, anchor)) = self.viewport.paths.branch_origin {
                        self.document.create_path_branch(trunk, anchor, path)?.0
                    } else {
                        self.document.create_path_draft(path)?
                    }
                } else {
                    let id = path.id;
                    let section_scale = self.viewport.paths.transform.pending_section_scale;
                    let try_sharpen = self.viewport.paths.tube.is_some() && section_scale == 1.;
                    let requested = try_sharpen.then(|| path.clone());
                    let result = self
                        .document
                        .update_path_with_section_scale(path, section_scale);
                    let result = if result.is_err()
                        && let Some(wanted) = requested.as_ref()
                        && let Some(fitted) = self.document.fit_free_tube_corner_edit(wanted)
                    {
                        let fitted = self.document.update_path(fitted);
                        limited_corner = fitted.is_ok();
                        fitted
                    } else {
                        result
                    };
                    if let Err(error) = result {
                        if self.viewport.paths.tube.is_some()
                            && let Some(saved) = self.document.path(id)
                        {
                            // A drag is an automatic commit in Tube. Restore the
                            // valid curve so the artist can adjust its settings or
                            // retry immediately, rather than locking the panel
                            // behind a rejected draft.
                            let selected = self.viewport.paths.selected;
                            self.viewport.paths.select(saved.clone());
                            self.viewport.paths.selected =
                                selected.filter(|&index| index < saved.points.len());
                            let message = format!("Edit not applied. {error}");
                            self.viewport.paths.tube_edit_error = Some(message.clone());
                            return Err(message);
                        }
                        return Err(error);
                    }
                    id
                };
                self.viewport
                    .paths
                    .accept_saved(self.document.path(id).unwrap().clone());
                self.paths.selected_path = Some(id);
                self.ui.status = if limited_corner {
                    "Corner sharpened to fit this thickness. Reduce the radius for a tighter bend."
                } else if !self.document.tube_partners(id).is_empty() {
                    "Linked tubes updated together. Undo restores the whole edit."
                } else {
                    "Path saved; Undo restores the previous path"
                }
                .into();
            }
            PathCommand::Discard => {
                if self.viewport.paths.cancel_branch(&self.document) {
                    return Ok(());
                }
                let id = self.viewport.paths.draft.as_ref().map(|p| p.id);
                if let Some(path) = id.and_then(|id| self.document.path(id).cloned()) {
                    self.viewport.paths.select(path);
                } else {
                    self.viewport.paths.clear_selection();
                }
            }
            PathCommand::Delete(id) => {
                if self
                    .viewport
                    .paths
                    .draft
                    .as_ref()
                    .is_none_or(|path| path.id != id)
                    || self
                        .document
                        .path(id)
                        .is_none_or(|path| path.target != self.document.active_model_id())
                {
                    return Err("Select a saved path on the active model first".into());
                }
                self.document.delete_path(id)?;
                self.viewport.paths.clear_selection();
                self.paths.selected_path = None;
                self.ui.status = "Path deleted. Undo restores it.".into();
            }
            PathCommand::Reproject => {
                if self.viewport.paths.dirty(&self.document) {
                    return Err("Save or discard edits before reprojecting the saved path".into());
                }
                let id = self
                    .viewport
                    .paths
                    .draft
                    .as_ref()
                    .ok_or("Select a saved path")?
                    .id;
                self.document
                    .reproject_path(id, self.paths.reproject_distance)?;
                self.viewport
                    .paths
                    .select(self.document.path(id).unwrap().clone());
                self.ui.status = "Path reattached to the current surface".into();
            }
            PathCommand::Detach => {
                let path = self
                    .viewport
                    .paths
                    .draft
                    .as_ref()
                    .ok_or("Select a path first")?;
                if path.id == 0 {
                    self.viewport.paths.draft = Some(path.detached());
                } else {
                    if self.viewport.paths.dirty(&self.document) {
                        return Err("Save or discard path edits before detaching it".into());
                    }
                    let id = path.id;
                    self.document.detach_path(id)?;
                    self.viewport
                        .paths
                        .select(self.document.path(id).unwrap().clone());
                }
                self.ui.status =
                    "Free path: move, rotate and scale it independently of the surface".into();
            }
            PathCommand::Preview | PathCommand::StrokeEntirePath => {
                let auto_apply = matches!(command, PathCommand::StrokeEntirePath);
                if self.viewport.paths.dirty(&self.document) {
                    return Err("Save the path before applying or previewing a brush".into());
                }
                let id = self
                    .viewport
                    .paths
                    .draft
                    .as_ref()
                    .ok_or("Select a saved path")?
                    .id;
                let options = self.automatic_path_options(id)?;
                if self.paths.use_brush_size {
                    self.paths.brush_radius_world = Some(options.radius);
                }
                let brush = &self.document.brushes()[self.ui.selected];
                let request = self.document.prepare_path_stroke(id, brush, options)?;
                let job =
                    BackgroundJob::start("clay-path-stroke", move |cancel| request.run(&cancel))?;
                self.paths.worker = Some(Worker { job, auto_apply });
                self.ui.status = if auto_apply {
                    "Stroking the entire path… Cancel stops the operation before it commits."
                } else {
                    "Computing path stroke preview…"
                }
                .into();
            }
            PathCommand::Apply => {
                let preview = self.paths.preview.take().ok_or("Preview a stroke first")?;
                let attachment_warning = preview.attachment_warning().map(str::to_owned);
                let path_id = self.viewport.paths.draft.as_ref().map(|path| path.id);
                let result = self.document.apply_path_stroke(preview);
                self.paths.cancel();
                let changed = result?;
                if let Some(path) = path_id.and_then(|id| self.document.path(id)).cloned() {
                    self.viewport.paths.select(path);
                }
                let stale = self
                    .viewport
                    .paths
                    .draft
                    .as_ref()
                    .is_some_and(|p| p.is_stale(self.document.mesh()));
                self.ui.status = if !changed {
                    "The stroke made no change.".into()
                } else if let Some(warning) = attachment_warning {
                    format!("Stroke applied. Guide attachment needs attention: {warning}")
                } else if stale {
                    "Stroke applied. Reproject the saved path before reusing it on the changed surface.".into()
                } else {
                    "Stroke applied. The saved path is ready to use again.".into()
                };
            }
            PathCommand::CancelPreview => {
                let automatic = self.paths.applying_entire_path();
                self.paths.cancel();
                self.ui.status = if automatic {
                    "Entire-path stroke cancelled; geometry unchanged"
                } else {
                    "Brush preview cancelled; geometry unchanged"
                }
                .into();
            }
            PathCommand::Close => {
                self.paths.cancel();
                self.viewport.paths = Default::default();
                self.ui.paths_active = false;
                self.viewport.wait_for_release();
            }
        }
        Ok(())
    }
    pub(super) fn poll_paths(&mut self) {
        let result = self
            .paths
            .worker
            .as_mut()
            .and_then(|worker| worker.job.poll());
        if let Some(result) = result {
            let auto_apply = self.paths.applying_entire_path();
            self.paths.worker = None;
            match result {
                Ok(preview) => {
                    if auto_apply && self.ui.tool_change.is_none() {
                        self.paths.preview = Some(preview);
                        if let Err(error) = self.dispatch_path(PathCommand::Apply) {
                            self.paths.cancel();
                            self.ui.status = error;
                        }
                        self.sync_path_history_state();
                        return;
                    }
                    self.ui.status = format!(
                        "{} brush samples ready. Apply commits one undo step.",
                        preview.sample_count()
                    );
                    if let Some(warning) = preview.attachment_warning() {
                        self.ui
                            .status
                            .push_str(&format!(" Guide attachment needs attention: {warning}"));
                    }
                    self.paths.preview_mesh = Some(Arc::new(preview.mesh().clone()));
                    self.paths.preview = Some(preview);
                }
                Err(error) => self.ui.status = error,
            }
        }
        self.sync_path_history_state();
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod radius_tests {
    use super::*;
    use crate::sculpt::{Vec3, paths::PathPoint};

    fn setup() -> (App, u64) {
        let mut app = App::default();
        let id = app
            .document
            .create_path(
                "Scale reference".into(),
                PathMode::Free,
                [Vec3(-0.4, 0., 0.2), Vec3(0.4, 0., 0.7)]
                    .into_iter()
                    .map(|position| PathPoint {
                        position,
                        normal: Vec3(0., 0., 1.),
                    })
                    .collect(),
                false,
                0.,
            )
            .unwrap();
        app.paths.viewport_size = Some(egui::vec2(800., 600.));
        (app, id)
    }
    #[test]
    fn automatic_size_uses_active_brush_zoom_viewport_and_front_path_depth() {
        let (mut app, id) = setup();
        assert!(app.paths.use_brush_size);
        let initial = app.automatic_path_options(id).unwrap().radius;
        assert!((initial - 60. / 210.).abs() < 1e-6);
        let mut brush = app.document.brushes()[app.ui.selected].clone();
        brush.radius = 90.;
        app.document.update_brush(app.ui.selected, brush).unwrap();
        app.camera.zoom = 2.;
        assert!((app.automatic_path_options(id).unwrap().radius - initial * 0.75).abs() < 1e-6);
        app.paths.viewport_size = Some(egui::vec2(1600., 1200.));
        let orthographic = app.automatic_path_options(id).unwrap().radius;
        app.camera.perspective = true;
        let eye = app.camera.eye_distance();
        let expected = orthographic * (eye - 0.7) / eye;
        assert!((app.automatic_path_options(id).unwrap().radius - expected).abs() < 1e-6);
        // Reversing traversal must not change which side sets the footprint.
        let mut path = app.document.path(id).unwrap().clone();
        path.reverse();
        app.document.update_path(path).unwrap();
        assert!((app.automatic_path_options(id).unwrap().radius - expected).abs() < 1e-6);
    }
    #[test]
    fn custom_automatic_radius_is_explicit_and_pressure_stays_separate() {
        let (mut app, id) = setup();
        app.paths.viewport_size = None;
        assert!(app.automatic_path_options(id).is_err());
        app.paths.use_brush_size = false;
        app.paths.options.radius = 0.37;
        app.paths.options.pressure = 0.42;
        app.paths.options.reverse = true;
        app.paths.options.invert = true;
        assert_eq!(app.automatic_path_options(id).unwrap(), app.paths.options);
        app.camera.zoom = 8.;
        assert_eq!(app.automatic_path_options(id).unwrap(), app.paths.options);
    }
}
