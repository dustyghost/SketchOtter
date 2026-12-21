//! Local, conforming edge splits and conservative manifold edge collapses.
use super::{
    Alpha, Brush, Dab, Kind, Mesh, Vec3,
    alpha::Projection,
    math::closest_triangle,
    subdivision::{max_triangles, max_vertices},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

mod collapse;
mod quads;
mod refinement;
mod relaxation;
mod relief;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdaptiveSettings {
    #[serde(default = "super::Topology::triangles")]
    pub topology: super::Topology,
    pub unmasked_only: bool,
    pub enabled: bool,
    pub detail: f32,
    pub relative: bool,
    pub refine: bool,
    pub simplify: bool,
    pub collapse_ratio: f32,
}
impl Default for AdaptiveSettings {
    fn default() -> Self {
        Self {
            topology: super::Topology::Triangles,
            unmasked_only: false,
            enabled: false,
            detail: 8.,
            relative: false,
            refine: true,
            simplify: true,
            collapse_ratio: 0.4,
        }
    }
}
impl AdaptiveSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn validate(&self) -> Result<(), String> {
        if !self.detail.is_finite()
            || !(1. ..=32.).contains(&self.detail)
            || !self.collapse_ratio.is_finite()
            || !(0.1..=0.8).contains(&self.collapse_ratio)
        {
            return Err("Invalid adaptive sculpt settings".into());
        }
        Ok(())
    }
    pub(crate) fn collapse_fraction(&self, kind: Kind) -> f32 {
        if matches!(kind, Kind::Decimate | Kind::Smooth) {
            (self.collapse_ratio * 2.).min(0.95)
        } else {
            self.collapse_ratio
        }
    }
    pub fn edge_length(&self, brush: &Brush, dab: Dab) -> f32 {
        if self.relative {
            dab.radius * self.detail / 100.
        } else {
            let pixels = brush.radius
                * if brush.pressure_radius {
                    dab.pressure.powf(brush.pressure_curve).max(0.05)
                } else {
                    1.
                };
            dab.radius * self.detail / pixels
        }
    }
}
#[derive(Clone, Copy, Default)]
struct SplitOptions {
    relief: bool,
    unmasked_only: bool,
}
#[derive(Clone, Copy)]
struct CollapseOptions {
    threshold: f32,
    limit: usize,
    unmasked_only: bool,
    preserve_surface: bool,
}

const COLLAPSE_FACE_BLOCK: usize = 128;

fn patch_outcode(point: Vec3, (low, high): (Vec3, Vec3)) -> u8 {
    u8::from(point.0 < low.0)
        | (u8::from(point.0 > high.0) << 1)
        | (u8::from(point.1 < low.1) << 2)
        | (u8::from(point.1 > high.1) << 3)
        | (u8::from(point.2 < low.2) << 4)
        | (u8::from(point.2 > high.2) << 5)
}

/// Each block stores an inclusive bound on its vertex indices. Bounds are
/// gathered during candidate classification and live for this collapse only.
#[derive(Default)]
struct CollapseFaceBlocks {
    bounds: Vec<(usize, usize)>,
}

impl CollapseFaceBlocks {
    fn for_each_face(
        &self,
        mesh: &Mesh,
        vertices: &[usize],
        mut visit: impl FnMut(usize, [usize; 3]),
    ) {
        for (block, faces) in mesh.triangles.chunks(COLLAPSE_FACE_BLOCK).enumerate() {
            if let Some(&(low, high)) = self.bounds.get(block) {
                let first = vertices.partition_point(|&vertex| vertex < low);
                if !vertices.get(first).is_some_and(|&vertex| vertex <= high) {
                    continue;
                }
            }
            for (offset, &face) in faces.iter().enumerate() {
                visit(block * COLLAPSE_FACE_BLOCK + offset, face);
            }
        }
    }
}

/// Position of an adaptive pass relative to the brush's deformation of the mesh.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdaptivePhase {
    BeforeDeformation,
    AfterDeformation,
}

impl AdaptivePhase {
    fn allows_collapse(self, kind: Kind) -> bool {
        // Smooth needs the original vertices for its position update.
        match kind {
            Kind::Smooth => self == Self::AfterDeformation,
            _ => self == Self::BeforeDeformation,
        }
    }
}

