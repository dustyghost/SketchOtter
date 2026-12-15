//! Brush library editing and import.
use super::*;

impl Document {
    pub fn update_brush(&mut self, index: usize, mut brush: Brush) -> Result<(), String> {
        validate_brush(&brush)?;
        let target = self
            .brushes
            .get_mut(index)
            .ok_or("Brush no longer exists")?;
        if (target.kind == Kind::RestoreShape) != (brush.kind == Kind::RestoreShape) {
            return Err("Restore Shape cannot replace an ordinary brush preset".into());
        }
        if (brush.material.base_color != target.material.base_color
            || brush.material.primary_asset() != target.material.primary_asset())
            && brush.texture_colour == target.texture_colour
            && brush.secondary_colour == target.secondary_colour
            && brush.secondary_texture_colour == target.secondary_texture_colour
        {
            brush.texture_colour = None;
        }
        brush.id = Some(target.identity());
        if *target != brush {
            *target = brush;
            self.dirty |= target.kind != Kind::RestoreShape;
        }
        Ok(())
    }
    pub fn set_alpha(&mut self, index: usize, alpha: Alpha) -> Result<(), String> {
        let mut brush = self
            .brushes
            .get(index)
            .ok_or("Brush no longer exists")?
            .clone();
        brush.alpha = alpha;
        self.update_brush(index, brush)
    }
    pub fn append_brush(&mut self, mut brush: Brush) -> Result<usize, String> {
        validate_brush(&brush)?;
        if brush.kind == Kind::RestoreShape {
            return Err("Restore Shape is an editing tool, not a brush preset".into());
        }
        if self
            .brushes
            .iter()
            .filter(|b| b.kind != Kind::RestoreShape)
            .count()
            >= 256
        {
            return Err("Brush library is limited to 256 presets".into());
        }
        brush.ensure_identity();
        if self
            .brushes
            .iter()
            .any(|b| b.identity() == brush.identity())
        {
            brush.renew_identity();
        }
        self.brushes.push(brush);
        self.dirty = true;
        Ok(self.brushes.len() - 1)
    }
    /// Validate and merge the entire batch before changing the library.
    pub fn import_brushes(
        &mut self,
        incoming: Vec<Brush>,
    ) -> Result<(usize, usize, Option<usize>), String> {
        let mut brushes = self.brushes.clone();
        let mut added = 0;
        let mut updated = 0;
        let mut last = None;
        let mut seen = std::collections::HashSet::new();
        for mut brush in incoming {
            validate_brush(&brush)?;
            if brush.kind == Kind::RestoreShape {
                return Err("Restore Shape is an editing tool, not a brush preset".into());
            }
            brush.ensure_identity();
            let id = brush.identity();
            if let Some(index) = brushes.iter().position(|b| b.identity() == id) {
                if brushes[index] != brush {
                    brushes[index] = brush;
                    if seen.insert(id) {
                        updated += 1;
                    }
                }
                last = Some(index);
            } else {
                if brushes
                    .iter()
                    .filter(|b| b.kind != Kind::RestoreShape)
                    .count()
                    >= 256
                {
                    return Err("Brush library is limited to 256 presets".into());
                }
                last = Some(brushes.len());
                brushes.push(brush);
                seen.insert(id);
                added += 1;
            }
        }
        if brushes != self.brushes {
            self.brushes = brushes;
            self.dirty = true;
        }
        Ok((added, updated, last))
    }
    pub fn duplicate_brush(&mut self, index: usize) -> Result<usize, String> {
        let mut brush = self
            .brushes
            .get(index)
            .ok_or("Brush no longer exists")?
            .clone();
        brush.name.push_str(" copy");
        brush.renew_identity();
        self.append_brush(brush)
    }
}
