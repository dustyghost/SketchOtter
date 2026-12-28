//! Stitch each pair of cyclic boundaries with a shortest path over consumed edges.
use super::*;

fn stitch(x: &[V], a: &[usize], b: &[usize], outside: &[i32], mirror: bool) -> Result<Vec<Quad>> {
    let (m, n) = (a.len(), b.len());
    let mut pair = (0, 0);
    let mut best = f64::INFINITY;
    for (i, &u) in a.iter().enumerate() {
        for (j, &v) in b.iter().enumerate() {
            let d = x[u].distance_squared(x[v]);
            if d < best {
                best = d;
                pair = (i, j);
            }
        }
    }
    let a = |i: usize| a[(pair.0 + i) % m];
    let b = |j: usize| b[(pair.1 + j) % n];
    let scale = (0..m).map(|i| x[a(i)].distance(x[a(i + 1)])).sum::<f64>() / m as f64;
    let at = |i, j| i * (n + 1) + j;
    let mut cost = vec![f64::INFINITY; at(m, n) + 1];
    cost[0] = 0.;
    let mut prev = vec![None; cost.len()];
    for i in 0..=m {
        for j in 0..=n {
            let start = at(i, j);
            if !cost[start].is_finite() {
                continue;
            }
            for (di, dj) in [(1, 1), (2, 0), (0, 2)] {
                if i + di > m || j + dj > n || (di == 2 && m <= n) || (dj == 2 && n <= m) {
                    continue;
                }
                let f = match di {
                    2 => [a(i), a(i + 1), a(i + 2), b(j)],
                    0 => [a(i), b(j + 2), b(j + 1), b(j)],
                    _ => [a(i), a(i + 1), b(j + 1), b(j)],
                };
                let mut turn = 0;
                if di != dj {
                    let (lose, gain) = if di == 2 { (f[1], f[3]) } else { (f[2], f[0]) };
                    let seam = mirror && x[lose].x == 0.;
                    if outside[lose] < 2 || seam && outside[lose] < 3 {
                        continue;
                    }
                    turn = if seam {
                        -3
                    } else {
                        outside[gain] - outside[lose]
                    };
                }
                let s = quality(f.map(|u| x[u]));
                let span = x[f[0]].distance(x[f[3]]) / scale;
                let val = cost[start]
                    + (1. - s).powi(2)
                    + 3. * s.min(0.).powi(2)
                    + 0.25 * span * span
                    + 1.5 * turn as f64;
                let end = at(i + di, j + dj);
                if val < cost[end] {
                    cost[end] = val;
                    prev[end] = Some((start, f));
                }
            }
        }
    }
    let mut id = at(m, n);
    let mut faces = vec![];
    while id != 0 {
        let (p, f) = prev[id].ok_or("Cannot join guide to surrounding grid")?;
        faces.push(f);
        id = p;
    }
    Ok(faces)
}

