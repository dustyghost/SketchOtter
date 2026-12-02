//! Read-only normal candidates with cancellation and scene/options validation.
use super::*;
use crate::{
    background_job::BackgroundJob,
    document::ProjectionSource,
    sculpt::detail_bake::normals::{NormalBakeOptions, NormalMap},
    ui::detail_bake::BakeCommand,
};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
#[derive(Clone, Copy, PartialEq)]
struct Key {
    revision: u64,
    target: u64,
    source: ProjectionSource,
    options: NormalBakeOptions,
}
struct Candidate {
    map: Arc<NormalMap>,
    review: Result<Arc<crate::viewport::bake_review::Scene>, String>,
}
#[derive(Default)]
pub(super) struct State {
    worker: Option<BackgroundJob<Candidate>>,
    export: Option<BackgroundJob<()>>,
    key: Option<Key>,
    progress: Arc<AtomicU32>,
}
impl State {
    pub fn busy(&self) -> bool {
        self.worker.is_some() || self.export.is_some()
    }
}
impl App {
    fn normal_bake_key(&self) -> Option<Key> {
        Some(Key {
            revision: self.document.display_revision(),
            target: self.document.active_model_id(),
            source: self.ui.detail_bake.source?,
            options: self.ui.detail_bake.options,
        })
    }
    pub(super) fn detail_bake_command(&mut self, command: BakeCommand) -> Result<(), String> {
        match command {
            BakeCommand::Open => {
                self.document.require_projection_target()?;
                self.ui.detail_bake.open = true;
                if self.ui.detail_bake.source.is_none() {
                    self.ui.detail_bake.source = (0..self.document.model_count())
                        .find(|i| *i != self.document.active_model_index())
                        .map(ProjectionSource::Submodel);
                }
                Ok(())
            }
            BakeCommand::Cancel => {
                if let Some(worker) = &self.detail_bake.worker {
                    worker.cancel();
                }
                if let Some(worker) = &self.detail_bake.export {
                    worker.cancel();
                }
                self.ui.detail_bake.clear_candidate();
                self.ui.detail_bake.notice =
                    "Candidate discarded; original scene and maps kept.".into();
                Ok(())
            }
            BakeCommand::Preview => {
                if self.detail_bake.busy() {
                    return Err("Wait for or cancel the current bake operation".into());
                }
                self.ui.detail_bake.options.validate()?;
                let key = self.normal_bake_key().ok_or("Choose a detailed source")?;
                let source = self.document.projection_source(key.source)?;
                let target = self.document.mesh().clone();
                let progress = Arc::new(AtomicU32::new(0));
                let worker_progress = progress.clone();
                let worker = BackgroundJob::start("sketchotter-normal-bake", move |cancel| {
                    let map =
                        Arc::new(target.bake_normal_map(&source, key.options, &cancel, &|p| {
                            worker_progress.store((p * 850.) as u32, Ordering::Relaxed)
                        })?);
                    let review = crate::viewport::bake_review::Scene::new(
                        &target,
                        &source,
                        map.clone(),
                        &cancel,
                    )
                    .map(Arc::new);
                    worker_progress.store(1000, Ordering::Relaxed);
                    Ok(Candidate { map, review })
                })?;
                self.ui.detail_bake.clear_candidate();
                self.ui.detail_bake.busy = true;
                self.ui.detail_bake.notice = "Baking normal candidate…".into();
                self.detail_bake.key = Some(key);
                self.detail_bake.progress = progress;
                self.detail_bake.worker = Some(worker);
                Ok(())
            }
            BakeCommand::Export => {
                if self.detail_bake.busy() {
                    return Err("Wait for the current bake operation".into());
                }
                if self.detail_bake.key.is_none() || self.detail_bake.key != self.normal_bake_key()
                {
                    self.ui.detail_bake.clear_candidate();
                    return Err("Scene or bake settings changed; bake a new candidate".into());
                }
                let map = self
                    .ui
                    .detail_bake
                    .candidate
                    .clone()
                    .ok_or("Bake a normal candidate first")?;
                let target = self.document.mesh().clone();
                let source = crate::ui::detail_bake::source_label(
                    &self.document,
                    self.ui.detail_bake.source,
                );
                let directory =
                    std::path::PathBuf::from(self.ui.detail_bake.export_directory.trim());
                self.detail_bake.export = Some(BackgroundJob::start(
                    "sketchotter-normal-export",
                    move |cancel| {
                        persistence::detail_bake::export_normal_candidate(
                            &directory, &target, &map, &source, &cancel,
                        )
                    },
                )?);
                self.ui.detail_bake.exporting = true;
                self.ui.detail_bake.notice = "Exporting frozen candidate…".into();
                Ok(())
            }
        }
    }
    pub(super) fn poll_detail_bake(&mut self, ctx: &egui::Context) {
        if self.detail_bake.key.is_some() && self.detail_bake.key != self.normal_bake_key() {
            if let Some(worker) = &self.detail_bake.worker {
                worker.cancel();
            }
            self.ui.detail_bake.clear_candidate();
            self.ui.detail_bake.notice =
                "Scene or bake settings changed; bake a new candidate.".into();
            self.detail_bake.key = None;
        }
        self.ui.detail_bake.progress =
            self.detail_bake.progress.load(Ordering::Relaxed) as f32 / 1000.;
        if let Some(result) = self.detail_bake.worker.as_mut().and_then(|w| w.poll()) {
            self.detail_bake.worker = None;
            self.ui.detail_bake.busy = false;
            match result {
                Ok(candidate) if self.detail_bake.key.is_some() && self.ui.detail_bake.open => {
                    self.ui.detail_bake.candidate = Some(candidate.map);
                    self.ui.detail_bake.notice = match candidate.review {
                        Ok(scene) => {
                            self.ui.detail_bake.review = Some(scene);
                            "Candidate ready. Compare in 3D and inspect coverage before export."
                                .into()
                        }
                        Err(error) => format!("Candidate ready for export. {error}"),
                    };
                }
                Ok(_) => {}
                Err(error) => self.ui.detail_bake.notice = error,
            }
        }
        if let Some(result) = self.detail_bake.export.as_mut().and_then(|w| w.poll()) {
            self.detail_bake.export = None;
            self.ui.detail_bake.exporting = false;
            self.ui.detail_bake.notice = match result {
                Ok(()) => {
                    "Export complete. bake.json records encoding, reference and validity.".into()
                }
                Err(error) => error,
            };
        }
        if self.detail_bake.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{Geometry, detail_bake::tests::plane};
    fn setup() -> App {
        let mut app = App::default();
        app.document
            .replace_geometry(Geometry::new(plane(0.)))
            .unwrap();
        app.document.preserve_projection_reference().unwrap();
        app.detail_bake_command(BakeCommand::Open).unwrap();
        app.ui.detail_bake.options.capture.size = 16;
        app
    }
    fn finish(app: &mut App) {
        let ctx = egui::Context::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.detail_bake.busy() {
            app.poll_detail_bake(&ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    #[test]
    fn detail_bake_candidate_is_read_only_and_settings_or_scene_edits_invalidate_it() {
        let mut app = setup();
        let before = app.document.project();
        let history = app.document.history_counts();
        let dirty = app.document.is_dirty();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        assert!(
            app.ui.detail_bake.candidate.is_some(),
            "{}",
            app.ui.detail_bake.notice
        );
        assert!(app.ui.detail_bake.review.is_some());
        app.ui.detail_bake.comparison_open = true;
        assert!(app.document.project() == before);
        assert_eq!(app.document.history_counts(), history);
        assert_eq!(app.document.is_dirty(), dirty);
        app.ui.detail_bake.options.padding += 1;
        app.poll_detail_bake(&egui::Context::default());
        assert!(app.ui.detail_bake.candidate.is_none());
        assert!(app.ui.detail_bake.review.is_none() && !app.ui.detail_bake.comparison_open);
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        let mut geometry = app.document.geometry_snapshot();
        geometry.mesh.vertices[0].2 += 0.01;
        app.document.replace_geometry(geometry).unwrap();
        finish(&mut app);
        assert!(app.ui.detail_bake.candidate.is_none());
        assert!(!app.ui.detail_bake.busy);
    }
    #[test]
    fn detail_bake_cancel_discards_worker_and_can_rebake() {
        let mut app = setup();
        let before = app.document.project();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        app.detail_bake_command(BakeCommand::Cancel).unwrap();
        finish(&mut app);
        assert!(app.ui.detail_bake.candidate.is_none());
        assert!(app.document.project() == before);
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        assert!(app.ui.detail_bake.candidate.is_some());
    }
}
