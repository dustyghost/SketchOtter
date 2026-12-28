//! One-chart cubed sphere for closed, sphere-like components. The grid has
//! eight valence-three corners, no stitching cuts and an even median row.
use super::*;
use crate::{Diagnostics, Stage};
const UNSUITABLE: &str = "This surface cannot use a single spherical grid. Choose Advanced → Standard and set loops crossing the mirror plane to Direction.";

fn chart(
    source: &Surface,
    opt: &Options,
    plane: Option<(usize, f64)>,
    cancel: &dyn Fn() -> bool,
) -> Result<Surface> {
    let n = source.positions.len();
    ensure(source.triangles.len() + 4 == 2 * n, UNSUITABLE)?;
    let mut adj = vec![Vec::new(); n];
    let mut normals = vec![V::ZERO; n];
    for &[i, j, k] in &source.triangles {
        let [a, b, c] = [i, j, k].map(|id| source.positions[id]);
        let normal = (b - a).cross(c - a).normalize_or_zero();
        for (p, q) in [(i, j), (j, k), (k, i)] {
            adj[p].push(q);
            normals[p] += normal;
        }
    }
    let mut center = (source.positions.iter().copied().reduce(V::min).unwrap()
        + source.positions.iter().copied().reduce(V::max).unwrap())
        * 0.5;
    if let Some((axis, h)) = plane {
        center[axis] = h;
    }
    let mut p: Vec<_> = source.positions.iter().map(|v| *v - center).collect();
    // On coarse inputs one diffusion step spans several output cells.
    // Keep an existing valid radial chart instead of shrinking the poles.
    let coarse = n < opt.target_quads;
    // Diffuse the embedding only, keeping sculpt samples for the inverse map.
    for _ in 0..if coarse { 0 } else { 8 } {
        check(cancel)?;
        p = adj
            .iter()
            .enumerate()
            .map(|(i, row)| p[i].lerp(row.iter().map(|&j| p[j]).sum::<V>() / row.len() as f64, 0.5))
            .collect();
    }
    for v in &mut p {
        *v = v.normalize_or_zero();
    }
    let mut area = vec![0.; n];
    let mut goal = vec![0.; n];
    for &f in &source.triangles {
        let [a, b, c] = f.map(|i| p[i]);
        ensure(a.dot(b.cross(c)) > 1e-14, UNSUITABLE)?;
        let [a, b, c] = f.map(|i| source.positions[i]);
        let surface = (b - a).cross(c - a).length();
        for i in f {
            let bend = (1. - normals[i].length() / adj[i].len() as f64)
                .max(0.)
                .sqrt();
            goal[i] += surface
                * 4f64.powf(opt.detail.get(i).copied().unwrap_or(0.))
                * (1. + 4. * opt.adaptive * bend);
        }
    }
    // Equalize local area by diffusion. A vertex moves towards its lower
    // density neighbours, enlarging the chart under high-detail samples.
    let mut rho = vec![0.; n];
    for _ in 0..if coarse && opt.adaptive == 0. && opt.detail.iter().all(|&d| d == 0.) {
        0
    } else {
        16
    } {
        check(cancel)?;
        area.fill(0.);
        for &f in &source.triangles {
            let [a, b, c] = f.map(|i| p[i]);
            let size = (b - a).cross(c - a).length();
            for i in f {
                area[i] += size;
            }
        }
        for i in 0..n {
            rho[i] = (goal[i] / area[i]).ln();
        }
        let smooth: Vec<_> = adj
            .iter()
            .map(|row| row.iter().map(|&j| rho[j]).sum::<f64>() / row.len() as f64)
            .collect();
        p = adj
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let shift = row
                    .iter()
                    .map(|&j| (p[j] - p[i]) * (smooth[i] - smooth[j]).clamp(-0.5, 0.5))
                    .sum::<V>()
                    / row.len() as f64;
                (p[i].lerp(
                    row.iter().map(|&j| p[j]).sum::<V>() / row.len() as f64,
                    0.25,
                ) + shift * 0.45)
                    .normalize_or_zero()
            })
            .collect();
    }
    let mut solid = 0.;
    for &f in &source.triangles {
        let [a, b, c] = f.map(|i| p[i]);
        let d = a.dot(b.cross(c));
        ensure(d > 1e-14, UNSUITABLE)?;
        solid += 2. * d.atan2(1. + a.dot(b) + b.dot(c) + c.dot(a));
    }
    ensure((solid - 4. * std::f64::consts::PI).abs() < 1e-5, UNSUITABLE)?;
    Ok(Surface {
        positions: p,
        triangles: source.triangles.clone(),
    })
}

