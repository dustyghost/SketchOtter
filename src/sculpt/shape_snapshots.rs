//! Frozen positions tied to a particular fixed-topology model and layer stack.
use super::{Brush, Dab, Mesh, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::Arc};

pub(crate) const MAX_SHAPES: usize = 32;
pub(crate) const MAX_SHAPE_VERTICES: usize = 250_000;
pub(crate) const MAX_TOTAL_VERTICES: usize = 1_000_000;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeSnapshot {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) model: u64,
    // A live layered stack cannot change vertex ordering or connectivity.
    // The original stack identity survives deletion of every live layer.
    // v10 stacks derive it from the first layer until the first deletion.
    pub(crate) stack_anchor: u64,
    pub(crate) topology: u64,
    pub(crate) positions: Arc<[Vec3]>,
}

impl ShapeSnapshot {
    pub(crate) fn same_stack(
        &self,
        model: u64,
        stack: &super::sculpt_layers::SculptLayerStack,
        vertex_count: usize,
    ) -> bool {
        self.model == model
            && stack.lineage() == self.stack_anchor
            && self.topology == stack.topology
            && self.positions.len() == vertex_count
    }
}

pub(crate) fn validate(snapshots: &[ShapeSnapshot]) -> Result<(), String> {
    if snapshots.len() > MAX_SHAPES {
        return Err("Keep up to 32 shape snapshots per project".into());
    }
    let mut remaining = MAX_TOTAL_VERTICES;
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for snapshot in snapshots {
        super::layer_snapshots::validate_name(&snapshot.name)?;
        if snapshot.id == 0
            || !ids.insert(snapshot.id)
            || snapshot.model == 0
            || snapshot.stack_anchor == 0
            || !names.insert((snapshot.model, snapshot.name.as_str()))
            || !(1..=MAX_SHAPE_VERTICES).contains(&snapshot.positions.len())
            || snapshot
                .positions
                .iter()
                .any(|&point| !super::sculpt_layers::finite(point))
        {
            return Err("Invalid or duplicate shape snapshot".into());
        }
        remaining = remaining
            .checked_sub(snapshot.positions.len())
            .ok_or("Shape snapshots exceed the 1,000,000 saved vertex budget")?;
    }
    Ok(())
}

impl Mesh {
    /// Returns (positions changed, all vertices receiving influence already matched).
    pub(crate) fn restore_shape_dabs(
        &mut self,
        target: &[Vec3],
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[super::alpha::Projection],
    ) -> (bool, bool) {
        if self.vertices.len() != target.len()
            || dabs
                .iter()
                .any(|dab| !dab.radius.is_finite() || dab.radius <= 0.)
        {
            return (false, false);
        }
        let mut eligible = self.sculptable_vertices();
        let normals = self.stamp_normals(brush.kind, dabs, &mut eligible);
        let footprint = brush.prepare_weight();
        let strengths: Vec<_> = dabs
            .iter()
            .map(|dab| brush.strength * brush.dab_pressure(dab))
            .collect();
        let mut changed = false;
        let mut hit = false;
        let mut all_match = true;
        for ((i, point), &goal) in self.vertices.iter_mut().enumerate().zip(target) {
            let mask = self.mask[i];
            if !eligible[i] || mask >= 1. {
                continue;
            }
            // Use the strongest symmetry overlap so one sampled dab never
            // restores a seam multiple times.
            let mut weight = 0_f32;
            for (index, dab) in dabs.iter().enumerate() {
                let offset = *point - dab.center;
                if offset.len() > dab.radius * 1.5
                    || normals
                        .get(i)
                        .is_none_or(|normal| normal.dot(dab.normal) < 0.1)
                {
                    continue;
                }
                let influence = footprint.weight(
                    offset.dot(dab.right) / dab.radius,
                    offset.dot(dab.up) / dab.radius,
                ) * strengths[index]
                    * stencils
                        .get(index)
                        .map_or(1., |stencil| stencil.weight(*point));
                if influence.is_finite() {
                    weight = weight.max(influence);
                }
            }
            let t = (weight * (1. - mask)).clamp(0., 1.);
            if t == 0. {
                continue;
            }
            hit = true;
            all_match &= *point == goal;
            // A convex combination in f64 avoids overflow from subtracting
            // opposite finite f32 positions and monotonically approaches the
            // target without crossing it.
            let blend = |current: f32, saved: f32| {
                (f64::from(current) * (1. - f64::from(t)) + f64::from(saved) * f64::from(t)) as f32
            };
            let next = Vec3(
                blend(point.0, goal.0),
                blend(point.1, goal.1),
                blend(point.2, goal.2),
            );
            changed |= next != *point;
            *point = next;
        }
        (changed, hit && all_match)
    }
}
