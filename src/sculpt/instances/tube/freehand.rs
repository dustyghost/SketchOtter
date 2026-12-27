//! Reduce only new brush strokes. The tube follows the interpolated guide,
//! so measuring distances to chords between handles would miss overshoot.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FreehandDetail {
    Fine,
    #[default]
    Balanced,
    Fewer,
    Off,
}

impl FreehandDetail {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Fine => "Fine",
            Self::Balanced => "Balanced",
            Self::Fewer => "Fewer points",
            Self::Off => "Off",
        }
    }

    fn tolerance(self, radius: f32) -> Option<f32> {
        Some(
            radius
                * match self {
                    Self::Fine => 0.02,
                    Self::Balanced => 0.05,
                    Self::Fewer => 0.12,
                    Self::Off => return None,
                },
        )
    }
}

pub(crate) fn prepare_freehand(
    path: &SurfacePath,
    radius: f32,
    thickness: &Thickness,
    detail: FreehandDetail,
    branch: bool,
    symmetry: Option<&Symmetry>,
) -> Option<SurfacePath> {
    if path.id != 0
        || path.mode != PathMode::Free
        || path.closed
        || path.has_attached_route()
        || path.ring_orientation.is_some()
        || path.smoothing != 1.
        || !path.corner_rounding.is_empty()
        || path.points.len() < 3
    {
        return None;
    }
    // Never erase a tight turn to make an invalid stroke pass. Retain the
    // existing bounded bend recovery for standalone Free strokes only.
    let recipe = recipe(1, 1, radius, thickness.clone());
    let mut source = path.clone();
    source.id = 1;
    source.target = source.target.max(1);
    if check_bends(&source, &recipe).is_err() {
        return if branch {
            None
        } else {
            fit_freehand_bends(path, radius, thickness)
        };
    }
    let tolerance = detail.tolerance(radius)?;
    let mut reduced = simplify(&source, tolerance, radius)?;
    check_bends(&reduced, &recipe).ok()?;
    if let Some(symmetry) = symmetry {
        let masks = |p| {
            mirror_members(p, symmetry, thickness)
                .into_iter()
                .map(|(_, mask)| mask)
                .collect::<Vec<_>>()
        };
        if masks(source) != masks(reduced.clone()) {
            return None;
        }
    }
    reduced.id = path.id;
    reduced.target = path.target;
    Some(reduced)
}

/// Only after all surface picks and the route between them have been
/// projected and validated. Keep that exact route until a handle is edited.
pub(crate) fn simplify_surface(
    paths: &mut [SurfacePath],
    id: u64,
    radius: f32,
    detail: FreehandDetail,
) {
    let Some(tolerance) = detail.tolerance(radius) else {
        return;
    };
    let Some(path) = paths.iter_mut().find(|p| p.id == id) else {
        return;
    };
    if path.mode != PathMode::Surface
        || !path.has_attached_route()
        || path.closed
        || path.ring_orientation.is_some()
        || !path.corner_rounding.is_empty()
        || path.smoothing != 1.
        || path.points.len() < 3
    {
        return;
    }
    let mut control_path = path.clone();
    control_path.attached_route = None;
    if let Some(mut reduced) = simplify(&control_path, tolerance, radius)
        && reduced.validate().is_ok()
    {
        let signature = reduced.shape_signature();
        reduced.attached_route = path.attached_route.take().map(|mut route| {
            route.shape_signature = signature;
            route
        });
        *path = reduced;
    }
}

// Cumulative distances along the actual polyline used to generate the tube.
fn distances(points: &[PathPoint]) -> Vec<f32> {
    let mut result = Vec::with_capacity(points.len());
    result.push(0.);
    for pair in points.windows(2) {
        result.push(result.last().unwrap() + (pair[1].position - pair[0].position).len());
    }
    result
}

// Compare in traversal order, including backtracking. Check the knots of
// both polylines: between successive knots both positions vary linearly.
fn follows(
    a: &[PathPoint],
    da: &[f32],
    b: &[PathPoint],
    db: &[f32],
    tolerance: f32,
    surface: bool,
) -> bool {
    let la = da[a.len() - 1] - da[0];
    let lb = db[b.len() - 1] - db[0];
    if la <= 0. || lb <= 0. || (la - lb).abs() > tolerance {
        return false;
    }
    let mut j = 1;
    for (p, d) in a.iter().zip(da) {
        let target = db[0] + (d - da[0]) / la * lb;
        while j + 1 < b.len() && db[j] < target {
            j += 1;
        }
        let t = ((target - db[j - 1]) / (db[j] - db[j - 1]).max(f32::EPSILON)).clamp(0., 1.);
        let left = b[j - 1];
        let right = b[j];
        let position = left.position * (1. - t) + right.position * t;
        if (p.position - position).len() > tolerance
            || (surface
                && p.normal
                    .dot((left.normal * (1. - t) + right.normal * t).norm())
                    < 0.999)
        {
            return false;
        }
    }
    true
}

fn simplify(source: &SurfacePath, tolerance: f32, radius: f32) -> Option<SurfacePath> {
    let raw = source.dense_curve();
    let last = source.points.len() - 1;
    let stride = (raw.len() - 1) / last;
    let length = distances(&raw);
    let total = length[raw.len() - 1];
    // Keep a central grip on long straight strokes. Choose by travelled
    // distance so pausing the pen does not pull it toward one end.
    let mut keep = vec![0];
    if total > radius * 6. {
        let middle = (1..last).min_by(|&a, &b| {
            let error = |i: usize| (length[i * stride] - total * 0.5).abs();
            error(a).total_cmp(&error(b))
        })?;
        keep.push(middle);
    }
    keep.push(last);
    let mut candidate = source.clone();
    let surface = source.mode == PathMode::Surface;
    // Bisect failing spans together. Recheck their neighbours too, because
    // cubic tangents depend on the previous and next handles.
    while keep.len() < source.points.len() {
        candidate.points = keep.iter().map(|&i| source.points[i]).collect();
        let curve = candidate.dense_curve();
        let curve_length = distances(&curve);
        let matches = |a: std::ops::RangeInclusive<usize>, b: std::ops::RangeInclusive<usize>| {
            let (a, da) = (&raw[a.clone()], &length[a]);
            let (b, db) = (&curve[b.clone()], &curve_length[b]);
            follows(a, da, b, db, tolerance, surface) && follows(b, db, a, da, tolerance, surface)
        };
        let mut split = vec![false; keep.len() - 1];
        for (i, pair) in keep.windows(2).enumerate() {
            if !matches(
                pair[0] * stride..=pair[1] * stride,
                i * stride..=(i + 1) * stride,
            ) {
                if pair[1] > pair[0] + 1 {
                    split[i] = true;
                } else {
                    if i > 0 {
                        split[i - 1] = true;
                    }
                    if i + 1 < split.len() {
                        split[i + 1] = true;
                    }
                }
            }
        }
        if !split.contains(&true) {
            // Bound accumulated drift too: taper and twist use whole-path distance.
            return matches(0..=raw.len() - 1, 0..=curve.len() - 1).then_some(candidate);
        }
        let mut next = vec![0];
        for (pair, refine) in keep.windows(2).zip(split) {
            if refine && pair[1] > pair[0] + 1 {
                next.push(usize::midpoint(pair[0], pair[1]));
            }
            next.push(pair[1]);
        }
        if next.len() == keep.len() {
            return None;
        }
        keep = next;
    }
    None
}
