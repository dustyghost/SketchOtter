//! Checkpoint worker for editable layer workspaces. Never writes to the
//! ordinary project or recovery store, and never restores automatically.
use crate::{
    background_job::BackgroundJob,
    document::SculptLayerWorkspace,
    persistence::sculpt_layers::{self, Purpose},
    sculpt::Project,
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
pub(super) struct Recovery {
    directory: Option<PathBuf>,
    path: Option<PathBuf>,
    worker: Option<BackgroundJob<()>>,
    last_attempt: Option<Instant>,
    revision: Option<u64>,
    pub(super) latest: Option<PathBuf>,
}

impl Recovery {
    pub(super) fn configure(&mut self, directory: PathBuf) {
        self.directory = Some(directory);
        self.refresh();
    }

    pub(super) fn refresh(&mut self) {
        self.latest = self
            .directory
            .as_ref()
            .and_then(|directory| std::fs::read_dir(directory).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                entry.file_type().is_ok_and(|kind| kind.is_file())
                    && entry
                        .path()
                        .extension()
                        .is_some_and(|x| x == "claylayers-recovery")
            })
            .filter_map(|entry| {
                let modified = entry.metadata().ok()?.modified().ok()?;
                Some((modified, entry.path()))
            })
            .max()
            .map(|(_, path)| path);
    }

    pub(super) fn running(&self) -> bool {
        self.worker.is_some()
    }

    /// Called only when no checkpoint worker is running. Old checkpoints
    /// from other workspaces remain intact.
    pub(super) fn new_workspace(&mut self) {
        self.path = None;
        self.revision = None;
        self.last_attempt = None;
    }

    pub(super) fn retire_saved(&mut self) {
        // The caller prevents a Save from racing the worker. A failed
        // retirement may keep a redundant, still-valid checkpoint.
        if let Some(path) = self.path.take() {
            let _ = std::fs::remove_file(path);
        }
        self.refresh();
    }

    pub(super) fn restored(&mut self, path: PathBuf) {
        self.new_workspace();
        // Don't overwrite (or auto-remove) the crash copy on restore.
        self.latest = Some(path);
    }

    pub(super) fn tick(
        &mut self,
        ctx: &egui::Context,
        workspace: &SculptLayerWorkspace,
        ready: bool,
        interval: Duration,
    ) -> Result<(), String> {
        if let Some(worker) = &mut self.worker {
            if let Some(result) = worker.poll() {
                self.worker = None;
                if let Err(error) = result {
                    self.revision = None;
                    return Err(error);
                }
                self.refresh();
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
                return Ok(());
            }
        }
        let Some(directory) = &self.directory else {
            return Ok(());
        };
        let Some(session) = workspace.session() else {
            return Ok(());
        };
        let revision = session.document().display_revision();
        if !ready || self.revision == Some(revision) {
            return Ok(());
        }
        let now = Instant::now();
        if let Some(last) = self.last_attempt {
            let wait = interval.saturating_sub(now.duration_since(last));
            if !wait.is_zero() {
                ctx.request_repaint_after(wait);
                return Ok(());
            }
        }
        self.last_attempt = Some(now);
        let path = self
            .path
            .get_or_insert_with(|| checkpoint_path(directory))
            .clone();
        self.worker = Some(start(path, session.project())?);
        self.revision = Some(revision);
        ctx.request_repaint_after(Duration::from_millis(100));
        Ok(())
    }
}

fn checkpoint_path(directory: &Path) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    directory.join(format!(
        "layers-{}-{}-{}.claylayers-recovery",
        std::process::id(),
        time.as_nanos(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ))
}

fn start(path: PathBuf, project: Project) -> Result<BackgroundJob<()>, String> {
    BackgroundJob::start("sculpt-layer-recovery", move |_| {
        let directory = path.parent().ok_or("No Sculpt Layers recovery directory")?;
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        let path = path
            .to_str()
            .ok_or("Sculpt Layers recovery path is not UTF-8")?;
        sculpt_layers::save(path, project, Purpose::Recovery)
    })
}
