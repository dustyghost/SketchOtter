//! Saved bake images are independent library snapshots, committed as one edit.
use super::*;
use crate::sculpt::texture::Texture;
impl Document {
    pub(crate) fn add_baked_images(&mut self, images: Vec<Texture>) -> Result<(), String> {
        if images.is_empty() {
            return Err("Choose at least one baked map to add.".into());
        }
        let mut ids = std::collections::HashSet::new();
        for image in &images {
            image.validate()?;
            if image.baked.is_none()
                || !ids.insert(image.id)
                || self.texture_asset(image.id).is_some()
            {
                return Err("Baked images must be new independent library snapshots.".into());
            }
        }
        self.end_stroke();
        let mut candidate = self.geometry_snapshot();
        candidate.scene.texture_library.extend(images);
        self.commit_texture_library(candidate, "Add baked maps to library")
    }
}