/// Bound topology work per rendered input frame, shared by all interpolated dabs.
pub(crate) struct Budget {
    pub splits: usize,
    pub collapses: usize,
    fan_splits: usize,
    passes: usize,
    flips: usize,
    flip_passes: usize,
    relax: bool,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            splits: 256,
            collapses: 256,
            fan_splits: 8,
            passes: 8,
            flips: 128,
            flip_passes: 2,
            relax: true,
        }
    }
}

/// Symmetry dabs and their matching projected masks, in the same order.
#[derive(Clone, Copy)]
pub(crate) struct Region<'a> {
    pub dabs: &'a [Dab],
    pub stencils: &'a [Projection],
}
impl Region<'_> {
    fn permits_reconnection(&self, brush: &Brush, points: &[Vec3]) -> bool {
        self.stencils.is_empty()
            || self.stencils.iter().zip(self.dabs).any(|(stencil, dab)| {
                // A different symmetry projector must not grant permission unless
                // its corresponding brush dab actually covers the same region.
                (!brush.pressure || dab.pressure > 0.)
                    && points.iter().all(|p| {
                        let offset = *p - dab.center;
                        offset.len() <= dab.radius * 1.5
                            && brush.weight(
                                offset.dot(dab.right) / dab.radius,
                                offset.dot(dab.up) / dab.radius,
                            ) > 0.001
                    })
                    && stencil.coverage_bounds(points).0 >= 0.999
            })
    }
}

