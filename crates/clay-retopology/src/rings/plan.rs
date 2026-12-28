//! Group footprints before editing. Distinguish adjacent openings from a chain of sections.
use super::*;

pub(super) struct Plan {
    pub band: Band,
    paths: Vec<Vec<V>>,
    bridge: bool,
}
// Two side-by-side openings can share fringe quads without sharing a guide.
// Leave contested faces in the base grid. Each strip must still enclose its
// own centre, retain its guide and have two simple boundaries. Nested rings
// have a common interior and continue through the joint strip planner.
fn separate_openings(
    grid: &Grid,
    ctx: &mut Context,
    part: &[usize],
    bands: &[Band],
    paths: &[Vec<V>],
) -> Result<Option<Vec<Plan>>> {
    if part.iter().any(|&i| !bands[i].disk) {
        return Ok(None);
    }
    let mut claims = vec![0u8; grid.q.len()];
    for &i in part {
        for (count, &inside) in claims.iter_mut().zip(&bands[i].mask) {
            *count += u8::from(inside);
        }
    }
    let mut plans = Vec::new();
    let mut interior = vec![false; grid.q.len()];
    for &i in part {
        check(ctx.cancel)?;
        let band = &bands[i];
        let outside: Vec<_> = band.mask.iter().map(|&inside| !inside).collect();
        let pieces = grid.components(&outside);
        if pieces.len() != 2 || pieces[0].iter().any(|&f| claims[f] != 0 || interior[f]) {
            return Ok(None);
        }
        for &f in &pieces[0] {
            interior[f] = true;
        }
        let mask: Vec<_> = band
            .mask
            .iter()
            .zip(&claims)
            .map(|(&inside, &count)| inside && count == 1)
            .collect();
        if grid.components(&mask).len() != 1 || grid.boundaries(&mask).is_err() {
            return Ok(None);
        }
        ctx.charge(grid.q.len() * paths[i].len())?;
        if paths[i].iter().any(|&p| !mask[nearest(&grid.centers, p)]) {
            return Ok(None);
        }
        plans.push(Plan {
            band: Band {
                mask,
                h: band.h,
                disk: true,
            },
            paths: vec![paths[i].clone()],
            bridge: false,
        });
    }
    Ok(Some(plans))
}

