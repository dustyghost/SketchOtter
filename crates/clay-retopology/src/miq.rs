//! Experimental seamless parameterization. The mapping energy and greedy
//! integer rounding follow Bommes et al. (2009); conservative orientation
//! half-spaces follow the general construction in Bommes et al. (2013), §3.1.
//! This is not the latter paper's global branch-and-cut optimizer.
mod atlas;
mod extract;
mod features;
mod quadratic;

use crate::{Diagnostics, Layout, Options, Result, Stage, Surface, field};
use quadratic::Budget;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, atomic::AtomicBool},
};

pub(crate) fn bend_edges(
    s: &Surface,
    o: &Options,
    cancel: &dyn Fn() -> bool,
) -> Result<BTreeSet<[usize; 2]>> {
    Ok(features::Features::detect(s, o.sharp_threshold(), cancel)?.edges)
}

/// Experimental MIQ parameterization with independently checked IGM conditions.
/// Keeps callback ownership with the caller; only the sparse numerical solve
/// uses a scoped worker, whose cancellation flag is checked every QP iteration.
pub fn reconstruct(
    source: &Surface,
    options: &Options,
    cancel: &dyn Fn() -> bool,
    progress: &dyn Fn(Stage),
) -> Result<Layout> {
    reconstruct_with_plane(source, options, None, cancel, progress)
}

/// Constrain the intersection of an already split closed surface with a mirror
/// plane. The axis indexes XYZ. The positive half supplies both sides' quads.
pub fn reconstruct_with_plane(
    source: &Surface,
    options: &Options,
    plane: Option<(usize, f64)>,
    cancel: &dyn Fn() -> bool,
    progress: &dyn Fn(Stage),
) -> Result<Layout> {
    solve(source, options, plane, false, cancel, progress).map(|pair| pair.0)
}

