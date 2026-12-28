//! Source sections and constrained alignment of free support rows.
use super::*;
use crate::topology::edge;
use glam::DMat3 as M;

impl Context<'_> {
    pub fn project(&mut self, p: V) -> Result<V> {
        Ok(self.bvh.nearest(p, &mut self.work, self.cancel)?.point)
    }
    pub fn sample(&mut self, g: &[V], n: usize) -> Result<Vec<V>> {
        if self.opt.detail.is_empty() || !self.painted {
            return Ok(resample(g, n, None));
        }
        // Integrate at sub-edge spacing without shortcutting a painted corner.
        let step = perimeter(g) / (n * 8) as f64;
        let mut p = Vec::with_capacity(n * 8 + g.len());
        for (i, &a) in g.iter().enumerate() {
            let b = g[(i + 1) % g.len()];
            let count = (a.distance(b) / step).ceil() as usize;
            for j in 0..count {
                p.push(a.lerp(b, j as f64 / count as f64));
            }
        }
        let rates = self.rates(&p)?;
        Ok(resample(&p, n, Some(&rates)))
    }
    pub fn rates(&mut self, p: &[V]) -> Result<Vec<f64>> {
        let mut result = Vec::with_capacity(p.len());
        for &u in p {
            if !self.painted {
                result.push(1.);
                continue;
            }
            let hit = self.bvh.nearest(u, &mut self.work, self.cancel)?;
            let mut sum = 0.;
            let mut weight = 0.;
            for j in self.source.triangles[hit.face] {
                let w = 1. / u.distance(self.source.positions[j]).max(1e-10);
                sum += self.opt.detail[j] * w;
                weight += w;
            }
            result.push((sum / weight * 0.5).exp2());
        }
        Ok(result)
    }
    pub fn section(&mut self, p: V, t: V, inward: V, reach: f64) -> Result<[V; 25]> {
        let mut next = BTreeMap::new();
        let mut start = None;
        let mut d = f64::INFINITY;
        let mut foot = None;
        let mut closest = f64::INFINITY;
        self.charge(self.source.triangles.len())?;
        for (i, face) in self.source.triangles.iter().enumerate() {
            if i % 2048 == 0 {
                check(self.cancel)?;
            }
            let x = face.map(|j| self.source.positions[j]);
            let s = x.map(|v| (v - p).dot(t));
            let mut crossings = [None, None];
            for j in 0..3 {
                let k = (j + 1) % 3;
                if (s[j] > 0.) != (s[k] > 0.) {
                    let point = x[j].lerp(x[k], s[j] / (s[j] - s[k]));
                    crossings[usize::from(s[k] > 0.)] = Some((edge(face[j], face[k]), point));
                }
            }
            if let [Some((a, v)), Some((b, w))] = crossings {
                // A section through one large flat panel may have no input
                // edge near the guide. Start on the segment in that case.
                let u = w - v;
                if u.length_squared() > 0. {
                    let q = v + u * ((p - v).dot(u) / u.length_squared()).clamp(0., 1.);
                    if q.distance_squared(p) < closest {
                        closest = q.distance_squared(p);
                        foot = Some((b, q));
                    }
                }
                if v.distance_squared(p) < d {
                    d = v.distance_squared(p);
                    start = Some(a);
                }
                next.insert(a, (b, v));
            }
        }
        let mut line = Vec::new();
        let first = start.ok_or("Guide misses source section")?;
        let first = if d > 0.25 * reach * reach
            && let Some((id, q)) = foot
        {
            line.push(q);
            id
        } else {
            first
        };
        let mut id = first;
        while let Some((j, v)) = next.remove(&id) {
            line.push(v);
            id = j;
        }
        ensure(id == first && line.len() >= 3, "Open profile")?;
        let n = line.len();
        if (line[1] - line[n - 1]).dot(inward) < 0. {
            line[1..].reverse();
        }
        let mut total = 0.;
        let mut i = 0;
        let mut result = [V::ZERO; 25];
        for (j, out) in result.iter_mut().enumerate() {
            let at = reach * j as f64 / 24.;
            loop {
                ensure(i + 1 < n, "Short profile")?;
                let len = line[i].distance(line[i + 1]);
                if len > 0. && total + len >= at {
                    *out = line[i].lerp(line[i + 1], (at - total) / len);
                    break;
                }
                total += len;
                i += 1;
            }
        }
        Ok(result)
    }
    fn fold(&mut self, p: V, h: f64) -> Result<Option<V>> {
        self.charge(self.source.triangles.len())?;
        let mut candidates = Vec::new();
        let mut links = BTreeMap::new();
        let mut first = 0;
        let mut best = f64::INFINITY;
        for (i, f) in self.source.triangles.iter().enumerate() {
            if i % 2048 == 0 {
                check(self.cancel)?;
            }
            let [a, b, c] = f.map(|j| self.source.positions[j]);
            let d = ((a + b + c) / 3.).distance_squared(p) / (h * h);
            if d >= 1. {
                continue;
            }
            if d < best {
                best = d;
                first = candidates.len();
            }
            let n = (b - a).cross(c - a);
            for j in 0..3 {
                links.insert((f[j], f[(j + 1) % 3]), candidates.len());
            }
            candidates.push((*f, n.normalize_or_zero(), n.length() * (1. - d)));
        }
        if candidates.len() < 4 {
            return Ok(None);
        }
        let mut stack = vec![first];
        let mut seen = BTreeSet::new();
        let mut tensor = M::ZERO;
        let mut sum = 0.;
        while let Some(i) = stack.pop() {
            if !seen.insert(i) {
                continue;
            }
            let (f, n, w) = candidates[i];
            tensor += outer(n) * w;
            sum += w;
            for j in 0..3 {
                if let Some(&other) = links.get(&(f[(j + 1) % 3], f[j])) {
                    stack.push(other);
                }
            }
        }
        if seen.len() < 4 || sum <= 0. {
            return Ok(None);
        }
        Ok(axis(tensor * (1. / sum)))
    }
    pub fn align(&mut self, row: &mut [V]) -> Result<()> {
        let n = row.len();
        let mut lengths = Vec::new();
        for i in 0..n {
            lengths.push(row[i].distance(row[(i + 1) % n]));
        }
        let h = median(&mut lengths);
        ensure(h > 0., "Collapsed support")?;
        let mut weights = vec![M::ZERO; n];
        let mut rhs = vec![V::ZERO; n];
        for i in 0..n {
            let j = (i + 1) % n;
            let e = row[j] - row[i];
            if let Some(d) = self.fold((row[i] + row[j]) * 0.5, h)? {
                let cos = e.normalize_or_zero().dot(d).abs();
                if cos >= 0.5 {
                    let w = (M::IDENTITY - outer(d)) * (cos * cos);
                    weights[i] = w;
                    rhs[i] += w * e;
                    rhs[j] -= w * e;
                }
            }
        }
        // Solve (I + D' W D) displacement = D' W residual by conjugate gradients.
        // W is a contraction, so the condition number is bounded by five.
        let mut delta = vec![V::ZERO; n];
        let mut dir = rhs.clone();
        let mut rr = dot(&rhs, &rhs);
        for _ in 0..16 {
            if rr <= 1e-16 * h * h {
                break;
            }
            let mut product = dir.clone();
            for i in 0..n {
                let j = (i + 1) % n;
                let x = weights[i] * (dir[i] - dir[j]);
                product[i] += x;
                product[j] -= x;
            }
            let alpha = rr / dot(&dir, &product);
            for i in 0..n {
                delta[i] += dir[i] * alpha;
                rhs[i] -= product[i] * alpha;
            }
            let next = dot(&rhs, &rhs);
            for i in 0..n {
                dir[i] = rhs[i] + dir[i] * (next / rr);
            }
            rr = next;
        }
        for (i, p) in row.iter_mut().enumerate() {
            *p = self.project(*p + delta[i].clamp_length_max(0.15 * h))?;
        }
        Ok(())
    }
}
fn dot(a: &[V], b: &[V]) -> f64 {
    a.iter().zip(b).map(|(u, v)| u.dot(*v)).sum()
}
fn outer(v: V) -> M {
    M::from_cols(v * v.x, v * v.y, v * v.z)
}
// Symmetric 3x3 normal tensor, trace one. Only use an isolated minimum.
fn axis(t: M) -> Option<V> {
    let a = t - M::IDENTITY * (1. / 3.);
    let p = (a.to_cols_array().iter().map(|x| x * x).sum::<f64>() / 6.).sqrt();
    if p < 1e-12 {
        return None;
    }
    let theta = ((a * (1. / p)).determinant() * 0.5).clamp(-1., 1.).acos() / 3.;
    let hi = 1. / 3. + 2. * p * theta.cos();
    let lo = 1. / 3. + 2. * p * (theta + std::f64::consts::TAU / 3.).cos();
    if 1. - hi - lo <= 0.025_f64.max(4. * lo) {
        return None;
    }
    let b = t - M::IDENTITY * lo;
    let [x, y, z] = [b.x_axis, b.y_axis, b.z_axis];
    [x.cross(y), y.cross(z), z.cross(x)]
        .into_iter()
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?
        .try_normalize()
}
