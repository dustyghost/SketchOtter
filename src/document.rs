//! Owns persistent content and mesh edits. No UI, window, or tablet dependencies.
use crate::{
    history::History,
    sculpt::{
        AdaptiveBudget, AdaptiveSettings, Alpha, Brush, Dab, Geometry, Kind, Mesh, MeshSettings,
        Project, Symmetry, validate_brush,
    },
};
mod alphas;
mod attributes;
mod brushes;
mod diagnostics;
mod edit;
mod fusion;
mod mask;
mod mesh;
mod modeling;
pub(crate) use modeling::SelectionGroupEdit;
mod modeling_groups;
mod path_stroke;
mod paths;
mod primitive;
mod tube;
mod tube_junction_weld;
pub use path_stroke::{PathStrokeOptions, PathStrokePreview, PathStrokeRequest, PathStrokeSession};
pub(crate) use tube::TubeCurveEdit;
mod panels;
mod projection;
mod retopology;
pub use projection::ProjectionSource;
mod arrays;
mod boolean;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod boolean_tests;
mod cage;
mod cameras;
mod instances;
mod layer_snapshots;
mod materials;
mod native_layers;
mod paint;
mod references;
pub(crate) mod regions;
mod relax;
mod scene;
mod shape_snapshots;
pub(crate) use layer_snapshots::SnapshotCommand;
pub(crate) use native_layers::LayerCommand;
pub(crate) use shape_snapshots::ShapeCommand;
mod baked_images;
mod stroke;
#[cfg(all(
    test,
    any(target_os = "linux", target_os = "macos"),
    not(feature = "focused-retopology")
))]
pub(crate) mod stroke_capture;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;
mod texture_library;
mod thickness;
mod transform;
mod uv;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod visibility_cache_tests;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod visibility_edit_tests;
pub(crate) use edit::EditKind;
use edit::EditSession;