fn map(from: &Surface, to: &Surface, hit: crate::surface::Hit) -> V {
    let f = from.triangles[hit.face];
    let [a, b, c] = f.map(|i| from.positions[i]);
    let (u, v, d) = (b - a, c - a, hit.point - a);
    let n = u.cross(v);
    let w = n / n.length_squared();
    let [a, b, c] = f.map(|i| to.positions[i]);
    a + (b - a) * d.cross(v).dot(w) + (c - a) * u.cross(d).dot(w)
}
// A closest-point lookup on the faceted sphere can collapse several
// adjacent samples onto the same coarse edge. Find the triangle containing
// the radial line instead, starting from the spatial index's nearest face.
fn lift(
    sphere: &Surface,
    source: &Surface,
    adj: &BTreeMap<(usize, usize), usize>,
    mut face: usize,
    p: V,
    work: &mut usize,
) -> Result<V> {
    for _ in 0..sphere.triangles.len().min(128) {
        *work = work
            .checked_sub(1)
            .ok_or("Rounded layout exceeded the surface lookup budget")?;
        let f = sphere.triangles[face];
        let [a, b, c] = f.map(|i| sphere.positions[i]);
        let w = [p.dot(b.cross(c)), p.dot(c.cross(a)), p.dot(a.cross(b))];
        let k = if w[0] < w[1] { 0 } else { 1 };
        let k = if w[k] < w[2] { k } else { 2 };
        if w[k] >= -1e-15 {
            let [a, b, c] = f.map(|i| source.positions[i]);
            return Ok((a * w[0] + b * w[1] + c * w[2]) / w.iter().sum::<f64>());
        }
        face = *adj
            .get(&(f[(k + 2) % 3], f[(k + 1) % 3]))
            .ok_or(UNSUITABLE)?;
    }
    Err(UNSUITABLE.into())
}

type Plane = Option<(usize, f64)>;
fn reflect(mut p: V, axis: usize) -> V {
    p[axis] = -p[axis];
    p
}
struct GridMap {
    p: Vec<V>,
    q: Vec<Quad>,
    pair: Vec<usize>,
    fixed: BTreeMap<usize, V>,

