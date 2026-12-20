use super::*;
impl Document {
    pub(crate) fn require_texture_history(&self) -> Result<(), String> {
        let mut history = crate::history::History::default();
        history.retention = self.history.retention;
        history.record_owned(self.geometry.clone(), "Texture history check", None);
        if history.undo.is_empty() {
            return Err("This textured scene exceeds the current Undo memory budget. Increase History retention in the diagnostic settings before painting (up to 1024 MiB)".into());
        }
        Ok(())
    }
    /// Propagate active image changes to matching IDs in the library, stored levels
    /// and other models. Independent copies must have distinct IDs before editing.
    pub(crate) fn sync_texture_uses(&mut self) {
        Self::sync_geometry_texture_uses(&mut self.geometry);
    }
    pub(crate) fn sync_geometry_texture_uses(geometry: &mut Geometry) {
        let textures = geometry.mesh.uv.textures.clone();
        for image in &mut geometry.scene.texture_library {
            if let Some(source) = textures.iter().find(|t| t.id == image.id) {
                *image = source.clone();
            }
        }
        let sync = |mesh: &mut Mesh| {
            for t in &mut mesh.uv.textures {
                if let Some(source) = textures.iter().find(|s| s.id == t.id) {
                    *t = source.clone();
                }
            }
        };
        for mesh in geometry
            .settings
            .lower
            .iter_mut()
            .chain(&mut geometry.settings.upper)
        {
            sync(mesh);
        }
        for model in &mut geometry.submodels {
            sync(&mut model.mesh);
            for mesh in model
                .mesh_settings
                .lower
                .iter_mut()
                .chain(&mut model.mesh_settings.upper)
            {
                sync(mesh);
            }
        }
    }
    pub(crate) fn assign_texture(
        &mut self,
        texture: crate::sculpt::texture::Texture,
    ) -> Result<(), String> {
        self.assign_textures(vec![texture])
    }
    pub(crate) fn assign_textures(
        &mut self,
        textures: Vec<crate::sculpt::texture::Texture>,
    ) -> Result<(), String> {
        self.assign_texture_capture(textures, None)
    }
    /// Prepare layout inheritance and image assignments on one candidate.
    /// Preserve displaced images in the library and check undo capacity before commit.
    pub(crate) fn assign_texture_capture(
        &mut self,
        textures: Vec<crate::sculpt::texture::Texture>,
        layouts: Option<Vec<(usize, crate::sculpt::uv::UvMap)>>,
    ) -> Result<(), String> {
        self.require_sculpt_mesh()?;
        let mut candidate = self.texture_capture_candidate(layouts.as_deref())?;
        let current_level = candidate.settings.level();
        let total_levels = candidate.settings.levels();
        for texture in &textures {
            if !texture.is_paintable() {
                return Err("Baked maps are library images for inspection and export, not paint destinations".into());
            }
            texture.validate()?;
        }
        self.end_stroke();
        for texture in textures {
            texture.validate()?;
            let previous: Vec<_> = std::iter::once(&candidate.mesh)
                .chain(&candidate.settings.lower)
                .chain(&candidate.settings.upper)
                .flat_map(|mesh| &mesh.uv.textures)
                .filter(|t| t.channel == texture.channel && t.id != texture.id)
                .cloned()
                .collect();
            for old in previous {
                Self::retain_texture(&mut candidate, old);
            }
            if let Some(old) = candidate
                .scene
                .texture_library
                .iter_mut()
                .find(|t| t.id == texture.id)
            {
                *old = texture.clone();
            }
            let assign = |mesh: &mut Mesh| {
                if let Some(old) = mesh
                    .uv
                    .textures
                    .iter_mut()
                    .find(|t| t.channel == texture.channel)
                {
                    *old = texture.clone();
                } else {
                    mesh.uv.textures.push(texture.clone());
                }
            };
            assign(&mut candidate.mesh);
            for (index, mesh) in candidate
                .settings
                .lower
                .iter_mut()
                .chain(&mut candidate.settings.upper)
                .enumerate()
            {
                let level = if index < current_level - 1 {
                    index + 1
                } else {
                    total_levels - (index - (current_level - 1))
                };
                let matching = layouts
                    .as_ref()
                    .is_none_or(|maps| maps.iter().any(|(l, _)| *l == level));
                if matching && !mesh.uv.corners.is_empty() {
                    assign(mesh);
                }
            }
            for model in &mut candidate.submodels {
                for mesh in std::iter::once(&mut model.mesh)
                    .chain(model.mesh_settings.lower.iter_mut())
                    .chain(model.mesh_settings.upper.iter_mut())
                {
                    for t in &mut mesh.uv.textures {
                        if t.id == texture.id {
                            *t = texture.clone();
                        }
                    }
                }
            }
        }
        self.commit_texture_library(candidate, "Assign texture")
    }
    fn texture_capture_candidate(
        &self,
        layouts: Option<&[(usize, crate::sculpt::uv::UvMap)]>,
    ) -> Result<Geometry, String> {
        let mut candidate = self.geometry_snapshot();
        let current_level = candidate.settings.level();
        let total_levels = candidate.settings.levels();
        if let Some(layouts) = layouts {
            if !layouts.iter().any(|(level, _)| *level == current_level) {
                return Err("Capture is missing the active level's UV layout".into());
            }
            for (level, uv) in layouts {
                if *level == 0 || *level > total_levels {
                    return Err("Capture UV level no longer exists".into());
                }
                let mesh = if *level == current_level {
                    &mut candidate.mesh
                } else if *level < current_level && *level > 0 {
                    candidate
                        .settings
                        .lower
                        .get_mut(*level - 1)
                        .ok_or("Capture UV level no longer exists")?
                } else {
                    let index = candidate
                        .settings
                        .upper
                        .len()
                        .checked_sub(*level - current_level)
                        .ok_or("Capture UV level no longer exists")?;
                    candidate
                        .settings
                        .upper
                        .get_mut(index)
                        .ok_or("Capture UV level no longer exists")?
                };
                if !uv.current(mesh) {
                    return Err("Capture UV topology no longer matches the model".into());
                }
                uv.validate()?;
                let previous = mesh.uv.textures.clone();
                mesh.uv = uv.clone();
                for image in previous {
                    if !uv.textures.iter().any(|new| new.id == image.id) {
                        Self::retain_texture(&mut candidate, image);
                    }
                }
            }
        }
        if !candidate.mesh.uv.current(&candidate.mesh) {
            return Err("Generate UVs before assigning a texture".into());
        }
        Ok(candidate)
    }
    pub(crate) fn apply_texture_vertex_paint(
        &mut self,
        materials: Vec<crate::sculpt::Material>,
        image: crate::sculpt::texture::Texture,
        layouts: Vec<(usize, crate::sculpt::uv::UvMap)>,
    ) -> Result<(), String> {
        self.require_sculpt_mesh()?;
        let mut candidate = self.texture_capture_candidate(Some(&layouts))?;
        if materials.len() != candidate.mesh.vertices.len() {
            return Err("Texture sample count no longer matches the model".into());
        }
        for material in &materials {
            material.validate()?;
        }
        candidate.mesh.materials = materials;
        let active = candidate.settings.level();
        let total = candidate.settings.levels();
        candidate
            .mesh
            .uv
            .textures
            .retain(|texture| texture.id != image.id);
        for (index, mesh) in candidate
            .settings
            .lower
            .iter_mut()
            .chain(&mut candidate.settings.upper)
            .enumerate()
        {
            let level = if index < active - 1 {
                index + 1
            } else {
                total - (index - (active - 1))
            };
            if layouts.iter().any(|(l, _)| *l == level) {
                mesh.uv.textures.retain(|texture| texture.id != image.id);
            }
        }
        Self::retain_texture(&mut candidate, image);
        self.end_stroke();
        self.commit_texture_library(candidate, "Apply texture to vertex paint")
    }
    pub(crate) fn remove_texture(
        &mut self,
        channel: crate::sculpt::texture::Channel,
    ) -> Result<(), String> {
        self.remove_texture_uses(|texture| texture.channel == channel)
    }

