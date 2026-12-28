//! Edit a path network in the same transaction as its guide geometry.
use super::*;
use crate::sculpt::paths::{MAX_PATH_JUNCTIONS, PathBranchAnchor, PathJunction, PathJunctionPoint};
use std::collections::{BTreeMap, HashMap};

impl Document {
    pub(crate) fn path_junctions(&self) -> &[PathJunction] {
        &self.geometry.scene.path_junctions
    }

    pub(crate) fn junction_at(&self, path: u64, point: usize) -> Option<&PathJunction> {
        let member = PathJunctionPoint { path, point };
        self.path_junctions()
            .iter()
            .find(|j| j.members.contains(&member))
    }

    pub(crate) fn create_path_branch(
        &mut self,
        trunk: u64,
        anchor: PathBranchAnchor,
        branch: SurfacePath,
    ) -> Result<(u64, u64), String> {
        let mut next = self.geometry_snapshot();
        let ids = self.append_path_branch(&mut next, trunk, anchor, branch)?;
        crate::sculpt::instances::tube::check_edited_bends(&self.geometry, &next)?;
        self.replace_geometry_named(next, "Create path branch")?;
        Ok(ids)
    }

    /// Stage an editable branch without committing, so a branch Tube or other
    /// live output can be created in the same geometry transaction.
    pub(in crate::document) fn append_path_branch(
        &self,
        next: &mut Geometry,
        trunk: u64,
        anchor: PathBranchAnchor,
        mut branch: SurfacePath,
    ) -> Result<(u64, u64), String> {
        let point = self.prepare_branch_anchor(next, trunk, anchor)?;
        let trunk_path = next
            .paths
            .iter()
            .find(|p| p.id == trunk)
            .ok_or("Trunk path is missing")?;
        if branch.mode != trunk_path.mode || branch.closed || branch.ring_orientation.is_some() {
            return Err("Draw an open branch using the same path mode as the trunk".into());
        }
        branch.offset = trunk_path.offset;
        branch.target = trunk_path.target;
        branch.attached_route = None;
        *branch
            .points
            .first_mut()
            .ok_or("Draw a branch with a start and an end")? = trunk_path.points[point];
        let child = self.append_path_draft(next, branch)?;
        let junction = add_members(
            &mut next.scene.path_junctions,
            PathJunctionPoint { path: trunk, point },
            PathJunctionPoint {
                path: child,
                point: 0,
            },
        )?;
        self.sync_junction_points(next, trunk, 0.01)?;
        Ok((child, junction))
    }

    /// Attach an already saved editable curve without replacing either path.
    /// The second curve's selected control is snapped to the trunk.
    #[cfg(all(test, not(feature = "focused-retopology")))]
    pub(crate) fn connect_path_branch(
        &mut self,
        trunk: u64,
        anchor: PathBranchAnchor,
        branch: u64,
        branch_point: usize,
    ) -> Result<u64, String> {
        if trunk == branch {
            return Err("Choose a separate path to attach at the junction".into());
        }
        let mut next = self.geometry_snapshot();
        let point = self.prepare_branch_anchor(&mut next, trunk, anchor)?;
        let child = self.path(branch).ok_or("Branch path is missing")?;
        let parent = self.path(trunk).ok_or("Trunk path is missing")?;
        compatible(parent, child)?;
        if child.is_stale(self.mesh()) {
            return Err("Reproject the branch before joining these paths".into());
        }
        check_anchor(child, branch_point)?;
        let junction = add_members(
            &mut next.scene.path_junctions,
            PathJunctionPoint { path: trunk, point },
            PathJunctionPoint {
                path: branch,
                point: branch_point,
            },
        )?;
        self.sync_junction_points(&mut next, trunk, 0.01)?;
        crate::sculpt::instances::tube::check_edited_bends(&self.geometry, &next)?;
        self.replace_geometry_named(next, "Join path controls")?;
        Ok(junction)
    }

    pub(crate) fn detach_path_junction(&mut self, path: u64, point: usize) -> Result<(), String> {
        if self.junction_at(path, point).is_none() {
            return Err("This control point is not attached to a path junction".into());
        }
        let mut next = self.geometry_snapshot();
        let partners = self.tube_partners(path);
        remove_members(&mut next, |member| {
            member.point == point
                && (member.path == path || partners.iter().any(|(id, _)| *id == member.path))
        });
        self.replace_geometry_named(next, "Detach path junction")
    }