pub(super) fn plans(
    grid: &Grid,
    ctx: &mut Context,
    mut paths: Vec<Vec<V>>,
    mirror: bool,
) -> Result<Vec<Plan>> {
    paths.sort_by(|a, b| {
        mean(a)
            .to_array()
            .partial_cmp(&mean(b).to_array())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut bands = Vec::new();
    let mut supports = vec![];
    let mut dense: Vec<Vec<V>> = vec![];
    for path in &paths {
        ctx.charge(grid.q.len() * path.len())?;
        let band = grid.band(path, mirror, ctx.cancel)?;
        let h = band.h;
        let p = resample(path, (perimeter(path) / h * 8.).ceil() as usize, None);
        for (i, &u) in p.iter().enumerate() {
            check(ctx.cancel)?;
            ensure(ctx.project(u)?.distance(u) < 0.5 * h, "Loop off surface")?;
            for (j, &v) in p[..i].iter().enumerate() {
                let gap = i - j;
                ensure(
                    gap.min(p.len() - gap) <= 6 || u.distance(v) > 0.32 * h,
                    "Pinched loop",
                )?;
            }
            for prev in &dense {
                ctx.charge(prev.len())?;
                ensure(
                    prev[nearest(prev, u)].distance(u) > 0.2 * h,
                    "Guides intersect",
                )?;
            }
        }
        dense.push(p);
        let support: BTreeSet<_> = grid
            .q
            .iter()
            .zip(&band.mask)
            .filter(|(_, use_it)| **use_it)
            .flat_map(|(f, _)| f.iter().copied())
            .collect();
        supports.push(support);
        bands.push(band);
    }
    let mut remaining: BTreeSet<_> = (0..paths.len()).collect();
    let mut result = vec![];
    while let Some(start) = remaining.pop_first() {
        let mut part = vec![start];
        let mut next = 0;
        while next < part.len() {
            let j = part[next];
            next += 1;
            remaining.retain(|&i| {
                if supports[j].is_disjoint(&supports[i]) {
                    true
                } else {
                    part.push(i);
                    false
                }
            });
        }
        part.sort_by(|&a, &b| perimeter(&paths[b]).total_cmp(&perimeter(&paths[a])));
        let anchor = part[0];
        let mut mask = bands[anchor].mask.clone();
        let bridge = part
            .iter()
            .skip(1)
            .any(|&i| paths[i].iter().any(|&p| !mask[nearest(&grid.centers, p)]));
        let mut h = bands[anchor].h;
        if bridge {
            let linked = |i: usize, j: usize| i != j && !supports[i].is_disjoint(&supports[j]);
            let first = part
                .iter()
                .find(|&&i| part.iter().filter(|&&j| linked(i, j)).count() == 1)
                .ok_or("Cyclic guide overlap")?;
            let mut order = vec![*first];
            while order.len() < part.len() {
                let ids: Vec<_> = part
                    .iter()
                    .copied()
                    .filter(|&i| !order.contains(&i) && linked(i, *order.last().unwrap()))
                    .collect();
                ensure(ids.len() == 1, "Branched guide overlap")?;
                order.push(ids[0]);
            }
            part = order;
            h = median(&mut part.iter().map(|&i| bands[i].h).collect::<Vec<_>>());
            for &j in &part {
                for (a, &b) in mask.iter_mut().zip(&bands[j].mask) {
                    *a |= b;
                }
            }
            let size = mask.iter().filter(|&&x| x).count();
            for island in grid.components(&mask.iter().map(|&x| !x).collect::<Vec<_>>()) {
                if island.len() <= size / 5
                    && island.iter().all(|&i| grid.adj[i].iter().any(|&j| mask[j]))
                {
                    for i in island {
                        mask[i] = true;
                    }
                }
            }
            // Preserve the existing joint strip whenever its two ends are
            // usable, including sections on opposite sides of a limb.
            if grid.boundaries(&mask).is_err()
                && let Some(independent) = separate_openings(grid, ctx, &part, &bands, &paths)?
            {
                result.extend(independent);
                continue;
            }
        }
        result.push(Plan {
            band: Band {
                mask,
                h,
                disk: bands[anchor].disk,
            },
            bridge,
            paths: part.into_iter().map(|i| paths[i].clone()).collect(),
        });
    }
    Ok(result)
}

fn vector_area(g: &[V]) -> V {
    let c = mean(g);
    (0..g.len())
        .map(|i| (g[i] - c).cross(g[(i + 1) % g.len()] - c))
        .sum()
}
fn register(a: &[V], b: &[V], reverse: bool) -> Vec<V> {
    let n = a.len();
    let mut best = f64::INFINITY;
    let mut order = (0, 1);
    for shift in 0..n {
        for stride in [1, n - 1] {
            if !reverse && stride != 1 {
                continue;
            }
            let score: f64 = (0..n)
                .map(|i| a[i].distance_squared(b[(shift + i * stride) % n]))
                .sum();
            if score < best {
                best = score;
                order = (shift, stride);
            }
        }
    }
    (0..n).map(|i| b[(order.0 + i * order.1) % n]).collect()
}
impl Plan {
    pub fn load(&self) -> f64 {
        self.paths.iter().map(|g| perimeter(g)).sum()
    }
    pub fn rows(
        &mut self,
        ctx: &mut Context,
        grid: &Grid,
        ends: &[Vec<usize>; 2],
        extra: isize,
    ) -> Result<Vec<Vec<V>>> {
        let boundary = ends
            .each_ref()
            .map(|ids| ids.iter().map(|&i| grid.x[i]).collect::<Vec<_>>());
        let [a, b] = &boundary;
        let h = self.band.h;
        let budget = self.band.mask.iter().filter(|&&x| x).count() as isize + extra
            - ((a.len() + b.len()) / 2) as isize;
        ensure(budget > 0, "Insufficient loop budget")?;
        let mut spans = vec![];
        if self.bridge {
            let distance = |g: &[V]| a.iter().map(|&p| p.distance(g[nearest(g, p)])).sum::<f64>();
            if distance(&self.paths[0]) > distance(self.paths.last().unwrap()) {
                self.paths.reverse();
            }
            for pair in self.paths.windows(2) {
                let p = resample(&pair[0], 128, None);
                let mut d: Vec<_> = resample(&pair[1], 128, None)
                    .iter()
                    .map(|&x| x.distance(p[nearest(&p, x)]))
                    .collect();
                ensure(
                    d.iter().all(|&v| v > 0.45 * h),
                    "Insufficient guide separation",
                )?;
                spans.push((median(&mut d) / h).round().max(1.) as usize);
            }
        } else if vector_area(a).dot(vector_area(&self.paths[0])) < 0. {
            self.paths[0].reverse();
        }
        let len = perimeter(&self.paths[0]);
        let width = (len / h / std::f64::consts::TAU * 1.15).clamp(1.6, 4.8);
        let count = if self.bridge {
            3 + spans.iter().sum::<usize>()
        } else if self.band.disk {
            3
        } else {
            2 + (width * 0.65).round() as usize
        };
        let paths = if self.bridge {
            &self.paths[..]
        } else {
            &self.paths[..1]
        };
        let mut desired = 0.;
        for g in paths {
            let rates = ctx.rates(&resample(g, 64, None))?;
            desired += perimeter(g) / h * rates.iter().sum::<f64>() / 64.;
        }
        let mut n = ((desired / paths.len() as f64).round() as usize).min(budget as usize / count);
        n = n.saturating_sub((n + b.len()) % 2);
        ensure(
            (6..=256).contains(&n) && n as f64 * h >= len * 0.52 && count <= 128,
            "Insufficient loop samples",
        )?;
        let mut fixed = BTreeSet::from([1usize]);
        let mut rows = vec![];
        let mut first = ctx.sample(&self.paths[0], n)?;
        if self.bridge {
            first = register(&resample(a, n, None), &first, true);
            let collar = |ctx: &mut Context, row: &[V], cycle: &[V]| -> Result<Vec<V>> {
                let aligned = register(row, &resample(cycle, n, None), false);
                row.iter()
                    .zip(aligned)
                    .map(|(&p, q)| ctx.project((p + q) * 0.5))
                    .collect()
            };
            rows.push(collar(ctx, &first, a)?);
            rows.push(first);
            for (g, steps) in self.paths[1..].iter().zip(spans) {
                let left = rows.last().unwrap().clone();
                let right = register(&left, &ctx.sample(g, n)?, true);
                for j in 1..steps {
                    rows.push(between(ctx, &left, &right, j as f64 / steps as f64)?);
                }
                fixed.insert(rows.len());
                rows.push(right);
            }
            rows.push(collar(ctx, rows.last().unwrap(), b)?);
        } else {
            rows = single(ctx, grid, first, h, len, self.band.disk, count)?;
            for path in &self.paths[1..] {
                let curve = register(&rows[1], &ctx.sample(path, n)?, true);
                let cost = |i: usize| {
                    curve
                        .iter()
                        .zip(&rows[i])
                        .map(|(a, b)| a.distance(*b))
                        .sum::<f64>()
                };
                let index = (2..count - 1)
                    .min_by(|&i, &j| cost(i).total_cmp(&cost(j)))
                    .ok_or("No free support row")?;
                ensure(fixed.insert(index), "Guides claim the same row")?;
                rows[index] = curve;
            }
            if fixed.len() > 1 {
                let mut anchors: Vec<_> = fixed.iter().copied().collect();
                anchors.push(count - 1);
                for ab in anchors.windows(2) {
                    let (a, b) = (ab[0], ab[1]);
                    for i in a + 1..b {
                        rows[i] =
                            between(ctx, &rows[a], &rows[b], (i - a) as f64 / (b - a) as f64)?;
                    }
                }
            }
        }
        for (i, row) in rows.iter_mut().enumerate().take(count - 1).skip(1) {
            if !fixed.contains(&i) {
                ctx.align(row)?;
            }
        }
        Ok(rows)
    }
}
fn between(ctx: &mut Context, a: &[V], b: &[V], t: f64) -> Result<Vec<V>> {
    a.iter()
        .zip(b)
        .map(|(&p, &q)| ctx.project(p.lerp(q, t)))
        .collect()
}
fn single(
    ctx: &mut Context,
    grid: &Grid,
    guide: Vec<V>,
    h: f64,
    len: f64,
    disk: bool,
    count: usize,
) -> Result<Vec<Vec<V>>> {
    let n = guide.len();
    let mut rows = vec![vec![V::ZERO; n]; count];
    rows[1] = guide;
    let reach = if disk {
        1.5
    } else {
        (len / h / std::f64::consts::TAU).min(4.)
    } * h;
    for i in 0..n {
        let p = rows[1][i];
        let t = tangent(&rows[1], i);
        let inward = grid
            .normal(nearest(&grid.centers, p))
            .cross(t)
            .normalize_or_zero();
        rows[0][i] = ctx.project(p - inward * (0.7 * h))?;
        let line = ctx.section(p, t, inward, reach)?;
        let bend = |j: usize| (line[j] - line[0]).cross(line[24] - line[0]).length();
        let peak = (0..25)
            .max_by(|&a, &b| bend(a).total_cmp(&bend(b)))
            .unwrap()
            .clamp(7, 14);
        let ids = match count {
            3 => vec![11],
            4 => vec![peak, (24 + peak) / 2],
            _ => vec![peak / 2, peak, (24 + peak) / 2],
        };
        for (k, id) in ids.into_iter().enumerate() {
            rows[k + 2][i] = line[id];
        }
    }
    for row in &mut rows[2..count - 1] {
        let p = row.clone();
        for i in 0..n {
            let fair = p[i] * 0.5 + (p[(i + 1) % n] + p[(i + n - 1) % n]) * 0.25;
            row[i] = fair.lerp(ctx.project(fair)?, 0.3);
        }
    }
    Ok(rows)
}