    pub(crate) fn edit_uv(
        &mut self,
        label: &'static str,
        edit: impl FnOnce(&mut crate::sculpt::uv::UvMap) -> Result<(), String>,
    ) -> Result<(), String> {
        self.require_sculpt_mesh()?;
        self.end_stroke();
        let mut uv = self.mesh().uv.clone();
        edit(&mut uv)?;
        uv.validate()?;
        if uv == self.mesh().uv {
            return Ok(());
        }
        self.end_edit();
        self.record_edit(label);
        self.geometry.mesh.uv = uv;
        self.reconcile_paint_target();
        self.dirty = true;
        self.display_changed();
        Ok(())
    }
    pub(crate) fn mark_uv_seams(
        &mut self,
        edges: Vec<[usize; 2]>,
        mark: bool,
    ) -> Result<(), String> {
        if edges.is_empty() {
            return Err("Select edges in Modeling, then mark or clear UV seams".into());
        }
        let valid: std::collections::BTreeSet<_> = self
            .mesh()
            .triangles
            .iter()
            .flat_map(|t| (0..3).map(move |c| crate::sculpt::uv::edge(t[c], t[(c + 1) % 3])))
            .collect();
        if edges.iter().any(|e| !valid.contains(e)) {
            return Err("Edge selection is out of date".into());
        }
        let stale = !self.mesh().uv.corners.is_empty() && !self.mesh().uv.current(self.mesh());
        self.edit_uv(
            if mark {
                "Mark UV seams"
            } else {
                "Clear UV seams"
            },
            |uv| {
                if stale {
                    uv.corners.clear();
                    uv.topology.clear();
                    uv.seams.clear();
                    uv.masks.clear();
                    uv.removed.clear();
                }
                let mut seams: std::collections::BTreeSet<_> = uv.seams.iter().copied().collect();
                for edge in edges {
                    if mark {
                        seams.insert(edge);
                    } else {
                        seams.remove(&edge);
                    }
                }
                uv.seams = seams.into_iter().collect();
                Ok(())
            },
        )
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Geometry, Primitive, PrimitiveKind,
        texture::{Channel, Texture},
    };
    #[test]
    fn texture_stroke_shared_assets_undo_save_and_reload_are_atomic() {
        let mut doc = Document::default();
        let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
        mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
        doc.replace_geometry(Geometry::new(mesh)).unwrap();
        doc.assign_texture(Texture::new(Channel::Color, 32, &Default::default()).unwrap())
            .unwrap();
        doc.duplicate_model(false).unwrap();
        let before = doc.geometry_snapshot();
        let mut changed = doc.mesh().uv.textures[0].clone();
        changed.pixels.u16_mut()[0] = 12345;
        doc.assign_texture(changed.clone()).unwrap();
        assert_eq!(doc.geometry.submodels[0].mesh.uv.textures[0], changed);
        let after = doc.geometry_snapshot();
        doc.undo();
        assert_eq!(doc.geometry_snapshot(), before);
        doc.redo();
        assert_eq!(doc.geometry_snapshot(), after);
        let bytes = serde_json::to_vec(&doc.project()).unwrap();
        let restored: Project = serde_json::from_slice(&bytes).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.mesh.uv, doc.mesh().uv);
        let mut invalid = changed;
        invalid.width = 0;
        assert!(doc.assign_texture(invalid).is_err());
        assert_eq!(doc.geometry_snapshot(), after);
        let mut topo = doc.geometry_snapshot();
        topo.mesh.triangles[0].swap(0, 1);
        doc.replace_geometry(topo).unwrap();
        assert!(!doc.mesh().uv.current(doc.mesh()));
        doc.undo();
        assert!(doc.mesh().uv.current(doc.mesh()));
    }
}
