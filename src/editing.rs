//! Initial UI-independent modelling API. Build with `--no-default-features`.
//! See `docs/editing-api.md` for the supported surface and compatibility policy.
use crate::{
    background_job::BackgroundJob,
    document::{Document, ModelRef},
    sculpt::{BooleanMethod, BooleanRole, Mesh, Primitive, Transform, boolean, fusion},
};
use std::{
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DOCUMENT: AtomicU64 = AtomicU64::new(1);

/// A session-local handle for a submodel at one scene revision. Reacquire it
/// after edits, including reordering, changing selection, Undo and Redo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelHandle {
    document: u64,
    revision: u64,
    index: usize,
}

/// A serially borrowed modelling session. No window, renderer or dialogs are used.
pub struct Editor<'a>(&'a mut Document);

/// Outcomes distinct from application-specific notices and dialogs.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditError {
    StaleTarget,
    TargetNotSelected,
    Busy,
    BatchLimit,
    Cancelled,
    EmptyResult,
    Rejected(String),
}
impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaleTarget => f.write_str("Submodel or scene changed; reacquire the target"),
            Self::TargetNotSelected => f.write_str("Select the requested submodel first"),
            Self::Busy => f.write_str("Finish the active document edit or preview first"),
            Self::BatchLimit => f.write_str("Edit batch is limited to 64 commands"),
            Self::Cancelled => f.write_str("Boolean evaluation cancelled"),
            Self::EmptyResult => f.write_str("Boolean evaluation produced no faces"),
            Self::Rejected(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for EditError {}

/// Revision shared with desktop invalidation plus an indication of mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub changed: bool,
    pub revision: u64,
}

/// A worker-derived Boolean preview. Only its submitting scene revision can bake it.
pub struct BooleanResult {
    target: ModelHandle,
    mesh: Mesh,
}
impl BooleanResult {
    pub(crate) fn from_worker(target: ModelHandle, mesh: Mesh) -> Result<Self, EditError> {
        if mesh.triangles.is_empty() {
            Err(EditError::EmptyResult)
        } else {
            Ok(Self { target, mesh })
        }
    }

    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }
}

/// A read-only evaluation job. Poll from any event loop; no egui frame is required.
pub struct BooleanJob {
    target: ModelHandle,
    worker: Option<BackgroundJob<Mesh>>,
}
/// Observable worker lifecycle; the solver does not expose percentages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanJobState {
    Evaluating,
    Cancelling,
    Finished,
}

impl BooleanJob {
    /// Reports the lifecycle without consuming a result.
    pub fn state(&self) -> BooleanJobState {
        match &self.worker {
            None => BooleanJobState::Finished,
            Some(worker) if worker.is_cancelled() => BooleanJobState::Cancelling,
            Some(_) => BooleanJobState::Evaluating,
        }
    }

    /// Cancellation is effective until completion is taken.
    pub fn cancel(&self) {
        if let Some(worker) = &self.worker {
            worker.cancel();
        }
    }
    /// Takes the terminal result exactly once. `None` means pending or already taken.
    pub fn poll(&mut self) -> Option<Result<BooleanResult, EditError>> {
        let worker = self.worker.as_mut()?;
        let result = worker.poll()?;
        let cancelled = worker.is_cancelled();
        self.worker = None;
        Some(if cancelled {
            Err(EditError::Cancelled)
        } else {
            result
                .map_err(EditError::Rejected)
                .and_then(|mesh| BooleanResult::from_worker(self.target, mesh))
        })
    }
}

impl Document {
    pub fn editing(&mut self) -> Editor<'_> {
        Editor(self)
    }
}

// Both desktop and headless preview use the same snapshot, solver and cancellation.
pub(crate) fn start_boolean(document: &Document) -> Result<BackgroundJob<Mesh>, String> {
    let operands = document.boolean_operands()?;
    let resolution = document.boolean_resolution();
    let method = document.boolean_method();
    BackgroundJob::start("clay-boolean-stack", move |cancel| match method {
        BooleanMethod::Voxel => boolean::evaluate(&operands, resolution, cancel),
        BooleanMethod::Surface => fusion::boolean::evaluate(&operands, cancel),
    })
}