    axis: Option<usize>,
}
impl GridMap {
    fn cube(side: i32, axis: Option<usize>) -> Self {
        let mut ids = BTreeMap::new();
        let mut q = vec![];
        for d in 0..3 {
            for sign in [-1, 1] {
                for i in 0..side {
                    for j in 0..side {
                        let mut f =
                            [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| {
                                let mut key = [sign * side, 2 * i - side, 2 * j - side];
                                key.rotate_right(d);
                                let id = ids.len();
                                *ids.entry(key).or_insert(id)
                            });
                        if sign < 0 {
                            f.swap(1, 3);
                        }
                        q.push(f);
                    }
                }
            }
        }
        let mut p = vec![V::ZERO; ids.len()];
        let mut pair = vec![0; ids.len()];
        for (&key, &i) in &ids {
            p[i] = V::from_array(
                key.map(|k| (std::f64::consts::FRAC_PI_4 * k as f64 / side as f64).tan()),
            )
            .normalize();
            let mut twin = key;
            if let Some(d) = axis {
                twin[d] *= -1;
            }
            pair[i] = ids[&twin];
        }
        Self {
            p,
            q,
            pair,
            fixed: BTreeMap::new(),

            axis,
        }
    }
    fn symmetric(&self, x: &mut [V], h: f64) {
        if let Some(d) = self.axis {
            for (i, &j) in self.pair.iter().enumerate() {
                if i == j {
                    x[i][d] = h;
                } else if self.p[i][d] > 0. {
                    x[j] = x[i];
                    x[j][d] = 2. * h - x[i][d];
                }
            }
        }
    }
}
// A loop crossing the plane must have one continuous positive arc. Mirror
// this arc, including its exact two endpoints, before picking the patch.
fn folded(g: &[V], d: usize, h: f64) -> Result<(Vec<V>, bool)> {
    let signed = |p: V| p[d] - h;
    if g.iter().all(|p| signed(*p) > 0.) {
        return Ok((g.to_vec(), false));
    }
    if g.iter().all(|p| signed(*p) < 0.) {
        return Ok((
            g.iter()
                .map(|&p| {
                    let mut v = reflect(p, d);
                    v[d] += 2. * h;
                    v
                })
                .collect(),
            false,
        ));
    }
    let mut half = vec![];
    let cut = |a: V, b: V| {
        let mut v = a.lerp(b, signed(a) / (signed(a) - signed(b)));
        v[d] = h;
        v
    };
    for i in 0..g.len() {
        let (a, b) = (g[i], g[(i + 1) % g.len()]);
        if signed(a) <= 0. && signed(b) > 0. {
            ensure(
                half.is_empty(),
                "Use a loop that crosses the mirror plane exactly twice.",
            )?;
            half.push(cut(a, b));
            for j in 1..=g.len() {
                let p = g[(i + j) % g.len()];
                if signed(p) <= 0. {
                    half.push(cut(g[(i + j - 1) % g.len()], p));
                    break;
                }
                half.push(p);
            }
        }
    }
    ensure(
        half.len() > 2 && g.iter().any(|p| signed(*p) < 0.),
        "Move the loop off the mirror plane or cross it twice.",
    )?;
    for j in (1..half.len() - 1).rev() {
        let mut p = half[j];
        p[d] = 2. * h - p[d];
        half.push(p);
    }
    Ok((half, true))
}
impl GridMap {
    fn insert(
        &mut self,
        mut guide: Vec<V>,
        mut curve: Vec<V>,
        cross: bool,
        work: &mut usize,
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        let pole = mean(&curve).normalize_or_zero();
        ensure(
            curve.iter().all(|p| p.dot(pole) > 0.),
            "This guide spans too much of the spherical grid.",
        )?;
        let u = pole.any_orthonormal_vector();
        let v = pole.cross(u);
        let uv = |p: V| glam::DVec2::new(p.dot(u), p.dot(v)) / p.dot(pole);
        let mut pts: Vec<_> = curve.iter().copied().map(uv).collect();
        if (0..pts.len())
            .map(|i| pts[i].perp_dot(pts[(i + 1) % pts.len()]))
            .sum::<f64>()
            < 0.
        {
            pts.reverse();
            guide.reverse();
            curve.reverse();
        }
        let limit = pts.iter().map(|p| p.length_squared()).fold(0., f64::max);
        let mut mask = BTreeSet::new();
        for (k, f) in self.q.iter().enumerate() {
            if k % 256 == 0 {
                check(cancel)?;
            }
            let mut c = mean(&f.map(|j| self.p[j]));
            if let Some(d) = self.axis {
                if !cross && c[d] < 0. {
                    continue;
                }
                if cross {
                    c[d] = c[d].abs();
                }
            }
            if c.dot(pole) <= 0. {
                continue;
            }
            let z = uv(c);
            if z.length_squared() > limit {
                continue;
            }
            *work = work
                .checked_sub(pts.len())
                .ok_or("Too many guide samples")?;
            let mut inside = false;
            for i in 0..pts.len() {
                let a = pts[i];
                let b = pts[(i + 1) % pts.len()];
                if (a.y > z.y) != (b.y > z.y) && z.x < (b.x - a.x) * (z.y - a.y) / (b.y - a.y) + a.x
                {
                    inside = !inside;
                }
            }
            if inside {
                mask.insert(k);
            }
        }
        let mut edges = BTreeSet::new();
        for &k in &mask {
            let f = self.q[k];
            for i in 0..4 {
                let (a, b) = (f[i], f[(i + 1) % 4]);
                if !edges.remove(&(b, a)) {
                    edges.insert((a, b));
                }
            }
        }
        let size = edges.len();
        ensure(size <= 2048, "Loop exceeds the supported perimeter.")?;
        *work = work
            .checked_sub(size * size)
            .ok_or("Too many loop samples")?;
        let next: BTreeMap<_, _> = edges.into_iter().collect();
        ensure(
            size >= 8 && size == next.len(),
            "Use more target quads or a wider closed loop.",
        )?;
        let mut start = *next.keys().next().unwrap();
        if cross {
            start = *next
                .keys()
                .find(|&&i| self.pair[i] == i)
                .ok_or("Loop needs room across the mirror plane")?;
        }
        let mut rim = vec![start];
        while rim.len() < size {
            let i = *next
                .get(rim.last().unwrap())
                .ok_or("Broken loop boundary")?;
            ensure(i != start, "Guide encloses separate regions")?;
            rim.push(i);
        }
        ensure(
            next.get(rim.last().unwrap()) == Some(&start),
            "Invalid guide rim",
        )?;
        ensure(
            !rim.iter().any(|i| self.fixed.contains_key(i)),
            "Guides intersect",
        )?;
        if let Some(d) = self.axis {
            if cross {
                ensure(
                    (0..size).all(|j| self.pair[rim[j]] == rim[(size - j) % size]),
                    "Loop needs a symmetric strip across the plane.",
                )?;
            } else {
                ensure(rim.iter().all(|&j| self.p[j][d] > 0.), "Guide crosses seam")?;
            }
        }
        // Match cyclic phase by circular mean of nearest rim correspondences.
        let mut phase = glam::DVec2::ZERO;
        let regular = resample(&curve, size, None);
        for (i, &j) in rim.iter().enumerate() {
            let a = std::f64::consts::TAU * (nearest(&regular, self.p[j]) as f64 - i as f64)
                / size as f64;
            phase += glam::DVec2::from_angle(a);
        }
        let offset = if cross {
            (0..curve.len())
                .filter(|&k| curve[k][self.axis.unwrap()] == 0.)
                .min_by(|&a, &b| {
                    curve[a]
                        .distance_squared(self.p[start])
                        .total_cmp(&curve[b].distance_squared(self.p[start]))
                })
                .ok_or("Missing guide crossing")?
        } else {
            ((phase.to_angle() / std::f64::consts::TAU).rem_euclid(1.) * curve.len() as f64).round()
                as usize
                % curve.len()
        };
        curve.rotate_left(offset);
        guide.rotate_left(offset);
        let lengths: Vec<_> = (0..guide.len())
            .map(|i| curve[i].distance(curve[(i + 1) % curve.len()]))
            .collect();
        let mut at = 0.;
        let mut k = 0;
        let total = lengths.iter().sum::<f64>();
        let mut samples = vec![];
        for i in 0..size {
            let s = total * i as f64 / size as f64;
            while k + 1 < curve.len() && at + lengths[k] <= s {
                at += lengths[k];
                k += 1;
            }
            let r = ((s - at) / lengths[k].max(1e-14)).clamp(0., 1.);
            let b = (k + 1) % curve.len();
            samples.push((
                curve[k].lerp(curve[b], r).normalize(),
                guide[k].lerp(guide[b], r),
            ));
        }
        ensure(
            total.is_finite() && total > 1e-8,
            "Closed guide needs distinct samples",
        )?;
        let mut inner = BTreeMap::new();
        let mut band = vec![];
        for (i, &a) in rim.iter().enumerate() {
            let (mut p, sample) = samples[i];
            if cross && (i == 0 || 2 * i == size) {
                p[self.axis.unwrap()] = 0.;
            }
            let m = self.p.len();
            self.p.push(p);
            self.p.push(self.p[a]);
            self.fixed.insert(m, sample);
            self.pair.extend([m, m + 1]);
            inner.insert(a, m + 1);
            band.push(m);
        }
        for i in 0..size {
            let j = (i + 1) % size;
            let (a, b) = (rim[i], rim[j]);
            let (m, n) = (band[i], band[j]);
            self.q.extend([[a, b, n, m], [m, n, n + 1, m + 1]]);
        }
        if let Some(d) = self.axis {
            if cross {
                for i in 0..size {
                    let a = band[i];
                    let b = band[(size - i) % size];
                    self.pair[a] = b;
                    self.pair[a + 1] = b + 1;
                }
            } else {
                let mut mirrored = BTreeMap::new();
                for (&a, &m) in rim.iter().zip(&band) {
                    for j in [m, m + 1] {
                        let t = self.p.len();
                        self.p.push(reflect(self.p[j], d));
                        self.pair.push(j);
                        self.pair[j] = t;
                    }
                    mirrored.insert(self.pair[a], self.pair[m + 1]);
                }
                for k in self.q.len() - size * 2..self.q.len() {
                    self.q.push(self.q[k].map(|i| self.pair[i]));
                    self.q.last_mut().unwrap().swap(1, 3);
                }
                let faces: BTreeSet<_> = mask
                    .iter()
                    .map(|&k| {
                        let mut a = self.q[k].map(|i| self.pair[i]);
                        a.sort();
                        a
                    })
                    .collect();
                let end = self.q.len() - size * 4;
                for f in &mut self.q[..end] {
                    let mut key = *f;
                    key.sort();
                    if faces.contains(&key) {
                        for i in f {
                            if let Some(&j) = mirrored.get(i) {
                                *i = j;
                            }
                        }
                    }
                }
            }
        }
        for k in mask {
            for i in &mut self.q[k] {
                if let Some(&j) = inner.get(i) {
                    *i = j;
                }
            }
        }
        Ok(())
    }
    fn relax(&mut self, cancel: &dyn Fn() -> bool) -> Result<()> {
        let mut adj = vec![vec![]; self.p.len()];
        for f in &self.q {
            for j in 0..4 {
                adj[f[j]].push(f[(j + 1) % 4]);
            }
        }
        for pass in 0..16 {
            check(cancel)?;
            let mut next = self.p.clone();
            for (i, row) in adj.iter().enumerate() {
                if self.fixed.contains_key(&i) || self.fixed.contains_key(&self.pair[i]) {
                    continue;
                }
                next[i] = self.p[i]
                    .lerp(
                        row.iter().map(|&j| self.p[j]).sum::<V>() / row.len() as f64,
                        0.7,
                    )
                    .normalize_or_zero();
            }
            // Use signed tangent-plane area constraints as the ring settles.
            // Move only the free corners of a weak cell. This also protects
            // the neighbouring cells outside a narrow guide's support row.
            if pass >= 12 {
                for f in &self.q {
                    let normal = mean(&f.map(|i| next[i])).normalize_or_zero();
                    for k in 0..4 {
                        let [a, b, c] = [f[k], f[(k + 1) % 4], f[(k + 3) % 4]];
                        let (u, v) = (next[b] - next[a], next[c] - next[a]);
                        let gap = 0.12 * (u.length_squared() + v.length_squared())
                            - normal.dot(u.cross(v));
                        if gap <= 0. {
                            continue;
                        }
                        let gb = v.cross(normal);
                        let gc = normal.cross(u);
                        let mut grad = [-gb - gc, gb, gc];
                        for (&i, g) in [a, b, c].iter().zip(&mut grad) {
                            if self.fixed.contains_key(&i) || self.fixed.contains_key(&self.pair[i])
                            {
                                *g = V::ZERO;
                            }
                        }
                        let scale = gap
                            / grad
                                .iter()
                                .map(|v| v.length_squared())
                                .sum::<f64>()
                                .max(1e-20);
                        for (i, g) in [a, b, c].into_iter().zip(grad) {
                            if g != V::ZERO {
                                next[i] = (next[i] + g * scale).normalize_or_zero();
                            }
                        }
                    }
                }
            }
            self.symmetric(&mut next, 0.);
            self.p = next;
        }
        Ok(())
    }
}

