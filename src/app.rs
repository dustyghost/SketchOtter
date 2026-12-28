//! Application controller: coordinates UI commands, document changes, and IO adapters.
use crate::command::SelectionHistoryStep;
use crate::{
    camera::Camera,
    command::{Command, PendingAction},
    document::Document,
    mesh_job::{MeshJob, Operation},
    persistence,
    preferences::{self, Action, Preferences, Shortcut},
    tablet::Tablet,
    ui::UiState,
    viewport::{Viewport, ViewportOptions},
};
use eframe::egui;

mod actions;
mod boolean;
mod cameras;
mod commands;
mod context_menu;
mod detail_bake;
mod diagnostics;
mod exports;
mod files;
mod fusion;
mod instances;
mod jobs;
mod map_export;
mod masking;
mod native_project_dialog;
mod panels;
mod path_branch_weld;
pub(crate) mod paths;
pub(crate) mod policy;
mod projection;
mod recovery;
mod references;
mod repair;
mod sculpt_layers;
pub(crate) mod textures;
mod tool_change;
#[cfg(all(test, any(not(feature = "focused-retopology"), feature = "qa-divide")))]
mod unified_divide;

pub struct App {
    tube_junction_weld: path_branch_weld::TubeJunctionWeld,
    pub(crate) document: Document,
    pub(crate) camera: Camera,
    pub(crate) viewport: Viewport,
    ui: UiState,
    tablet: Tablet,
    pressure: f32,
    touch: crate::touch::TouchInput,
    diagnostic_environment: crate::diagnostics::Environment,
    projection: projection::ProjectionState,
    fusion: fusion::FusionState,
    repair: repair::State,
    boolean: boolean::State,
    paths: paths::PathState,
    closing: bool,
    pending_native_layer_bake: Option<u64>,
    layer_ignore_strength_release: bool,
    use_native_project_dialogs: bool,
    native_project_dialog: Option<std::sync::mpsc::Receiver<native_project_dialog::Selection>>,
    texture_export_folder_dialog: Option<(
        bool,
        std::sync::mpsc::Receiver<native_project_dialog::Selection>,
    )>,
    mesh_job: Option<jobs::PendingMeshJob>,
    texture_exchange: Option<textures::ExchangeJob>,
    texture_set_export: Option<textures::SetExportJob>,
    map_export: Option<map_export::Job>,
    detail_bake: detail_bake::State,
    export_job: Option<
        crate::background_job::BackgroundJob<(
            std::path::PathBuf,
            crate::persistence::material_export::ExportBundle,
        )>,
    >,
    recovery: Option<crate::recovery::Recovery>,
    recovery_entries: Vec<crate::recovery::Entry>,
    recovery_error: Option<String>,
    preferences_path: Option<std::path::PathBuf>,
    saved_preferences: Preferences,
    preferences_changed: Option<std::time::Instant>,
    open_settings_windows: [bool; 3],
    frame_trace: Option<FrameTrace>,
}

struct FrameTrace {
    started: std::time::Instant,
    last_report: std::time::Instant,
    updates: u64,
    input_frames: u64,
    total_updates: u64,
    total_input_frames: u64,
    last_egui_frame: u64,
}

impl FrameTrace {
    fn new() -> Self {
        let started = std::time::Instant::now();
        Self {
            started,
            last_report: started,
            updates: 0,
            input_frames: 0,
            total_updates: 0,
            total_input_frames: 0,
            last_egui_frame: 0,
        }
    }

    fn record(&mut self, ctx: &egui::Context) {
        self.updates += 1;
        self.total_updates += 1;
        self.last_egui_frame = ctx.cumulative_frame_nr();
        if ctx.input(|input| !input.events.is_empty()) {
            self.input_frames += 1;
            self.total_input_frames += 1;
        }
        let elapsed = self.last_report.elapsed();
        if elapsed < std::time::Duration::from_secs(2) {
            return;
        }
        eprintln!(
            "CLAY_IDLE_FRAME_TRACE interval_ms={} app_updates={} input_frames={} egui_frame={}",
            elapsed.as_millis(),
            self.updates,
            self.input_frames,
            ctx.cumulative_frame_nr()
        );
        self.last_report = std::time::Instant::now();
        self.updates = 0;
        self.input_frames = 0;
    }

    fn finish(&self) {
        eprintln!(
            "CLAY_IDLE_FRAME_TRACE_TOTAL elapsed_ms={} app_updates={} input_frames={} egui_frame={}",
            self.started.elapsed().as_millis(),
            self.total_updates,
            self.total_input_frames,
            self.last_egui_frame
        );
    }
}

/// Poll a file or bake job without releasing its slot on a cancellation request.
/// The feature owns validation and commit, including stale-result checks.
fn poll_background<J, T>(
    ctx: &egui::Context,
    slot: &mut Option<J>,
    poll: impl FnOnce(&mut J) -> Option<Result<T, String>>,
) -> Option<(J, Result<T, String>)> {
    let Some(result) = poll(slot.as_mut()?) else {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        return None;
    };
    Some((slot.take().expect("polled occupied job slot"), result))
}

const BACKGROUND_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(33);
const PREFERENCE_SAVE_DELAY: std::time::Duration = std::time::Duration::from_millis(750);

fn include_repaint_delay(current: &mut Option<std::time::Duration>, delay: std::time::Duration) {
    *current = Some(current.map_or(delay, |current| current.min(delay)));
}

impl Default for App {
    fn default() -> Self {
        Self {
            document: Document::default(),

            tube_junction_weld: Default::default(),
            camera: Camera::default(),
            viewport: Viewport::default(),
            ui: UiState::default(),
            tablet: Tablet::new(),
            pressure: 1.,
            touch: Default::default(),
            diagnostic_environment: Default::default(),
            projection: Default::default(),
            fusion: Default::default(),
            repair: Default::default(),
            boolean: Default::default(),
            paths: Default::default(),
            closing: false,
            pending_native_layer_bake: None,
            layer_ignore_strength_release: false,
            use_native_project_dialogs: false,
            native_project_dialog: None,
            texture_export_folder_dialog: None,
            mesh_job: None,
            texture_exchange: None,
            texture_set_export: None,
            map_export: None,
            detail_bake: Default::default(),
            export_job: None,
            recovery: None,
            recovery_entries: Vec::new(),
            recovery_error: None,
            preferences_path: None,
            saved_preferences: Preferences::default(),
            preferences_changed: None,
            open_settings_windows: [false; 3],
            frame_trace: std::env::var_os("CLAY_IDLE_FRAME_TRACE").map(|_| FrameTrace::new()),
        }
    }
}
impl App {
    pub fn open_startup_project(&mut self, path: String, ctx: &egui::Context) {
        self.request(PendingAction::Open(path), ctx);
    }

