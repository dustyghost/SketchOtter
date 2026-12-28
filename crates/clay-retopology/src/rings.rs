//! Local reconstruction on a validated, closed quad layout.
//! Keep the original immutable until the complete candidate passes source checks.
mod crossing;
mod rounded;
pub use rounded::rounded_layout;
mod patch;
mod plan;
mod profile;
mod region;

use crate::{Layout, Options, Result, Surface, Vec3 as V, check, surface::Bvh, validate_layout};
use region::{Band, Grid};
use std::collections::{BTreeMap, BTreeSet};
type Quad = [usize; 4];
struct Context<'a> {
    source: &'a Surface,
    bvh: Bvh<'a>,
    opt: &'a Options,
    cancel: &'a dyn Fn() -> bool,
    work: usize,
    painted: bool,
    bends: BTreeSet<[usize; 2]>,
}
impl Context<'_> {
    fn charge(&mut self, n: usize) -> Result<()> {
        check(self.cancel)?;
        self.work = self.work.checked_sub(n).ok_or("Closed loop work limit")?;
        Ok(())
    }
}
fn ensure(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}
fn nearest(v: &[V], p: V) -> usize {
    let mut best = f64::INFINITY;
    let mut index = 0;
    for (i, u) in v.iter().enumerate() {
        let d = u.distance_squared(p);
        if d < best {
            index = i;
            best = d;
        }
    }
    index
}
fn mean(v: &[V]) -> V {
    v.iter().sum::<V>() / v.len() as f64
}
fn median(x: &mut [f64]) -> f64 {
    x.sort_by(f64::total_cmp);
    (x[x.len() / 2] + x[(x.len() - 1) / 2]) * 0.5
}
fn tangent(p: &[V], i: usize) -> V {
    let n = p.len();
    (p[(i + 1) % n] - p[(i + n - 1) % n]).normalize_or_zero()
}
fn perimeter(p: &[V]) -> f64 {
    (0..p.len())
        .map(|i| p[i].distance(p[(i + 1) % p.len()]))
        .sum()
}
fn counts(n: usize, f: &[Quad]) -> Vec<i32> {
    let mut count = vec![0; n];
    for &j in f.iter().flatten() {
        count[j] += 1;
    }
    count
}
fn resample(g: &[V], n: usize, rates: Option<&[f64]>) -> Vec<V> {
    let mut t = vec![0.];
    let m = g.len();
    for i in 0..m {
        t.push(
            t[i] + g[i].distance(g[(i + 1) % m])
                * rates.map_or(1., |r| (r[i] + r[(i + 1) % m]) * 0.5),
        );
    }
    let mut i = 0;
    (0..n)
        .map(|k| {
            let s = k as f64 * t[m] / n as f64;
            while i + 1 < m && t[i + 1] <= s {
                i += 1;
            }
            g[i].lerp(g[(i + 1) % m], (s - t[i]) / (t[i + 1] - t[i]))
        })
        .collect()
}
fn quality(p: [V; 4]) -> f64 {
    let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or_zero();
    (0..4)
        .map(|j| {
            let u = p[(j + 1) % 4] - p[j];
            let v = p[(j + 3) % 4] - p[j];
            2. * u.cross(v).dot(n) / (u.length_squared() + v.length_squared()).max(1e-12)
        })
        .fold(1., f64::min)
}
/// Paths are ordered polylines on the original surface. Mirroring currently
/// requires a shared X=0 seam. The caller retains the baseline on failure.
pub fn reconstruct(
    source: &Surface,
    opt: &Options,
    base: &Layout,
    paths: Vec<Vec<V>>,
    mirror: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<Layout> {
    ensure(!opt.preserve_sharp, "Sharp loops need a feature-aware base")?;
    build(source, opt, base, paths, mirror, &[], cancel)
}

/// Keep the sharp edges traced through extraction. Never guess their indices
/// from proximity on the final mesh, especially around nearby sheets.
pub struct LoopBase {
    layout: Layout,
    protected: Vec<[usize; 2]>,
    plane: Option<(usize, f64)>,
}
pub fn solve_base(
    source: &Surface,
    opt: &Options,
    plane: Option<(usize, f64)>,
    cancel: &dyn Fn() -> bool,
    progress: &dyn Fn(crate::Stage),
) -> Result<LoopBase> {
    let (layout, mut protected) = crate::miq::solve(source, opt, plane, true, cancel, progress)?;
    // Extraction merges real and artificial seam edges. If the split input
    // already has a sharp seam, conservatively protect its complete boundary.
    if opt.preserve_sharp
        && let Some((axis, h)) = plane
        && crate::miq::bend_edges(source, opt, cancel)?
            .iter()
            .any(|edge| edge.iter().all(|&i| source.positions[i][axis] == h))
    {
        for q in &layout.quads {
            for j in 0..4 {
                let edge = [q[j], q[(j + 1) % 4]];
                if edge.iter().all(|&i| layout.positions[i][axis] == h) {
                    protected.push(edge);
                }
            }
        }
    }
    Ok(LoopBase {
        layout,
        protected,
        plane,
    })
}
impl LoopBase {
    pub fn finish(
        mut self,
        source: &Surface,
        opt: &Options,
        mut paths: Vec<Vec<V>>,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Layout> {
        check(cancel)?;
        crate::topology::validate(source)?;
        let Some((axis, h)) = self.plane else {
            return build(
                source,
                opt,
                &self.layout,
                paths,
                false,
                &self.protected,
                cancel,
            );
        };
        // Use an orientation-preserving cyclic permutation. The positive and
        // negative quads were emitted in pairs by reflect_half. Restore exact
        // local pairs before matching, even after model-space f32 conversion.
        let local = |p: V| V::new(p[axis] - h, p[(axis + 1) % 3], p[(axis + 2) % 3]);
        let mut surface = source.clone();
        for p in &mut surface.positions {
            *p = local(*p);
        }
        for p in paths.iter_mut().flatten() {
            *p = local(*p);
        }
        let x = &mut self.layout.positions;
        for p in x.iter_mut() {
            *p = local(*p);
        }
        for pair in self.layout.quads.as_chunks::<2>().0 {
            for (i, j) in pair[0].into_iter().zip(pair[1].into_iter().rev()) {
                if i != j {
                    x[j] = patch::reflect(x[i]);
                }
            }
        }
        let mut out = build(
            &surface,
            opt,
            &self.layout,
            paths,
            true,
            &self.protected,
            cancel,
        )?;
        for p in &mut out.positions {
            let [x, y, z] = p.to_array();
            p[axis] = (x + h) as f32 as f64;
            p[(axis + 1) % 3] = y;
            p[(axis + 2) % 3] = z;
        }
        validate_layout(source, opt, &mut out, cancel)?;
        crossing::screen(&out, cancel)?;
        Ok(out)
    }
}
fn build(
    source: &Surface,
    opt: &Options,
    base: &Layout,
    mut paths: Vec<Vec<V>>,
    mirror: bool,
    protected: &[[usize; 2]],
    cancel: &dyn Fn() -> bool,
) -> Result<Layout> {
    check(cancel)?;
    ensure(
        (1..=32).contains(&paths.len()) && !base.quads.is_empty() && base.quads.len() <= 50_000,
        "Unsupported closed guide settings",
    )?;
    ensure(
        opt.detail.is_empty() || opt.detail.len() == source.positions.len(),
        "Invalid density",
    )?;
    crate::topology::validate(source)?;
    for g in &mut paths {
        if g.len() > 1 && g.first() == g.last() {
            g.pop();
        }
        ensure(
            (4..=4096).contains(&g.len())
                && g.iter().all(|v| v.is_finite())
                && g.windows(2).all(|ab| ab[0] != ab[1]),
            "Invalid closed guide",
        )?;
        if mirror {
            if g[0].x < 0. {
                for p in g.iter_mut() {
                    *p = patch::reflect(*p);
                }
            }
            ensure(g.iter().all(|p| p.x > 0.), "Guide crosses mirror seam")?;
        }
    }
    let grid = Grid::new(&base.positions, &base.quads, protected)?;
    let mut ctx = Context {
        source,
        bvh: Bvh::new(source, cancel)?,
        opt,
        cancel,
        work: 100_000_000,
        bends: if opt.preserve_sharp {
            crate::miq::bend_edges(source, opt, cancel)?
        } else {
            BTreeSet::new()
        },
        painted: opt.detail.iter().any(|&d| d != 0.),
    };
    let plans = plan::plans(&grid, &mut ctx, paths, mirror)?;
    let mut draft = patch::Draft::new(&grid, mirror)?;
    let extra =
        (opt.target_quads as isize - grid.q.len() as isize).div_euclid(if mirror { 2 } else { 1 });
    let total = plans.iter().map(plan::Plan::load).sum::<f64>();
    let mut used = 0;
    let mut cumulative = 0.;
    for mut plan in plans {
        check(cancel)?;
        cumulative += plan.load();
        let budget = (extra as f64 * cumulative / total).round() as isize;
        let ends = grid.boundaries(&plan.band.mask)?;
        let rows = plan.rows(&mut ctx, &grid, &ends, budget - used)?;
        used = budget;
        draft.insert(&grid, &plan.band, &ends, rows)?;
    }
    let (mut result, gap) = draft.finish(&grid, &mut ctx)?;
    for p in &mut result.positions {
        // Retain the offset coordinate until it is back in model space.
        let axial = p.x;
        *p = p.as_vec3().as_dvec3();
        if mirror {
            p.x = axial;
        }
    }
    validate_layout(source, opt, &mut result, cancel)?;
    crossing::screen(&result, cancel)?;
    if !gap.is_empty() {
        // Keep the validated layout if the local adjustment fails projection,
        // harms the worst element or invalidates any global surface check.
        let mut candidate = Layout {
            positions: result.positions.clone(),
            quads: result.quads.clone(),
            triangles: Vec::new(),
            diagnostics: result.diagnostics.clone(),
        };
        if patch::fair_gap(&mut ctx, &mut candidate, &gap).unwrap_or(false)
            && validate_layout(source, opt, &mut candidate, cancel).is_ok()
            && crossing::screen(&candidate, cancel).is_ok()
        {
            result = candidate;
        }
        check(cancel)?;
    }
    Ok(result)
}
