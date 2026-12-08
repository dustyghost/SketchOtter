//! Atomic history boundary for the bounded editing API.
use super::*;
use crate::editing::EditError;

pub(crate) struct EditingBatch<'a> {
    document: &'a mut Document,
    before: Option<Geometry>,
    settings: Option<crate::diagnostics::EditSettings>,
    dirty: bool,
    array_source_edit: Option<u64>,
    selected_instance: Option<(u64, usize)>,
    texture_paint: Option<crate::sculpt::texture::Channel>,
    initial_revision: u64,
}

impl EditingBatch<'_> {
    pub(crate) fn begin(document: &mut Document) -> Result<EditingBatch<'_>, EditError> {
        if document.edit_in_progress()
            || document.instance_preview_active()
            || document.api_batch.is_some()
        {
            return Err(EditError::Busy);
        }
        let settings = document.capture_edit_settings();
        let bytes = crate::history::snapshot_entry_bytes(&document.geometry, &settings);
        let limit = document.history_retention().memory_mib * 1024 * 1024;
        if bytes > limit {
            return Err(EditError::Rejected(
                "Scene exceeds the editing batch history budget".into(),
            ));
        }
        let before = document.geometry.clone();
        document.api_batch = Some(0);
        Ok(EditingBatch {
            before: Some(before),
            settings: Some(settings),
            dirty: document.dirty,
            array_source_edit: document.array_source_edit,
            selected_instance: document.selected_instance,
            texture_paint: document.texture_paint,
            initial_revision: document.display_revision(),
            document,
        })
    }

    pub(crate) fn document(&mut self) -> &mut Document {
        self.document
    }

    pub(crate) fn commit(mut self, label: &'static str) {
        self.document.api_batch = None;
        // Do not invalidate history or dirty the project for a net no-op.
        if self
            .before
            .as_ref()
            .is_some_and(|before| before == &self.document.geometry)
        {
            self.restore_session();
            self.before = None;
        } else if let Some(before) = self.before.take() {
            self.document
                .history
                .record_owned(before, label, self.settings.take());
        }
    }

    fn restore_session(&mut self) {
        self.document.dirty = self.dirty;
        self.document.array_source_edit = self.array_source_edit;
        self.document.selected_instance = self.selected_instance;
        self.document.texture_paint = self.texture_paint;
    }
}

impl Drop for EditingBatch<'_> {
    fn drop(&mut self) {
        if let Some(before) = self.before.take() {
            self.document.api_batch = None;
            self.document.end_edit();
            self.document.end_stroke();
            self.document.geometry = before;
            self.restore_session();
            if self.document.display_revision() != self.initial_revision {
                // Handles created during a failed batch must not be reusable.
                self.document.display_changed();
            }
        }
    }
}