pub struct ModelRef<'a> {
    pub name: &'a str,
    pub metadata: &'a crate::sculpt::ModelMetadata,
    pub mesh: &'a Mesh,
    pub settings: &'a MeshSettings,
}
impl<'a> ModelRef<'a> {
    pub fn display_mesh(&self, current: bool) -> &'a Mesh {
        if current || !self.mesh.materials.is_empty() || !self.mesh.uv.textures.is_empty() {
            self.mesh
        } else {
            self.settings.lower.first().unwrap_or(self.mesh)
        }
    }
}
pub struct Document {
    duplicate_transform: Option<transform::DuplicateTransform>,
    instance_preview: Option<instances::Preview>,
    instance_cache: std::sync::OnceLock<Result<instances::ResolvedInstances, String>>,
    pub(crate) selected_instance: Option<(u64, usize)>,
    array_source_edit: Option<u64>,
    alphas: Vec<crate::sculpt::alpha::Asset>,
    stencil: Option<crate::sculpt::alpha::Stencil>,
    references: Vec<crate::reference::ReferenceImage>,
    saved_cameras: Vec<crate::saved_camera::SavedCamera>,
    layer_snapshots: Vec<crate::sculpt::layer_snapshots::LayerSnapshot>,
    layer_identity_high_water: u64,
    keep_inactive_levels: bool,
    pub(crate) xray_all: bool,
    xray_parts: Vec<std::sync::Weak<()>>,
    project_session: u64,
    shape_snapshots: Vec<crate::sculpt::shape_snapshots::ShapeSnapshot>,
    restore_shape_target: Option<u64>,
    shape_topology: std::sync::OnceLock<u64>,
    geometry: Geometry,
    // Effective visibility of the active source mesh. UI readers share one
    // scan until the document's existing display invalidation boundary.
    hidden_face_count: std::sync::OnceLock<usize>,
    masked_face_count: std::sync::OnceLock<usize>,
    #[cfg(test)]
    hidden_count_scans: std::sync::atomic::AtomicUsize,
    regions: regions::Journal,
    display_revision: u64,
    geometry_display_revision: u64,
    source_revision: u64,
    // Preserved only for level navigation without attribute changes. Every edit,
    // including texture-only changes, invalidates saved level displays.
    level_content_revision: u64,
    brushes: Vec<Brush>,
    history: History,
    diagnostic_context: Option<serde_json::Value>,
    symmetry: Symmetry,
    dirty: bool,
    edit: Option<EditSession>,
    stroke_active: bool,
    layer_record_target: Option<(u64, usize)>,
    pub(crate) restore_shape_noop: bool,
    layer_stroke_dirty_before: Option<bool>,
    layer_strength_before: Option<native_layers::StrengthDraft>,
    relax_surface: Option<(u64, crate::sculpt::RelaxationSurface)>,
    relax_stroke: Option<(bool, crate::diagnostics::EditSettings)>,
    pub(crate) texture_paint: Option<crate::sculpt::texture::Channel>,
    paint_stroke: Option<(bool, crate::diagnostics::EditSettings)>,
    paint_sequence: u32,
    paint_scratch: crate::sculpt::texture::PaintScratch,
    pub(crate) relax_status: Option<String>,
    stroke_deformed: bool,
    stroke_before: Option<Geometry>,
    stroke_flatten_planes: Vec<(crate::sculpt::Vec3, crate::sculpt::Vec3)>,
    current_path: String,
    has_saved_path: bool,
    adaptive_budget: AdaptiveBudget,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            duplicate_transform: None,
            instance_preview: None,
            instance_cache: Default::default(),
            selected_instance: None,
            array_source_edit: None,
            alphas: Vec::new(),
            stencil: None,
            references: Vec::new(),
            saved_cameras: Vec::new(),
            layer_snapshots: Vec::new(),
            layer_identity_high_water: 0,
            keep_inactive_levels: false,
            xray_all: false,
            xray_parts: Vec::new(),
            project_session: 0,
            shape_snapshots: Vec::new(),
            restore_shape_target: None,
            shape_topology: std::sync::OnceLock::new(),
            geometry: Geometry::new(Mesh::starting_sphere()),
            hidden_face_count: Default::default(),
            masked_face_count: Default::default(),
            #[cfg(test)]
            hidden_count_scans: Default::default(),
            regions: regions::Journal::default(),
            display_revision: 0,
            geometry_display_revision: 0,
            source_revision: 0,
            level_content_revision: 0,
            brushes: Kind::ALL
                .into_iter()
                .map(Brush::new)
                .chain(std::iter::once(Brush::alpha_drag()))
                .collect(),
            history: History::default(),
            diagnostic_context: None,
            symmetry: Symmetry::default(),
            dirty: false,
            edit: None,
            stroke_active: false,
            layer_record_target: None,
            restore_shape_noop: false,
            layer_stroke_dirty_before: None,
            layer_strength_before: None,
            relax_surface: None,
            relax_stroke: None,
            texture_paint: None,
            paint_stroke: None,
            paint_sequence: 0,
            paint_scratch: Default::default(),
            relax_status: None,
            stroke_deformed: false,
            stroke_before: None,
            stroke_flatten_planes: Vec::new(),
            current_path: "sculpt.clay".into(),
            has_saved_path: false,
            adaptive_budget: AdaptiveBudget::default(),
        }
    }
}
impl Document {
    /// Session-only invalidation token for display geometry, materials, and ownership.
    pub(crate) fn stroke_active(&self) -> bool {
        self.stroke_active
    }
    pub(crate) fn display_revision(&self) -> u64 {
        self.display_revision
    }
    pub(crate) fn hidden_face_count(&self) -> usize {
        *self.hidden_face_count.get_or_init(|| {
            #[cfg(test)]
            self.hidden_count_scans
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.mesh().hidden_face_count()
        })
    }
    pub(crate) fn geometry_display_revision(&self) -> u64 {
        self.geometry_display_revision
    }
    pub(crate) fn level_display_key(&self) -> (u64, usize) {
        (self.level_content_revision, self.mesh_settings().level())
    }
    // Invalidate edit tokens and level caches while retaining the current
    // positions, topology and normals (texture edits or preview commitment).
    fn display_changed_preserving_geometry(&mut self) {
        self.regions.clear();
        self.hidden_face_count.take();
        self.masked_face_count.take();
        self.display_revision = self.display_revision.wrapping_add(1);
        self.level_content_revision = self.display_revision;
    }
    pub(crate) fn set_keep_inactive_levels(&mut self, keep: bool) {
        if self.keep_inactive_levels != keep {
            self.keep_inactive_levels = keep;
            self.display_changed();
        }
    }
    pub(crate) fn show_current_level(&self, index: usize) -> bool {
        self.keep_inactive_levels || index == self.active_model_index()
    }
    fn display_changed(&mut self) {
        self.restore_shape_noop = false;
        self.regions.clear();
        self.invalidate_display();
    }
    fn invalidate_display(&mut self) {
        self.hidden_face_count.take();
        self.masked_face_count.take();
        self.instance_cache.take();
        self.shape_topology.take();
        self.display_revision = self.display_revision.wrapping_add(1);
        self.geometry_display_revision = self.geometry_display_revision.wrapping_add(1);
        self.level_content_revision = self.display_revision;
        self.source_revision = self.display_revision;
    }
    pub(crate) fn source_revision(&self) -> u64 {
        self.source_revision
    }
    fn instances_display_changed(&mut self) {
        let source_revision = self.source_revision;
        self.display_changed();
        self.source_revision = source_revision;
    }
    pub fn brushes(&self) -> &[Brush] {
        &self.brushes
    }
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
    pub(crate) fn edit_in_progress(&self) -> bool {
        self.edit.is_some()
            || self.stroke_active
            || self.duplicate_transform.is_some()
            || self.layer_strength_before.is_some()
    }
    pub(crate) fn recover_project(&mut self, project: Project) -> Result<(), String> {
        self.replace_project(project, "recovered.clay")?;
        self.dirty = true;
        Ok(())
    }
    pub fn current_path(&self) -> &str {
        &self.current_path
    }
    pub fn undo_label(&self) -> Option<&'static str> {
        self.history.undo_label()
    }
    pub fn redo_label(&self) -> Option<&'static str> {
        self.history.redo_label()
    }
    /// Return retained undo and redo counts, in that order, after budget eviction.
    pub fn history_counts(&self) -> (usize, usize) {
        self.history.counts()
    }
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }
    /// Build a saveable snapshot without marking the document saved.
    /// Use committed geometry during native layer and duplicate-transform previews.
    /// The version accounts for inactive models and saved snapshots. Live undo history stays local.
    pub fn project(&self) -> Project {
        let geometry = self
            .layer_stroke_dirty_before
            .and(self.stroke_before.as_ref())
            .or_else(|| {
                self.layer_strength_before
                    .as_ref()
                    .map(|draft| &draft.before)
            })
            .cloned()
            .unwrap_or_else(|| {
                self.duplicate_transform
                    .as_ref()
                    .map_or_else(|| self.geometry_snapshot(), |drag| drag.before.clone())
            });
        let version = self
            .snapshot_format_version()
            .max(Project::version_for_scene(
                &geometry.settings,
                &geometry.scene.active_metadata,
                &geometry.submodels,
            ));
        Project {
            paths: geometry.paths,
            alphas: self.alphas.clone(),
            stencil: self.stencil.clone(),
            references: self.references.clone(),
            saved_cameras: self.saved_cameras.clone(),
            layer_snapshots: self.layer_snapshots.clone(),
            shape_snapshots: self.shape_snapshots.clone(),
            version,
            scene: geometry.scene,
            model_name: geometry.name,
            submodels: geometry.submodels,
            mesh: geometry.mesh,
            brushes: self
                .brushes
                .iter()
                .filter(|b| b.kind != Kind::RestoreShape)
                .cloned()
                .collect(),
            symmetry: self.symmetry.clone(),
            mesh_settings: geometry.settings,
        }
    }
    pub(crate) fn xray_part(&self, metadata: &crate::sculpt::ModelMetadata) -> bool {
        self.xray_parts
            .iter()
            .any(|part| part.as_ptr() == std::sync::Arc::as_ptr(&metadata.view_key))
    }

    pub(crate) fn toggle_xray(&mut self, index: Option<usize>) {
        if let Some(index) = index {
            let Some(model) = self.model(index) else {
                return;
            };
            let key = std::sync::Arc::downgrade(&model.metadata.view_key);
            let enabled = self.xray_part(model.metadata);
            self.xray_parts
                .retain(|part| part.strong_count() != 0 && !part.ptr_eq(&key));
            if !enabled {
                self.xray_parts.push(key);
            }
        } else {
            self.xray_all = !self.xray_all;
        }
        self.display_changed();
    }

    pub fn has_saved_path(&self) -> bool {
        self.has_saved_path
    }
    /// Adopt the destination and clear the dirty flag. Call only after successful project IO.
    /// This method writes no files.
    pub fn mark_saved(&mut self, path: &str) {
        self.has_saved_path = true;
        self.current_path = path.into();
        self.dirty = false;
    }
    /// Replace the scene, clear history and reset the save path.
    /// The caller must resolve unsaved work before starting a new document.
    pub fn new_sphere(&mut self) {
        self.cancel_native_layer_strength();
        self.array_source_edit = None;
        self.cancel_instance_preview();
        self.selected_instance = None;
        self.cancel_native_layer_stroke();
        self.layer_record_target = None;
        self.end_edit();
        self.texture_paint = None;
        self.references.clear();
        self.saved_cameras.clear();
        self.layer_snapshots.clear();
        self.shape_snapshots.clear();
        self.restore_shape_target = None;
        self.layer_identity_high_water = 0;
        self.xray_all = false;
        self.xray_parts.clear();
        self.project_session = self.project_session.wrapping_add(1);
        self.stencil = None;
        self.geometry = Geometry::new(Mesh::starting_sphere());
        self.display_changed();
        self.history.reset();
        self.dirty = false;
        self.end_stroke();
        self.current_path = "untitled.clay".into();
        self.has_saved_path = false;
    }
    /// Validate before changing anything, so an invalid open leaves the current document intact.
    pub fn replace_project(&mut self, project: Project, path: &str) -> Result<(), String> {
        self.install_project(project, path)
    }

    fn install_project(&mut self, mut project: Project, path: &str) -> Result<(), String> {
        project.validate()?;
        project.restore_smooth_surfaces();
        let identity_high_water = Self::initialize_layer_identities(&mut project)?;
        self.cancel_native_layer_strength();
        self.cancel_native_layer_stroke();
        self.layer_record_target = None;
        self.array_source_edit = None;
        self.cancel_instance_preview();
        self.selected_instance = None;
        self.texture_paint = None;
        self.end_edit();
        self.geometry = Geometry {
            paths: project.paths,
            scene: project.scene,
            name: project.model_name,
            submodels: project.submodels,
            mesh: project.mesh,
            settings: project.mesh_settings,
        };
        self.display_changed();
        self.alphas = project.alphas;
        self.stencil = project.stencil;
        self.references = project.references;
        self.saved_cameras = project.saved_cameras;
        self.layer_snapshots = project.layer_snapshots;
        self.shape_snapshots = project.shape_snapshots;
        self.restore_shape_target = None;
        self.layer_identity_high_water = identity_high_water;
        self.xray_all = false;
        self.xray_parts.clear();
        self.project_session = self.project_session.wrapping_add(1);
        self.brushes = project.brushes;
        if !self.shape_snapshots.is_empty() {
            self.ensure_restore_shape_brush();
        }
        self.symmetry = project.symmetry;
        self.history.reset();
        self.end_stroke();
        self.mark_saved(path);
        Ok(())
    }
    /// End pending edits and restore the nearest retained geometry if available.
    /// A successful swap marks the document dirty and can evict older history.
    pub fn undo(&mut self) {
        self.cancel_native_layer_strength();
        self.cancel_native_layer_stroke();
        self.layer_record_target = None;
        self.cancel_instance_preview();
        self.selected_instance = None;
        self.end_edit();
        self.end_stroke();
        let previous_ids: Vec<_> = self.materials().iter().map(|a| a.id).collect();
        if self.history.undo(&mut self.geometry) {
            self.dirty = true;
            self.display_changed();
            self.sync_material_brushes(&previous_ids);
            self.reconcile_paint_target();
        }
    }
    /// End pending edits and reapply the nearest retained change if available.
    /// A newly committed geometry edit discards the previous redo branch.
    pub fn redo(&mut self) {
        self.cancel_native_layer_strength();
        self.cancel_native_layer_stroke();
        self.layer_record_target = None;
        self.cancel_instance_preview();
        self.selected_instance = None;
        self.end_edit();
        self.end_stroke();
        let previous_ids: Vec<_> = self.materials().iter().map(|a| a.id).collect();
        if self.history.redo(&mut self.geometry) {
            self.sync_material_brushes(&previous_ids);
            self.reconcile_paint_target();
            self.dirty = true;
            self.display_changed();
        }
    }
}