    fn prepare_branch_anchor(
        &self,
        next: &mut Geometry,
        trunk: u64,
        anchor: PathBranchAnchor,
    ) -> Result<usize, String> {
        let path = self.path(trunk).ok_or("Trunk path is missing")?;
        self.require_path_target(path)?;
        if path.is_stale(self.mesh()) {
            return Err("Reproject the trunk before branching from this surface path".into());
        }
        let point = match anchor {
            PathBranchAnchor::Point(point) => {
                check_anchor(path, point)?;
                point
            }
            PathBranchAnchor::Segment { insert_at, point } => {
                let last = path.points.len() - usize::from(!path.closed);
                if !(1..=last).contains(&insert_at) {
                    return Err("Choose a segment on the trunk path".into());
                }
                let mut updated = path.clone();
                updated.insert_point(insert_at, point)?;
                if updated.mode == PathMode::Surface {
                    updated.reproject(self.mesh(), 0.01)?;
                }
                updated.validate()?;
                check_anchor(&updated, insert_at)?;
                // This is a known insertion, so existing control identities
                // move by exactly one slot regardless of matching coordinates.
                for member in next
                    .scene
                    .path_junctions
                    .iter_mut()
                    .flat_map(|j| &mut j.members)
                {
                    if member.path == trunk && member.point >= insert_at {
                        member.point += 1;
                    }
                }
                *next.paths.iter_mut().find(|p| p.id == trunk).unwrap() = updated;
                insert_at
            }
        };
        Ok(point)
    }

    pub(super) fn sync_junction_points(
        &self,
        next: &mut Geometry,
        source: u64,
        reproject_distance: f32,
    ) -> Result<(), String> {
        let Some(path) = next.paths.iter().find(|p| p.id == source) else {
            return Ok(());
        };
        let mut changed = BTreeMap::<u64, Vec<(usize, PathPoint)>>::new();
        for junction in &next.scene.path_junctions {
            let Some(anchor) = junction.members.iter().find(|m| m.path == source) else {
                continue;
            };
            check_anchor(path, anchor.point)?;
            let point = path.points[anchor.point];
            for other in junction.members.iter().filter(|m| m.path != source) {
                let linked = next
                    .paths
                    .iter()
                    .find(|p| p.id == other.path)
                    .ok_or("Linked path is missing")?;
                compatible(path, linked)?;
                check_anchor(linked, other.point)?;
                if linked.points[other.point] != point {
                    changed
                        .entry(other.path)
                        .or_default()
                        .push((other.point, point));
                }
            }
        }
        for (id, edits) in changed {
            let path = next.paths.iter_mut().find(|p| p.id == id).unwrap();
            for (index, point) in edits {
                path.points[index] = point;
            }
            path.attached_route = None;
            if path.mode == PathMode::Surface {
                self.require_path_target(path)?;
                path.reproject(self.mesh(), reproject_distance)?;
            }
            path.validate()?;
        }
        Ok(())
    }
}

fn compatible(a: &SurfacePath, b: &SurfacePath) -> Result<(), String> {
    if a.target != b.target || a.mode != b.mode || a.offset != b.offset {
        return Err("Junction paths must have the same target, mode and offset; detach the junction to change them independently".into());
    }
    Ok(())
}

fn check_anchor(path: &SurfacePath, index: usize) -> Result<(), String> {
    let point = path
        .points
        .get(index)
        .ok_or("Choose a control point on the path")?;
    if path.ring_orientation.is_some() {
        return Err(
            "Computed ring controls cannot belong to a junction; use an editable curve".into(),
        );
    }
    if path.corner_rounding(index) > 0. {
        return Err("A rounded corner does not pass through its control point; use a point on an unrounded segment".into());
    }
    if path.points.iter().filter(|other| *other == point).count() != 1 {
        return Err("Choose a control point that is not repeated on this path".into());
    }
    Ok(())
}

fn add_members(
    junctions: &mut Vec<PathJunction>,
    trunk: PathJunctionPoint,
    child: PathJunctionPoint,
) -> Result<u64, String> {
    if junctions.iter().any(|j| j.members.contains(&child)) {
        return Err("Detach the branch control from its current junction first".into());
    }
    if let Some(existing) = junctions.iter_mut().find(|j| j.members.contains(&trunk)) {
        if existing.members.iter().any(|m| m.path == child.path) {
            return Err("This path already meets the junction".into());
        }
        existing.members.push(child);
        return Ok(existing.id);
    }
    if junctions.len() >= MAX_PATH_JUNCTIONS {
        return Err("Path junction limit reached".into());
    }
    let id = junctions
        .iter()
        .map(|j| j.id)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or("Path junction identity limit reached")?;
    junctions.push(PathJunction {
        id,
        members: vec![trunk, child],
    });
    Ok(id)
}

