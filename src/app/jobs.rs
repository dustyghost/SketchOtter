//! Coordinate background geometry jobs and transactional completion.
use super::*;

/// Keep the history snapshot with its worker. Cancellation releases the snapshot
/// immediately, but the worker still occupies the slot until it finishes.
pub(super) struct PendingMeshJob {
    worker: MeshJob,
    settings: Option<crate::diagnostics::EditSettings>,
}

impl PendingMeshJob {
    pub(super) fn is_cancelled(&self) -> bool {
        self.worker.is_cancelled()
    }
}

impl App {
    pub(super) fn start_mesh_job(&mut self, operation: Operation) -> Result<(), String> {
        if matches!(operation, Operation::ImportObj(_)) {
            if self.document.model_count() >= 64 {
                return Err("Submodels are limited to 64".into());
            }
        } else if !matches!(
            operation,
            Operation::BakeInstances(_) | Operation::MakeTubeSculptable(_)
        ) {
            self.document.require_sculpt_mesh()?;
        }
        if self.mesh_job.is_some() {
            return Err("A mesh operation is already running".into());
        }
        let was_dragging = self.viewport.session.gesture.is_some();
        if matches!(operation, Operation::SlicePath(..)) {
            self.viewport.pause_slice_path(&mut self.document);
        } else {
            self.viewport.cancel(&mut self.document);
        }
        self.mesh_job = Some(PendingMeshJob {
            settings: Some(self.document.capture_edit_settings()),
            worker: MeshJob::start(self.document.geometry_snapshot(), operation.clone())?,
        });
        if was_dragging {
            self.viewport.wait_for_release();
        }
        self.ui.mesh_busy = true;
        self.ui.status = format!("{}…", operation.label());
        Ok(())
    }
    pub(super) fn cancel_mesh_job(&mut self) {
        if let Some(job) = &mut self.mesh_job {
            job.worker.cancel();
            job.settings = None;
            self.ui.status = "Mesh operation cancelled; original mesh kept".into();
        }
        self.ui.mesh_busy = self.mesh_job.is_some();
    }
    pub(super) fn take_finished_mesh_job(
        &mut self,
    ) -> Option<(
        PendingMeshJob,
        Result<crate::sculpt::ValidatedGeometry, String>,
    )> {
        let result = self.mesh_job.as_mut()?.worker.poll()?;
        let job = self.mesh_job.take()?;
        self.ui.mesh_busy = false;
        Some((job, result))
    }
    pub(super) fn poll_mesh_job(&mut self) {
        if let Some((job, result)) = self.take_finished_mesh_job() {
            if job.is_cancelled() {
                return;
            }
            let operation = job.worker.operation;
            let label = operation.history_label();
            let settings = job.settings;
            match result.and_then(|geometry| {
                if matches!(operation, Operation::Edges(_))
                    && self.document.geometry_matches(geometry.geometry())
                {
                    Ok(())
                } else {
                    self.document
                        .commit_validated_geometry(geometry, label, settings)
                }
            }) {
                Ok(()) => {
                    if matches!(
                        operation,
                        Operation::ImportObj(_) | Operation::Slice(..) | Operation::SlicePath(..)
                    ) {
                        self.ui.show_polygroups = true;
                    }
                    if matches!(
                        operation,
                        Operation::ImportObj(_) | Operation::BakeInstances(_)
                    ) {
                        self.ui.selected_vertex_group = None;
                        self.viewport
                            .reset_transform_pivot(&self.document, self.ui.transform_mode);
                    }
                    if matches!(operation, Operation::MakeTubeSculptable(_)) {
                        // Close the editor only after the bake has committed. A
                        // cancelled or rejected conversion leaves the Tube editable.
                        let _ = self.dispatch_path(crate::command::PathCommand::Close);
                        self.sync_path_history_state();
                        self.document.selected_instance = None;
                        self.ui.selected_vertex_group = None;
                        self.ui.modeling.active = false;
                        self.ui.edges.selecting = false;
                        self.ui.selection_tool = None;
                        self.ui.slice_active = false;
                        self.ui.materials.sampling = false;
                        self.ui.arrange_references = false;
                        self.ui.instances.placing = false;
                        self.viewport.object_brush = None;
                        self.ui.transform_mode = crate::viewport::TransformMode::Sculpt;
                        self.viewport
                            .reset_transform_pivot(&self.document, self.ui.transform_mode);
                        self.ui.status =
                            "Tube converted to a sculptable submodel. Undo restores the live Tube."
                                .into();
                        return;
                    }
                    self.ui.status = format!(
                        "{} complete: {} vertices, {} triangles",
                        operation.history_label(),
                        self.document.mesh().vertices.len(),
                        self.document.mesh().triangles.len()
                    )
                }
                Err(error) => {
                    self.diagnostic_warning(&format!(
                        "{} failed; detailed error text withheld",
                        operation.history_label()
                    ));
                    self.ui.status = error;
                }
            }
        }
    }
}