pub(super) struct Draft {
    pub x: Vec<V>,
    pub remove: Vec<bool>,
    owners: Vec<u8>,
    pub faces: Vec<Quad>,
    pub locks: BTreeSet<usize>,
    pub pairs: BTreeMap<usize, usize>,
}
fn key(p: V) -> [u64; 3] {
    p.to_array().map(|x| if x == 0. { 0 } else { x.to_bits() })
}
pub(super) fn reflect(p: V) -> V {
    V::new(-p.x, p.y, p.z)
}
impl Draft {
    pub fn new(grid: &Grid, mirror: bool) -> Result<Self> {
        let mut pairs = BTreeMap::new();
        if mirror {
            let ids: BTreeMap<_, _> = grid
                .x
                .iter()
                .enumerate()
                .map(|(i, &p)| (key(p), i))
                .collect();
            ensure(ids.len() == grid.x.len(), "Coincident mirror vertices")?;
            for (i, &p) in grid.x.iter().enumerate() {
                pairs.insert(i, *ids.get(&key(reflect(p))).ok_or("Asymmetric baseline")?);
            }
        }
        Ok(Self {
            x: grid.x.to_vec(),
            remove: vec![false; grid.q.len()],
            owners: vec![0; grid.x.len()],
            faces: vec![],
            locks: BTreeSet::new(),
            pairs,
        })
    }
    pub fn insert(
        &mut self,
        grid: &Grid,
        band: &Band,
        ends: &[Vec<usize>; 2],
        rows: Vec<Vec<V>>,
    ) -> Result<()> {
        let mirror = !self.pairs.is_empty();
        let mut mask = band.mask.clone();
        if mirror {
            let mut reflected = BTreeSet::new();
            for (i, f) in grid.q.iter().enumerate() {
                if mask[i] {
                    let mut twin = f.map(|j| self.pairs[&j]);
                    twin.sort();
                    reflected.insert(twin);
                }
            }
            for (i, &f) in grid.q.iter().enumerate() {
                let mut k = f;
                k.sort();
                if reflected.remove(&k) {
                    ensure(!mask[i], "Overlapping mirror")?;
                    mask[i] = true;
                }
            }
            ensure(reflected.is_empty(), "Missing mirror face")?;
        }
        let mut vertices = BTreeSet::new();
        for (i, f) in grid.q.iter().enumerate() {
            if mask[i] {
                // Adjacent annuli may stitch to the same retained edge, but
                // no two patches may replace the same face, including mirrors.
                ensure(!self.remove[i], "Overlapping guide collars")?;
                self.remove[i] = true;
                vertices.extend(f.iter().copied());
            }
        }
        ensure(
            vertices.is_disjoint(&grid.fixed),
            "Closed guide overlaps a protected crease. Move the guide away from the crease.",
        )?;
        for v in vertices {
            self.owners[v] += 1;
        }
        let first = self.x.len();
        let width = rows[0].len();
        for row in rows {
            ensure(
                row.len() == width && row.iter().all(|p| p.is_finite() && (!mirror || p.x > 0.)),
                "Guide crosses seam",
            )?;
            self.x.extend(row);
        }
        let end = self.x.len();
        let ids: Vec<_> = (first..end).collect();
        self.locks.extend(first + width..end - width);
        let mut outside = counts(
            grid.x.len(),
            &grid
                .q
                .iter()
                .enumerate()
                .filter_map(|(i, &f)| (!band.mask[i]).then_some(f))
                .collect::<Vec<_>>(),
        );
        outside.resize(end, 2);
        let start = self.faces.len();
        self.faces
            .extend(stitch(&self.x, &ends[0], &ids[..width], &outside, mirror)?);
        for u in first..end - width {
            let v = if (u + 1 - first).is_multiple_of(width) {
                u + 1 - width
            } else {
                u + 1
            };
            self.faces.push([u, v, v + width, u + width]);
        }
        self.faces.extend(stitch(
            &self.x,
            &ids[ids.len() - width..],
            &ends[1],
            &outside,
            mirror,
        )?);
        if mirror {
            for i in first..end {
                let j = self.x.len();
                self.pairs.insert(i, j);
                self.pairs.insert(j, i);
                self.x.push(reflect(self.x[i]));
                if self.locks.contains(&i) {
                    self.locks.insert(j);
                }
            }
            for i in start..self.faces.len() {
                let mut twin = self.faces[i].map(|j| self.pairs[&j]);
                twin.reverse();
                self.faces.push(twin);
            }
        }
        Ok(())
    }
    pub fn finish(mut self, grid: &Grid, ctx: &mut Context) -> Result<(Layout, Vec<usize>)> {
        let mut faces: Vec<_> = grid
            .q
            .iter()
            .enumerate()
            .filter_map(|(i, &f)| (!self.remove[i]).then_some(f))
            .collect();
        let start = faces.len();
        faces.extend(self.faces);
        ensure(faces.len() <= ctx.opt.target_quads, "Loop budget exceeded")?;
        let mut free = vec![false; self.x.len()];
        for &j in faces[start..].iter().flatten() {
            free[j] = !self.locks.contains(&j) && (self.pairs.is_empty() || self.x[j].x >= 0.);
        }
        let degree = counts(self.x.len(), &faces);
        for &i in &self.locks {
            ensure(degree[i] == 4, "Guide interrupted by a pole")?;
        }
        let anchors = relax(ctx, &mut self.x, &faces, &self.pairs, &free, &degree)?;
        // Only original grid vertices next to a shared boundary can
        // move. Never adjust independent guides, mirrored or painted layouts.
        let mut gap = BTreeSet::new();
        if self.pairs.is_empty() && !ctx.painted && self.owners.iter().any(|&n| n > 1) {
            for f in &faces {
                if f.iter()
                    .any(|&i| self.owners.get(i).is_some_and(|&n| n > 1))
                {
                    gap.extend(
                        f.iter()
                            .copied()
                            .filter(|&i| i < grid.x.len() && free[i] && !anchors.contains_key(&i)),
                    );
                }
            }
        }
        let mut map = vec![usize::MAX; degree.len()];
        let mut positions = vec![];
        for (i, &d) in degree.iter().enumerate() {
            if d != 0 {
                ensure(d >= 3, "Loop has a collapsed fan")?;
                map[i] = positions.len();
                positions.push(self.x[i]);
            }
        }
        for (i, f) in faces.iter_mut().enumerate() {
            if i >= start
                || f.iter()
                    .any(|&j| free[j] || self.pairs.get(&j).is_some_and(|&k| free[k]))
            {
                ensure(
                    quality(f.map(|j| self.x[j])) > 0.05,
                    "Weak guide transition",
                )?;
            }
            *f = f.map(|j| map[j]);
        }
        ensure(
            positions.len() + grid.q.len() == grid.x.len() + faces.len(),
            "Loop changed surface topology",
        )?;
        Ok((
            Layout {
                positions,
                quads: faces,
                triangles: vec![],
                diagnostics: Default::default(),
            },
            gap.into_iter().map(|i| map[i]).collect(),
        ))
    }
}