pub(crate) fn solve(
    source: &Surface,
    options: &Options,
    plane: Option<(usize, f64)>,
    combined: bool,
    cancel: &dyn Fn() -> bool,
    progress: &dyn Fn(Stage),
) -> Result<(Layout, Vec<[usize; 2]>)> {
    if plane.is_some_and(|(i, h)| i >= 3 || !h.is_finite()) {
        return Err("Invalid mirror plane".into());
    }
    crate::validate_request(source, options, cancel)?;
    let flag = Arc::new(AtomicBool::new(false));
    let result = std::thread::scope(|scope| {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker_flag = flag.clone();
        let worker = scope.spawn(move || {
            run(source, options, plane, combined, worker_flag, &|s| {
                let _ = tx.send(s);
            })
        });
        loop {
            if cancel() {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            match rx.recv_timeout(std::time::Duration::from_millis(10)) {
                Ok(stage) => progress(stage),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        worker
            .join()
            .unwrap_or_else(|_| Err("Experimental integer-grid worker failed".into()))
    });
    crate::check(cancel)?;
    result.map_err(|error| {
        #[cfg(feature = "audit")]
        eprintln!("Integer-grid diagnostic: {error}");
        if error.contains("relaxation did not converge")
            || error.contains("relaxation failed independent")
        {
            "Retopology could not find a valid layout with these settings. Try a different target."
                .into()
        } else if error.contains("exceeded its solve budget") {
            "Retopology reached its solve limit. Try a different target.".into()
        } else {
            error
        }
    })
}

fn run(
    source: &Surface,
    options: &Options,
    plane: Option<(usize, f64)>,
    combined: bool,
    flag: Arc<AtomicBool>,
    progress: &dyn Fn(Stage),
) -> Result<(Layout, Vec<[usize; 2]>)> {
    let cancel = || flag.load(std::sync::atomic::Ordering::Relaxed);
    let mut budget = Budget::new(flag.clone());
    // Parameterize the source domain directly, as in MIQ. The shared field
    // sampler may refine long triangles but does not redistribute the sculpt.
    let (field, features) = solve_field(source, options, plane, combined, &cancel, progress)?;
    let (atlas, x) = parameterize(&field, features, options, &mut budget, progress)?;
    progress(Stage::Extraction);
    let extract::Extracted {
        mut positions,
        quads,
        feature_edges,
    } = extract::extract(&field.surface, &atlas, &x, options.max_vertices, &cancel)?;
    let triangles = crate::surface::triangulate(&quads, &cancel)?;
    let topology = crate::topology::validate(source)?;
    if crate::topology::validate_connectivity(&Surface {
        positions: positions.clone(),
        triangles,
    })? != topology
    {
        return Err("Integer-grid extraction changed surface topology".into());
    }
    progress(Stage::SurfaceFit);
    let mut fixed = vec![false; positions.len()];
    for e in &feature_edges {
        for &v in e {
            fixed[v] = true;
        }
    }
    let fit = crate::surface::fit_with_fixed(
        &field.surface,
        &field.spacing,
        &mut positions,
        &quads,
        &fixed,
        &cancel,
    )?;
    let mut layout = Layout {
        positions,
        quads,
        triangles: fit.triangles,
        diagnostics: Diagnostics {
            input_vertices: source.positions.len(),
            samples: field.surface.positions.len(),
            max_fitting_distance: fit.displacement,
            max_surface_error: fit.error,
            ..Default::default()
        },
    };
    let mut protected = if combined && options.preserve_sharp {
        feature_edges
    } else {
        vec![]
    };
    if let Some((axis, offset)) = plane {
        reflect_half(
            &mut layout,
            axis,
            offset,
            options.max_vertices,
            &cancel,
            &mut protected,
        )?;
    }
    progress(Stage::OriginalSurfaceValidation);
    crate::validate_layout(source, options, &mut layout, &cancel)?;
    if crate::topology::validate(&Surface {
        positions: layout.positions.clone(),
        triangles: layout.triangles.clone(),
    })? != topology
    {
        return Err("Integer-grid result changed surface topology".into());
    }
    budget.check()?;
    Ok((layout, protected))
}

fn solve_field(
    source: &Surface,
    options: &Options,
    plane: Option<(usize, f64)>,
    combined: bool,
    cancel: &dyn Fn() -> bool,
    progress: &dyn Fn(Stage),
) -> Result<(field::Field, features::Features)> {
    if options.preserve_sharp || plane.is_some() {
        let (source, options, mut edges) =
            features::prepare(source, options, plane, combined, cancel)?;
        let field =
            field::solve_feature_directions(&source, &options, &mut edges, cancel, progress)?;
        let graph = features::Features::from_edges(&field.surface, edges, cancel)?;
        Ok((field, graph))
    } else {
        Ok((
            field::solve_soft_directions(source, options, cancel, progress)?,
            features::Features::default(),
        ))
    }
}

fn relax(
    atlas: &mut atlas::Atlas,
    fixed: &BTreeMap<usize, f64>,
    active: &mut BTreeSet<usize>,
    budget: &mut Budget,
) -> Result<Vec<f64>> {
    let mut x = atlas.problem.solve(fixed, budget)?;
    for iteration in 0..16 {
        if constrain_orientation(atlas, &x, active)? == 0 {
            return Ok(x);
        }
        if iteration == 15 {
            break;
        }
        // Newly activated orientation rows can reuse the warm linear solve,
        // just as they do during rounding, before restarting the full QP.
        x = match atlas.problem.update(fixed, &x, budget) {
            Ok(next) => next,
            Err(_) => {
                budget.check()?;
                atlas.problem.solve(fixed, budget)?
            }
        };
    }
    Err("Integer-grid orientation solve exceeded its iteration budget".into())
}

fn constrain_orientation(
    atlas: &mut atlas::Atlas,
    x: &[f64],
    active: &mut BTreeSet<usize>,
) -> Result<usize> {
    let mut added = 0;
    for f in 0..atlas.corners.len() {
        let [a, b, c] = atlas.coordinates(x, f);
        if !positive_orientation([a, b, c]) {
            if !active.insert(f) {
                #[cfg(feature = "audit")]
                eprintln!(
                    "MIQ active orientation: face {f}, signed area2 {:.17e}, reference area2 {:.17e}",
                    (b - a).perp_dot(c - a),
                    (atlas.reference[f][1] - atlas.reference[f][0])
                        .perp_dot(atlas.reference[f][2] - atlas.reference[f][0])
                );
                return Err("Integer-grid orientation constraints failed validation".into());
            }
            atlas
                .problem
                .inequalities
                .extend(atlas.orientation_constraints(f)?);
            added += 1;
        }
    }
    Ok(added)
}

/// Filter the sign, not the triangle's absolute area. Shewchuk's orient2d
/// first-stage error bound is below 4*EPSILON times the determinant sum.
/// Ambiguous/zero/nonfinite signs still require repair; there is no exact-
/// arithmetic fallback here. This retains tiny but provably positive cap faces.
fn positive_orientation([a, b, c]: [glam::DVec2; 3]) -> bool {
    let [u, v] = [b - a, c - a];
    let left = u.x * v.y;
    let right = u.y * v.x;
    let determinant = left - right;
    let magnitude = left.abs() + right.abs();
    let error = 4. * f64::EPSILON * magnitude;
    magnitude.is_normal() && determinant.is_finite() && determinant > error
}

fn parameterize(
    field: &field::Field,
    features: features::Features,
    options: &Options,
    budget: &mut Budget,
    progress: &dyn Fn(Stage),
) -> Result<(atlas::Atlas, Vec<f64>)> {
    let cancel = || budget.cancel.load(std::sync::atomic::Ordering::Relaxed);
    let directions = (!features.edges.is_empty())
        .then(|| {
            field::feature_side_directions(
                field,
                &features.edges,
                options.max_vertices,
                &cancel,
                progress,
            )
        })
        .transpose()?;
    let mut atlas = atlas::Atlas::new(field, features.clone(), None, &cancel)?;
    let mut alternate = None;
    if let Some(directions) = directions {
        let mut sided = atlas::Atlas::new(field, features, Some(&directions), &cancel)?;
        // Both bounded constructions obey the same feature directions. Prefer
        // fewer poles on smooth feature curves, then fewer total poles; sharp
        // junctions/corners are intentional. Choose before the numerical solve.
        let score = |a: &atlas::Atlas| {
            let vertices: BTreeSet<_> = a.features.edges.iter().flatten().copied().collect();
            let on_curve = a
                .singularities
                .iter()
                .filter(|&&(f, k)| {
                    let v = field.surface.triangles[f][k];
                    vertices.contains(&v) && !a.features.corners.contains(&v)
                })
                .count();
            (on_curve, a.singularities.len())
        };
        #[cfg(feature = "audit")]
        eprintln!(
            "MIQ feature field poles: shared {:?}, sided {:?}",
            score(&atlas),
            score(&sided)
        );
        if score(&sided) < score(&atlas) {
            std::mem::swap(&mut atlas, &mut sided);
        }
        alternate = Some(sided);
    }
    match parameterize_atlas(atlas, field, budget, progress) {
        Ok(map) => Ok(map),
        Err(error) => {
            budget.check()?;
            let Some(alternate) = alternate else {
                return Err(error);
            };
            // Field quality is a heuristic, not a feasibility certificate.
            // One alternate construction shares the original overall deadline,
            // constraints and all acceptance gates; it never changes methods.
            #[cfg(feature = "audit")]
            eprintln!(
                "MIQ feature map rejected ({error}); trying the alternate feature field within the same budget"
            );
            parameterize_atlas(alternate, field, budget, progress)
        }
    }
}

fn parameterize_atlas(
    mut atlas: atlas::Atlas,
    field: &field::Field,
    budget: &mut Budget,
    progress: &dyn Fn(Stage),
) -> Result<(atlas::Atlas, Vec<f64>)> {
    let mut fixed = BTreeMap::new();
    let mut active = BTreeSet::new();
    let mut x = relax(&mut atlas, &fixed, &mut active, budget)?;
    atlas.complete_singularities(&field.surface, &x, &|| {
        budget.cancel.load(std::sync::atomic::Ordering::Relaxed)
    })?;
    let mut remaining: BTreeSet<_> = atlas.problem.integers.iter().copied().collect();
    while !remaining.is_empty() {
        budget.check()?;
        progress(Stage::Parameterization {
            remaining: remaining.len(),
        });
        // A quarter-turn seam cycle can force its singular point onto a
        // half-integer even when every translation is integral. Fix singular
        // coordinates first so seam rounding cannot lock in that parity trap.
        let singular_phase = remaining.iter().any(|&i| i < atlas.uv_variables);
        // Exact integers in the relaxation can be fixed together without
        // changing its minimizer. Other variables are fixed one at a time.
        let exact: Vec<_> = remaining
            .iter()
            .copied()
            .filter(|&i| {
                (!singular_phase || i < atlas.uv_variables) && (x[i] - x[i].round()).abs() < 1e-7
            })
            .collect();
        if !exact.is_empty() {
            for i in exact {
                remaining.remove(&i);
                fixed.insert(i, x[i].round());
            }
            x = update(&mut atlas, &fixed, &x, &mut active, budget)?;
            continue;
        }
        let i = *remaining
            .iter()
            .filter(|&&i| !singular_phase || i < atlas.uv_variables)
            .min_by(|&&a, &&b| {
                (x[a] - x[a].round())
                    .abs()
                    .total_cmp(&(x[b] - x[b].round()).abs())
                    .then(a.cmp(&b))
            })
            .unwrap();
        let continuous = x[i];
        fixed.insert(i, continuous.round());
        match update(&mut atlas, &fixed, &x, &mut active, budget) {
            Ok(next) => x = next,
            Err(error) if error.contains("PrimalInfeasible") => {
                // One bounded alternate rounding, never an unbounded integer
                // search. An infeasible map is a rejection, not partial output.
                fixed.insert(
                    i,
                    if continuous.round() > continuous {
                        continuous.floor()
                    } else {
                        continuous.ceil()
                    },
                );
                x = update(&mut atlas, &fixed, &x, &mut active, budget)?;
            }
            Err(error) => return Err(error),
        }
        remaining.remove(&i);
    }
    budget.check()?;
    progress(Stage::MapValidation {
        faces: atlas.corners.len(),
    });
    for &i in &atlas.problem.integers {
        if (x[i] - x[i].round()).abs() > 1e-6 {
            return Err("Integer-grid seam or singularity is not integral".into());
        }
    }
    if !atlas.features.edges.is_empty() {
        // Eliminating redundant equations can leave an integer at ~1e-15
        // from its fixed value. Along a feature this manufactures tiny cells
        // on the wrong side of an exact grid line. Canonicalize only certified
        // integer coordinates, then revalidate the complete map and equations.
        atlas.canonicalize_integers(&mut x)?;
        atlas.problem.validate_solution(&x, &fixed)?;
        if (0..atlas.corners.len()).any(|f| !positive_orientation(atlas.coordinates(&x, f))) {
            return Err("Integer-grid feature snapping failed map orientation validation".into());
        }
    }
    Ok((atlas, x))
}

fn update(
    atlas: &mut atlas::Atlas,
    fixed: &BTreeMap<usize, f64>,
    initial: &[f64],
    active: &mut BTreeSet<usize>,
    budget: &mut Budget,
) -> Result<Vec<f64>> {
    #[cfg(feature = "audit")]
    let start = std::time::Instant::now();
    let mut initial = initial.to_vec();
    // Use the same lazy orientation conditions as a full relaxation, but first
    // update the warm system with them. A newly inverted triangle need not
    // discard the reusable factor and restart the whole constrained optimizer.
    for _ in 0..16 {
        let x = atlas.problem.update(fixed, &initial, budget);
        budget.check()?;
        match x {
            Ok(x) => {
                let flipped = (0..atlas.corners.len())
                    .filter(|&f| !positive_orientation(atlas.coordinates(&x, f)))
                    .count();
                #[cfg(feature = "audit")]
                eprintln!(
                    "MIQ update {:.3}s; {} fixed; {flipped} nonpositive triangles",
                    start.elapsed().as_secs_f64(),
                    fixed.len()
                );
                if flipped == 0 {
                    return Ok(x);
                }
                if constrain_orientation(atlas, &x, active).is_err() {
                    break;
                }
                initial = x;
            }
            Err(error) => {
                #[cfg(feature = "audit")]
                eprintln!(
                    "MIQ update {:.3}s; {} fixed; {error}",
                    start.elapsed().as_secs_f64(),
                    fixed.len()
                );
                #[cfg(not(feature = "audit"))]
                let _ = error;
                break;
            }
        }
    }
    relax(atlas, fixed, active, budget)
}

// A constrained seam consists of entire edges. Never clip an extracted quad
// or join vertices by proximity across unrelated sheets.
fn reflect_half(
    layout: &mut Layout,
    axis: usize,
    offset: f64,
    limit: usize,
    cancel: &dyn Fn() -> bool,
    protected: &mut Vec<[usize; 2]>,
) -> Result<()> {
    let extent = layout
        .positions
        .iter()
        .map(|p| (p[axis] - offset).abs())
        .fold(0., f64::max);
    let eps = extent * 1e-9;
    let mut pairs = vec![None; layout.positions.len()];
    let mut positions = Vec::new();
    let mut quads = Vec::new();
    let mut seam = false;
    for (i, q) in layout.quads.iter().enumerate() {
        if i % 512 == 0 {
            crate::check(cancel)?;
        }
        let d = q.map(|v| layout.positions[v][axis] - offset);
        if !d.iter().any(|&x| x > eps) {
            continue;
        }
        if d.iter().any(|&x| x < -eps) {
            return Err("Quad crosses the mirror seam. Try another target.".into());
        }
        let pair = q.map(|v| {
            *pairs[v].get_or_insert_with(|| {
                let mut p = layout.positions[v];
                let a = positions.len();
                if (p[axis] - offset).abs() <= eps {
                    seam = true;
                    p[axis] = offset;
                    positions.push(p);
                    [a, a]
                } else {
                    positions.push(p);
                    p[axis] = 2. * offset - p[axis];
                    positions.push(p);
                    [a, a + 1]
                }
            })
        });
        if positions.len() > limit {
            return Err("Mirrored layout exceeds the vertex limit".into());
        }
        quads.push(pair.map(|p| p[0]));
        let mut mirrored = pair.map(|p| p[1]);
        mirrored.reverse();
        quads.push(mirrored);
    }
    if !seam {
        return Err("The mirror plane must cut through the sculpt".into());
    }
    // Transfer extraction provenance, excluding the artificial plane constraint.
    for [a, b] in std::mem::take(protected) {
        if let (Some(u), Some(v)) = (pairs[a], pairs[b]) {
            if u[0] == u[1] && v[0] == v[1] {
                continue;
            }
            for side in 0..2 {
                protected.push([u[side], v[side]]);
            }
        }
    }
    layout.positions = positions;
    layout.quads = quads;
    Ok(())
}

#[cfg(test)]
pub(crate) fn test_map(source: &Surface, options: &Options) -> Result<usize> {
    let (field, features) = solve_field(source, options, None, false, &|| false, &|_| {})?;
    let mut budget = Budget::new(Arc::new(AtomicBool::new(false)));
    let (atlas, x) = parameterize(&field, features, options, &mut budget, &|_| {})?;
    for f in 0..atlas.corners.len() {
        let [a, b, c] = atlas.coordinates(&x, f);
        assert!((b - a).perp_dot(c - a) > 0.);
    }
    let extract::Extracted {
        positions, quads, ..
    } = extract::extract(&field.surface, &atlas, &x, options.max_vertices, &|| false)?;
    assert_eq!(
        crate::topology::validate(&Surface {
            positions: positions.clone(),
            triangles: crate::surface::triangulate(&quads, &|| false)?
        })?,
        crate::topology::validate(source)?
    );
    Ok(quads.len())
}

#[cfg(test)]
mod orientation_tests {
    use super::positive_orientation;
    use glam::DVec2;

    #[test]
    fn tiny_positive_maps_pass_but_flipped_collapsed_and_uncertain_maps_do_not() {
        for scale in [1., 1e-5] {
            let t = [DVec2::ZERO, DVec2::new(1., 0.), DVec2::new(0.3, 1e-7)].map(|p| p * scale);
            for offset in [DVec2::ZERO, DVec2::new(-35., 12.)] {
                let p = t.map(|p| p + offset);
                assert!(positive_orientation(p));
                assert!(!positive_orientation([p[0], p[2], p[1]]));
                assert!(!positive_orientation([p[0], p[1], p[1]]));
            }
        }
        let almost_line = [
            DVec2::ZERO,
            DVec2::ONE,
            DVec2::new(2., 2. + f64::EPSILON * 2.),
        ];
        assert!(!positive_orientation(almost_line));
        assert!(!positive_orientation([
            DVec2::ZERO,
            DVec2::X,
            DVec2::splat(f64::NAN)
        ]));
        assert!(!positive_orientation([
            DVec2::ZERO,
            DVec2::new(1e-160, 0.),
            DVec2::new(0., 1e-160)
        ]));
    }
}
