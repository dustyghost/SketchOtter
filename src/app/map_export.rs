//! Snapshot-based unified export; no model assignments or history changes.
use super::*;
use crate::{
    background_job::BackgroundJob,
    persistence::map_export::{Recipe, Source},
};
use std::{path::PathBuf, time::Duration};
pub(super) struct Job {
    worker: BackgroundJob<PathBuf>,
}
impl App {
    pub(super) fn start_map_export(
        &mut self,
        recipe: Recipe,
        directory: String,
    ) -> Result<(), String> {
        if self.map_export.is_some() || self.texture_set_export.is_some() || self.detail_bake.busy()
        {
            return Err("Wait for or cancel the current export or bake operation.".into());
        }
        let infos = crate::ui::texture_export::source_infos(
            &self.document,
            self.ui.detail_bake.candidate.as_deref(),
            self.ui.detail_bake.displacement,
            recipe.surface_size,
        );
        let model = self
            .document
            .model(self.document.active_model_index())
            .unwrap();
        recipe.plan(model.name, &infos)?;
        let packed_roles: Vec<_> = recipe
            .packs
            .iter()
            .flat_map(|p| p.rgba)
            .filter_map(|c| {
                if let persistence::map_export::PackComponent::Map { role, .. } = c {
                    Some(role)
                } else {
                    None
                }
            })
            .collect();
        let needed =
            |m: &persistence::map_export::Choice| m.enabled || packed_roles.contains(&m.role);
        let uses_current = recipe.include_reference
            || recipe
                .maps
                .iter()
                .any(|m| needed(m) && matches!(m.source, Source::Current(_)));
        let capture = recipe.target != persistence::map_conventions::ExportTarget::Generic
            || recipe
                .maps
                .iter()
                .any(|m| needed(m) && matches!(m.source, Source::Surface(_)));
        let current = if uses_current {
            Some(self.checked_map_export_bundle()?)
        } else {
            None
        };
        let mesh = self.document.mesh();
        let bytes = mesh
            .vertices
            .len()
            .saturating_mul(64)
            .saturating_add(mesh.triangles.len().saturating_mul(128))
            .saturating_add(
                mesh.materials
                    .len()
                    .saturating_mul(std::mem::size_of::<crate::sculpt::Material>()),
            );
        if capture && bytes > 256 * 1024 * 1024 {
            return Err("This surface exceeds the export capture snapshot budget. Use assigned/saved sources with Separate maps, or reduce the model before capturing.".into());
        }
        let mut ids: std::collections::HashSet<u64> = recipe
            .maps
            .iter()
            .filter(|m| needed(m))
            .filter_map(|m| {
                if let Source::Saved(id) = m.source {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        for output in &recipe.legacy_outputs {
            match output.source {
                persistence::texture_set::Source::Asset { id }
                | persistence::texture_set::Source::RawAsset { id } => {
                    ids.insert(id);
                }
                persistence::texture_set::Source::Packed { rgba } => {
                    for c in rgba {
                        if let persistence::texture_set::Component::Image { id, .. } = c {
                            ids.insert(id);
                        }
                    }
                }
                _ => (),
            }
        }
        let assets = ids
            .into_iter()
            .map(|id| {
                self.document.texture_asset(id).cloned().ok_or_else(|| {
                    "A selected saved image is no longer available. Choose another source."
                        .to_owned()
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let snapshot = persistence::map_export::Snapshot {
            model: model.name.to_owned(),
            opacity_mode: model.metadata.opacity_mode,
            mesh: if capture {
                mesh.clone()
            } else {
                Default::default()
            },
            assigned: mesh.uv.textures.clone(),
            assets,
            current,
        };
        let path = PathBuf::from(directory.trim());
        if directory.trim().is_empty() {
            return Err("Choose a new export folder.".into());
        }
        let worker = BackgroundJob::start("sketchotter-export-maps", move |cancel| {
            persistence::map_export::export(&path, &recipe, snapshot, &cancel)
        })?;
        self.map_export = Some(Job { worker });
        self.ui.texture_export.busy = true;
        self.ui.texture_export.notice = "Exporting an immutable copy of the selected maps…".into();
        self.ui.uv.texture_set_busy = true;
        self.ui.detail_bake.exporting = true;
        Ok(())
    }
    pub(super) fn cancel_map_export(&mut self) {
        if let Some(job) = &self.map_export {
            job.worker.cancel();
            self.ui.texture_export.notice =
                "Cancelling after the current bounded export stage…".into();
        }
    }
    pub(super) fn poll_map_export(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.map_export else {
            return;
        };
        let Some(result) = job.worker.poll() else {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        };
        self.map_export = None;
        self.ui.texture_export.busy = false;
        self.ui.uv.texture_set_busy = false;
        self.ui.detail_bake.exporting = false;
        let notice = match result {
            Ok(path) => {
                self.ui.detail_bake.last_export_directory = Some(path.clone());
                format!("Texture export complete: {}", path.display())
            }
            Err(error) => error,
        };
        self.ui.texture_export.notice = notice.clone();
        self.ui.status = notice;
    }
}