fn relax(
    ctx: &mut Context,
    x: &mut [V],
    faces: &[Quad],
    pairs: &BTreeMap<usize, usize>,
    free: &[bool],
    degree: &[i32],
) -> Result<BTreeMap<usize, (V, f64)>> {
    let init = x.to_vec();
    let local: Vec<_> = faces
        .iter()
        .filter(|f| f.iter().any(|&j| free[j]))
        .collect();
    let ids: Vec<_> = (0..x.len()).filter(|&i| free[i]).collect();
    // Soft crease anchors use only the hit triangle. Looking up the nearest
    // bend globally would attract a support row to the opposite eyelid.
    let mut anchors = BTreeMap::new();
    if !ctx.bends.is_empty() {
        let mut lengths = vec![0.; x.len()];
        for &face in &local {
            for j in 0..4 {
                lengths[face[j]] += x[face[j]].distance(x[face[(j + 1) % 4]]);
            }
        }
        for &i in &ids {
            let h = lengths[i] / degree[i] as f64;
            let hit = ctx.bvh.nearest(x[i], &mut ctx.work, ctx.cancel)?;
            let f = ctx.source.triangles[hit.face];
            let mut best = 0.5 * h;
            for j in 0..3 {
                let e = crate::topology::edge(f[j], f[(j + 1) % 3]);
                if !ctx.bends.contains(&e) {
                    continue;
                }
                let [a, b] = e.map(|v| ctx.source.positions[v]);
                let u = b - a;
                let q = a + u * ((x[i] - a).dot(u) / u.length_squared()).clamp(0., 1.);
                let d = x[i].distance(q);
                if d < best {
                    best = d;
                    anchors.insert(i, (q, 1. - 2. * d / h));
                }
            }
        }
    }
    let mut delta = vec![V::ZERO; x.len()];
    // Eight bounded smoothing steps followed by a single area-gradient correction.
    for pass in 0..=8 {
        check(ctx.cancel)?;
        delta.fill(V::ZERO);
        for &f in &local {
            let p = f.map(|i| x[i]);
            let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or_zero();
            for j in 0..4 {
                if pass != 8 {
                    delta[f[j]] += p[(j + 1) % 4];
                    continue;
                }
                let a = (j + 3) % 4;
                let c = (j + 1) % 4;
                let u = p[c] - p[j];
                let v = p[a] - p[j];
                let gap = 0.2 * (u.length_squared() + v.length_squared()) - u.cross(v).dot(n);
                if gap > 0. {
                    let gradients = [n.cross(u), n.cross(v - u), n.cross(-v)];
                    let weight = gap
                        / gradients
                            .iter()
                            .map(|g| g.length_squared())
                            .sum::<f64>()
                            .max(1e-14);
                    for (k, g) in [a, j, c].into_iter().zip(gradients) {
                        delta[f[k]] += g * weight;
                    }
                }
            }
        }
        for &i in &ids {
            let p = if pass == 8 {
                x[i] + delta[i]
            } else {
                let smooth = x[i] * 0.35 + delta[i] * (0.55 / degree[i] as f64) + init[i] * 0.1;
                anchors
                    .get(&i)
                    .map_or(smooth, |&(q, w)| smooth.lerp(q, 0.25 * w))
            };
            x[i] = ctx.project(p)?;
            if let Some(&j) = pairs.get(&i) {
                if i == j {
                    x[i].x = 0.;
                } else {
                    ensure(x[i].x > 0., "Loop crossed mirror")?;
                    x[j] = reflect(x[i]);
                }
            }
        }
    }
    Ok(anchors)
}

