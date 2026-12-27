//! Persistent Tube groups use the planes at creation. XOR maps either member
//! directly to its sibling, even if a coincident reflection was skipped.
use super::*;
use crate::sculpt::Vec3;
use tube::Mirror;

impl Document {
    pub(super) fn link_tubes(
        next: &mut Geometry,
        members: &[(u64, u8)],
        center: Vec3,
    ) -> Result<(), String> {
        if members.len() < 2 {
            return Ok(());
        }
        let sets = &mut next.scene.instances.sets;
        let group = sets
            .iter()
            .filter_map(|s| match &s.layout {
                Layout::Path(r) => r.tube_mirror.map(|m| m.group),
                _ => None,
            })
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Tube group limit reached")?;
        for set in sets {
            if let Layout::Path(r) = &mut set.layout
                && let Some(&(_, mask)) = members.iter().find(|(id, _)| *id == r.path)
            {
                r.reflected_section = mask.count_ones() % 2 == 1;
                r.tube_mirror = Some(Mirror {
                    group,
                    mask,
                    center,
                });
            }
        }
        Ok(())
    }

    pub(crate) fn tube_partners(&self, id: u64) -> Vec<(u64, Mirror)> {
        let Some(link) = self
            .tube_set_for_path(id)
            .and_then(|(_, r, _)| r.tube_mirror)
        else {
            return vec![];
        };
        self.instances()
            .sets
            .iter()
            .filter_map(|s| {
                let Layout::Path(r) = &s.layout else {
                    return None;
                };
                let other = r.tube_mirror?;
                (r.path != id && other.group == link.group).then_some((
                    r.path,
                    Mirror {
                        mask: link.mask ^ other.mask,
                        ..link
                    },
                ))
            })
            .collect()
    }

    pub(super) fn commit_tube_settings(
        &mut self,
        mut next: Geometry,
        index: usize,
        label: &'static str,
    ) -> Result<(), String> {
        let sets = &mut next.scene.instances.sets;
        let Layout::Path(source) = sets[index].layout.clone() else {
            return Err("Missing tube".into());
        };
        for (path, _) in self.tube_partners(source.path) {
            let (i, _, _) = self.tube_set_for_path(path).ok_or("Missing linked tube")?;
            let Layout::Path(r) = &mut sets[i].layout else {
                return Err("Missing linked tube".into());
            };
            r.middle.source = source.middle.source;
            r.scale = source.scale;
            r.thickness = source.thickness.clone();
            r.twist_profile = source.twist_profile.clone();
            r.tube_ends = source.tube_ends;
            tube::check_bends(self.path(path).ok_or("Missing linked path")?, r)?;
        }
        self.replace_geometry_named(next, label)
    }

    // A junction can transmit an edit back into a linked branch. Unlink the
    // whole connected tree so that independent edits cannot leak across it.
    pub(crate) fn unlink_tubes(&mut self, id: u64) -> Result<(), String> {
        if self.tube_partners(id).is_empty() {
            return Err("Select a linked tube".into());
        }
        let mut paths = vec![id];
        let mut cursor = 0;
        while cursor < paths.len() {
            let path = paths[cursor];
            for other in self.tube_partners(path).into_iter().map(|(p, _)| p).chain(
                self.path_junctions()
                    .iter()
                    .filter(|j| j.members.iter().any(|m| m.path == path))
                    .flat_map(|j| j.members.iter().map(|m| m.path)),
            ) {
                if !paths.contains(&other) {
                    paths.push(other);
                }
            }
            cursor += 1;
        }
        let mut next = self.geometry_snapshot();
        for set in &mut next.scene.instances.sets {
            if let Layout::Path(r) = &mut set.layout
                && paths.contains(&r.path)
            {
                r.tube_mirror = None;
            }
        }
        self.replace_geometry_named(next, "Unlink tube mirrors")
    }
}