impl GridMap {
    // Order mirrored faces around the same first vertex so the preferred
    // render diagonal mirrors too. Outward checks still have final authority.
    fn align(&mut self) -> Result<()> {
        if self.axis.is_none() {
            return Ok(());
        }
        let mut ids = BTreeMap::new();
        for (i, &f) in self.q.iter().enumerate() {
            let mut key = f;
            key.sort();
            ids.insert(key, i);
        }
        for i in 0..self.q.len() {
            let mut twin = self.q[i].map(|id| self.pair[id]);
            twin.swap(1, 3);
            let mut key = twin;
            key.sort();
            let j = *ids
                .get(&key)
                .ok_or("The loop interrupted mirror symmetry")?;
            if i < j {
                self.q[j] = twin;
            }
        }
        Ok(())
    }
    // Match each source crease sample to a compatible edge on its local
    // sheet, then fit the two endpoints in a single damped least-squares step.
    fn fit_bends(&self, ctx: &mut Context, x: &mut [V]) -> Result<()> {
        if ctx.bends.is_empty() {
            return Ok(());
        }
        let mesh = Surface {
            positions: x.to_vec(),
            triangles: self
                .q
                .iter()
                .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
                .collect(),
        };
        let index = Bvh::new(&mesh, ctx.cancel)?;
        let mut normals = BTreeMap::new();
        for &f in &ctx.source.triangles {
            let [a, b, c] = f.map(|i| ctx.source.positions[i]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            for k in 0..3 {
                let (u, v) = (f[k], f[(k + 1) % 3]);
                if ctx.bends.contains(&crate::topology::edge(u, v)) {
                    normals.insert((u, v), n);
                }
            }
        }
        let mut targets = BTreeMap::new();
        let mut pull = vec![V::ZERO; x.len()];
        let mut weight = vec![0.; x.len()];
        let mut around = vec![vec![]; x.len()];
        for (i, f) in self.q.iter().enumerate() {
            for &j in f {
                around[j].push(i);
            }
        }
        for &[i, j] in &ctx.bends {
            let [a, b] = [i, j].map(|k| ctx.source.positions[k]);
            let dir = (b - a).normalize_or_zero();
            for t in [0.25, 0.75] {
                let p = a.lerp(b, t);
                let hit = index.nearest(p, &mut ctx.work, ctx.cancel)?;
                let f = self.q[hit.face / 2];
                let mut best = None;
                let mut cost = f64::INFINITY;
                for k in 0..4 {
                    let (u, v) = (f[k], f[(k + 1) % 4]);
                    let e = x[v] - x[u];
                    let h = e.length();
                    let dot = e.normalize_or_zero().dot(dir).abs();
                    if dot < 0.7 {
                        continue;
                    }
                    let r = ((p - x[u]).dot(e) / e.length_squared()).clamp(0., 1.);
                    let delta = p - x[u].lerp(x[v], r);
                    let score = delta.length_squared() + 0.2 * h * h * (1. - dot);
                    if score < cost && delta.length() < 0.6 * h {
                        cost = score;
                        best = Some((u, v, r, delta, h));
                    }
                }
                if let Some((u, v, r, delta, h)) = best {
                    if let (Some(l), Some(r)) = (normals.get(&(i, j)), normals.get(&(j, i))) {
                        let sign = l.cross(*r).dot(dir).signum();
                        let entry = targets.entry(crate::topology::edge(u, v)).or_insert(sign);
                        if *entry != sign {
                            *entry = 0.;
                        }
                    }
                    for (k, w) in [(u, 1. - r), (v, r)] {
                        let alpha = w * a.distance(b) / h;
                        pull[k] += alpha * delta;
                        weight[k] += alpha;
                    }
                }
            }
        }
        for i in 0..x.len() {
            if weight[i] == 0.
                || self.fixed.contains_key(&i)
                || self.fixed.contains_key(&self.pair[i])
            {
                continue;
            }
            if let Some(d) = self.axis
                && (self.p[i][d] <= 0.
                    || around[i]
                        .iter()
                        .any(|&k| self.q[k].iter().any(|&j| self.p[j][d] == 0.)))
            {
                continue;
            }
            let old = x[i];
            let candidate = ctx.project(old + pull[i] / (weight[i] + 0.2))?;
            let good = around[i].iter().all(|&k| {
                let before = self.q[k].map(|j| x[j]);
                let after = self.q[k].map(|j| if j == i { candidate } else { x[j] });
                let normal = |p: [V; 4]| (p[2] - p[0]).cross(p[3] - p[1]);
                quality(after) > 0.25 && normal(before).dot(normal(after)) > 0.
            });
            if good {
                x[i] = candidate;
            }
        }
        self.angle_step(
            x,
            &targets,
            ctx.opt.sharp_angle_degrees.to_radians(),
            ctx.cancel,
        )
    }
    // A signed dihedral angle has normal derivatives of inverse altitude at
    // its two opposite vertices. Project the local deficit once, limiting
    // displacement relative to the edge length. Never turn a valley into a ridge.
    fn angle_step(
        &self,
        x: &mut [V],
        targets: &BTreeMap<[usize; 2], f64>,
        threshold: f64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        let mut wings = BTreeMap::new();
        let mut locked = BTreeSet::new();
        for &f in &self.q {
            if self.axis.is_some() && f.iter().any(|&i| self.pair[i] == i) {
                locked.extend(f);
            }
            let [a, b, c, d] = f;
            for t in [[a, b, c], [a, c, d]] {
                for k in 0..3 {
                    wings.insert((t[k], t[(k + 1) % 3]), t[(k + 2) % 3]);
                }
            }
        }
        let original = x.to_vec();
        for (&[a, b], &sign) in targets {
            check(cancel)?;
            let (Some(&c), Some(&d)) = (wings.get(&(a, b)), wings.get(&(b, a))) else {
                continue;
            };
            let ids = [a, b, c, d];
            if self
                .axis
                .is_some_and(|axis| ids.iter().any(|&i| self.p[i][axis] < 0.))
            {
                continue;
            }
            let e = x[b] - x[a];
            let h = e.length();
            let axis = e.normalize_or_zero();
            let n = axis.cross(x[c] - x[a]);
            let m = (x[d] - x[a]).cross(axis);
            if n.length().min(m.length()) < 0.2 * h || h == 0. {
                continue;
            }
            let angle = n.cross(m).dot(axis).atan2(n.dot(m));
            if angle * sign < 0.3 * threshold || angle.abs() >= threshold {
                continue;
            }
            let gc = -n / n.length_squared();
            let gd = -m / m.length_squared();
            let gb = -(gc * (x[c] - x[a]).dot(axis) + gd * (x[d] - x[a]).dot(axis)) / h;
            let mut grad = [-gb - gc - gd, gb, gc, gd];
            for (k, &i) in ids.iter().enumerate() {
                if self.fixed.contains_key(&i) || locked.contains(&i) {
                    grad[k] = V::ZERO;
                }
            }
            let denom = grad.iter().map(|g| g.length_squared()).sum::<f64>();
            if denom <= 0. {
                continue;
            }
            let step = (sign * (threshold + 0.02) - angle) / denom;
            for (i, g) in ids.into_iter().zip(grad) {
                if g != V::ZERO {
                    x[i] =
                        original[i] + (x[i] + step * g - original[i]).clamp_length_max(0.075 * h);
                }
            }
        }
        Ok(())
    }
}

const MIN_QUALITY: f64 = 0.05;
const NARROW: &str = "Some quads became too narrow. Try another target or choose Standard in Advanced and set loops crossing the mirror plane to Direction.";

impl GridMap {
    // Smooth the change in offset along the two rows bordering each fixed
    // loop. Work in model space, where chart distortion is already known.
    fn fair_rows(&self, ctx: &mut Context, x: &mut [V], h: f64) -> Result<()> {
        let fixed =
            |i: usize| self.fixed.contains_key(&i) || self.fixed.contains_key(&self.pair[i]);
        // Protect the endpoints and both wings of already fitted sharp
        // hinges. Moving a wing alone can flatten a crease across the row.
        let mut locked = vec![false; x.len()];
        if let Some(threshold) = ctx.opt.sharp_threshold() {
            let mut sides = BTreeMap::new();
            for &[a, b, c, d] in &self.q {
                check(ctx.cancel)?;
                for (u, v, w) in [(a, b, c), (b, c, a), (c, d, a), (d, a, c)] {
                    let n = (x[v] - x[u]).cross(x[w] - x[u]).normalize_or_zero();
                    if let Some((other, normal)) = sides.remove(&(v, u)) {
                        if n.dot(normal) <= threshold {
                            for i in [u, v, w, other] {
                                locked[i] = true;
                            }
                        }
                    } else {
                        sides.insert((u, v), (w, n));
                    }
                }
            }
        }
        let mut along = BTreeMap::<usize, Vec<(usize, usize, usize)>>::new();
        let mut adjacent = vec![Vec::new(); x.len()];
        for (k, &f) in self.q.iter().enumerate() {
            for j in 0..4 {
                let [a, b, c, d] = std::array::from_fn(|r| f[(j + r) % 4]);
                adjacent[a].push(k);
                if fixed(a) && fixed(b) && !fixed(c) && !fixed(d) {
                    along.entry(d).or_default().push((a, b, c));
                    along.entry(c).or_default().push((b, a, d));
                }
            }
        }
        let orig = x.to_vec();
        let normal = |p: [V; 4]| (p[2] - p[0]).cross(p[3] - p[1]);
        for (i, row) in along {
            check(ctx.cancel)?;
            let &[(a, b, c), (other, d, e)] = row.as_slice() else {
                continue;
            };
            if locked[i]
                || locked[self.pair[i]]
                || a != other
                || self.axis.is_some_and(|axis| self.p[i][axis] <= 0.)
            {
                continue;
            }
            let target = orig[a] + ((orig[c] - orig[b]) + (orig[e] - orig[d])) * 0.5;
            let cap = 0.2
                * orig[i]
                    .distance(orig[a])
                    .min(orig[i].distance(orig[c]))
                    .min(orig[i].distance(orig[e]));
            let hit = ctx.bvh.nearest(orig[i], &mut ctx.work, ctx.cancel)?;
            let tri = ctx.source.triangles[hit.face];
            if (0..3).any(|k| {
                ctx.bends
                    .contains(&crate::topology::edge(tri[k], tri[(k + 1) % 3]))
            }) {
                continue;
            }
            let delta = target - orig[i];
            let tangent = delta - hit.normal * delta.dot(hit.normal);
            let p = ctx.project(orig[i] + (tangent * 0.5).clamp_length_max(cap))?;
            if p.distance(orig[i]) > cap * 1.01 {
                continue;
            }
            let twin = self.pair[i];
            let mut q = p;
            if let Some(axis) = self.axis {
                q[axis] = 2. * h - p[axis];
            }
            let proposal = |v: usize| {
                if v == i {
                    p.as_vec3().as_dvec3()
                } else if v == twin {
                    q.as_vec3().as_dvec3()
                } else {
                    x[v]
                }
            };
            let safe = adjacent[i].iter().chain(&adjacent[twin]).all(|&k| {
                let f = self.q[k];
                let before = f.map(|v| x[v]);
                let after = f.map(proposal);
                quality(after) >= quality(before).min(0.4) && normal(before).dot(normal(after)) > 0.
            });
            if safe {
                x[i] = p.as_vec3().as_dvec3();
                x[twin] = q.as_vec3().as_dvec3();
            }
        }
        Ok(())
    }