/// Fair the short rows between independently fitted strips. At a regular
/// vertex opposite edges define two rows. Include the adjacent fixed
/// vertices in the bending energy so a kink cannot simply move outwards.
pub(super) fn fair_gap(ctx: &mut Context, layout: &mut Layout, gap: &[usize]) -> Result<bool> {
    let x = &mut layout.positions;
    let mut active = vec![false; x.len()];
    for &i in gap {
        active[i] = true;
    }
    let local: Vec<_> = layout
        .quads
        .iter()
        .copied()
        .filter(|f| f.iter().any(|&i| active[i]))
        .collect();
    let normal = |p: [V; 4]| (p[2] - p[0]).cross(p[3] - p[1]).normalize_or_zero();
    let mut fan = BTreeMap::<usize, Vec<(usize, usize)>>::new();
    let mut normals = vec![V::ZERO; x.len()];
    let mut nearby = active.clone();
    for f in &local {
        for &i in f {
            nearby[i] = true;
        }
    }
    for &f in &layout.quads {
        if !f.iter().any(|&i| nearby[i]) {
            continue;
        }
        let n = normal(f.map(|i| x[i]));
        for j in 0..4 {
            if nearby[f[j]] {
                fan.entry(f[j])
                    .or_default()
                    .push((f[(j + 1) % 4], f[(j + 3) % 4]));
                normals[f[j]] += n;
            }
        }
    }
    let mut rows = Vec::new();
    for (&i, around) in &fan {
        normals[i] = normals[i].normalize_or_zero();
        if around.len() == 4 {
            for &(a, b) in around {
                if let Some(&(_, c)) = around.iter().find(|&&(u, _)| u == b)
                    && a < c
                    && (active[a] || active[i] || active[c])
                {
                    rows.push([a, i, c]);
                }
            }
        }
    }
    if rows.is_empty() {
        return Ok(false);
    }
    let score = |x: &[V]| {
        let worst = local
            .iter()
            .map(|f| quality(f.map(|i| x[i])))
            .fold(1f64, f64::min);
        let (bend, peak) = rows
            .iter()
            .map(|&[a, i, b]| {
                ((x[a] - x[i]).normalize_or_zero() + (x[b] - x[i]).normalize_or_zero())
                    .length_squared()
            })
            .fold((0., 0f64), |(sum, peak), turn| (sum + turn, peak.max(turn)));
        (worst, bend, peak)
    };
    let mut lengths: Vec<_> = local
        .iter()
        .flat_map(|f| (0..4).map(|i| x[f[i]].distance(x[f[(i + 1) % 4]])))
        .collect();
    let spacing = median(&mut lengths);
    let original = x.clone();
    let tangent = |i: usize, v: V| v - normals[i] * v.dot(normals[i]);
    let mut delta = vec![V::ZERO; x.len()];
    for _ in 0..4 {
        check(ctx.cancel)?;
        // Edge-length energy keeps poles balanced where no opposite row exists.
        for (&i, around) in &fan {
            delta[i] = around
                .iter()
                .map(|&(a, _)| {
                    let e = x[a] - x[i];
                    e - e.normalize_or_zero() * spacing
                })
                .sum();
        }
        // Scale each cosine gradient by the product of its edge lengths.
        // This avoids large steps on short edges without dividing by an angle.
        for &[a, i, b] in &rows {
            let u = x[a] - x[i];
            let v = x[b] - x[i];
            let du = u.normalize_or_zero();
            let dv = v.normalize_or_zero();
            let g = v - du * du.dot(v);
            let h = u - dv * dv.dot(u);
            delta[i] += g + h;
            delta[a] -= g;
            delta[b] -= h;
        }
        // Resist shearing the quads as the rows straighten. Weight the
        // mean-ratio gradient by the corner's deviation from a square.
        for &f in &local {
            let p = f.map(|i| x[i]);
            let n = normal(p);
            for j in 0..4 {
                let a = (j + 1) % 4;
                let b = (j + 3) % 4;
                let u = p[a] - p[j];
                let v = p[b] - p[j];
                let q =
                    2. * u.cross(v).dot(n) / (u.length_squared() + v.length_squared()).max(1e-12);
                let g = (v.cross(n) - q * u) * (1. - q);
                let h = (n.cross(u) - q * v) * (1. - q);
                delta[f[a]] += g;
                delta[f[b]] += h;
                delta[f[j]] -= g + h;
            }
        }
        for &i in gap {
            x[i] = ctx
                .project(x[i] + tangent(i, delta[i]) / 32.)?
                .as_vec3()
                .as_dvec3();
        }
    }
    let before = score(&original);
    let after = score(x);
    Ok(after.0 > before.0
        && after.1 < before.1
        && after.2 <= before.2
        && local.iter().all(|f| {
            let p = f.map(|i| original[i]);
            let r = f.map(|i| x[i]);
            normal(p).dot(normal(r)) > 0.
                && (0..4).all(|i| p[i].distance(r[i]) < 0.5 * p[i].distance(p[(i + 1) % 4]))
        }))
}
