//! Apply a live Tube's two longitudinal charts as one history transaction.
use super::{Document, Layout, Thickness, tube, validate_tube};
use crate::sculpt::instances::TwistProfile;

impl Document {
    pub(crate) fn tube_path_for_display_owner(
        &self,
        owner: usize,
    ) -> Option<&crate::sculpt::paths::SurfacePath> {
        let index = owner.checked_sub(self.model_count())?;
        let placements = self.instance_placements().ok()?;
        let &(id, _, _) = placements.get(index)?;
        let set = self.instances().sets.iter().find(|set| set.id == id)?;
        let Layout::Path(recipe) = &set.layout else {
            return None;
        };
        let (tube_index, _, _) = self.tube_set_for_path(recipe.path)?;
        if self.instances().sets[tube_index].id != set.id {
            return None;
        }
        self.path(recipe.path)
    }

    pub(crate) fn tube_curves(&self, id: u64) -> Option<(&Thickness, &TwistProfile)> {
        let (_, recipe, _) = self.tube_set_for_path(id)?;
        Some((&recipe.thickness, &recipe.twist_profile))
    }

    pub(crate) fn set_tube_curves(
        &mut self,
        id: u64,
        thickness: Thickness,
        twist: TwistProfile,
    ) -> Result<(), String> {
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the instance preview before editing the Tube curves".into(),
            );
        }
        thickness.validate()?;
        twist.validate()?;
        let (index, old, _) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
        if old.thickness == thickness && old.twist_profile == twist {
            return Ok(());
        }
        let path = self.path(id).ok_or("Tube path is missing")?;
        let mut recipe = old.clone();
        recipe.thickness = thickness;
        recipe.twist_profile = twist;
        tube::check_bends(path, &recipe)?;
        let mut next = self.geometry_snapshot();
        let library = &mut next.scene.instances;
        library.sets[index].layout = Layout::Path(recipe);
        validate_tube(&library.sets[index], &next.paths, library)?;
        self.replace_geometry_named(next, "Edit tube thickness and rotation")
    }
}