impl Mesh {
    fn adaptive_protected_vertices(&self, unmasked_only: bool) -> Vec<bool> {
        let mut protected = vec![false; self.vertices.len()];
        for &v in self
            .loose_edges
            .iter()
            .flatten()
            .chain(self.loose_vertices.iter())
        {
            protected[v] = true;
        }
        if self.hidden_faces.is_empty()
            && !unmasked_only
            && (self.polygroups.is_empty() || self.vertex_groups.iter().all(|group| group.visible))
        {
            return protected;
        }
        for (fi, t) in self.triangles.iter().enumerate() {
            if !self.face_visible(fi) || (unmasked_only && t.iter().any(|&v| self.mask[v] > 0.)) {
                for &v in t {
                    protected[v] = true;
                }
            }
        }
        if unmasked_only {
            for q in &self.quads {
                if q.iter().any(|&v| self.mask[v] > 0.) {
                    for &v in q {
                        protected[v] = true;
                    }
                }
            }
        }
        protected
    }
    fn retain_adaptive_quads(&mut self) {
        if self.quads.is_empty() {
            return;
        }
        let key = |mut t: [usize; 3]| {
            t.sort_unstable();
            t
        };
        let faces: HashSet<_> = self.triangles.iter().copied().map(key).collect();
        self.quads.retain(|&[a, b, c, d]| {
            a != b
                && a != c
                && a != d
                && b != c
                && b != d
                && c != d
                && ((faces.contains(&key([a, b, c])) && faces.contains(&key([a, c, d])))
                    || (faces.contains(&key([a, b, d])) && faces.contains(&key([b, c, d]))))
        });
    }
    /// A placed stamp has no later dabs to finish refinement. Resolve its footprint
    /// on the undeformed surface so new vertices sample the alpha, rather than
    /// merely subdividing an already jagged displacement afterwards.
    #[cfg(test)]
    pub(crate) fn prepare_drag_stamp(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        settings: &AdaptiveSettings,
    ) -> bool {
        self.prepare_stenciled_stamp(brush, dabs, &[], settings)
    }
    pub(crate) fn prepare_stenciled_stamp(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        settings: &AdaptiveSettings,
    ) -> bool {
        self.prepare_stenciled_stamp_cancellable(brush, dabs, stencils, settings, &|| false)
    }
    pub(crate) fn prepare_stenciled_stamp_cancellable(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        settings: &AdaptiveSettings,
        cancelled: &impl Fn() -> bool,
    ) -> bool {
        if !self.creases.is_empty()
            || !settings.enabled
            || !settings.refine
            || !matches!(
                brush.effective_stroke_mode(),
                super::StrokeMode::DragRect | super::StrokeMode::DragDot
            )
            || matches!(
                brush.kind,
                Kind::Mask | Kind::Paint | Kind::Smooth | Kind::Relax | Kind::Decimate
            )
            || brush.strength <= 0.
            || dabs.is_empty()
        {
            return false;
        }
        let target = settings.edge_length(brush, dabs[0]);
        if !target.is_finite() || target <= 1e-7 {
            return false;
        }
        if settings.topology == super::Topology::Quads {
            return self.prepare_quad_stamp(brush, Region { dabs, stencils }, settings, cancelled);
        }
        let relief = brush.kind == Kind::Standard
            && (matches!(brush.alpha, Alpha::Image { .. }) || !stencils.is_empty());
        // Relief error needs more local samples than the edge-length heuristic.
        // Keep an explicit work ceiling and larger batches for interactive previews.
        let mut remaining = if relief { 16384 } else { 8192 };
        let mut changed = false;
        for _ in 0..32 {
            if cancelled() {
                break;
            }
            let count = self.split_local_impl::<true>(
                brush,
                dabs,
                stencils,
                target,
                remaining.min(if relief { 1024 } else { 512 }),
                SplitOptions {
                    relief: true,
                    unmasked_only: settings.unmasked_only,
                },
            );
            changed |= count > 0;
            let flips = if relief {
                // Reconnect on the undeformed surface so quality improvement
                // cannot flatten the relief or interpolate its heights afterwards.
                self.improve_edges(brush, dabs, stencils, 512, settings.unmasked_only, false)
            } else {
                0
            };
            changed |= flips > 0;
            remaining -= count;
            if (count == 0 && flips == 0) || remaining == 0 {
                break;
            }
        }
        changed
    }
    #[cfg(test)]
    pub(crate) fn adapt(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        settings: &AdaptiveSettings,
        budget: &mut Budget,
        phase: AdaptivePhase,
    ) -> bool {
        self.adapt_stenciled(
            brush,
            Region {
                dabs,
                stencils: &[],
            },
            settings,
            budget,
            phase,
        )
    }
    pub(crate) fn adapt_stenciled(
        &mut self,
        brush: &Brush,
        region: Region<'_>,
        settings: &AdaptiveSettings,
        budget: &mut Budget,
        phase: AdaptivePhase,
    ) -> bool {
        let Region { dabs, stencils } = region;
        if !self.creases.is_empty()
            || !settings.enabled
            || matches!(brush.kind, Kind::Mask | Kind::Paint | Kind::Relax)
            || brush.strength <= 0.
            || dabs.is_empty()
            || matches!(&brush.alpha,Alpha::Image { pixels,.. } if pixels.iter().all(|&p|p==0.))
        {
            return false;
        }
        let target = settings.edge_length(brush, dabs[0]);
        if !target.is_finite() || target <= 1e-7 {
            return false;
        }
        if settings.topology == super::Topology::Quads {
            return self.adapt_quads(brush, region, settings, budget, phase);
        }
        let cleanup = brush.kind == Kind::Decimate;
        let smoothing = brush.kind == Kind::Smooth;
        let mut changed = false;
        let mut topology_changed = false;
        let smooth_remesh =
            smoothing && phase == AdaptivePhase::AfterDeformation && settings.simplify;
        if smooth_remesh && budget.fan_splits > 0 {
            let count = self.collapse_short_detail_cycles(
                brush,
                dabs,
                stencils,
                target * settings.collapse_fraction(brush.kind),
                budget.fan_splits,
                settings.unmasked_only,
            );
            budget.fan_splits -= count;
            topology_changed = count > 0;
            changed |= count > 0;
        }
        if phase.allows_collapse(brush.kind)
            && !topology_changed
            && (settings.simplify || cleanup)
            && budget.collapses > 0
        {
            let count = self.collapse_local(
                brush,
                dabs,
                stencils,
                CollapseOptions {
                    threshold: (if brush.kind == Kind::Detail {
                        target.min(dabs[0].radius * super::detail::CORE_EDGE_FRACTION)
                    } else {
                        target
                    }) * settings.collapse_fraction(brush.kind),
                    // Cleanup can remove more independent edges in the same mesh
                    // scan. Deformation brushes retain their smaller allowance.
                    limit: budget.collapses.min(if cleanup { 256 } else { 32 }),
                    unmasked_only: settings.unmasked_only,
                    preserve_surface: cleanup || smoothing,
                },
            );
            budget.collapses = 0;
            changed |= count > 0;
        }
        if settings.refine && !cleanup && !smoothing && budget.splits > 0 {
            for _ in 0..4 {
                if budget.passes == 0 {
                    break;
                }
                budget.passes -= 1;
                let count = self.split_local(
                    brush,
                    dabs,
                    stencils,
                    target,
                    budget.splits.min(64),
                    settings.unmasked_only,
                );
                budget.splits -= count;
                changed |= count > 0;
                if count == 0 || budget.splits == 0 {
                    break;
                }
            }
        }
        if ((!cleanup && !smoothing && settings.refine) || smooth_remesh)
            && budget.flips > 0
            && budget.flip_passes > 0
        {
            budget.flip_passes -= 1;
            let count = self.improve_edges(
                brush,
                dabs,
                stencils,
                budget.flips.min(64),
                settings.unmasked_only,
                smooth_remesh,
            );
            budget.flips -= count;
            changed |= count > 0;
        }
        let smooth_rebalance = smooth_remesh && budget.relax;
        let deformation_relax = matches!(brush.kind, Kind::Snake | Kind::Detail)
            && phase == AdaptivePhase::AfterDeformation
            && settings.refine
            && budget.relax;
        if smooth_rebalance || deformation_relax {
            budget.relax = false;
            changed |= self.relax_surface(brush, dabs, stencils, target, settings.unmasked_only);
        }
        changed
    }
    /// Classify each shared vertex once before scanning faces. An outcode's
    /// common bit means all three corners lie beyond the same brush-box plane.
    /// This only rejects distant faces; the exact footprint/normal/visibility
    /// checks still decide membership. Pack symmetry outcodes so one face scan
    /// tests several brush boxes. Rebuild after every topology/position edit.
    fn patch_candidates(&self, brush: &Brush, dabs: &[Dab]) -> Vec<usize> {
        self.patch_candidates_impl(brush, dabs, None)
    }