pub(super) fn remove_members(next: &mut Geometry, remove: impl Fn(&PathJunctionPoint) -> bool) {
    for junction in &mut next.scene.path_junctions {
        junction.members.retain(|member| !remove(member));
    }
    next.scene
        .path_junctions
        .retain(|junction| junction.members.len() >= 2);
}

/// Existing locator identity survives index shifts because a retained point's
/// exact control data maps to its new index. Same-length moves can fall back to
/// the original index only when all surviving controls have kept their order.
pub(super) fn remap_junction_points(
    next: &mut Geometry,
    before: &SurfacePath,
    after: &SurfacePath,
) -> Result<(), String> {
    if before.points == after.points
        || !next
            .scene
            .path_junctions
            .iter()
            .any(|j| j.members.iter().any(|m| m.path == before.id))
    {
        return Ok(());
    }
    let point_key = |point: &PathPoint| {
        let crate::sculpt::Vec3(x, y, z) = point.position;
        let crate::sculpt::Vec3(a, b, c) = point.normal;
        [x, y, z, a, b, c].map(|n| if n == 0. { 0 } else { n.to_bits() })
    };
    let mut indices = HashMap::<[u32; 6], Option<usize>>::new();
    for (i, point) in after.points.iter().enumerate() {
        indices
            .entry(point_key(point))
            .and_modify(|found| *found = None)
            .or_insert(Some(i));
    }
    let mapping: Vec<_> = before
        .points
        .iter()
        .map(|p| indices.get(&point_key(p)).copied())
        .collect();
    let same_order = before.points.len() == after.points.len()
        && mapping.iter().enumerate().all(|(i, found)| match found {
            Some(Some(next)) => *next == i,
            Some(None) => false,
            None => true,
        });
    for member in next
        .scene
        .path_junctions
        .iter_mut()
        .flat_map(|j| &mut j.members)
        .filter(|m| m.path == before.id)
    {
        let index = match mapping.get(member.point).copied().flatten() {
            Some(Some(index)) => index,
            None if same_order => member.point,
            _ => {
                return Err(
                    "Detach the junction before removing or replacing its control point".into(),
                );
            }
        };
        check_anchor(after, index)?;
        member.point = index;
    }
    Ok(())
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::Vec3;

    fn p(x: f32, y: f32) -> PathPoint {
        PathPoint {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        }
    }

    fn draft(points: Vec<PathPoint>, mode: PathMode) -> SurfacePath {
        SurfacePath {
            id: 0,
            name: "Branch".into(),
            target: 0,
            mode,
            points,
            smoothing: 0.,
            offset: 0.,
            ring_orientation: None,
            corner_rounding: Vec::new(),
            closed: false,
            seam: 0,
            surface_signature: 0,
            attached_route: None,
        }
    }

    fn trunk(d: &mut Document, mode: PathMode) -> u64 {
        d.create_path(
            "Trunk".into(),
            mode,
            vec![p(-0.8, 0.), p(0., 0.), p(0.8, 0.)],
            false,
            0.,
        )
        .unwrap()
    }

    #[test]
    fn path_junction_existing_anchor_preserves_trunk_and_roundtrips_atomically() {
        let mut d = Document::default();
        let root = trunk(&mut d, PathMode::Free);
        let before = d.project();
        let original = d.path(root).unwrap().clone();
        let (branch, id) = d
            .create_path_branch(
                root,
                PathBranchAnchor::Point(1),
                draft(vec![p(0., 0.1), p(0.2, 0.6)], PathMode::Free),
            )
            .unwrap();
        assert_eq!(d.path(root), Some(&original));
        assert_eq!(d.path(branch).unwrap().points[0], original.points[1]);
        assert_eq!(d.junction_at(branch, 0).unwrap().id, id);
        assert_eq!(d.history_counts(), (2, 0));
        let saved = d.project();
        let text = serde_json::to_string(&saved).unwrap();
        assert!(text.contains("path_junctions"));
        d.undo();
        assert!(d.project() == before);
        d.redo();
        assert!(d.project() == saved);
        let mut reopen = Document::default();
        reopen
            .replace_project(serde_json::from_str(&text).unwrap(), "branched.clay")
            .unwrap();
        assert!(reopen.project() == saved);

        let legacy = serde_json::to_string(&before).unwrap();
        assert!(!legacy.contains("path_junctions"));
        reopen
            .replace_project(serde_json::from_str(&legacy).unwrap(), "pre-branches.clay")
            .unwrap();
        assert!(reopen.path_junctions().is_empty());
    }

    #[test]
    fn path_junction_survives_insert_and_reverse_and_drags_each_member() {
        let mut d = Document::default();
        let root = trunk(&mut d, PathMode::Free);
        let (first, id) = d
            .create_path_branch(
                root,
                PathBranchAnchor::Point(1),
                draft(vec![p(0., 0.), p(0.2, 0.6)], PathMode::Free),
            )
            .unwrap();
        let (second, same) = d
            .create_path_branch(
                root,
                PathBranchAnchor::Point(1),
                draft(vec![p(0., 0.), p(0.2, -0.6)], PathMode::Free),
            )
            .unwrap();
        assert_eq!(id, same);
        assert_eq!(d.junction_at(root, 1).unwrap().members.len(), 3);

        let mut edited = d.path(root).unwrap().clone();
        edited.insert_point(1, p(-0.4, 0.)).unwrap();
        d.update_path(edited).unwrap();
        assert_eq!(d.junction_at(root, 2).unwrap().id, id);
        let mut edited = d.path(root).unwrap().clone();
        edited.reverse();
        d.update_path(edited).unwrap();
        assert_eq!(d.junction_at(root, 1).unwrap().id, id);

        let before_drag = d.project();
        let count = d.history_counts();
        let mut edited = d.path(first).unwrap().clone();
        edited.points[0] = p(0.1, 0.1);
        d.update_path(edited).unwrap();
        assert_eq!(d.path(root).unwrap().points[1], p(0.1, 0.1));
        assert_eq!(d.path(second).unwrap().points[0], p(0.1, 0.1));
        assert_eq!(d.path(second).unwrap().points[1], p(0.2, -0.6));
        assert_eq!(d.history_counts(), (count.0 + 1, 0));
        d.undo();
        assert!(d.project() == before_drag);
    }

    #[test]
    fn path_junction_segment_attachment_and_removal_leave_no_orphans() {
        let mut d = Document::default();
        let root = trunk(&mut d, PathMode::Free);
        let (first, first_id) = d
            .create_path_branch(
                root,
                PathBranchAnchor::Point(1),
                draft(vec![p(0., 0.), p(0.2, 0.6)], PathMode::Free),
            )
            .unwrap();
        let other = d
            .create_path(
                "Other".into(),
                PathMode::Free,
                vec![p(-0.4, 0.3), p(-0.6, 0.6)],
                false,
                0.,
            )
            .unwrap();
        let second_id = d
            .connect_path_branch(
                root,
                PathBranchAnchor::Segment {
                    insert_at: 1,
                    point: p(-0.4, 0.),
                },
                other,
                0,
            )
            .unwrap();
        assert_ne!(first_id, second_id);
        assert_eq!(d.junction_at(root, 2).unwrap().id, first_id);
        assert_eq!(d.junction_at(root, 1).unwrap().id, second_id);
        assert_eq!(d.path(other).unwrap().points[0], p(-0.4, 0.));

        let before = d.project();
        let mut candidate = d.path(root).unwrap().clone();
        candidate.remove_point(2).unwrap();
        assert!(d.update_path(candidate).unwrap_err().contains("Detach"));
        assert!(d.project() == before);

        d.detach_path_junction(other, 0).unwrap();
        assert_eq!(d.path_junctions().len(), 1);
        d.delete_path(first).unwrap();
        assert!(d.path_junctions().is_empty());
        assert!(d.path(root).is_some());
        assert!(d.path(other).is_some());
        d.undo();
        assert_eq!(d.junction_at(first, 0).unwrap().id, first_id);
    }

    #[test]
    fn path_junction_surface_stays_attached_and_detaches_cleanly() {
        let mesh = Mesh {
            vertices: vec![
                Vec3(-1., -1., 0.),
                Vec3(1., -1., 0.),
                Vec3(1., 1., 0.),
                Vec3(-1., 1., 0.),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            mask: vec![0.; 4],
            ..Default::default()
        };
        let mut d = Document::default();
        d.replace_geometry(Geometry::new(mesh)).unwrap();
        let root = trunk(&mut d, PathMode::Surface);
        let (branch, junction) = d
            .create_path_branch(
                root,
                PathBranchAnchor::Point(1),
                draft(vec![p(0., 0.), p(0.2, 0.4)], PathMode::Surface),
            )
            .unwrap();
        let mut changed = d.path(root).unwrap().clone();
        changed.points[1] = p(0.1, 0.1);
        d.update_path(changed).unwrap();
        let a = d.path(root).unwrap();
        let b = d.path(branch).unwrap();
        assert!((a.points[1].position - b.points[0].position).len() < 1e-5);
        assert!(a.attached_route.is_some() && b.attached_route.is_some());
        assert_eq!(d.junction_at(branch, 0).unwrap().id, junction);
        d.detach_path(branch).unwrap();
        assert_eq!(d.path(branch).unwrap().mode, PathMode::Free);
        assert!(d.path_junctions().is_empty());
        d.project().validate().unwrap();
    }
}