impl Editor<'_> {
    fn document_id(&self) -> u64 {
        *self
            .0
            .editing_id
            .get_or_init(|| NEXT_DOCUMENT.fetch_add(1, Ordering::Relaxed))
    }
    pub fn revision(&self) -> u64 {
        self.0.display_revision()
    }
    /// Ordered handles follow the current submodel list, top to bottom.
    pub fn models(&self) -> impl ExactSizeIterator<Item = ModelHandle> + '_ {
        let document = self.document_id();
        let revision = self.revision();
        (0..self.0.model_count()).map(move |index| ModelHandle {
            document,
            revision,
            index,
        })
    }
    pub fn active(&self) -> ModelHandle {
        ModelHandle {
            document: self.document_id(),
            revision: self.revision(),
            index: self.0.active_model_index(),
        }
    }
    pub fn model(&self, handle: ModelHandle) -> Result<ModelRef<'_>, EditError> {
        let index = self.resolve(handle)?;
        self.0.model(index).ok_or(EditError::StaleTarget)
    }
    pub fn history_counts(&self) -> (usize, usize) {
        self.0.history_counts()
    }
    pub fn is_dirty(&self) -> bool {
        self.0.is_dirty()
    }
    fn resolve(&self, handle: ModelHandle) -> Result<usize, EditError> {
        if handle.document == self.document_id()
            && handle.revision == self.revision()
            && handle.index < self.0.model_count()
        {
            Ok(handle.index)
        } else {
            Err(EditError::StaleTarget)
        }
    }
    fn idle(&self) -> Result<(), EditError> {
        if self.0.edit_in_progress() || self.0.instance_preview_active() {
            Err(EditError::Busy)
        } else {
            Ok(())
        }
    }
    fn active_target(&self, handle: ModelHandle) -> Result<(), EditError> {
        if self.resolve(handle)? == self.0.active_model_index() {
            self.idle()
        } else {
            Err(EditError::TargetNotSelected)
        }
    }
    fn mesh_target(&self, handle: ModelHandle) -> Result<(), EditError> {
        self.active_target(handle)?;
        if self.0.attached_array(handle.index).is_some() {
            return Err(EditError::Rejected(
                "Editing the source of an attached array is not supported by this API".into(),
            ));
        }
        Ok(())
    }
    fn count_command(&mut self) -> Result<(), EditError> {
        if let Some(count) = &mut self.0.api_batch {
            if *count >= 64 {
                return Err(EditError::BatchLimit);
            }
            *count += 1;
        }
        Ok(())
    }
    /// Runs up to 64 modelling commands as one labelled history entry.
    /// Returning an error (including Cancelled) restores the original scene
    /// and history. Propagate command errors with `?`. Undo, Redo and nesting
    /// are disallowed during the batch.
    pub fn batch<T>(
        &mut self,
        label: &'static str,
        run: impl FnOnce(&mut Editor<'_>) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        let mut batch = crate::document::editing_batch::EditingBatch::begin(self.0)?;
        let value = run(&mut batch.document().editing())?;
        batch.commit(label);
        Ok(value)
    }
    fn change(&self, previous: u64) -> Change {
        let revision = self.revision();
        Change {
            changed: previous != revision,
            revision,
        }
    }
    pub fn select(&mut self, target: ModelHandle) -> Result<Change, EditError> {
        let index = self.resolve(target)?;
        self.idle()?;
        self.count_command()?;
        self.0.select_submodel(index).map_err(EditError::Rejected)?;
        Ok(self.change(target.revision))
    }
    /// Rebuilds the active model as ordinary polygon geometry. Uses its bounds
    /// centre when non-empty, matching the desktop Modeling primitive action.
    pub fn replace_with_primitive(
        &mut self,
        target: ModelHandle,
        primitive: Primitive,
    ) -> Result<Change, EditError> {
        self.mesh_target(target)?;
        self.count_command()?;
        self.0
            .initialize_modeling_primitive(primitive)
            .map_err(EditError::Rejected)?;
        Ok(self.change(target.revision))
    }
    /// Appends an ordinary polygon primitive at the bottom and selects it.
    /// Its recipe coordinates are scene units. No import or file is involved.
    pub fn append_primitive(
        &mut self,
        name: &str,
        primitive: Primitive,
    ) -> Result<ModelHandle, EditError> {
        self.idle()?;
        self.count_command()?;
        if self.0.model_count() >= 64 {
            return Err(EditError::Rejected("Submodels are limited to 64".into()));
        }
        if name.trim().is_empty() || name.len() > 112 {
            return Err(EditError::Rejected(
                "Primitive name must contain 1–112 bytes".into(),
            ));
        }
        let mesh = primitive.mesh().map_err(EditError::Rejected)?;
        let mut next = self.0.geometry_snapshot();
        next.import_mesh(mesh, name).map_err(EditError::Rejected)?;
        self.0
            .replace_geometry_named(next, "Add modeling primitive")
            .map_err(EditError::Rejected)?;
        Ok(self.active())
    }
    /// Translates in scene units and rotates in radians; the identity is a no-op.
    /// When `respect_mask` is true, masked vertices retain their weighted position.
    pub fn transform(
        &mut self,
        target: ModelHandle,
        transform: Transform,
        respect_mask: bool,
    ) -> Result<Change, EditError> {
        self.mesh_target(target)?;
        self.count_command()?;
        self.0
            .apply_transform(transform, respect_mask)
            .map_err(EditError::Rejected)?;
        self.0.end_stroke();
        Ok(self.change(target.revision))
    }
    pub fn set_boolean_role(
        &mut self,
        handle: ModelHandle,
        role: BooleanRole,
    ) -> Result<Change, EditError> {
        let index = self.resolve(handle)?;
        self.idle()?;
        self.count_command()?;
        let model = self.0.model(index).ok_or(EditError::StaleTarget)?;
        let name = model.name.to_owned();
        let mut metadata = model.metadata.clone();
        metadata.boolean_role = role;
        self.0
            .set_model_metadata(index, name, metadata)
            .map_err(EditError::Rejected)?;
        Ok(self.change(handle.revision))
    }
    /// Group and Boolean method are those of the selected model and scene,
    /// respectively. The default method is voxel at resolution 32.
    pub fn evaluate_boolean(&self, target: ModelHandle) -> Result<BooleanJob, EditError> {
        self.active_target(target)?;
        let worker = start_boolean(self.0).map_err(EditError::Rejected)?;
        Ok(BooleanJob {
            target,
            worker: Some(worker),
        })
    }
    /// Bake creates a new submodel and hides its source operands as one Undo.
    /// A cancelled or stale evaluation cannot write to the scene.
    pub fn bake_boolean(&mut self, preview: BooleanResult) -> Result<ModelHandle, EditError> {
        self.active_target(preview.target)?;
        self.count_command()?;
        self.0
            .bake_boolean(preview.mesh, preview.target.revision)
            .map_err(EditError::Rejected)?;
        Ok(self.active())
    }
    pub fn undo(&mut self) -> Result<Change, EditError> {
        if self.0.api_batch.is_some() {
            return Err(EditError::Busy);
        }
        self.idle()?;
        let previous = self.revision();
        self.0.undo();
        Ok(self.change(previous))
    }
    pub fn redo(&mut self) -> Result<Change, EditError> {
        if self.0.api_batch.is_some() {
            return Err(EditError::Busy);
        }
        self.idle()?;
        let previous = self.revision();
        self.0.redo();
        Ok(self.change(previous))
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{PrimitiveKind, Vec3};
    use std::time::{Duration, Instant};

    fn finish(job: &mut BooleanJob) -> Result<BooleanResult, EditError> {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(result) = job.poll() {
                return result;
            }
            assert!(Instant::now() < deadline, "Boolean job timed out");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn headless_plate_matches_desktop_domain_results_and_history() {
        let mut document = Document::default();
        let mut edit = document.editing();
        let mut cutter = Primitive::for_kind(PrimitiveKind::Cube);
        cutter.size = Vec3(0.35, 1., 0.36);
        edit.replace_with_primitive(edit.active(), cutter).unwrap();
        edit.transform(
            edit.active(),
            Transform {
                translation: Vec3(0.35, 0., 0.),
                ..Default::default()
            },
            true,
        )
        .unwrap();
        edit.set_boolean_role(edit.active(), BooleanRole::Subtract)
            .unwrap();

        let mut plate = Primitive::for_kind(PrimitiveKind::Cube);
        plate.size = Vec3(2., 0.2, 1.);
        let plate = edit.append_primitive("Plate", plate).unwrap();
        edit.set_boolean_role(plate, BooleanRole::Add).unwrap();

        let before = document.project();
        let counts = document.history_counts();
        let mut reference = Document::default();
        reference
            .replace_project(before.clone(), "test.clay")
            .unwrap();
        let mut native = start_boolean(&reference).unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let native_mesh = loop {
            if let Some(result) = native.poll() {
                break result.unwrap();
            }
            assert!(Instant::now() < deadline, "Native Boolean job timed out");
            std::thread::sleep(Duration::from_millis(2));
        };
        reference
            .bake_boolean(native_mesh, reference.display_revision())
            .unwrap();

        let mut edit = document.editing();
        let mut job = edit.evaluate_boolean(edit.active()).unwrap();
        let result = finish(&mut job).unwrap();
        assert!(job.poll().is_none());
        let output = edit.bake_boolean(result).unwrap();
        edit.model(output).unwrap().mesh.validate_closed().unwrap();
        assert_eq!(edit.history_counts(), (counts.0 + 1, 0));
        assert_eq!(document.undo_label(), Some("Bake Boolean stack"));
        let after = document.project();
        assert!(after == reference.project());
        let mut edit = document.editing();
        assert!(edit.undo().unwrap().changed);
        assert!(matches!(edit.model(output), Err(EditError::StaleTarget)));
        assert_eq!(edit.history_counts(), (counts.0, 1));
        assert!(document.project() == before);
        assert!(document.editing().redo().unwrap().changed);
        assert!(document.project() == after);
    }

    #[test]
    fn targets_expire_and_no_ops_preserve_redo_and_dirty_state() {
        let mut document = Document::default();
        let mut other = Document::default();
        let foreign = other.editing().active();
        let mut edit = document.editing();
        assert_eq!(edit.select(foreign), Err(EditError::StaleTarget));
        let previous = edit.active();
        edit.append_primitive("Cube", Primitive::default()).unwrap();
        assert_eq!(edit.select(previous), Err(EditError::StaleTarget));
        assert!(edit.undo().unwrap().changed);
        document.mark_saved("test.clay");
        let mut edit = document.editing();
        let target = edit.active();
        assert!(!edit.is_dirty());
        assert!(!edit.select(target).unwrap().changed);
        assert!(
            !edit
                .transform(target, Transform::default(), true)
                .unwrap()
                .changed
        );
        assert_eq!(edit.history_counts(), (0, 1));
        assert!(!edit.is_dirty());
        document.begin_stroke();
        let mut edit = document.editing();
        assert_eq!(edit.select(target), Err(EditError::Busy));
    }

    #[test]
    fn batch_groups_success_and_rolls_back_failure_and_cancellation() {
        let mut document = Document::default();
        let initial = document.project();
        document
            .editing()
            .batch("Build plate", |edit| {
                let cube = Primitive::for_kind(PrimitiveKind::Cube);
                let added = edit.append_primitive("Plate", cube)?;
                edit.set_boolean_role(added, BooleanRole::Add)?;
                edit.transform(
                    edit.active(),
                    Transform {
                        translation: Vec3(1., 0., 0.),
                        ..Default::default()
                    },
                    true,
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(document.undo_label(), Some("Build plate"));
        assert_eq!(document.history_counts(), (1, 0));
        document.editing().undo().unwrap();
        assert!(document.project() == initial);
        document.mark_saved("test.clay");

        let mut leaked = None;
        for cancel in [false, true] {
            let outcome = document.editing().batch("Rejected build", |edit| {
                leaked = Some(edit.append_primitive("Tentative", Primitive::default())?);
                if cancel {
                    Err(EditError::Cancelled)
                } else {
                    edit.append_primitive("", Primitive::default()).map(|_| ())
                }
            });
            assert!(outcome.is_err());
            assert!(document.project() == initial);
            assert_eq!(document.history_counts(), (0, 1));
            assert!(!document.is_dirty());
            assert!(matches!(
                document.editing().model(leaked.unwrap()),
                Err(EditError::StaleTarget)
            ));
        }

        let mut edit = document.editing();
        assert_eq!(
            edit.batch("No-op", |edit| {
                let target = edit.active();
                for _ in 0..64 {
                    assert!(!edit.select(target)?.changed);
                }
                assert_eq!(edit.undo(), Err(EditError::Busy));
                edit.select(target).map(|_| ())
            }),
            Err(EditError::BatchLimit)
        );
        assert_eq!(edit.history_counts(), (0, 1));
        assert!(!edit.is_dirty());
        assert!(edit.redo().unwrap().changed);
        assert_eq!(edit.models().len(), 2);
    }

    #[test]
    fn cancelled_or_stale_boolean_cannot_bake() {
        let mut document = Document::default();
        let mut edit = document.editing();
        let cube = Primitive::for_kind(PrimitiveKind::Cube);
        edit.replace_with_primitive(edit.active(), cube).unwrap();
        edit.set_boolean_role(edit.active(), BooleanRole::Add)
            .unwrap();
        let mut cancelled = edit.evaluate_boolean(edit.active()).unwrap();
        assert_eq!(cancelled.state(), BooleanJobState::Evaluating);
        cancelled.cancel();
        assert_eq!(cancelled.state(), BooleanJobState::Cancelling);
        assert!(matches!(finish(&mut cancelled), Err(EditError::Cancelled)));
        assert_eq!(cancelled.state(), BooleanJobState::Finished);

        let mut job = edit.evaluate_boolean(edit.active()).unwrap();
        let result = finish(&mut job).unwrap();
        edit.set_boolean_role(edit.active(), BooleanRole::Regular)
            .unwrap();
        let before = edit.history_counts();
        assert_eq!(edit.bake_boolean(result), Err(EditError::StaleTarget));
        assert_eq!(edit.models().len(), 1);
        assert_eq!(edit.history_counts(), before);
    }
}