    // Lifting a well-shaped chart cell onto a curved surface can flatten one
    // corner. Give only failing, still convex cells one signed-area correction.
    // Work from a snapshot so adjacent cells cannot compound the displacement.
    fn repair_lift(&self, ctx: &mut Context, x: &mut [V], h: f64) -> Result<()> {
        let mut moves = BTreeMap::new();
        let normal = |p: [V; 4]| (p[2] - p[0]).cross(p[3] - p[1]);
        for &f in &self.q {
            let p = f.map(|i| x[i]);
            let score = quality(p);
            if score > MIN_QUALITY {
                continue;
            }
            check(ctx.cancel)?;
            ensure(score > 0., NARROW)?;
            if self
                .axis
                .is_some_and(|d| f.iter().any(|&i| self.p[i][d] < 0.))
            {
                continue;
            }
            let n = normal(p).normalize_or_zero();
            for k in 0..4 {
                let [a, b, c] = [f[k], f[(k + 1) % 4], f[(k + 3) % 4]];
                let (u, v) = (x[b] - x[a], x[c] - x[a]);
                let area = n.dot(u.cross(v));
                let denom = u.length_squared() + v.length_squared();
                if 2. * area > MIN_QUALITY * denom {
                    continue;
                }
                // Same signed-area target as chart relaxation. Project the
                // smallest linear correction back to the original surface.
                let gb = v.cross(n);
                let gc = n.cross(u);
                let mut grad = [-gb - gc, gb, gc];
                for (&i, g) in [a, b, c].iter().zip(&mut grad) {
                    if self.fixed.contains_key(&i)
                        || self.fixed.contains_key(&self.pair[i])
                        || (self.axis.is_some() && i == self.pair[i])
                    {
                        *g = V::ZERO;
                    }
                }
                let norm = grad.iter().map(|g| g.length_squared()).sum::<f64>();
                ensure(norm > 0., NARROW)?;
                let step = (0.12 * denom - area) / norm;
                let limit = 0.15 * u.length().min(v.length());
                for (i, g) in [a, b, c].into_iter().zip(grad) {
                    if g == V::ZERO {
                        continue;
                    }
                    let (delta, cap) = moves.entry(i).or_insert((V::ZERO, limit));
                    *delta += step * g;
                    *cap = cap.min(limit);
                }
            }
        }
        if moves.is_empty() {
            return Ok(());
        }
        let mut candidate = x.to_vec();
        for (i, (delta, cap)) in moves {
            let point = ctx.project(x[i] + delta.clamp_length_max(cap))?;
            ensure(point.distance(x[i]) <= cap * 1.001, NARROW)?;
            candidate[i] = point.as_vec3().as_dvec3();
            // Reflect only edited points. Re-reflecting already rounded f32
            // coordinates could perturb unrelated vertices on offset planes.
            if let Some(d) = self.axis {
                let mut twin = point;
                twin[d] = 2. * h - point[d];
                candidate[self.pair[i]] = twin.as_vec3().as_dvec3();
            }
        }
        for &f in &self.q {
            let before = f.map(|i| x[i]);
            let after = f.map(|i| candidate[i]);
            if before != after {
                ensure(
                    normal(before).dot(normal(after)) > 0.
                        && quality(after) >= quality(before).min(0.25),
                    NARROW,
                )?;
            }
        }
        x.copy_from_slice(&candidate);
        Ok(())
    }
}

pub fn rounded_layout(
    source: &Surface,
    opt: &Options,
    plane: Plane,
    paths: Vec<Vec<V>>,
    cancel: &dyn Fn() -> bool,
    progress: &dyn Fn(Stage),
) -> Result<Layout> {
    crate::validate_request(source, opt, cancel)?;
    ensure(
        plane.is_none_or(|(d, h)| d < 3 && h.is_finite()),
        "Invalid mirror plane",
    )?;
    ensure(
        opt.guides.is_empty(),
        "Choose Standard in Advanced for direction guides.",
    )?;
    progress(Stage::Fitting);
    let sphere = chart(source, opt, plane, cancel)?;
    let sphere_index = Bvh::new(&sphere, cancel)?;
    let mut work = 100_000_000;
    let side = 2 * ((opt.target_quads as f64 / 24.).sqrt().floor() as i32);
    ensure(
        side >= 4,
        "Use at least 96 target quads for Rounded layout.",
    )?;
    let mut grid = GridMap::cube(side, plane.map(|p| p.0));
    ensure(
        grid.p.len() <= opt.max_vertices,
        "Rounded layout exceeds the vertex budget.",
    )?;
    ensure(
        paths.len() <= 32,
        "Use at most 32 required loops for Rounded layout.",
    )?;
    let index = Bvh::new(source, cancel)?;
    for g in paths {
        ensure(
            (4..=4096).contains(&g.len()) && g.iter().all(|p| p.is_finite()),
            "Invalid closed guide",
        )?;
        let (g, cross) = match plane {
            Some((d, h)) => folded(&g, d, h)?,
            None => (g, false),
        };
        let mut curve = vec![];
        for &p in &g {
            let mut u = map(source, &sphere, index.nearest(p, &mut work, cancel)?).normalize();
            if let Some((d, h)) = plane {
                if p[d] == h {
                    u[d] = 0.;
                }
                if cross && p[d] < h {
                    u = reflect(curve[g.len() - curve.len()], d);
                }
            }
            curve.push(u);
        }
        grid.insert(g, curve, cross, &mut work, cancel)?;
        ensure(
            grid.p.len() <= opt.max_vertices && grid.q.len() <= opt.target_quads * 3 / 2,
            "Loop budget exceeded",
        )?;
    }
    if !grid.fixed.is_empty() {
        grid.relax(cancel)?;
    }
    progress(Stage::Extraction);
    let mut x = Vec::new();
    let mut adjacent = BTreeMap::new();
    if source.positions.len() < opt.target_quads {
        for (i, f) in sphere.triangles.iter().enumerate() {
            for j in 0..3 {
                adjacent.insert((f[j], f[(j + 1) % 3]), i);
            }
        }
    }
    for &p in &grid.p {
        let hit = sphere_index.nearest(p, &mut work, cancel)?;
        x.push(if adjacent.is_empty() {
            map(&sphere, source, hit)
        } else {
            lift(&sphere, source, &adjacent, hit.face, p, &mut work)?
        });
    }
    for (&i, &v) in &grid.fixed {
        x[i] = v;
    }
    grid.align()?;
    let h = plane.map_or(0., |p| p.1);
    grid.symmetric(&mut x, h);
    let mut ctx = Context {
        source,
        bvh: index,
        opt,
        cancel,
        work,
        bends: BTreeSet::new(),
        painted: false,
    };
    if opt.preserve_sharp {
        ctx.bends = crate::miq::bend_edges(source, opt, cancel)?;
        grid.fit_bends(&mut ctx, &mut x)?;
        grid.symmetric(&mut x, h);
    }
    for p in &mut x {
        *p = p.as_vec3().as_dvec3();
    }
    let valid = |x: &[V]| {
        grid.q
            .iter()
            .all(|f| quality(f.map(|i| x[i])) > MIN_QUALITY)
    };
    if !valid(&x) {
        grid.repair_lift(&mut ctx, &mut x, h)?;
        ensure(valid(&x), NARROW)?;
    }
    if !grid.fixed.is_empty() {
        grid.fair_rows(&mut ctx, &mut x, h)?;
    }
    let mut out = Layout {
        positions: x,
        quads: grid.q,
        triangles: vec![],
        diagnostics: Diagnostics::default(),
    };
    progress(Stage::OriginalSurfaceValidation);
    validate_layout(source, opt, &mut out, cancel)?;
    if let Some((axis, h)) = plane {
        // Validation may select a different diagonal on a concave face.
        // A rounded preview must never silently lose mirror correspondence.
        let triangles: BTreeSet<_> = out
            .triangles
            .iter()
            .map(|&f| {
                let mut key = f;
                key.sort();
                key
            })
            .collect();
        for (i, &j) in grid.pair.iter().enumerate() {
            let p = out.positions[i];
            let q = out.positions[j];
            let tolerance = f64::from(f32::EPSILON) * (h.abs() + p[axis].abs() + q[axis].abs());
            ensure(
                (p[axis] + q[axis] - 2. * h).abs() <= tolerance
                    && (0..3).all(|d| d == axis || p[d] == q[d]),
                "The model could not fit a mirrored grid.",
            )?;
        }
        ensure(
            out.triangles.iter().all(|f| {
                let mut key = f.map(|i| grid.pair[i]);
                key.sort();
                triangles.contains(&key)
            }),
            "A mirrored quad could not share its render diagonal. Try a different target or choose Standard in Advanced and set loops crossing the mirror plane to Direction.",
        )?;
    }
    crossing::screen(&out, cancel)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball() -> Surface {
        let grid = GridMap::cube(2, None);
        Surface {
            positions: grid.p,
            triangles: grid
                .q
                .into_iter()
                .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
                .collect(),
        }
    }

    #[test]
    fn rounded_lift_repairs_only_free_corners_and_rejects_folds() {
        let source = Surface {
            positions: vec![V::ZERO, V::X, V::X + V::Y, V::Y],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        let mut ctx = Context {
            source: &source,
            bvh: Bvh::new(&source, &|| false).unwrap(),
            opt: &Options::default(),
            cancel: &|| false,
            work: 10000,
            bends: BTreeSet::new(),
            painted: false,
        };
        let mut grid = GridMap {
            p: source.positions.clone(),
            q: vec![[0, 1, 2, 3]],
            pair: vec![0, 1, 2, 3],
            fixed: BTreeMap::from([(1, V::X), (3, V::Y)]),
            axis: None,
        };
        let before = [V::ZERO, V::X, V::new(0.51, 0.51, 0.), V::Y];
        let mut x = before;
        assert!(quality(x) > 0. && quality(x) < MIN_QUALITY);
        grid.repair_lift(&mut ctx, &mut x, 0.).unwrap();
        assert!(quality(x) > MIN_QUALITY);
        assert_eq!([x[0], x[1], x[3]], [before[0], before[1], before[3]]);
        let mut folded = before;
        folded[2] = V::new(0.49, 0.49, 0.);
        assert!(grid.repair_lift(&mut ctx, &mut folded, 0.).is_err());
        grid.fixed.insert(2, before[2]);
        let mut locked = before;
        assert!(grid.repair_lift(&mut ctx, &mut locked, 0.).is_err());
        assert_eq!(locked, before);
    }

    #[test]
    fn rounded_auto_respects_budget_and_cancellation() {
        let src = ball();
        let mut opt = Options {
            target_quads: 96,
            max_vertices: 96,
            preserve_sharp: false,
            ..Default::default()
        };
        let run = |o: &Options| rounded_layout(&src, o, Some((0, 0.)), vec![], &|| false, &|_| {});
        assert!(run(&opt).err().unwrap().contains("vertex budget"));
        // Source-spacing validation also needs room for midpoint samples.
        opt.max_vertices = Options::default().max_vertices;
        let layout = run(&opt).unwrap();
        assert_eq!((layout.quads.len(), layout.positions.len()), (96, 98));
        assert!(rounded_layout(&src, &opt, None, vec![], &|| true, &|_| {}).is_err());
    }

    #[test]
    fn rounded_crossing_uses_positive_arc_on_offset_plane() {
        let mut g = vec![
            V::new(0., 2., 0.),
            V::new(0., 4., -1.),
            V::new(1., 4., 1.),
            V::new(1., 2., 0.),
        ];
        let (out, cross) = folded(&g, 1, 3.).unwrap();
        assert!(cross);
        assert_eq!(out.iter().filter(|x| x.y == 3.).count(), 2);
        for v in &out {
            assert!(out.contains(&V::new(v.x, 6. - v.y, v.z)));
        }
        g.swap(0, 1);
        assert!(folded(&g, 1, 3.).is_err());
    }
}
