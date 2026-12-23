//! Submodels, scene organization, and model metadata.
use super::*;

impl Document {
    /// Keep the global brush target usable after switching model or restoring history.
    /// Returns true when an unavailable image target fell back to vertices.
    pub(crate) fn reconcile_paint_target(&mut self) -> bool {
        let Some(channel) = self.texture_paint else {
            return false;
        };
        let mesh = self.mesh();
        let valid = mesh.uv.current(mesh)
            && mesh
                .uv
                .textures
                .iter()
                .any(|texture| texture.channel == channel)
            && (0..mesh.uv.corners.len()).any(|face| mesh.uv.mapped(face))
            && mesh
                .uv
                .corners
                .iter()
                .enumerate()
                .filter(|(face, _)| mesh.uv.mapped(*face))
                .all(|(_, corners)| {
                    crate::sculpt::uv::area(*corners).abs() >= 1e-12
                        && corners
                            .iter()
                            .flatten()
                            .all(|value| (0. ..=1.).contains(value))
                });
        if !valid {
            self.texture_paint = None;
        }
        !valid
    }

    pub fn active_model_index(&self) -> usize {
        self.geometry.scene.active_index
    }
    pub fn model_count(&self) -> usize {
        self.geometry.submodels.len() + 1
    }
    pub fn model(&self, index: usize) -> Option<ModelRef<'_>> {
        if index >= self.model_count() {
            return None;
        }
        if index == self.active_model_index() {
            Some(ModelRef {
                name: &self.geometry.name,
                metadata: &self.geometry.scene.active_metadata,
                mesh: self.mesh(),
                settings: self.mesh_settings(),
            })
        } else {
            let model = &self.geometry.submodels[if index > self.active_model_index() {
                index - 1
            } else {
                index
            }];
            Some(ModelRef {
                name: &model.name,
                metadata: &model.metadata,
                mesh: &model.mesh,
                settings: &model.mesh_settings,
            })
        }
    }
    pub fn submodel_names(&self) -> impl Iterator<Item = &str> {
        (0..self.model_count()).map(|i| self.model(i).unwrap().name)
    }
    pub fn groups(&self) -> &[String] {
        &self.geometry.scene.groups
    }
    pub fn active_visible(&self) -> bool {
        self.geometry.scene.active_metadata.visible
    }
    pub(super) fn ordered_models(&self) -> Vec<crate::sculpt::Submodel> {
        (0..self.model_count())
            .map(|i| {
                let m = self.model(i).unwrap();
                crate::sculpt::Submodel {
                    name: m.name.into(),
                    metadata: m.metadata.clone(),
                    mesh: m.mesh.clone(),
                    mesh_settings: m.settings.clone(),
                }
            })
            .collect()
    }
    pub(super) fn install_models(
        &mut self,
        mut models: Vec<crate::sculpt::Submodel>,
        active: usize,
    ) {
        let selected = models.remove(active);
        self.geometry.mesh = selected.mesh;
        self.geometry.settings = selected.mesh_settings;
        self.geometry.name = selected.name;
        self.geometry.scene.active_metadata = selected.metadata;
        self.geometry.scene.active_index = active;
        self.array_source_edit = None;
        self.selected_instance = None;
        self.geometry.submodels = models;
        self.reconcile_paint_target();
        self.dirty = true;
        self.display_changed();
    }
    pub(super) fn snapshot_model_exists(&self, id: u64) -> bool {
        (0..self.model_count())
            .filter_map(|index| self.model(index))
            .any(|model| model.metadata.model_id == id)
    }

    pub(super) fn ensure_active_model_identity(&self, next: &mut Geometry) -> Result<(), String> {
        // Plain meshes can share the sentinel ID 0 until an edit needs a
        // stable reference to this submodel.
        if next.scene.active_metadata.model_id == 0 {
            next.scene.active_metadata.model_id = next
                .submodels
                .iter()
                .map(|model| model.metadata.model_id)
                .chain(next.paths.iter().map(|path| path.target))
                .chain(self.snapshot_model_ids())
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("Model identity limit reached")?;
        }
        Ok(())
    }

    pub fn select_submodel(&mut self, index: usize) -> Result<(), String> {
        self.cancel_instance_preview();
        self.selected_instance = None;
        self.end_edit();
        if index >= self.model_count() {
            return Err("Submodel no longer exists".into());
        }
        if index == self.active_model_index() {
            return Ok(());
        }
        self.array_source_edit = None;
        self.end_edit();
        self.end_stroke();
        self.record_edit("Select submodel");
        let old_active = self.active_model_index();
        let target = index - usize::from(index > old_active);
        let mut selected = self.geometry.submodels.remove(target);
        std::mem::swap(&mut self.geometry.mesh, &mut selected.mesh);
        std::mem::swap(&mut self.geometry.settings, &mut selected.mesh_settings);
        std::mem::swap(&mut self.geometry.name, &mut selected.name);
        std::mem::swap(
            &mut self.geometry.scene.active_metadata,
            &mut selected.metadata,
        );
        self.geometry
            .submodels
            .insert(old_active - usize::from(old_active > index), selected);
        self.geometry.scene.active_index = index;
        self.reconcile_paint_target();
        self.dirty = true;
        self.display_changed();
        Ok(())
    }
    /// Delete the active model as one scene edit. The final model becomes an
    /// empty, ordinary mesh slot because projects always own one active model.
    /// Returns false when that slot is already empty and reset.
    /// Remove the active model or reset the final slot to an empty mesh.
    /// Returns false for a linked source in use or an already empty final slot.
    /// Resolve confirmation in the controller before calling this method.
    pub fn delete_submodel(&mut self) -> bool {
        if self.instance_source_in_use(self.active_model_index()) {
            return false;
        }
        let active = self.active_model_index();
        let mut models = self.ordered_models();
        let next = if models.len() == 1 {
            let empty = crate::sculpt::Submodel {
                name: "Empty model".into(),
                metadata: Default::default(),
                mesh: Mesh::default(),
                mesh_settings: Default::default(),
            };
            if models[0] == empty {
                return false;
            }
            models[0] = empty;
            0
        } else {
            let order = self.submodel_panel_order();
            let position = order
                .iter()
                .position(|&i| i == active)
                .expect("active model is in panel");
            let neighbor = order
                .get(position + 1)
                .copied()
                .unwrap_or_else(|| order[position - 1]);
            models.remove(active);
            neighbor - usize::from(neighbor > active)
        };
        self.end_edit();
        self.end_stroke();
        self.record_edit("Delete submodel");
        let owner = self.instance_model_id(active);
        self.geometry.scene.instances.sets.retain(|s|!matches!(&s.layout, crate::sculpt::instances::Layout::Array(a) if a.owner==Some(owner)));
        self.install_models(models, next);
        true
    }

    pub fn duplicate_model(&mut self, extract: bool) -> Result<(), String> {
        self.duplicate_model_impl(extract, true)
    }

    pub(super) fn duplicate_model_impl(
        &mut self,
        extract: bool,
        record: bool,
    ) -> Result<(), String> {
        // Copying an editable stack would copy its snapshot identities onto
        // an unrelated object. Keep the source intact until duplication has
        // an explicit policy for new layer IDs and cross-model snapshots.
        if !extract && self.native_layers().is_some() {
            return Err("Cannot duplicate a model with editable sculpt layers. Bake Visible first, or cancel.".into());
        }
        if self.model_count() >= 64 {
            return Err("Submodels are limited to 64".into());
        }
        if extract {
            self.require_sculpt_mesh()?;
        }
        self.end_edit();
        // Finish texture padding and synchronize shared uses before cloning.
        self.end_stroke();
        let mesh = if extract {
            self.mesh()
                .extract_masked_threshold(self.geometry.scene.active_metadata.mask_threshold)?
        } else {
            self.mesh().clone()
        };
        let settings = if extract {
            MeshSettings::default()
        } else {
            self.geometry.settings.clone()
        };
        let attached = (!extract)
            .then(|| self.attached_array(self.active_model_index()).cloned())
            .flatten();
        let base = if extract { "Extract" } else { "Copy" };
        let mut number = 1;
        let name = loop {
            let name = format!("{base} {number}");
            if !self.submodel_names().any(|existing| existing == name) {
                break name;
            }
            number += 1;
        };
        let mut models = self.ordered_models();
        let index = self.active_model_index();
        let mut metadata = self.geometry.scene.active_metadata.clone();
        metadata.model_id = 0;
        metadata.view_key = Default::default();
        metadata.visible = true;
        let mut library = self.geometry.scene.instances.clone();
        if let Some(mut set) = attached {
            let id = models
                .iter()
                .map(|m| m.metadata.model_id)
                .chain(self.paths().iter().map(|p| p.target))
                .chain(self.snapshot_model_ids())
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("Model identity limit reached")?;
            metadata.model_id = id;
            set.id = self.next_instance_set_id()?;
            set.name = format!("{name} array");
            if let crate::sculpt::instances::Layout::Array(a) = &mut set.layout {
                a.owner = Some(id);
                a.piece.source = crate::sculpt::instances::Source::Model(id);
            }
            library.sets.push(set);
        }
        models.insert(
            index,
            crate::sculpt::Submodel {
                name,
                metadata,
                mesh,
                mesh_settings: settings,
            },
        );
        let references: Vec<_> = models
            .iter()
            .map(|m| (m.metadata.model_id, &m.mesh))
            .collect();
        library.validate_sets(&references, self.paths())?;
        if record {
            self.record_edit(if extract {
                "Extract masked submodel"
            } else {
                "Duplicate submodel"
            });
        }
        self.geometry.scene.instances = library;
        self.install_models(models, index);
        Ok(())
    }
    /// Match the grouped order displayed by the Submodels panel, even when
    /// folder order differs from the underlying scene indices.
    fn submodel_panel_order(&self) -> Vec<usize> {
        std::iter::once("")
            .chain(self.groups().iter().map(String::as_str))
            .flat_map(|group| {
                (0..self.model_count())
                    .filter(move |&i| self.model(i).unwrap().metadata.group == group)
            })
            .collect()
    }
    pub fn merge_down_target(&self) -> Option<usize> {
        let order = self.submodel_panel_order();
        let position = order.iter().position(|&i| i == self.active_model_index())?;
        order.get(position + 1).copied()
    }
    pub fn merge_down(&mut self) -> Result<(), String> {
        let target = self
            .merge_down_target()
            .ok_or("There is no submodel below the active one")?;
        let active = self.active_model_index();
        if self.attached_array(active).is_some() || self.attached_array(target).is_some() {
            return Err("Make the attached arrays editable before merging submodels".into());
        }
        if self.instance_source_in_use(active) || self.instance_source_in_use(target) {
            return Err(
                "Bake or remove linked instance sets before merging their source models".into(),
            );
        }
        let surface = |model: ModelRef<'_>| -> Result<Mesh, String> {
            if model.settings.primitive.is_some() && model.mesh.triangles.is_empty() {
                return Err("Fill the primitive before merging it into a sculpting mesh".into());
            }
            let mut mesh = if model.metadata.temporary_thickness > 0. {
                model.mesh.solidify_with_metadata(model.metadata)?
            } else {
                model.mesh.clone()
            };
            if !model.metadata.visible {
                mesh.set_face_visibility(vec![false; mesh.triangles.len()]);
            }
            Ok(mesh)
        };
        let mesh = surface(self.model(active).unwrap())?
            .merged_with(&surface(self.model(target).unwrap())?)?;
        let mut models = self.ordered_models();
        models[active].mesh = mesh;
        models[active].mesh_settings = MeshSettings::default();
        models[active].metadata.temporary_thickness = 0.;
        models[active].metadata.visible |= models[target].metadata.visible;
        models.remove(target);
        self.end_edit();
        self.end_stroke();
        self.record_edit("Merge down");
        self.install_models(models, active - usize::from(target < active));
        Ok(())
    }
    pub fn set_model_metadata(
        &mut self,
        index: usize,
        name: String,
        mut metadata: crate::sculpt::ModelMetadata,
    ) -> Result<(), String> {
        metadata.validate()?;
        self.end_edit();
        if name.trim().is_empty()
            || name.len() > 128
            || index >= self.model_count()
            || (!metadata.group.is_empty() && !self.groups().contains(&metadata.group))
        {
            return Err("Invalid submodel name or group".into());
        }
        let model = self.model(index).unwrap();
        let old = model.metadata;
        metadata.model_id = old.model_id;
        metadata.view_key = old.view_key.clone();
        if metadata.temporary_thickness > 0.
            && (old.temporary_thickness != metadata.temporary_thickness
                || old.thickness_loops != metadata.thickness_loops
                || old.thickness_crease != metadata.thickness_crease
                || old.thickness_groups != metadata.thickness_groups
                || old.thickness_group_mask != metadata.thickness_group_mask
                || old.thickness_mask_rim != metadata.thickness_mask_rim
                || (old.mask_threshold != metadata.mask_threshold && metadata.thickness_group_mask))
        {
            model.mesh.solidify_with_metadata(&metadata)?;
        }
        if model.name == name && *model.metadata == metadata {
            return Ok(());
        }
        self.end_edit();
        self.end_stroke();
        self.record_edit("Edit submodel");
        if index == self.active_model_index() {
            self.geometry.name = name;
            self.geometry.scene.active_metadata = metadata;
        } else {
            let slot = if index > self.active_model_index() {
                index - 1
            } else {
                index
            };
            self.geometry.submodels[slot].name = name;
            self.geometry.submodels[slot].metadata = metadata;
        }
        self.dirty = true;
        self.display_changed();
        Ok(())
    }
    pub fn reorder_model(&mut self, from: usize, to: usize) -> Result<(), String> {
        if from >= self.model_count() || to >= self.model_count() {
            return Err("Invalid submodel order".into());
        }
        if from == to {
            return Ok(());
        }
        self.end_edit();
        self.end_stroke();
        self.record_edit("Reorder submodels");
        let active = self.active_model_index();
        let new_active = if active == from {
            to
        } else if from < active && to >= active {
            active - 1
        } else if from > active && to <= active {
            active + 1
        } else {
            active
        };
        let mut models = self.ordered_models();
        let moved = models.remove(from);
        models.insert(to, moved);
        self.install_models(models, new_active);
        Ok(())
    }
    pub fn add_group(&mut self, name: String) -> Result<(), String> {
        let name = name.trim().to_string();
        if name.is_empty()
            || name.len() > 128
            || self.groups().len() >= 64
            || self.groups().contains(&name)
        {
            return Err("Choose a unique group name (up to 128 bytes)".into());
        }
        self.end_edit();
        self.end_stroke();
        self.record_edit("Add submodel group");
        self.geometry.scene.groups.push(name);
        self.dirty = true;
        Ok(())
    }
    pub fn remove_group(&mut self, name: &str) -> Result<(), String> {
        if !self.groups().iter().any(|g| g == name) {
            return Err("Group no longer exists".into());
        }
        self.end_edit();
        self.end_stroke();
        self.record_edit("Ungroup submodels");
        self.geometry.scene.groups.retain(|g| g != name);
        if self.geometry.scene.active_metadata.group == name {
            self.geometry.scene.active_metadata.group.clear();
        }
        for m in &mut self.geometry.submodels {
            if m.metadata.group == name {
                m.metadata.group.clear();
            }
        }
        self.display_changed();
        self.dirty = true;
        Ok(())
    }
    pub fn reorder_group(&mut self, from: usize, to: usize) -> Result<(), String> {
        if from >= self.groups().len() || to >= self.groups().len() {
            return Err("Invalid group order".into());
        }
        if from == to {
            return Ok(());
        }
        self.end_edit();
        self.end_stroke();
        self.record_edit("Reorder groups");
        let group = self.geometry.scene.groups.remove(from);
        self.geometry.scene.groups.insert(to, group);
        self.dirty = true;
        Ok(())
    }
    pub fn set_group_visible(&mut self, name: &str, visible: bool) -> Result<(), String> {
        if !self.groups().iter().any(|g| g == name) {
            return Err("Group no longer exists".into());
        }
        if !(0..self.model_count()).any(|i| {
            let m = self.model(i).unwrap();
            m.metadata.group == name && m.metadata.visible != visible
        }) {
            return Ok(());
        }
        self.end_edit();
        self.end_stroke();
        self.record_edit("Group visibility");
        if self.geometry.scene.active_metadata.group == name {
            self.geometry.scene.active_metadata.visible = visible;
        }
        for m in &mut self.geometry.submodels {
            if m.metadata.group == name {
                m.metadata.visible = visible;
            }
        }
        self.dirty = true;
        self.display_changed();
        Ok(())
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod selection_storage_tests {
    use super::*;
    #[test]
    fn texture_target_reconciles_when_switching_to_a_model_without_that_image() {
        use crate::sculpt::{
            Primitive, PrimitiveKind,
            texture::{Channel, Texture},
        };
        let mut document = Document::default();
        let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
        mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
        document
            .replace_geometry(crate::sculpt::Geometry::new(mesh))
            .unwrap();
        document
            .assign_texture(Texture::new(Channel::Color, 32, &Default::default()).unwrap())
            .unwrap();
        document.texture_paint = Some(Channel::Color);
        assert!(!document.reconcile_paint_target());
        document.duplicate_model(false).unwrap();
        assert_eq!(document.texture_paint, Some(Channel::Color));
        document.geometry.submodels[0].mesh.uv.textures.clear();
        let other = 1 - document.active_model_index();
        document.select_submodel(other).unwrap();
        assert_eq!(document.texture_paint, None);
        // A retained image does not make stale or entirely removed UVs paintable.
        document
            .geometry
            .mesh
            .uv
            .textures
            .push(Texture::new(Channel::Color, 32, &Default::default()).unwrap());
        document.texture_paint = Some(Channel::Color);
        document.geometry.mesh.uv.removed = vec![true; document.mesh().triangles.len()];
        assert!(document.reconcile_paint_target());
        assert_eq!(document.texture_paint, None);
    }

    #[test]
    fn selection_moves_existing_mesh_buffers_and_undo_restores_scene_order() {
        let mut document = Document::default();
        document.duplicate_model(false).unwrap();
        document.duplicate_model(false).unwrap();
        for target in [2, 0, 1, 2, 1, 0] {
            let before = document.project();
            let buffers: Vec<_> = (0..document.model_count())
                .map(|i| document.model(i).unwrap().mesh.vertices.as_ptr())
                .collect();
            document.select_submodel(target).unwrap();
            assert_eq!(document.active_model_index(), target);
            for (i, pointer) in buffers.iter().enumerate() {
                assert_eq!(document.model(i).unwrap().mesh.vertices.as_ptr(), *pointer);
            }
            document.undo();
            assert!(document.project() == before);
            document.redo();
            assert_eq!(document.active_model_index(), target);
        }
    }
}

impl Document {
    pub(crate) fn topology_drawing(
        &self,
    ) -> Result<Option<&crate::sculpt::manual::ink::Recipe>, String> {
        let Some(saved) = &self.geometry.scene.active_metadata.topology_drawing else {
            return Ok(None);
        };
        if saved.signature != crate::sculpt::paths::mesh_signature(self.mesh()) {
            return Err("The sculpt or its visibility changed. Undo that change to resume the saved strokes.".into());
        }
        Ok(Some(&saved.recipe))
    }
    fn drawing_for_sculpt(
        &self,
        recipe: crate::sculpt::manual::ink::Recipe,
    ) -> Result<Box<crate::sculpt::TopologyDrawing>, String> {
        recipe.validate()?;
        Ok(Box::new(crate::sculpt::TopologyDrawing {
            signature: crate::sculpt::paths::mesh_signature(self.mesh()),
            recipe,
        }))
    }
    pub(crate) fn keep_topology(
        &mut self,
        recipe: crate::sculpt::manual::ink::Recipe,
    ) -> Result<(), String> {
        self.require_modeling()?;
        let drawing = if recipe.lines.is_empty() {
            None
        } else {
            Some(self.drawing_for_sculpt(recipe)?)
        };
        if self.geometry.scene.active_metadata.topology_drawing != drawing {
            self.record_edit("Keep topology strokes");
            self.geometry.scene.active_metadata.topology_drawing = drawing;
            self.dirty = true;
            self.display_changed();
        }
        Ok(())
    }
    pub(crate) fn install_ink(
        &mut self,
        mesh: crate::sculpt::Mesh,
        edit: crate::history::TopologyEdit,
    ) -> Result<u64, String> {
        let id = if self.active_model_id() != 0 {
            self.active_model_id()
        } else {
            self.geometry
                .submodels
                .iter()
                .map(|m| m.metadata.model_id)
                .chain(self.geometry.paths.iter().map(|p| p.target))
                .chain(self.snapshot_model_ids())
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("Model identity limit reached")?
        };
        let drawing = self.drawing_for_sculpt(edit.recipe.clone())?;
        self.install_retopology(mesh)?;
        self.geometry.submodels[self.geometry.scene.active_index]
            .metadata
            .topology_drawing = Some(drawing);
        self.geometry.submodels[self.geometry.scene.active_index]
            .metadata
            .model_id = id;
        if let Some(entry) = self.history.undo.back_mut() {
            entry.topology = Some(Box::new(edit));
            self.history.enforce_limits();
        }
        Ok(id)
    }
    pub(crate) fn topology_edit(&self, redo: bool) -> Option<&crate::history::TopologyEdit> {
        (if redo {
            self.history.redo.last()
        } else {
            self.history.undo.back()
        })?
        .topology
        .as_deref()
    }
    pub(crate) fn install_retopology(&mut self, mesh: crate::sculpt::Mesh) -> Result<(), String> {
        self.require_modeling()?;
        if self.model_count() >= 64 {
            return Err("Submodels are limited to 64".into());
        }
        mesh.validate()?;
        self.end_edit();
        self.end_stroke();
        let mut models = self.ordered_models();
        let index = self.active_model_index();
        let number = (1..)
            .find(|n| {
                !self
                    .submodel_names()
                    .any(|s| s == format!("Retopology {n}"))
            })
            .unwrap();
        models.insert(
            index,
            crate::sculpt::Submodel {
                name: format!("Retopology {number}"),
                metadata: Default::default(),
                mesh,
                mesh_settings: Default::default(),
            },
        );
        self.record_edit("Create retopology submodel");
        self.install_models(models, index);
        Ok(())
    }
}
