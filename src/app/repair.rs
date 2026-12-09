//! Sculpt hole repair controller. Drafts never enter document/history until Apply.
use super::*;
use crate::{
    background_job::BackgroundJob,
    sculpt::{
        Mesh, Symmetry,
        fusion::Boundary,
        repair::{Options as RepairOptions, Repair, Strategy as RepairStrategy},
    },
};
use std::sync::Arc;

enum Output {
    Rims(Vec<Boundary>),
    Patch(Box<Repair>),
}
#[derive(Default)]
pub(super) struct State {
    open: bool,
    revision: u64,
    model: u64,
    symmetry: Symmetry,
    job: Option<BackgroundJob<Output>>,
    rims: Vec<Boundary>,
    included: Vec<bool>,
    draft: Option<Repair>,
    draft_choices: Option<(Vec<bool>, RepairOptions)>,
    display: Option<Arc<Mesh>>,
    options: RepairOptions,
    original: bool,
    notice: String,
}
impl App {
    fn require_repair(&self) -> Result<(), String> {
        self.document.require_modeling()?;
        if self.ui.modeling.active {
            return Err("Switch to Sculpt mode to seal holes".into());
        }
        if self.document.mesh_settings().levels() != 1 {
            return Err("Seal holes requires one subdivision level. Keep the desired level, then use Delete lower levels and Delete higher levels.".into());
        }
        if self.mesh_job.is_some() || self.ui.projection.open || self.ui.fusion.open {
            return Err("Finish or cancel the current surface operation first".into());
        }
        Ok(())
    }
    pub(super) fn open_repair(&mut self) -> Result<(), String> {
        self.require_repair()?;
        if self.repair.open {
            return Ok(());
        }
        self.viewport.cancel(&mut self.document);
        let mesh = self.document.mesh().clone();
        self.repair = State {
            open: true,
            revision: self.document.display_revision(),
            model: self.document.active_model_id(),
            symmetry: self.document.symmetry().clone(),
            job: Some(BackgroundJob::start(
                "detect-sculpt-holes",
                move |cancel| {
                    crate::sculpt::fusion::boundaries_cancellable(&mesh, cancel).map(Output::Rims)
                },
            )?),
            ..Default::default()
        };
        Ok(())
    }
    fn repair_current(&self) -> bool {
        self.repair.revision == self.document.display_revision()
            && self.repair.model == self.document.active_model_id()
            && &self.repair.symmetry == self.document.symmetry()
            && self.require_repair().is_ok()
    }
    fn preview_repair(&mut self) -> Result<(), String> {
        if !self.repair_current() {
            return Err("Mesh changed. Cancel and detect holes again.".into());
        }
        self.repair.draft = None;
        self.repair.display = None;
        let source = self.document.mesh().clone();
        let rims = self.repair.rims.clone();
        let included = self.repair.included.clone();
        let options = self.repair.options;
        self.repair.draft_choices = Some((included.clone(), options));
        self.repair.job = Some(BackgroundJob::start(
            "preview-sculpt-seals",
            move |cancel| {
                crate::sculpt::repair::preview(&source, &rims, &included, options, cancel)
                    .map(|repair| Output::Patch(Box::new(repair)))
            },
        )?);
        Ok(())
    }
    fn apply_repair(&mut self) -> Result<(), String> {
        if !self.repair_current() {
            return Err("Mesh changed. Cancel and detect holes again.".into());
        }
        if self.repair.draft_choices.as_ref()
            != Some(&(self.repair.included.clone(), self.repair.options))
        {
            return Err("Repair choices changed. Preview the repairs again.".into());
        }
        let draft = self
            .repair
            .draft
            .as_ref()
            .ok_or("Preview the repairs first")?;
        if draft.sealed == 0 {
            return Err("No accepted repairs to apply".into());
        }
        let mut geometry = self.document.geometry_snapshot();
        geometry.mesh = draft.mesh.clone();
        let summary = format!(
            "{} holes sealed · {} holes left open · {} quads · {} triangles. Closure alone does not prove a valid solid.",
            draft.sealed, draft.remaining, draft.quads, draft.triangles
        );
        self.document
            .replace_geometry_named(geometry, "Seal holes")?;
        self.repair = State::default();
        self.ui.status = summary;
        Ok(())
    }
    pub(super) fn repair_window(&mut self, ctx: &egui::Context) {
        if !self.repair.open {
            return;
        }
        if let Some((_, index)) = self.viewport.session.join_pick.take()
            && self.repair.job.is_none()
            && let Some(include) = self.repair.included.get_mut(index)
        {
            *include = !*include;
            self.repair.draft = None;
            self.repair.display = None;
            self.repair.notice = "Choices changed · Preview repairs again".into();
        }
        if !self.repair_current() {
            self.repair = State::default();
            self.ui.status =
                "Hole repair discarded because the active mesh or surface settings changed".into();
            return;
        }
        if let Some(result) = self.repair.job.as_mut().and_then(|j| j.poll()) {
            self.repair.job = None;
            match result {
                Ok(Output::Rims(rims)) => {
                    self.repair.included = vec![true; rims.len()];
                    self.repair.notice = if rims.is_empty() {
                        "No open rims detected. This does not check existing self-intersections."
                            .into()
                    } else {
                        "Choose openings, then Preview repairs.".into()
                    };
                    self.repair.rims = rims;
                }
                Ok(Output::Patch(draft)) => {
                    let draft = *draft;
                    self.repair.notice = format!(
                        "{} ready · {} left open · {} quads · {} triangles",
                        draft.sealed, draft.remaining, draft.quads, draft.triangles
                    );
                    self.repair.display = Some(Arc::new(draft.mesh.clone()));
                    self.repair.draft = Some(draft);
                }
                Err(error) => self.repair.notice = error,
            }
        }
        let mut open = true;
        let mut preview = false;
        let mut apply = false;
        let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut changed = false;
        egui::Window::new("Seal holes").id(egui::Id::new("sculpt_seal_holes"))
            .open(&mut open).default_width(380.).show(ctx, |ui| {
                ui.label("Active submodel only · symmetry does not add copies");
                ui.weak("Rims are shown through the surface. Orbit to inspect the far side. Yellow: included; teal: excluded.");
                ui.weak("Masked and hidden rims are rejected. Original geometry stays fixed; only new interior vertices are smoothed.");
                ui.label(&self.repair.notice);
                if self.repair.job.is_some() { ui.spinner(); ctx.request_repaint_after(std::time::Duration::from_millis(30)); }
                ui.add_enabled_ui(self.repair.job.is_none(), |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("All holes").clicked() { self.repair.included.fill(true); changed = true; }
                        if ui.button("None").clicked() { self.repair.included.fill(false); changed = true; }
                    });
                    egui::ScrollArea::vertical().max_height(220.).show(ui, |ui| {
                        for (index, (rim, include)) in self.repair.rims.iter().zip(&mut self.repair.included).enumerate() {
                            changed |= ui.checkbox(include, format!("Hole {} · {} edges · perimeter {:.3} model units", index + 1, rim.vertices.len(), rim.perimeter)).changed();
                            if let Some(draft) = &self.repair.draft { ui.label(&draft.outcomes[index]); }
                        }
                    });
                    let before = self.repair.options;
                    egui::ComboBox::from_label("Patch topology").selected_text(self.repair.options.strategy.label()).show_ui(ui, |ui| {
                        for strategy in [RepairStrategy::Quads, RepairStrategy::Adaptive] {
                            ui.selectable_value(&mut self.repair.options.strategy, strategy, strategy.label());
                        }
                    });
                    if self.repair.options.strategy == RepairStrategy::Adaptive {
                        ui.add(egui::Slider::new(&mut self.repair.options.spacing, 25..=200).text("Spacing (% median rim edge)"));
                        ui.add(egui::Slider::new(&mut self.repair.options.fairing, 0..=100).text("Interior smoothing (%)"));
                    } else {
                        ui.weak("The rim stays fixed. Dense rims use a bounded local layout. Any required triangles are reported; no automatic Adaptive fallback.");
                    }
                    changed |= before != self.repair.options;
                    ui.checkbox(&mut self.repair.original, "Show original openings");
                    ui.weak("Use viewport Wireframe to inspect the proposed patch. The missing shape is estimated from the rim; inspect every repair.");
                    preview = ui.add_enabled(!self.repair.rims.is_empty(), egui::Button::new("Preview repairs")).clicked();
                    apply = ui.add_enabled(!changed && self.repair.draft.as_ref().is_some_and(|d| d.sealed > 0), egui::Button::new("Apply accepted repairs")).clicked();
                });
                cancel |= ui.button("Cancel").clicked();
            });
        if cancel || !open {
            self.repair = State::default();
            return;
        }
        if changed {
            self.repair.draft = None;
            self.repair.display = None;
            self.repair.notice = "Choices changed · Preview repairs again".into();
        }
        let result = if apply {
            self.apply_repair()
        } else if preview {
            self.preview_repair()
        } else {
            Ok(())
        };
        if let Err(error) = result {
            self.repair.notice = error;
        }
    }
    pub(super) fn sync_repair_view(&mut self) {
        if !self.repair.open {
            return;
        }
        self.viewport.session.projection_mode = true;
        self.viewport.session.retopology_guides = None;
        self.viewport.session.retopology_selection = None;
        self.viewport.session.density_paint = None;
        self.viewport.session.projection_preview = if self.repair.original {
            None
        } else {
            self.repair.display.clone()
        };
        self.viewport.set_join_preview(None);
        self.viewport.session.join_rims = self
            .repair
            .rims
            .iter()
            .enumerate()
            .map(|(index, rim)| crate::viewport::JoinRim {
                label: Some(format!("Hole {}", index + 1)),
                side: 0,
                index,
                selected: self.repair.included[index],
                pickable: true,
                points: rim
                    .vertices
                    .iter()
                    .map(|&v| self.document.mesh().vertices[v])
                    .collect(),
            })
            .collect();
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    fn setup() -> (App, egui::Context) {
        let mut app = App::default();
        app.document
            .replace_geometry(crate::sculpt::Geometry::new(
                crate::sculpt::repair::tests::curved(),
            ))
            .unwrap();
        (app, egui::Context::default())
    }
    fn finish(app: &mut App, ctx: &egui::Context) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.repair.job.is_some() {
            let _ = ctx.run(Default::default(), |ctx| app.repair_window(ctx));
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    #[test]
    fn sculpt_seal_opens_with_quads_and_resets_after_explicit_adaptive_choice() {
        let (mut app, ctx) = setup();
        assert_eq!(RepairOptions::default().strategy, RepairStrategy::Quads);
        app.dispatch(Command::SealHoles, &ctx);
        finish(&mut app, &ctx);
        assert_eq!(app.repair.options.strategy, RepairStrategy::Quads);
        assert_eq!(
            crate::sculpt::CapOptions::default().strategy,
            crate::sculpt::CapStrategy::Basic
        );
        app.repair.options.strategy = RepairStrategy::Adaptive;
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            },
            |ctx| app.repair_window(ctx),
        );
        assert!(!app.repair.open);
        app.dispatch(Command::SealHoles, &ctx);
        finish(&mut app, &ctx);
        assert_eq!(app.repair.options.strategy, RepairStrategy::Quads);
    }
    #[test]
    fn sculpt_seal_entry_preview_apply_undo_redo_save_and_stale_guard() {
        let (mut app, ctx) = setup();
        app.document.duplicate_model(false).unwrap();
        app.document.set_dynamic_mesh(true).unwrap();
        app.document
            .set_symmetry(Symmetry {
                enabled: true,
                ..Default::default()
            })
            .unwrap();
        let original = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.dispatch(Command::SealHoles, &ctx);
        assert!(app.repair.open, "{}", app.ui.status);
        finish(&mut app, &ctx);
        assert_eq!(app.repair.rims.len(), 2);
        app.repair.included =
            crate::sculpt::repair::tests::top_only(app.document.mesh(), &app.repair.rims);
        app.repair.options.strategy = RepairStrategy::Adaptive;
        app.preview_repair().unwrap();
        finish(&mut app, &ctx);
        assert_eq!(
            app.repair.draft.as_ref().unwrap().sealed,
            1,
            "{}",
            app.repair.notice
        );
        let expected = app.repair.draft.as_ref().unwrap().mesh.clone();
        assert_eq!(app.document.geometry_snapshot(), original);
        assert_eq!(app.document.history_counts(), history);
        app.repair.included[0] = !app.repair.included[0];
        assert!(app.apply_repair().is_err());
        app.repair.included[0] = !app.repair.included[0];
        app.repair.options.spacing += 1;
        assert!(app.apply_repair().is_err());
        app.repair.options.spacing -= 1;
        assert_eq!(app.document.geometry_snapshot(), original);
        assert_eq!(app.document.history_counts(), history);
        app.apply_repair().unwrap();
        assert_eq!(app.document.mesh(), &expected);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        assert_eq!(
            app.document
                .model(1 - original.scene.active_index)
                .unwrap()
                .mesh,
            &original.submodels[0].mesh
        );
        let applied = app.document.geometry_snapshot();
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), original);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), applied);
        let bytes = serde_json::to_vec(&app.document.project()).unwrap();
        let restored: crate::sculpt::Project = serde_json::from_slice(&bytes).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.mesh, expected);
        let path =
            std::env::temp_dir().join(format!("sketchotter-seal-{}.clay", std::process::id()));
        crate::persistence::save_project(path.to_str().unwrap(), &app.document.project()).unwrap();
        let reopened = crate::persistence::load_project(path.to_str().unwrap()).unwrap();
        assert_eq!(reopened.mesh, expected);
        crate::sculpt::repair::tests::assert_rendered_patch_outward(
            &reopened.mesh,
            original.mesh.triangles.len(),
        );
        assert_eq!(reopened.submodels, app.document.project().submodels);
        std::fs::remove_file(path).unwrap();
        app.dispatch(Command::SealHoles, &ctx);
        finish(&mut app, &ctx);
        app.repair.options.strategy = RepairStrategy::Adaptive;
        app.preview_repair().unwrap();
        finish(&mut app, &ctx);
        app.document
            .select_submodel(1 - original.scene.active_index)
            .unwrap();
        assert!(app.apply_repair().is_err());
    }
    #[test]
    fn sculpt_quad_entry_preview_strategy_stale_apply_undo_redo_and_clay_round_trip() {
        for mesh in [
            crate::sculpt::repair::tests::even_curved(),
            crate::sculpt::repair::tests::odd_curved(),
        ] {
            let (mut app, ctx) = setup();
            app.document
                .replace_geometry(crate::sculpt::Geometry::new(mesh))
                .unwrap();
            let original = app.document.geometry_snapshot();
            let history = app.document.history_counts();
            app.dispatch(Command::SealHoles, &ctx);
            finish(&mut app, &ctx);
            app.repair.included =
                crate::sculpt::repair::tests::top_only(app.document.mesh(), &app.repair.rims);
            app.repair.options.strategy = RepairStrategy::Quads;
            app.preview_repair().unwrap();
            finish(&mut app, &ctx);
            let draft = app.repair.draft.as_ref().unwrap();
            assert_eq!(draft.sealed, 1, "{:?}", draft.outcomes);
            assert!(draft.quads > 0);
            let expected = draft.mesh.clone();
            crate::sculpt::repair::tests::assert_rendered_patch_outward(
                &expected,
                original.mesh.triangles.len(),
            );
            assert_eq!(app.document.geometry_snapshot(), original);
            assert_eq!(app.document.history_counts(), history);
            app.repair.options.strategy = RepairStrategy::Adaptive;
            assert!(app.apply_repair().is_err());
            app.repair.options.strategy = RepairStrategy::Quads;
            app.apply_repair().unwrap();
            assert_eq!(app.document.mesh(), &expected);
            assert_eq!(app.document.history_counts().0, history.0 + 1);
            app.dispatch(Command::Undo, &ctx);
            assert_eq!(app.document.geometry_snapshot(), original);
            app.dispatch(Command::Redo, &ctx);
            assert_eq!(app.document.mesh(), &expected);
            let path = std::env::temp_dir()
                .join(format!("sketchotter-quad-seal-{}.clay", std::process::id()));
            crate::persistence::save_project(path.to_str().unwrap(), &app.document.project())
                .unwrap();
            let reopened = crate::persistence::load_project(path.to_str().unwrap()).unwrap();
            assert_eq!(reopened.mesh, expected);
            crate::sculpt::repair::tests::assert_rendered_patch_outward(
                &reopened.mesh,
                original.mesh.triangles.len(),
            );
            std::fs::remove_file(path).unwrap();
        }
    }
    #[test]
    fn dense_quad_preview_cancel_history_and_reopen_are_atomic() {
        for strategy in [RepairStrategy::Quads, RepairStrategy::Adaptive] {
            let (mut app, ctx) = setup();
            app.document
                .replace_geometry(crate::sculpt::Geometry::new(
                    crate::sculpt::repair::tests::trimmed_sphere(56),
                ))
                .unwrap();
            let original = app.document.geometry_snapshot();
            let history = app.document.history_counts();
            app.dispatch(Command::SealHoles, &ctx);
            finish(&mut app, &ctx);
            app.repair.options.strategy = strategy;
            let start = std::time::Instant::now();
            app.preview_repair().unwrap();
            eprintln!("Dense preview dispatch returned in {:?}", start.elapsed());
            assert!(app.repair.job.is_some());
            app.repair.job.as_ref().unwrap().cancel();
            finish(&mut app, &ctx);
            assert!(app.repair.draft.is_none());
            assert_eq!(app.document.geometry_snapshot(), original);
            assert_eq!(app.document.history_counts(), history);
            app.preview_repair().unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
            while app.repair.job.is_some() {
                let _ = ctx.run(Default::default(), |ctx| app.repair_window(ctx));
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let draft = app.repair.draft.as_ref().unwrap();
            assert_eq!(draft.sealed, 1, "{:?}", draft.outcomes);
            assert_eq!(draft.remaining, 0);
            let expected = draft.mesh.clone();
            assert_eq!(app.document.geometry_snapshot(), original);
            assert_eq!(app.document.history_counts(), history);
            app.repair.options.strategy = if strategy == RepairStrategy::Quads {
                RepairStrategy::Adaptive
            } else {
                RepairStrategy::Quads
            };
            assert!(app.apply_repair().is_err());
            app.repair.options.strategy = strategy;
            app.apply_repair().unwrap();
            assert_eq!(app.document.mesh(), &expected);
            assert_eq!(app.document.history_counts().0, history.0 + 1);
            app.dispatch(Command::Undo, &ctx);
            assert_eq!(app.document.geometry_snapshot(), original);
            app.dispatch(Command::Redo, &ctx);
            assert_eq!(app.document.mesh(), &expected);
            let path = std::env::temp_dir().join(format!(
                "sketchotter-dense-quad-{}.clay",
                std::process::id()
            ));
            crate::persistence::save_project(path.to_str().unwrap(), &app.document.project())
                .unwrap();
            let reopened = crate::persistence::load_project(path.to_str().unwrap()).unwrap();
            assert_eq!(reopened.mesh, expected);
            let n = crate::sculpt::Vec3(0.61, -0.78, 0.09).norm();
            for t in &reopened.mesh.triangles[original.mesh.triangles.len()..] {
                let [a, b, c] = t.map(|i| reopened.mesh.vertices[i]);
                assert!((b - a).cross(c - a).dot(n) > 1e-10);
            }
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn sculpt_seal_final_closure_supports_brushing_smoothing_and_explicit_remesh() {
        for (strategy, mesh, rim_height) in [
            (
                RepairStrategy::Adaptive,
                crate::sculpt::repair::tests::curved(),
                0.35,
            ),
            (
                RepairStrategy::Quads,
                crate::sculpt::repair::tests::even_curved(),
                0.65,
            ),
        ] {
            let (mut app, ctx) = setup();
            app.document
                .replace_geometry(crate::sculpt::Geometry::new(mesh))
                .unwrap();
            app.dispatch(Command::SealHoles, &ctx);
            finish(&mut app, &ctx);
            app.repair.options.strategy = strategy;
            app.preview_repair().unwrap();
            finish(&mut app, &ctx);
            assert_eq!(
                app.repair.draft.as_ref().unwrap().remaining,
                0,
                "{strategy:?}: {}",
                app.repair.notice
            );
            app.apply_repair().unwrap();
            app.document.mesh().validate_closed().unwrap();
            let dab = crate::sculpt::Dab {
                center: crate::sculpt::Vec3(0., -1., rim_height),
                normal: crate::sculpt::Vec3(0., 0., 1.),
                right: crate::sculpt::Vec3(1., 0., 0.),
                up: crate::sculpt::Vec3(0., 1., 0.),
                radius: 0.8,
                pressure: 1.,
                delta: Default::default(),
                invert: false,
            };
            for kind in [crate::sculpt::Kind::Inflate, crate::sculpt::Kind::Smooth] {
                app.document.begin_stroke();
                assert!(
                    app.document
                        .apply_dab(&crate::sculpt::Brush::new(kind), dab),
                    "{strategy:?} {kind:?} must affect the repaired seam"
                );
                app.document.end_stroke();
                app.document.mesh().validate_closed().unwrap();
            }
            app.dispatch(Command::SetDynamicMesh(true), &ctx);
            app.dispatch(Command::SetRemeshResolution(16), &ctx);
            app.dispatch(Command::Remesh, &ctx);
            assert!(app.mesh_job.is_some(), "{}", app.ui.status);
            crate::app::test_support::finish_mesh_job(&mut app);
            app.document.mesh().validate_closed().unwrap();
        }
    }
    #[test]
    fn sculpt_seal_requires_editable_single_level_and_discards_changed_symmetry() {
        let (mut app, ctx) = setup();
        app.dispatch(Command::SealHoles, &ctx);
        app.document
            .set_symmetry(Symmetry {
                enabled: true,
                ..Default::default()
            })
            .unwrap();
        let history = app.document.history_counts();
        let _ = ctx.run(Default::default(), |ctx| app.repair_window(ctx));
        assert!(!app.repair.open);
        assert_eq!(app.document.history_counts(), history);
        app.dispatch(Command::Subdivide, &ctx);
        crate::app::test_support::finish_mesh_job(&mut app);
        assert!(app.document.mesh_settings().levels() > 1);
        let original = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.dispatch(Command::SealHoles, &ctx);
        assert!(!app.repair.open);
        assert!(
            app.ui.status.contains("one subdivision level"),
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.geometry_snapshot(), original);
        assert_eq!(app.document.history_counts(), history);
        let (mut app, ctx) = setup();
        app.document.initialize_primitive().unwrap();
        app.dispatch(Command::SealHoles, &ctx);
        assert!(!app.repair.open);
        assert!(app.ui.status.contains("Convert"), "{}", app.ui.status);
    }
    #[test]
    fn sculpt_seal_escape_closed_empty_and_cancelled_jobs_leave_history() {
        let (mut app, ctx) = setup();
        let original = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.dispatch(Command::SealHoles, &ctx);
        finish(&mut app, &ctx);
        app.repair.included.fill(false);
        app.preview_repair().unwrap();
        finish(&mut app, &ctx);
        assert!(app.apply_repair().is_err());
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            },
            |ctx| app.repair_window(ctx),
        );
        assert!(!app.repair.open);
        assert_eq!(app.document.geometry_snapshot(), original);
        assert_eq!(app.document.history_counts(), history);
        app.dispatch(Command::SealHoles, &ctx);
        app.repair.job.as_ref().unwrap().cancel();
        finish(&mut app, &ctx);
        assert!(app.repair.draft.is_none());
        assert_eq!(app.document.geometry_snapshot(), original);
        assert_eq!(app.document.history_counts(), history);
        app.repair = State::default();
        app.document
            .replace_geometry(crate::sculpt::Geometry::new(Mesh::sphere()))
            .unwrap();
        let history = app.document.history_counts();
        app.dispatch(Command::SealHoles, &ctx);
        finish(&mut app, &ctx);
        assert!(app.repair.rims.is_empty());
        assert_eq!(app.document.history_counts(), history);
    }
}