    fn patch_candidates_impl(
        &self,
        brush: &Brush,
        dabs: &[Dab],
        mut blocks: Option<&mut CollapseFaceBlocks>,
    ) -> Vec<usize> {
        #[cfg(test)]
        let scan_start = super::topology_benchmarks::scan_start();
        let reach = if matches!(
            brush.effective_stroke_mode(),
            super::StrokeMode::DragRect | super::StrokeMode::DragDot
        ) {
            1.5
        } else {
            1.
        };
        let magnitude = self
            .vertices
            .iter()
            .fold(0_f32, |m, p| m.max(p.0.abs()).max(p.1.abs()).max(p.2.abs()));
        fn collect_faces(
            triangles: &[[usize; 3]],
            blocks: Option<&mut CollapseFaceBlocks>,
            is_candidate: impl Fn([usize; 3]) -> bool,
            mut add: impl FnMut(usize),
        ) {
            if let Some(blocks) = blocks {
                for (block, faces) in triangles.chunks(COLLAPSE_FACE_BLOCK).enumerate() {
                    let (mut low, mut high) = (usize::MAX, 0);
                    for (offset, &[a, b, c]) in faces.iter().enumerate() {
                        low = low.min(a).min(b).min(c);
                        high = high.max(a).max(b).max(c);
                        if is_candidate([a, b, c]) {
                            add(block * COLLAPSE_FACE_BLOCK + offset);
                        }
                    }
                    blocks.bounds.push((low, high));
                }
            } else {
                for (index, &face) in triangles.iter().enumerate() {
                    if is_candidate(face) {
                        add(index);
                    }
                }
            }
        }

        let mut boxes = dabs.iter().filter_map(|dab| {
            if brush.pressure && dab.pressure <= 0. {
                return None;
            }
            let magnitude = magnitude
                .max(dab.center.0.abs())
                .max(dab.center.1.abs())
                .max(dab.center.2.abs());
            let radius = dab.radius * reach + 16. * f32::EPSILON * (magnitude + dab.radius + 1.);
            let extent = Vec3(radius, radius, radius);
            Some((dab.center - extent, dab.center + extent))
        });
        let mut nearby = Vec::new();
        let mut union = (dabs.len() > 2).then(|| vec![false; self.triangles.len()]);
        let mut add = |index: usize| {
            if let Some(union) = &mut union {
                union[index] = true;
            } else {
                nearby.push(index);
            }
        };
        let mut single_codes = Vec::new();
        let mut packed_codes = Vec::new();
        #[cfg(test)]
        let (mut active_dabs, mut face_scans) = (0, 0);
        // Test two symmetry boxes in one face scan using one byte per box.
        while let Some(first) = boxes.next() {
            let second = boxes.next();
            #[cfg(test)]
            {
                active_dabs += 1 + usize::from(second.is_some());
            }

            if let Some(second) = second {
                let mut common = u16::MAX;
                packed_codes.clear();
                packed_codes.extend(self.vertices.iter().map(|&point| {
                    let codes = u16::from_ne_bytes([
                        patch_outcode(point, first),
                        patch_outcode(point, second),
                    ]);
                    common &= codes;
                    codes
                }));
                let any_inside = |code: u16| code & 0xff == 0 || code >> 8 == 0;
                if any_inside(common) {
                    #[cfg(test)]
                    {
                        face_scans += 1;
                    }
                    collect_faces(
                        &self.triangles,
                        blocks.take(),
                        |[a, b, c]| any_inside(packed_codes[a] & packed_codes[b] & packed_codes[c]),
                        &mut add,
                    );
                }
            } else {
                single_codes.clear();
                single_codes.extend(
                    self.vertices
                        .iter()
                        .map(|&point| patch_outcode(point, first)),
                );
                let all_outside = single_codes
                    .iter()
                    .try_fold(0x3f, |common, code| {
                        let common = common & code;
                        (common != 0).then_some(common)
                    })
                    .is_some();
                if !all_outside {
                    #[cfg(test)]
                    {
                        face_scans += 1;
                    }
                    collect_faces(
                        &self.triangles,
                        blocks.take(),
                        |[a, b, c]| single_codes[a] & single_codes[b] & single_codes[c] == 0,
                        &mut add,
                    );
                }
            }
        }
        if let Some(union) = union {
            nearby.extend(
                union
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, near)| near.then_some(index)),
            );
        }
        #[cfg(test)]
        if let Some(start) = scan_start {
            super::topology_benchmarks::record_candidate_scan(
                start,
                self.vertices.len() * (1 + active_dabs),
                self.triangles.len() * face_scans,
            );
        }
        nearby
    }
    fn in_patch(
        &self,
        face: usize,
        t: [usize; 3],
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
    ) -> bool {
        self.in_patch_impl::<true>(face, t, brush, dabs, stencils)
    }
    fn in_patch_impl<const BROAD_PHASE: bool>(
        &self,
        face: usize,
        t: [usize; 3],
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
    ) -> bool {
        if !self.face_visible(face) || t.iter().all(|&i| self.mask[i] >= 0.999) {
            return false;
        }
        let [a, b, c] = t.map(|i| self.vertices[i]);
        let bounds = [
            (a.0.min(b.0).min(c.0), a.0.max(b.0).max(c.0)),
            (a.1.min(b.1).min(c.1), a.1.max(b.1).max(c.1)),
            (a.2.min(b.2).min(c.2), a.2.max(b.2).max(c.2)),
        ];
        // Drag stamps use the same depth reach as the displacement sampler;
        // on curved surfaces the projected alpha edge can lie beyond radius.
        let reach = if matches!(
            brush.effective_stroke_mode(),
            super::StrokeMode::DragRect | super::StrokeMode::DragDot
        ) {
            1.5
        } else {
            1.
        };
        let mut normal = None;
        dabs.iter().enumerate().any(|(index, dab)| {
            if brush.pressure && dab.pressure <= 0. {
                return false;
            }
            if BROAD_PHASE
                && bounds
                    .iter()
                    .zip([dab.center.0, dab.center.1, dab.center.2])
                    .any(|(&(low, high), center)| {
                        // Expand conservatively for the arithmetic in the exact
                        // closest-point test, including large translated models.
                        let padding = 16.
                            * f32::EPSILON
                            * (low.abs().max(high.abs()).max(center.abs()) + dab.radius + 1.);
                        let radius = dab.radius * reach + padding;
                        center < low - radius || center > high + radius
                    })
            {
                return false;
            }
            if brush.kind != Kind::Snake
                && normal
                    .get_or_insert_with(|| (b - a).cross(c - a).norm())
                    .dot(dab.normal)
                    < 0.1
            {
                return false;
            }
            let p = closest_triangle(dab.center, a, b, c);
            let offset = p - dab.center;
            if offset.len() > dab.radius * reach {
                return false;
            }
            if stencils
                .get(index)
                .is_some_and(|s| s.coverage_bounds(&[a, b, c]).1 <= 0.001)
            {
                return false;
            }
            [p, a, b, c, (a + b + c) * (1. / 3.)].into_iter().any(|p| {
                let d = p - dab.center;
                brush.weight(d.dot(dab.right) / dab.radius, d.dot(dab.up) / dab.radius) > 0.001
            })
        })
    }
}

fn edge(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod group_tests;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;
