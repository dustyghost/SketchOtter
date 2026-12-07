//! Persistent path-network junction IDs and editable control-point locators.
use super::{PathPoint, SurfacePath};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub(crate) const MAX_PATH_JUNCTIONS: usize = 512;
const MAX_JUNCTION_MEMBERS: usize = 2048;
const POSITION_EPSILON: f32 = 1e-5;

/// A control point, or an intentional insertion into the segment immediately
/// before `insert_at`. For the closing segment, use the current point count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PathBranchAnchor {
    Point(usize),
    Segment { insert_at: usize, point: PathPoint },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct PathJunctionPoint {
    pub path: u64,
    pub point: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PathJunction {
    pub id: u64,
    pub members: Vec<PathJunctionPoint>,
}

pub(crate) fn validate_junctions(
    paths: &[SurfacePath],
    junctions: &[PathJunction],
) -> Result<(), String> {
    if junctions.is_empty() {
        return Ok(());
    }
    if junctions.len() > MAX_PATH_JUNCTIONS {
        return Err("Path junction limit reached".into());
    }
    let paths: HashMap<_, _> = paths.iter().map(|p| (p.id, p)).collect();
    let mut ids = HashSet::new();
    let mut used = HashSet::new();
    for junction in junctions {
        if junction.id == 0
            || !ids.insert(junction.id)
            || !(2..=super::MAX_PATHS).contains(&junction.members.len())
        {
            return Err("Invalid path junction identity or size".into());
        }
        let mut anchor: Option<(&SurfacePath, PathPoint)> = None;
        let mut seen_paths = HashSet::new();
        for member in &junction.members {
            if !used.insert(*member)
                || !seen_paths.insert(member.path)
                || used.len() > MAX_JUNCTION_MEMBERS
            {
                return Err("A control point cannot belong to two junctions".into());
            }
            let path = paths
                .get(&member.path)
                .copied()
                .ok_or("Junction path does not exist")?;
            let point = *path
                .points
                .get(member.point)
                .ok_or("Junction control point does not exist")?;
            if let Some((first_path, first_point)) = anchor {
                if first_path.target != path.target
                    || first_path.mode != path.mode
                    || first_path.offset != path.offset
                {
                    return Err("Junction paths must share a target, path mode and offset".into());
                }
                if (path.display_position(point) - first_path.display_position(first_point)).len()
                    > POSITION_EPSILON
                {
                    return Err("Junction control points must stay together".into());
                }
            } else {
                anchor = Some((path, point));
            }
        }
    }
    Ok(())
}