    fn reset_touch_for_pen(&mut self, events: &[egui::Event]) {
        // Discard a finger gesture already in progress when the pen takes over.
        self.touch = Default::default();
        if events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                }
            )
        }) {
            self.viewport.start_pen_contact(&mut self.document);
        }
    }
    pub fn with_wgpu(state: &eframe::egui_wgpu::RenderState) -> Result<Self, String> {
        let mut app = Self::new();
        app.viewport.initialize_renderer(state)?;
        app.ui.detail_bake.canvas.initialize(state.target_format);
        let info = state.adapter.get_info();
        if app.frame_trace.is_some() {
            eprintln!(
                "CLAY_IDLE_FRAME_TRACE_ADAPTER backend={:?} adapter={} driver={} {}",
                info.backend, info.name, info.driver, info.driver_info
            );
        }
        app.diagnostic_environment.renderer = Some("wgpu".into());
        app.diagnostic_environment.backend = Some(format!("{:?}", info.backend));
        app.diagnostic_environment.gpu = Some(info.name);
        app.diagnostic_environment.driver = Some(format!("{} {}", info.driver, info.driver_info));
        Ok(app)
    }
    pub fn new() -> Self {
        let mut app = Self {
            use_native_project_dialogs: std::env::var_os("CLAY_IN_APP_PROJECT_DIALOG").is_none(),
            ..Self::default()
        };
        let path = preferences::path();
        if path.exists() {
            match preferences::load(&path) {
                Ok(prefs) => {
                    app.ui.preferences = prefs.clone();
                    app.saved_preferences = prefs;
                }
                Err(error) => app.ui.status = format!("Could not load preferences: {error}"),
            }
        }
        app.ui.detail_bake.options = app.ui.preferences.detail_bake.normal;
        app.ui.detail_bake.displacement = app.ui.preferences.detail_bake.displacement;
        let _ = app
            .document
            .set_history_retention(app.ui.preferences.history_retention);
        if let Err(error) = crate::sculpt::capacity::initialize(app.ui.preferences.mesh_capacity) {
            app.ui.status = error;
        }
        app.initialize_recovery(path.with_file_name("recovery"));
        app.preferences_path = Some(path);
        app.ui.initialize_startup_notice();
        app
    }
    fn handle_native_close_request(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.ui.projection.open {
            self.cancel_projection();
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.ui.fusion.open {
            self.cancel_fusion();
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.viewport.paths.active {
            let _ = self.dispatch_path(crate::command::PathCommand::Close);
        }
        if ctx.input(|i| i.viewport().close_requested())
            && (self.document.is_dirty() || self.native_project_dialog.is_some())
            && !self.closing
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.native_project_dialog.is_none() {
                self.request(PendingAction::Quit, ctx);
            }
        }
    }
    fn show_startup_notice(&mut self, ctx: &egui::Context) -> bool {
        if !self.ui.startup_notice_open {
            return false;
        }
        self.ui.startup_notice(ctx);
        if !self.ui.startup_notice_open {
            self.save_preferences();
            ctx.request_repaint();
        }
        // The Continue click must not reach the workspace in this frame.
        true
    }
    fn finish_parameter_input(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| !i.pointer.any_down() || !i.focused) {
            self.document.end_edit();
            if self.document.instance_preview_active()
                && !self.ui.instances.invalid
                && self
                    .document
                    .attached_array(self.document.active_model_index())
                    .is_some_and(|s| {
                        self.ui
                            .instances
                            .editor
                            .as_ref()
                            .is_none_or(|e| e.id == s.id)
                    })
                && !ctx.wants_keyboard_input()
                && let Err(error) = self.document.apply_instance_preview()
            {
                self.ui.status = error;
            }
        }
    }
    fn save_preferences(&mut self) {
        if !self.ui.search_has_reveal() {
            self.ui.preferences.sync_active_workspace();
        }
        let preferences = self.ui.preferences_for_save();
        if preferences == self.saved_preferences {
            return;
        }
        if let Some(path) = &self.preferences_path {
            match preferences::save(path, &preferences) {
                Ok(()) => {
                    self.saved_preferences = preferences;
                    self.preferences_changed = None;
                }
                Err(error) => {
                    self.ui.status = format!("Could not save preferences: {error}");
                    self.preferences_changed = Some(std::time::Instant::now());
                }
            }
        }
    }
    fn texture_export_running(&self) -> bool {
        self.map_export.is_some() || self.texture_set_export.is_some()
    }

    fn background_work_pending(&self) -> bool {
        self.tube_junction_weld.busy()
            || self.mesh_job.is_some()
            || self.export_job.is_some()
            || self.texture_exchange.is_some()
            || self.detail_bake.busy()
            || self.projection.has_worker()
            || self.fusion.has_worker()
            || self.boolean.has_worker()
            || self.paths.busy()
    }
    fn repaint_delay_for_pending_work(
        &self,
        ctx: &egui::Context,
        now: std::time::Instant,
    ) -> Option<std::time::Duration> {
        let mut delay = None;
        if self.background_work_pending()
            || self
                .recovery
                .as_ref()
                .is_some_and(crate::recovery::Recovery::needs_poll)
        {
            include_repaint_delay(&mut delay, BACKGROUND_POLL_INTERVAL);
        }
        if let Some(changed) = self.preferences_changed {
            include_repaint_delay(
                &mut delay,
                PREFERENCE_SAVE_DELAY.saturating_sub(now.saturating_duration_since(changed)),
            );
        }
        if !self.ui.recovery_open
            && self.recovery_ready(ctx)
            && let Some(recovery) = &self.recovery
            && let Some(until_due) = recovery.time_until_due(&self.ui.preferences.recovery, now)
        {
            include_repaint_delay(&mut delay, until_due);
        }
        delay
    }
    fn request_repaint_for_pending_work(&self, ctx: &egui::Context, now: std::time::Instant) {
        if let Some(delay) = self.repaint_delay_for_pending_work(ctx, now) {
            ctx.request_repaint_after(delay);
        }
    }
    /// Dialogs that take priority over viewport gestures, tool shortcuts and Zen.
    /// Explicit commands still use EditorPolicy for intent-specific exceptions.
    fn editor_dialog_open(&self) -> bool {
        let ui = &self.ui;
        ui.search_open()
            || ui.submodel_confirmation_open()
            || ui.pending.is_some()
            || ui.file_picker.is_some()
            || ui.recovery_open
            || ui.about_open
            || ui.diagnostics_open
            || ui.alphas.tube_picker_open()
            || ui.alphas.draft.is_some()
            || ui.alphas.overwrite.is_some()
            || ui.icon_capture_open()
    }

    /// Workspace shortcuts run before the search dialog updates its frame guard.
    /// Later input must also ignore the event that dismissed search.
    fn editor_input_blocked(&self) -> bool {
        self.editor_dialog_open()
            || self.ui.search_blocks_frame
            || self.ui.capturing.is_some()
            || self.ui.tool_change.is_some()
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input()
            || self.editor_input_blocked()
            || self.ui.viewport_controls.editor_open
            || self.ui.viewport_controls.arranging
        {
            return;
        }
        if self.ui.viewport_menu.context.is_some() && !self.ui.viewport_menu.pinned {
            return;
        }
        // Exact history chords win over quick-menu matching with hold modifiers
        // removed: Ctrl+Shift+Z is Redo, even though the chooser defaults to Z.
        for action in [Action::Undo, Action::Redo] {
            if let Some(binding) = self.ui.preferences.shortcut(&action).cloned() {
                let requested = ctx.input_mut(|input| {
                    let mut pressed = false;
                    input.events.retain(|event| {
                        let matches = Shortcut::from_event(event).as_ref() == Some(&binding);
                        pressed |= matches;
                        !matches
                    });
                    pressed
                });
                if requested {
                    self.execute_action(action, ctx);
                    return;
                }
            }
        }
        let visibility = self.temporary_visibility_active(ctx)
            || self.temporary_slice_active(ctx)
            || self.temporary_component_selection_active(ctx);
        let masking = self.temporary_mask_requested(ctx);
        let mask_binding = self.temporary_mask_binding(ctx).clone();
        for action in [
            Action::ViewportContextMenu,
            Action::MaskVisibilityMenu,
            Action::TransformMenu,
        ] {
            let binding = self.ui.preferences.shortcut(&action).cloned();
            let open_menu = binding.is_some_and(|binding| {
                ctx.input_mut(|input| {
                    let mut found = false;
                    input.events.retain(|event| {
                        let matches = Shortcut::from_event(event).is_some_and(|mut shortcut| {
                            // Alt reverses a held selection; it must not block its chooser.
                            if (visibility || masking) && !binding.alt {
                                shortcut.alt = false;
                            }
                            shortcut == binding
                                || (visibility
                                    && self
                                        .ui
                                        .preferences
                                        .visibility_hold
                                        .matches_shortcut(&shortcut, &binding))
                                || (masking && mask_binding.matches_shortcut(&shortcut, &binding))
                        });
                        found |= matches && !matches!(event, egui::Event::Key { repeat: true, .. });
                        !matches
                    });
                    found
                })
            });
            if open_menu {
                self.open_quick_menu(ctx, action);
                return;
            }
        }
        if visibility && let Some(key) = &self.ui.preferences.visibility_hold.key {
            ctx.input_mut(|input| {
                input.events.retain(|event| {
                    Shortcut::from_event(event).is_none_or(|shortcut| &shortcut.key != key)
                })
            });
        }
        if masking
            || self.temporary_slice_active(ctx)
            || self.temporary_component_selection_active(ctx)
        {
            return;
        }
        for action in self.ui.preferences.actions(ctx) {
            // Plain Tab belongs to focus traversal outside the viewport.
            if action == Action::ToggleZen
                && self.ui.preferences.shortcut(&action)
                    == Some(&Shortcut::new(egui::Key::Tab, egui::Modifiers::NONE))
            {
                continue;
            }
            self.execute_action(action, ctx);
            if self.ui.pending.is_some() || self.ui.file_picker.is_some() {
                break;
            }
        }
    }

    pub(super) fn show_brush_panel(
        &mut self,
        ctx: &egui::Context,
        tablet_status: &str,
        pressure: f32,
    ) -> Vec<Command> {
        let editor = &mut self.viewport.paths;
        if editor.active
            && editor.tube.is_some()
            && editor.brush.is_some()
            && self.ui.tool_change.is_none()
        {
            self.ui.brush_panel_with_tube(
                ctx,
                &self.document,
                tablet_status,
                pressure,
                &self.camera,
                Some(crate::ui::paths::TubeSidebar {
                    editor,
                    state: &mut self.paths,
                }),
            )
        } else {
            self.ui
                .brush_panel(ctx, &self.document, tablet_status, pressure, &self.camera)
        }
    }

    pub(crate) fn show_viewport(&mut self, ui: &mut egui::Ui) {
        let settings_windows = [
            self.ui.settings_open,
            self.ui.mesh_capacity_open,
            self.ui.layout_open,
        ];
        let opened_settings = settings_windows
            .iter()
            .zip(self.open_settings_windows)
            .any(|(&open, was_open)| open && !was_open);
        self.open_settings_windows = settings_windows;
        if opened_settings {
            // Opening a window interrupts the current gesture, but leaves the
            // viewport available for fresh input while ordinary settings stay open.
            self.viewport.cancel(&mut self.document);
            self.viewport.wait_for_release();
        }
        self.ui.preferences.lighting.install(ui.ctx());
        crate::viewport::set_wire_active_only(ui.ctx(), self.ui.wire_active_only);
        let previous = self.document.display_revision();
        self.document
            .set_keep_inactive_levels(self.ui.preferences.keep_inactive_levels);
        if self.document.display_revision() != previous {
            self.viewport
                .refresh_modifier_display(&self.document, previous);
        }
        crate::viewport::set_flat_shading(ui.ctx(), self.ui.flat_shading);
        if self.ui.render_scene.transition() {
            self.viewport.cancel_preserving_draft(&mut self.document);
            self.viewport.wait_for_release();
        }
        if self.ui.render_scene.enabled {
            let blocked = self.editor_input_blocked() || egui::Popup::is_any_open(ui.ctx());
            self.ui.viewport_menu.viewport_rect = Some(ui.available_rect_before_wrap());
            self.ui.render_scene.draw(
                ui,
                &self.document,
                &self.viewport,
                &mut self.camera,
                &self.ui.preferences,
                blocked,
            );
            return;
        }
        self.repair_window(ui.ctx());
        self.boolean_preview(ui.ctx());
        if self.ui.boolean_enabled {
            self.viewport
                .boolean_notice
                .clone_from(&self.ui.boolean_notice);
        }
        let mask_consumes_escape = self.update_temporary_mask(ui);
        self.ui.viewport_menu.viewport_rect = Some(ui.available_rect_before_wrap());
        if !ui.input(|i| self.ui.preferences.visibility_hold.active(i)) {
            self.ui.viewport_menu.suppress_visibility = false;
        }
        let menu_was_open = self.ui.viewport_menu.context.is_some();
        self.show_viewport_menu(ui.ctx());
        let mut temporary_components = self.temporary_component_selection_active(ui.ctx());
        if !menu_was_open && temporary_components && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.ui.viewport_menu.suppress_visibility = true;
            temporary_components = false;
            ui.input_mut(|i| {
                i.events.retain(|event| {
                    !matches!(
                        event,
                        egui::Event::Key {
                            key: egui::Key::Escape,
                            ..
                        }
                    )
                })
            });
        }
        if self.ui.viewport_menu.components_were_active != temporary_components {
            let was_dragging = self.viewport.session.gesture.is_some();
            self.viewport.cancel(&mut self.document);
            if was_dragging || (!temporary_components && ui.input(|i| i.pointer.primary_down())) {
                self.viewport.wait_for_release();
            }
        }
        self.ui.viewport_menu.components_were_active = temporary_components;
        let mut temporary_visibility = self.temporary_visibility_active(ui.ctx());
        if !menu_was_open && temporary_visibility && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.ui.viewport_menu.suppress_visibility = true;
            temporary_visibility = false;
            self.viewport.cancel(&mut self.document);
            self.viewport.wait_for_release();
            ui.input_mut(|i| {
                i.events.retain(|event| {
                    !matches!(
                        event,
                        egui::Event::Key {
                            key: egui::Key::Escape,
                            ..
                        }
                    )
                });
            });
        }
        if self.ui.viewport_menu.visibility_was_active && !temporary_visibility {
            self.viewport.cancel(&mut self.document);
            self.viewport.wait_for_release();
        }
        self.ui.viewport_menu.visibility_was_active = temporary_visibility;
        let mut temporary_slice = self.temporary_slice_active(ui.ctx());
        if !menu_was_open && temporary_slice && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.ui.viewport_menu.suppress_visibility = true;
            temporary_slice = false;
            ui.input_mut(|i| {
                i.events.retain(|event| {
                    !matches!(
                        event,
                        egui::Event::Key {
                            key: egui::Key::Escape,
                            ..
                        }
                    )
                })
            });
        }
        if self.ui.viewport_menu.slice_was_active != temporary_slice {
            let was_dragging = self.viewport.session.gesture.is_some();
            self.viewport.cancel(&mut self.document);
            if was_dragging || (!temporary_slice && ui.input(|i| i.pointer.primary_down())) {
                self.viewport.wait_for_release();
            }
        }
        self.ui.viewport_menu.slice_was_active = temporary_slice;

        self.paths.viewport_size = Some(ui.available_size());
        self.sync_path_brush_radius();
        self.show_tool_change(ui.ctx());
        if self.ui.tool_change.is_none() {
            self.show_paths(ui);
            self.ui.viewport_menu.viewport_rect = Some(ui.available_rect_before_wrap());
            self.paths.viewport_size = Some(ui.available_size());
            self.sync_path_brush_radius();
        }
        if !self.editor_input_blocked()
            && self.ui.projection.open
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.cancel_projection();
        }
        if !self.editor_input_blocked()
            && self.ui.fusion.open
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.cancel_fusion();
        }
        if let Some(id) = self.viewport.session.guided.used_path.take() {
            self.paths.selected_path = Some(id);
        }
        self.ui.edges.selected = self.viewport.selected_edges(&self.document).to_vec();
        if self.ui.file_picker.is_none()
            && self.ui.edges.selecting
            && !mask_consumes_escape
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.ui.edges.selecting = false;
            self.viewport.cancel(&mut self.document);
            self.viewport.wait_for_release();
        }
        self.viewport.modeling.sync(&self.document);
        self.ui.modeling.count = self.viewport.modeling.selection().len();
        self.ui.modeling.symmetry_error =
            self.viewport.modeling.symmetry_error().map(str::to_owned);
        self.ui.modeling.selection_undo = self
            .viewport
            .modeling
            .can_restore_selection(&self.document, SelectionHistoryStep::Undo);
        self.ui.modeling.selection_redo = self
            .viewport
            .modeling
            .can_restore_selection(&self.document, SelectionHistoryStep::Redo);
        self.ui.modeling.preview_amount = self.viewport.modeling.preview_amount();
        self.ui.modeling.boundary_preview_ready = self.viewport.modeling.boundary_preview_ready(
            &self.document,
            self.ui.modeling.protect_mask,
            self.ui.modeling.new_group,
        );
        self.ui.modeling.boundary_preview_summary = self
            .ui
            .modeling
            .boundary_preview_ready
            .then(|| {
                self.viewport
                    .modeling
                    .boundary_preview_summary()
                    .map(str::to_owned)
            })
            .flatten();
        self.ui.modeling.boundary_show_opening = self.viewport.modeling.boundary_show_opening();
        self.ui.modeling.snap_active = self.viewport.modeling.snap_active();
        self.ui.modeling.snap_ready = self.viewport.modeling.snap_ready();
        self.ui.modeling.snap_hint = self.viewport.modeling.snap_hint();
        if self.ui.file_picker.is_none()
            && self.ui.modeling.active
            && !mask_consumes_escape
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            if !self.viewport.modeling.dragging()
                && self.viewport.modeling.fuse_contact_preview().is_none()
                && !self.viewport.modeling.snap_active()
                && !self.ui.modeling.boundary_preview_ready
            {
                self.ui.modeling.active = false;
            }
            self.viewport.cancel(&mut self.document);
            self.viewport.wait_for_release();
        }
        let (confirmation_commands, editor_rect) = self.ui.submodel_confirmation(ui.ctx());
        for command in confirmation_commands {
            self.dispatch(command, ui.ctx());
        }
        let enabled = !opened_settings
            && !self.editor_input_blocked()
            && !self.ui.customization.popup_blocks_viewport
            && self.ui.customization.popup_menu.is_none()
            && !self.ui.viewport_menu.consumed_input
            && !(self.ui.viewport_menu.context.is_some()
                && ui
                    .ctx()
                    .pointer_hover_pos()
                    .is_some_and(|p| self.ui.viewport_menu.rect.is_some_and(|r| r.contains(p))))
            && self.mesh_job.is_none();
        if enabled
            && self.ui.arrange_references
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.arrange_references(false);
        }
        if enabled {
            // Native file drops target the window. Desktop drag protocols do not
            // necessarily update the normal pointer position (or supply one at all).
            // Consume each drop once, including when egui requests another layout pass.
            for file in ui.input_mut(|i| std::mem::take(&mut i.raw.dropped_files)) {
                self.dispatch(Command::AddReference(file), ui.ctx());
            }
        }
        if enabled
            && self.ui.slice_active
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.dispatch(Command::SliceTool(false), ui.ctx());
            // Releasing a cancelled cut must not start a sculpt stroke.
            self.viewport.wait_for_release();
        }
        let (commands, toolbar_rect) = if self.viewport.editing_modifiers() {
            (Vec::new(), None)
        } else {
            self.ui
                .transform_toolbar(ui.ctx(), ui.available_rect_before_wrap(), enabled)
        };
        for command in commands {
            self.dispatch(command, ui.ctx());
        }
        // A toolbar click must never also grab a handle or place an Action Line.
        let over_editor = editor_rect.is_some_and(|rect| {
            ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)))
        });
        let over_toolbar = toolbar_rect.is_some_and(|rect| {
            ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)))
        });
        let navigation_rect = ui.available_rect_before_wrap();
        self.viewport.navigation_rect = Some(navigation_rect);
        let mut controls = self.ui.viewport_controls(
            ui.ctx(),
            navigation_rect,
            &self.document,
            enabled
                && self.viewport.session.gesture.is_none()
                && !self.viewport.modeling.dragging(),
            toolbar_rect,
        );
        for command in controls.commands {
            self.dispatch(command, ui.ctx());
        }
        for (kind, delta) in controls.navigation {
            use crate::preferences::ViewportControlKind;
            match kind {
                ViewportControlKind::Pan => self.camera.pan += delta,
                ViewportControlKind::Zoom => self.camera.zoom_drag(delta),
                ViewportControlKind::Orbit => self.camera.orbit(delta),
                ViewportControlKind::Roll => self.camera.roll_drag(delta),
                ViewportControlKind::Action(_) => unreachable!(),
            }
        }
        let (camera_commands, camera_window_blocks) =
            self.ui
                .camera_window(ui.ctx(), &self.document, &self.camera);
        controls.blocks_viewport |= camera_window_blocks;
        for command in camera_commands {
            self.dispatch(command, ui.ctx());
        }
        let light_input = self.ui.light_controls.show(
            ui.ctx(),
            navigation_rect,
            &self.camera,
            &mut self.ui.preferences.lighting,
            enabled && !controls.blocks_viewport && self.viewport.session.gesture.is_none(),
        );
        self.ui.preferences.lighting.install(ui.ctx());
        let selected = self.ui.brush_index_for_context(&self.document, ui.ctx());
        let rect = ui.available_rect_before_wrap();
        let touch = self.touch.update(
            ui,
            &self.ui.preferences.touch,
            &mut self.camera,
            enabled
                && !self.ui.viewport_controls.arranging
                && !self.ui.viewport_controls.editor_open
                && self.viewport.session.gesture.is_none()
                && !self.viewport.modeling.dragging(),
            |pos| {
                rect.contains(pos)
                    && ui.ctx().layer_id_at(pos) == Some(ui.layer_id())
                    && !toolbar_rect.is_some_and(|r| r.contains(pos))
                    && !editor_rect.is_some_and(|r| r.contains(pos))
            },
        );
        for action in touch.actions {
            self.dispatch(Command::Action(action), ui.ctx());
        }
        self.capture_diagnostic_context(ui.ctx());
        let density_enabled = self.ui.projection.open
            && self.ui.projection.mode == crate::ui::SurfaceMode::Retopology
            && !self.ui.projection.busy;
        let density_paint = density_enabled
            .then_some(self.ui.projection.density_paint)
            .flatten();
        self.viewport.session.density_paint = density_paint.map(|mode| {
            (
                mode,
                self.ui.projection.density_radius,
                self.ui.projection.density_brush_strength,
            )
        });
        let show_density = density_paint.is_some()
            || (density_enabled
                && self.ui.projection.show_weights
                && self.projection.draft.is_none());
        if show_density {
            let revision = self.document.display_revision();
            if self
                .projection
                .density_display
                .as_ref()
                .is_none_or(|(r, _)| *r != revision)
            {
                self.projection.density_display = Some((
                    revision,
                    std::sync::Arc::new(self.document.mesh().density_overlay()),
                ));
            }
        } else {
            self.projection.density_display = None;
        }
        if !self.panels_draft_current() {
            self.invalidate_panel_preview();
        }
        self.sync_panel_outlines();
        self.viewport.session.projection_preview = self
            .paths
            .preview_mesh
            .clone()
            .or_else(|| {
                self.projection
                    .density_display
                    .as_ref()
                    .map(|(_, mesh)| mesh.clone())
            })
            .or_else(|| {
                self.projection
                    .draft
                    .as_ref()
                    .filter(|d| d.revision == self.document.display_revision())
                    .filter(|_| {
                        self.ui.projection.mode != crate::ui::SurfaceMode::Relaxation
                            || !self.ui.projection.show_adjustment_original
                    })
                    .map(|d| d.mesh.clone())
            })
            .or_else(|| {
                self.projection
                    .panel_display
                    .as_ref()
                    .filter(|d| d.revision == self.document.display_revision())
                    .map(|d| d.mesh.clone())
            });
        self.viewport.session.projection_mode =
            self.ui.projection.open || self.ui.fusion.open || self.tube_junction_weld.active();
        let layout_preview = self.ui.projection.open
            && self.ui.projection.mode == crate::ui::SurfaceMode::Retopology;
        self.viewport.session.retopology_guides = match &self.ui.projection.report {
            Some(crate::ui::SurfaceReport::Retopology { guides, .. })
                if layout_preview && !self.ui.projection.hide_flow_guide && !guides.is_empty() =>
            {
                Some(guides.clone())
            }
            _ => None,
        };
        self.viewport.session.retopology_selection = (layout_preview
            && !self.ui.projection.hide_flow_guide
            && self.viewport.session.retopology_guides.is_none())
        .then(|| {
            (
                self.ui.projection.flow_paths.clone(),
                self.ui.projection.layout.guide_plane(),
            )
        });
        if layout_preview
            && !self.ui.projection.hide_flow_guide
            && self.ui.projection.report.is_none()
            && self.ui.projection.group_loops().next().is_some()
        {
            self.viewport.session.retopology_guides = Some(self.ui.projection.group_overlay());
        }
        self.viewport
            .set_join_preview(self.fusion.display.clone().or_else(|| {
                self.projection
                    .draft
                    .as_ref()
                    .and_then(|d| d.display.clone())
                    .or_else(|| {
                        self.projection
                            .panel_display
                            .as_ref()
                            .filter(|d| d.revision == self.document.display_revision())
                            .and_then(|d| d.display.clone())
                    })
            }));
        self.viewport.session.show_join_patch = self.ui.fusion.show_patch;
        self.viewport.session.show_join_removed = self.ui.fusion.show_removed;
        self.viewport.session.guided.enabled = self.ui.guide_paths
            && !self.ui.mask_active
            && !temporary_visibility
            && !temporary_slice
            && !temporary_components;
        self.viewport.session.guided.path_starts_only = self.ui.path_starts_only;
        self.viewport.session.visibility_hold = Some(if !temporary_visibility {
            Default::default()
        } else {
            self.ui.preferences.visibility_hold.clone()
        });
        self.ui.materials.sampling &= self.ui.paint_input_index(&self.document).is_some();
        if self.ui.materials.sampling && !self.viewport.sample_colour {
            self.viewport.cancel(&mut self.document);
        }
        self.viewport.sample_colour = self.ui.materials.sampling;
        self.viewport.size_preview = self
            .ui
            .brush_size_preview
            .filter(|(frame, _)| *frame == ui.ctx().cumulative_frame_nr())
            .and_then(|(_, index)| self.document.brushes().get(index).cloned());
        if std::mem::take(&mut self.ui.instances.stop_placing)
            && let Some(mut brush) = self.viewport.object_brush.take()
        {
            brush.cancel(&mut self.document);
            if let Err(error) = self.remember_object_options() {
                self.ui.status = error;
            }
        }
        self.viewport.capture_axes = (self.ui.instances.capture_frame
            == Some(ui.ctx().cumulative_frame_nr())
            && self.document.active_visible())
        .then_some((
            self.ui.instances.pivot,
            self.ui.instances.forward,
            self.ui.instances.up,
        ));
        if let Some(brush) = &mut self.viewport.object_brush
            && !brush.stroking()
        {
            brush.options = self.ui.instances.brush;
        }
        let attached = self
            .document
            .attached_array(self.document.active_model_index())
            .map(|s| s.id);
        if attached != self.ui.instances.followed_array {
            self.ui.instances.followed_array = attached;
            self.ui.instances.array_edit = attached.is_some();
            self.ui.instances.array_layer = 0;
        }
        let legacy_preview = self.document.instance_preview_active()
            && self
                .ui
                .instances
                .editor
                .as_ref()
                .is_some_and(|s| Some(s.id) != attached);
        self.viewport.array_layer = (self.ui.instances.array_edit
            && !legacy_preview
            && !self.document.editing_array_source()
            && self.document.selected_instance.is_none())
        .then_some(self.ui.instances.array_layer);
        self.viewport.path_thickness.configure(
            self.ui
                .instances
                .editor
                .as_ref()
                .filter(|_| self.ui.instances.inline_thickness && !self.ui.instances.invalid)
                .map(|set| set.id)
                .filter(|&id| {
                    self.document
                        .selected_instance
                        .is_none_or(|(owner, _)| owner != id)
                }),
            self.ui.instances.thickness_path_points,
            self.ui.instances.thickness_sections,
        );
        let instance_editor = if let Some(id) = attached.filter(|_| !legacy_preview) {
            (self.ui.instances.array_edit
                || self.document.editing_array_source()
                || self.document.selected_instance.is_some())
            .then_some(id)
        } else {
            self.ui.instances.editor.as_ref().map(|s| s.id)
        };
        let selected_mask =
            selected.is_some_and(|i| self.document.brushes()[i].kind == crate::sculpt::Kind::Mask);
        let clear_available = self.document.primitive().is_none() && self.document.active_visible();
        self.sync_repair_view();
        self.viewport.show(
            ui,
            &mut self.document,
            &mut self.camera,
            ViewportOptions {
                instance_editor: instance_editor
                    .filter(|_| !temporary_slice && !temporary_components),
                edge_select: self.ui.edges.selecting
                    && !temporary_visibility
                    && !self.ui.mask_active
                    && !temporary_slice
                    && !temporary_components,
                region_projection: temporary_components.then_some(self.ui.modeling.projection),
                modeling: self
                    .ui
                    .modeling
                    .active
                    .then_some(self.ui.modeling.options())
                    .filter(|_| {
                        !temporary_visibility
                            && !self.ui.mask_active
                            && !temporary_slice
                            && !temporary_components
                    }),
                arrange_references: self.ui.arrange_references,
                references_visible: self.ui.references_visible,
                slice: (self.ui.slice_active || temporary_slice)
                    .then_some(self.ui.slice_options)
                    .filter(|_| !temporary_visibility),
                select: if temporary_slice {
                    None
                } else if temporary_visibility {
                    Some(if self.ui.preferences.visibility_vertex_group {
                        crate::viewport::SelectionTool::VertexGroup(
                            crate::viewport::VertexGroupTool::Visibility {
                                hide: self.ui.preferences.visibility_selection.hide,
                            },
                        )
                    } else {
                        self.ui.preferences.visibility_selection.tool()
                    })
                } else if self.ui.mask_active {
                    if self.ui.preferences.mask_vertex_group {
                        Some(crate::viewport::SelectionTool::VertexGroup(
                            crate::viewport::VertexGroupTool::Mask {
                                erase: self.ui.preferences.mask_preset.erase,
                            },
                        ))
                    } else {
                        self.ui.preferences.mask_preset.selection_tool()
                    }
                } else if temporary_components {
                    if self.ui.preferences.component_vertex_group {
                        Some(crate::viewport::SelectionTool::VertexGroup(
                            crate::viewport::VertexGroupTool::Components {
                                mode: self.ui.modeling.mode,
                                change: self.ui.preferences.component_region_change,
                                protect: self.ui.modeling.protect_mask,
                            },
                        ))
                    } else {
                        Some(crate::viewport::SelectionTool::Region(
                            crate::viewport::RegionTool {
                                shape: self.ui.preferences.component_region_shape,
                                through: self.ui.preferences.component_select_through,
                                flip: false,
                                operation: crate::viewport::RegionOperation::Components {
                                    mode: self.ui.modeling.mode,
                                    change: self.ui.preferences.component_region_change,
                                    protect: self.ui.modeling.protect_mask,
                                },
                            },
                        ))
                    }
                } else if matches!(
                    self.ui.selection_tool,
                    Some(crate::viewport::SelectionTool::Visibility(_))
                ) {
                    Some(if self.ui.preferences.visibility_vertex_group {
                        crate::viewport::SelectionTool::VertexGroup(
                            crate::viewport::VertexGroupTool::Visibility {
                                hide: self.ui.preferences.visibility_selection.hide,
                            },
                        )
                    } else {
                        self.ui.preferences.visibility_selection.tool()
                    })
                } else {
                    self.ui.selection_tool
                },
                slice_path_mode: self.ui.slice_path_mode,
                transform_mode: if temporary_visibility || temporary_slice || temporary_components {
                    crate::viewport::TransformMode::Sculpt
                } else {
                    self.ui.transform_mode
                },
                transform_operation: self.ui.transform_operation,
                transform_space: self.ui.transform_space,
                edit_gizmo: self.ui.edit_gizmo,
                invert_context: if self.ui.transform_mode != crate::viewport::TransformMode::Sculpt
                    || self.ui.slice_active
                    || temporary_slice
                    || temporary_components
                {
                    None
                } else if temporary_visibility
                    || (!self.ui.mask_active
                        && matches!(
                            self.ui.selection_tool,
                            Some(
                                crate::viewport::SelectionTool::Visibility(_)
                                    | crate::viewport::SelectionTool::Rectangle
                                    | crate::viewport::SelectionTool::Lasso
                            )
                        ))
                {
                    Some(crate::viewport::ModifierTap::Visibility)
                } else if self.ui.mask_active
                    || matches!(
                        self.ui.selection_tool,
                        Some(
                            crate::viewport::SelectionTool::MaskLasso
                                | crate::viewport::SelectionTool::MaskLassoOperation { .. }
                                | crate::viewport::SelectionTool::MaskLine { .. }
                        )
                    )
                    || selected_mask
                {
                    Some(crate::viewport::ModifierTap::Mask)
                } else {
                    None
                },
                clear_context: if self.ui.transform_mode != crate::viewport::TransformMode::Sculpt
                    || !clear_available
                    || self.ui.slice_active
                    || temporary_slice
                    || self.ui.paths_active
                    || self.viewport.paths.active
                    || self.ui.arrange_references
                    || instance_editor.is_some()
                {
                    None
                } else if temporary_visibility {
                    Some(crate::viewport::ModifierTap::ClearVisibility)
                } else if self.ui.mask_active {
                    Some(crate::viewport::ModifierTap::ClearMask)
                } else if temporary_components {
                    Some(crate::viewport::ModifierTap::ClearSelection)
                } else {
                    match self.ui.preferences.selection_mode {
                        preferences::SelectionMode::Mask => {
                            Some(crate::viewport::ModifierTap::ClearMask)
                        }
                        preferences::SelectionMode::Visibility => {
                            Some(crate::viewport::ModifierTap::ClearVisibility)
                        }
                        preferences::SelectionMode::Components if self.ui.modeling.active => {
                            Some(crate::viewport::ModifierTap::ClearSelection)
                        }
                        _ => None,
                    }
                },
                boolean_enabled: self.ui.boolean_enabled,
                open_modifiers: std::mem::take(&mut self.ui.open_modifiers),
                cage_axis: self.ui.cage_axis,
                cage_rotation: self.ui.cage_rotation,
                respect_mask: self.ui.respect_transform_mask,
                selected,
                temporary_mask: self.ui.mask_active,
                mask_erase: self.ui.preferences.mask_preset.erase ^ ui.input(|i| i.modifiers.alt),
                pressure: self.pressure,
                wire: self.ui.wire || (layout_preview && !show_density),
                wire_mode: self.ui.wire_mode,
                wire_triangles: self.ui.wire_triangles && !layout_preview,
                show_polygroups: self.ui.show_polygroups && !show_density,
                backface_opacity: if self.ui.show_backfaces {
                    self.ui.backface_opacity
                } else {
                    0.
                },
                show_guides: self.ui.show_symmetry_guides,
                guide_opacity: self.ui.guide_opacity,
                enabled: enabled
                    && !touch.blocks_pointer
                    && !controls.blocks_viewport
                    && !light_input
                    && (self.viewport.session.guided.dragging()
                        || (!over_toolbar
                            && !over_editor
                            && !self.ui.pointer_over_pinned_menu(ui.ctx()))),
                inline_controls_enabled: enabled
                    && !self.ui.viewport_controls.arranging
                    && !self.ui.viewport_controls.editor_open,
                reverse: if self.ui.mask_active {
                    preferences::Hold::Disabled
                } else {
                    self.ui.preferences.reverse
                },
                zoom_hold: if (self.ui.mask_active && !self.ui.preferences.mask_vertex_group)
                    || temporary_slice
                    || (temporary_components && !self.ui.preferences.component_vertex_group)
                {
                    preferences::Hold::Disabled
                } else {
                    self.ui.preferences.zoom_hold
                },
                pan_hold: if (self.ui.mask_active && !self.ui.preferences.mask_vertex_group)
                    || temporary_slice
                    || (temporary_components && !self.ui.preferences.component_vertex_group)
                {
                    preferences::Hold::Disabled
                } else {
                    self.ui.preferences.pan_hold
                },
            },
        );
        self.ui.modifier_history = self.viewport.modifier_counts();
        self.ui.last_deformation = self
            .document
            .mesh_settings()
            .deformations
            .as_ref()
            .and_then(|s| s.edits.last())
            .map(|m| m.tool);
        self.commit_path_gesture(ui.ctx());
        if self.ui.instances.placing && self.viewport.object_brush.is_none() {
            self.ui.instances.group = None;
            self.ui.instances.asset = None;
        }
        self.ui.instances.placing = self.viewport.object_brush.is_some();
        if std::mem::take(&mut self.viewport.array_selected) {
            self.ui.instances.array_edit = true;
        }
        if let Some(edit) = self.viewport.gizmo_edit_requested.take() {
            self.dispatch(Command::EditGizmo(edit), ui.ctx());
        }
        if let Some(command) = self.viewport.array_command.take() {
            self.dispatch(Command::Instances(command), ui.ctx());
        }
        if let Some(set) = self
            .viewport
            .copy_move
            .updated
            .take()
            .or_else(|| self.viewport.path_thickness.updated.take())
        {
            self.ui.instances.editor = Some(set);
            self.ui.instances.invalid = false;
        }
        self.ui.materials.sampling = self.viewport.sample_colour;
        let sampled = self.viewport.sampled_material.take().or_else(|| {
            self.viewport.sampled_colour.take().map(|colour| {
                let mut material = self.document.brushes()[self.ui.selected].material.clone();
                material.base_color = colour;
                material
            })
        });
        self.viewport.sampled_colour = None;
        if let Some(sampled) = sampled
            && let Err(error) = self.sample_surface_material(sampled)
        {
            self.ui.status = error;
        }
        self.ui.edges.selected = self.viewport.selected_edges(&self.document).to_vec();
        if self.ui.mask_active || temporary_visibility {
            self.viewport
                .modeling
                .accept_attribute_revision(&self.document);
        }
        if self.ui.mask_active {
            self.paint_temporary_mask_status(ui);
        }
        self.ui.modeling.count = self.viewport.modeling.selection().len();
        self.ui.modeling.selection_undo = self
            .viewport
            .modeling
            .can_restore_selection(&self.document, SelectionHistoryStep::Undo);
        self.ui.modeling.selection_redo = self
            .viewport
            .modeling
            .can_restore_selection(&self.document, SelectionHistoryStep::Redo);
        if temporary_visibility {
            let rect = self.ui.viewport_menu.viewport_rect.unwrap_or(ui.max_rect());
            let galley = ui.painter().layout(
                format!(
                    "Selection · Visibility · {} · {}{} · hold {} · tool menu {}",
                    self.ui.preferences.visibility_selection.shape.label(),
                    if self.ui.preferences.visibility_selection.hide ^ ui.input(|i| i.modifiers.alt)
                    {
                        "Hide"
                    } else {
                        "Isolate"
                    },
                    if self.ui.preferences.visibility_selection.flip {
                        " (flipped)"
                    } else {
                        ""
                    },
                    self.ui.preferences.visibility_hold.label(),
                    self.ui
                        .preferences
                        .shortcut(&Action::MaskVisibilityMenu)
                        .map_or("Unbound".into(), |s| s.label())
                ),
                egui::FontId::proportional(14.),
                egui::Color32::WHITE,
                (rect.width() - 172.).max(120.),
            );
            ui.painter().galley(
                rect.left_top() + egui::vec2(12., 42.),
                galley,
                egui::Color32::WHITE,
            );
        }
        self.ui.modeling.can_repeat = self.viewport.modeling.last_edit.is_some();
        self.ui.modeling.repeat_label =
            self.viewport.modeling.last_edit.map_or(String::new(), |o| {
                format!("{} · {:.3}", o.tool.label(), o.amount)
            });
        if let Some(amount) = self.viewport.modeling.requested_amount.take() {
            self.ui.modeling.amount = amount;
        }
        if let Some(direction) = self.viewport.modeling.requested_direction.take() {
            self.ui.modeling.transform_direction = direction;
        }
        if let Some(count) = self.viewport.modeling.requested_loop_count.take() {
            self.ui.modeling.loop_count = count;
        }
        if let Some(index) = self.viewport.reference_selection() {
            self.ui.selected_reference = index;
        }
        if let Some(operation) = self.viewport.completed_slice.take()
            && let Err(error) = self.start_mesh_job(operation)
        {
            self.ui.status = error;
        }
        if let Some(notice) = self.viewport.modeling.notice.take() {
            self.ui.status = notice.into();
        }
        if let Some(status) = self.viewport.status.take() {
            self.ui.status = status;
        }
    }
}
impl App {
    /// Workspace rendering is shared by the desktop update and interaction regressions.
    fn workspace_ui(&mut self, ctx: &egui::Context) {
        // Native egui menus observe Escape without consuming it. Dismiss the
        // popup before previews, shortcuts or the viewport see the same key.
        if egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            egui::Popup::close_all(ctx);
        }
        if self.pending_native_layer_bake.is_none() {
            self.workspace_shortcuts(ctx);
        }
        self.show_native_layer_bake(ctx);
        self.ui.search_blocks_frame = self.ui.search_open();
        let mut search_commands = Vec::new();
        self.ui
            .search_dialog(ctx, &self.document, &mut search_commands);
        if self.ui.search_blocks_frame && !self.ui.search_open() {
            self.viewport.wait_for_release();
        }
        for command in search_commands {
            self.dispatch(command, ctx);
        }
        // Reserve the return controls before floating destinations choose a position.
        self.ui.search_reveal_banner(ctx);
        if !self.ui.zen_mode {
            for command in self.ui.toolbar(ctx, &self.document, &self.camera) {
                self.dispatch(command, ctx);
            }
        } else {
            self.zen_toolbar(ctx);
        }
        let short = UiState::short_workspace(ctx);
        if (!self.ui.zen_mode && !short) || (short && self.ui.has_operation_notice()) {
            self.ui.status_bar(ctx);
        }
        let mut status_commands = Vec::new();
        egui::TopBottomPanel::bottom("operation_status").show(ctx, |ui| {
            self.ui
                .operation_status(ui, &self.document, &mut status_commands, short);
        });
        for command in status_commands {
            self.dispatch(command, ctx);
        }
        if self.ui.zen_mode {
            // Zen hides fixed shelves, not an explicitly requested transient menu.
            for command in self.ui.custom_shortcut_surface(ctx, &self.document) {
                self.dispatch(command, ctx);
            }
        } else {
            for command in self.ui.custom_surfaces(ctx, &self.document) {
                self.dispatch(command, ctx);
            }
            for command in self.show_brush_panel(ctx, &self.tablet.status(), self.pressure) {
                self.dispatch(command, ctx);
            }
        }
        if self.ui.tool_change.is_none() {
            for command in self.ui.projection_window(ctx, &self.document, &self.camera) {
                self.dispatch(command, ctx);
            }
            for command in self.ui.fusion_window(ctx, &self.document) {
                self.dispatch(command, ctx);
            }
        }
        for command in self.ui.detail_bake_window(ctx, &self.document) {
            self.dispatch(command, ctx);
        }
        for command in self.ui.uv_window(
            ctx,
            &self.document,
            &self.viewport.modeling.selected_faces(),
        ) {
            self.dispatch(command, ctx);
        }
        self.viewport.set_texture_exposure(if self.ui.uv.open {
            self.ui.uv.exposure
        } else {
            0.
        });
        self.viewport
            .set_uv_checker(self.ui.uv.open && self.ui.uv.checker);
        self.viewport
            .set_inspection_mode(self.ui.preferences.paint_inspection);
        self.ui.settings(ctx, &self.document);
        self.ui.viewport_controls_editor(ctx, &self.document);
        self.show_tube_junction_weld(ctx);
        self.shortcuts(ctx);
        if self.recovery_error.is_some() {
            egui::TopBottomPanel::bottom("recovery_error").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!(
                            "Recovery failed: {}",
                            self.recovery_error.as_deref().unwrap()
                        ),
                    );
                    if ui.button("Recovery settings…").clicked() {
                        self.open_recovery();
                    }
                });
            });
        }
        let mut reveal_commands = Vec::new();
        if !self.ui.zen_mode {
            self.ui
                .search_revealed_project(ctx, &self.document, &mut reveal_commands);
        }
        for command in reveal_commands {
            self.dispatch(command, ctx);
        }
        egui::CentralPanel::default().show(ctx, |ui| self.show_viewport(ui));
        if let Some(command) = self.ui.tube_alpha_popup(ctx, &self.document) {
            self.dispatch(command, ctx);
        }
        if let Some(command) = self.ui.alpha_popup(ctx) {
            self.dispatch(command, ctx);
        }
        if let Some(command) = self.ui.icon_capture_popup(ctx, &self.document) {
            self.dispatch(command, ctx);
        }
        if let Some(command) = self.ui.project_file_dialog(ctx) {
            self.dispatch(command, ctx);
        }
        if let Some(command) = self.ui.confirmation(ctx) {
            self.dispatch(command, ctx);
        }
        self.show_recovery(ctx);
        self.show_diagnostics(ctx);
        self.ui.about(ctx);
        if let Some(rect) = self.ui.viewport_menu.viewport_rect {
            self.ui.render_scene.show(
                ctx,
                &self.document,
                &self.viewport,
                &self.camera,
                rect.size(),
            );
        }
    }

    /// Consume repeats too, but only trigger Search and Zen on the initial press.
    fn consume_workspace_shortcut(ctx: &egui::Context, binding: &Shortcut) -> bool {
        ctx.input_mut(|input| {
            let mut pressed = false;
            input.events.retain(|event| {
                let matched = Shortcut::from_event(event).as_ref() == Some(binding);
                pressed |= matched && !matches!(event, egui::Event::Key { repeat: true, .. });
                !matched
            });
            pressed
        })
    }

    fn workspace_shortcuts(&mut self, ctx: &egui::Context) {
        if self.ui.capturing.is_none() {
            let binding = self.ui.preferences.shortcut(&Action::Search);
            let search = binding.is_some_and(|binding| {
                // Text fields own plain and Shift-only keys. Modified search
                // shortcuts remain available from a field, like Ctrl+F.
                if ctx.wants_keyboard_input() && !binding.ctrl && !binding.alt && !binding.command {
                    return false;
                }
                Self::consume_workspace_shortcut(ctx, binding)
            });
            if search {
                self.execute_action(Action::Search, ctx);
            }
        }
        let viewport_focus = ctx.memory(|m| m.focused().is_none())
            && self.ui.viewport_menu.viewport_rect.is_some_and(|rect| {
                ctx.input(|input| {
                    input
                        .pointer
                        .hover_pos()
                        .is_some_and(|point| rect.contains(point))
                })
            });
        let unobstructed = !self.editor_dialog_open()
            && !self.ui.layout_open
            && !self.ui.settings_open
            && !self.ui.viewport_controls.editor_open
            && !self.ui.viewport_controls.arranging
            && !self.ui.mesh_capacity_open
            && (self.ui.viewport_menu.context.is_none() || self.ui.viewport_menu.pinned)
            && self.ui.customization.popup_menu.is_none()
            && !egui::Popup::is_any_open(ctx)
            && !ctx.input(|i| i.pointer.any_down());
        let tab = Shortcut::new(egui::Key::Tab, egui::Modifiers::NONE);
        if viewport_focus
            && unobstructed
            && !ctx.wants_keyboard_input()
            && self.ui.preferences.shortcut(&Action::ToggleZen) == Some(&tab)
            && Self::consume_workspace_shortcut(ctx, &tab)
        {
            // egui computes its focus direction before widgets consume events.
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            self.execute_action(Action::ToggleZen, ctx);
        }
    }

    fn zen_toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("zen_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Zen mode");
                self.ui.render_scene.toggle(ui);
                if ui.button("Exit Zen mode").clicked() {
                    self.ui.set_zen_mode(false);
                    self.viewport.wait_for_release();
                }
                if ui.button("Search…").clicked() {
                    self.execute_action(Action::Search, ctx);
                }
                if ui.button("Workspace…").clicked() {
                    self.ui.set_zen_mode(false);
                    self.ui.layout_open = true;
                }
            });
        });
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.tablet.observe_repaints(ctx);
        if self.tablet.prepare_input(input) {
            self.reset_touch_for_pen(&input.events);
        }
    }

    fn on_exit(&mut self) {
        if let Some(trace) = &self.frame_trace {
            trace.finish();
        }
        self.save_preferences();
        if self.closing || !self.document.is_dirty() {
            self.retire_recovery();
        }
        self.viewport.destroy_renderer();
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.tablet.observe_repaints(ctx);
        if let Some(trace) = &mut self.frame_trace {
            trace.record(ctx);
        }
        if self.show_startup_notice(ctx) {
            return;
        }
        self.poll_native_project_dialog(ctx);
        self.poll_texture_export_folder_dialog(ctx);
        self.poll_mesh_job();
        self.poll_export(ctx);
        self.poll_texture_exchange(ctx);
        self.poll_texture_set_export(ctx);
        self.poll_map_export(ctx);
        self.poll_detail_bake(ctx);
        if self.texture_exchange.is_some() && !self.ui.uv.open {
            let mut cancel = false;
            egui::TopBottomPanel::top("texture_operation").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    ui.label(&self.ui.uv.operation);
                    if let Some(progress) = self.ui.uv.operation_progress {
                        ui.add(
                            egui::ProgressBar::new(progress)
                                .desired_width(160.)
                                .show_percentage(),
                        );
                    }
                    cancel = ui.button("Cancel texture operation").clicked();
                });
            });
            if cancel {
                let _ = self.texture_command(textures::TextureCommand::Cancel);
            }
        }
        self.poll_projection();
        self.poll_fusion();
        self.poll_paths();
        let native_pressure = ctx.input(|i| self.tablet.update_native(&i.events));
        self.pressure = native_pressure
            .or_else(|| self.tablet.pressure())
            .unwrap_or(1.);
        self.handle_native_close_request(ctx);
        if ctx.input(|input| !input.focused || input.key_pressed(egui::Key::Escape)) {
            self.document.cancel_native_layer_strength();
            self.layer_ignore_strength_release = true;
        }
        self.workspace_ui(ctx);
        if !ctx.input(|input| input.pointer.primary_down()) {
            self.layer_ignore_strength_release = false;
            // A collapsed/hidden sidebar may not report drag_stopped.
            self.document.cancel_native_layer_strength();
        }
        if !self.ui.search_has_reveal() {
            self.ui.preferences.sync_active_workspace();
        }
        if self.ui.preferences_for_save() != self.saved_preferences {
            let since = self
                .preferences_changed
                .get_or_insert_with(std::time::Instant::now);
            if since.elapsed() >= PREFERENCE_SAVE_DELAY {
                self.save_preferences();
            }
        } else {
            self.preferences_changed = None;
        }
        self.finish_parameter_input(ctx);
        self.tick_recovery(ctx);
        self.request_repaint_for_pending_work(ctx, std::time::Instant::now());
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;

#[cfg(test)]
mod retopology_tests;
#[cfg(test)]
mod test_support;

#[cfg(all(test, not(feature = "focused-retopology")))]
mod parameter_tests;

#[cfg(all(test, not(feature = "focused-retopology")))]
mod recovery_tests;

#[cfg(all(test, not(feature = "focused-retopology")))]
mod scheduling_tests;

#[cfg(test)]
mod mixed_invariant_tests;
#[cfg(test)]
mod workflow_tests;

#[cfg(all(test, any(not(feature = "focused-retopology"), feature = "qa-divide")))]
mod detail_release_review;

#[cfg(all(
    test,
    target_os = "linux",
    any(not(feature = "focused-retopology"), feature = "qa-divide")
))]
mod opacity_review;
