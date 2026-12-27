//! Apply a live Tube's two longitudinal charts as one history transaction.
use super::{Document, Layout, Thickness, tube, validate_tube};
use crate::sculpt::instances::{MIN_THICKNESS, TwistProfile};

pub(crate) enum TubeCurveEdit {
    Applied,
    NeedsFit { at: f32 },
    Fitted { scale: f32 },
}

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
        fit_to_bends: bool,
    ) -> Result<TubeCurveEdit, String> {
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the instance preview before editing the Tube curves".into(),
            );
        }
        thickness.validate()?;
        twist.validate()?;
        let (index, old, _) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
        if old.thickness == thickness && old.twist_profile == twist {
            return Ok(TubeCurveEdit::Applied);
        }
        let path = self.path(id).ok_or("Tube path is missing")?;
        let mut recipe = old.clone();
        recipe.thickness = thickness;
        recipe.twist_profile = twist;
        let (load, at) = tube::bend_load(path, &recipe)?;
        let outcome = if load > 1. {
            if !fit_to_bends {
                return Ok(TubeCurveEdit::NeedsFit { at });
            }
            // Lower the entire requested chart by one multiplier so its proportions
            // are preserved. Fold protection still applies after clamping.
            let scale = 0.98 / load;
            let adjusted = &mut recipe.thickness;
            let fit = |factor: f32| (factor * scale).max(MIN_THICKNESS);
            adjusted.uniform = fit(adjusted.uniform);
            adjusted.start = fit(adjusted.start);
            adjusted.end = fit(adjusted.end);
            for key in &mut adjusted.points {
                key.factor = fit(key.factor);
            }
            tube::check_bends(path, &recipe)?;
            TubeCurveEdit::Fitted { scale }
        } else {
            TubeCurveEdit::Applied
        };
        let mut next = self.geometry_snapshot();
        let library = &mut next.scene.instances;
        library.sets[index].layout = Layout::Path(recipe);
        validate_tube(&library.sets[index], &next.paths, library)?;
        self.commit_tube_settings(next, index, "Edit tube thickness and rotation")?;
        Ok(outcome)
    }
}
