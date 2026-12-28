//! Face-graph distances and a minimum cut around the stroke.
use super::*;
use crate::integer::maxflow::Network;
use std::collections::BinaryHeap;

pub(super) struct Grid<'a> {
    pub fixed: BTreeSet<usize>,
    pub x: &'a [V],
    pub q: &'a [Quad],
    pub centers: Vec<V>,
    pub adj: Vec<Quad>,
}
pub(super) struct Band {
    pub mask: Vec<bool>,
    pub disk: bool,
    pub h: f64,
}
impl<'a> Grid<'a> {
    pub fn new(x: &'a [V], q: &'a [Quad], protected: &[[usize; 2]]) -> Result<Self> {
        let mut edges = BTreeMap::new();
        for (i, f) in q.iter().enumerate() {
            for j in 0..4 {
                if f[j] >= x.len() || edges.insert((f[j], f[(j + 1) % 4]), i).is_some() {
                    return Err("Invalid loop base".into());
                }
            }
        }
        let mut adj = vec![[0; 4]; q.len()];
        for (i, f) in q.iter().enumerate() {
            for j in 0..4 {
                adj[i][j] = *edges
                    .get(&(f[(j + 1) % 4], f[j]))
                    .ok_or("Loops need closed quads")?;
            }
        }
        Ok(Self {
            fixed: protected.iter().flatten().copied().collect(),
            x,
            q,
            centers: q
                .iter()
                .map(|f| f.iter().map(|&i| x[i]).sum::<V>() / 4.)
                .collect(),
            adj,
        })
    }
    pub fn normal(&self, i: usize) -> V {
        let [a, b, c, d] = self.q[i].map(|j| self.x[j]);
        (c - a).cross(d - b).normalize_or_zero()
    }
    fn distances(&self, initial: Vec<(usize, f64)>, allow: &[bool], h: f64) -> Vec<f64> {
        let mut dist = vec![f64::INFINITY; self.q.len()];
        let mut queue = BinaryHeap::new();
        for (i, d) in initial {
            if d < dist[i] {
                dist[i] = d;
                queue.push((!d.to_bits(), i));
            }
        }
        while let Some((key, i)) = queue.pop() {
            let d = f64::from_bits(!key);
            if d > dist[i] {
                continue;
            }
            for j in self.adj[i] {
                if allow[j] {
                    let next = d + self.centers[i].distance(self.centers[j]) / h;
                    if next <= 8. && next < dist[j] {
                        dist[j] = next;
                        queue.push((!next.to_bits(), j));
                    }
                }
            }
        }
        dist
    }
    pub fn components(&self, allowed: &[bool]) -> Vec<Vec<usize>> {
        let mut remaining = allowed.to_vec();
        let mut parts = vec![];
        for i in 0..remaining.len() {
            if !remaining[i] {
                continue;
            }
            let mut stack = vec![i];
            remaining[i] = false;
            let mut part = vec![];
            while let Some(j) = stack.pop() {
                part.push(j);
                for k in self.adj[j] {
                    if remaining[k] {
                        remaining[k] = false;
                        stack.push(k);
                    }
                }
            }
            parts.push(part);
        }
        parts.sort_by_key(Vec::len);
        parts
    }
    pub fn band(&self, path: &[V], mirror: bool, cancel: &dyn Fn() -> bool) -> Result<Band> {
        let n = self.q.len();
        let mut lengths = Vec::new();
        for &p in path {
            check(cancel)?;
            let f = self.q[nearest(&self.centers, p)];
            for j in 0..4 {
                lengths.push(self.x[f[j]].distance(self.x[f[(j + 1) % 4]]));
            }
        }
        let h = median(&mut lengths);
        let size = perimeter(path) / h;
        ensure(
            (6.0..=256.).contains(&size),
            "Loop outside local sampling range",
        )?;
        let samples = resample(path, (size * 5.).ceil() as usize, None);
        let mut seeds = Vec::new();
        let mut left = Vec::new();
        let center = mean(&samples);
        for (i, &p) in samples.iter().enumerate() {
            check(cancel)?;
            let id = nearest(&self.centers, p);
            seeds.push((id, self.centers[id].distance(p) / h));
            left.push(
                self.normal(id)
                    .cross(tangent(&samples, i))
                    .normalize_or_zero(),
            );
        }
        if left
            .iter()
            .zip(&samples)
            .map(|(d, p)| d.dot(center - *p))
            .sum::<f64>()
            < 0.
        {
            for d in &mut left {
                *d = -*d;
            }
        }
        let dist = self.distances(seeds, &vec![true; n], h);
        let clear: Vec<_> = dist.iter().map(|&d| d > 0.8).collect();
        let parts = self.components(&clear);
        let disk = parts.len() > 1;
        let mut rim = vec![];
        for i in 0..n {
            if clear[i] && self.adj[i].iter().any(|&j| !clear[j]) {
                let j = nearest(&samples, self.centers[i]);
                if (self.centers[i] - samples[j]).dot(left[j]) > 0. {
                    rim.push((i, 0.));
                }
            }
        }
        let depth = self.distances(rim, &clear, h);
        let width = if disk {
            1.75
        } else {
            (samples.len() as f64 / 5. / std::f64::consts::TAU * 1.15).clamp(1.6, 4.8)
        };
        let mut score: Vec<_> = (0..n)
            .map(|i| (1.75 - dist[i]).max(width - 1.3 - depth[i]).clamp(-4., 3.))
            .collect();
        if disk {
            let &i = parts[0]
                .iter()
                .min_by(|&&a, &&b| dist[b].total_cmp(&dist[a]).then(a.cmp(&b)))
                .unwrap();
            if dist[i] < 3.5 {
                let f = self.q[i];
                let anchor = f[nearest(&f.map(|j| self.x[j]), center)];
                for (j, f) in self.q.iter().enumerate() {
                    if f.contains(&anchor) {
                        score[j] = -10.;
                    }
                }
            }
        }
        let mut net = Network::new(n + 2);
        for (i, value) in score.iter_mut().enumerate() {
            if (mirror && self.centers[i].x <= 0.)
                || self.q[i].iter().any(|j| self.fixed.contains(j))
            {
                *value = -10.;
            }
            for j in self.adj[i] {
                if i < j {
                    net.add(i + 1, j + 1, 70, 70);
                }
            }
            let cap = (value.abs() * 100.) as i32;
            if cap > 0 {
                if *value > 0. {
                    net.add(0, i + 1, cap, 0);
                } else {
                    net.add(i + 1, n + 1, cap, 0);
                }
            }
        }
        net.solve(false, cancel)?;
        let mut mask = net.source_side()[1..=n].to_vec();
        self.straighten(&mut mask, &score, cancel)?;
        let mut touched = vec![false; self.x.len()];
        for (i, f) in self.q.iter().enumerate() {
            if mask[i] {
                for &v in f {
                    touched[v] = true
                }
            }
        }
        for (i, f) in self.q.iter().enumerate() {
            if score[i] > -4.
                && f.iter().any(|&v| touched[v])
                && quality(f.map(|j| self.x[j])) <= 0.
            {
                mask[i] = true;
            }
        }
        Ok(Band { mask, h, disk })
    }
    fn straighten(
        &self,
        mask: &mut [bool],
        score: &[f64],
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        let initial = mask.to_vec();
        let degree = counts(self.x.len(), self.q);
        let mut outside = counts(
            self.x.len(),
            &self
                .q
                .iter()
                .enumerate()
                .filter_map(|(i, &f)| (!mask[i]).then_some(f))
                .collect::<Vec<_>>(),
        );
        for add in [true, false] {
            let mut runs = BTreeMap::new();
            let mut starts = vec![];
            for (i, f) in self.q.iter().enumerate() {
                if mask[i] != add {
                    continue;
                }
                for j in 0..4 {
                    let next = self.adj[i][j];
                    if mask[next] != add {
                        if outside[f[j]] != 2 {
                            starts.push(f[j]);
                        }
                        runs.insert(f[j], (f[(j + 1) % 4], if add { next } else { i }));
                    }
                }
            }
            let snapshot = outside.clone();
            for start in starts {
                check(cancel)?;
                let mut a = start;
                let mut cells = BTreeSet::new();
                while let Some(&(b, id)) = runs.get(&a) {
                    cells.insert(id);
                    a = b;
                    if snapshot[a] != 2 || a == start {
                        break;
                    }
                    ensure(cells.len() <= 1024, "Oversized boundary run")?;
                    if cells.len() > 1 && runs.get(&a).is_some_and(|p| cells.contains(&p.1)) {
                        break;
                    }
                }
                if cells
                    .iter()
                    .any(|&i| mask[i] == add || initial[i] == add || score[i].abs() > 1.25)
                {
                    continue;
                }
                let delta = if add { -1 } else { 1 };
                let mut changes = BTreeMap::<usize, i32>::new();
                for &i in &cells {
                    for j in self.q[i] {
                        *changes.entry(j).or_default() += delta;
                    }
                }
                let mut gain = 0;
                for (&j, &d) in &changes {
                    let penalty = |k: i32| {
                        if k == 0 || k == degree[j] {
                            0
                        } else {
                            (k - 2).abs()
                        }
                    };
                    gain += penalty(outside[j]) - penalty(outside[j] + d);
                }
                if gain > 0
                    && gain as f64 > cells.iter().map(|&i| score[i] * delta as f64).sum::<f64>()
                {
                    for i in cells {
                        mask[i] = add;
                    }
                    for (j, d) in changes {
                        outside[j] += d;
                    }
                }
            }
        }
        Ok(())
    }
    pub fn boundaries(&self, mask: &[bool]) -> Result<[Vec<usize>; 2]> {
        let mut links = BTreeMap::new();
        for (i, f) in self.q.iter().enumerate() {
            if mask[i] {
                for j in 0..4 {
                    if !mask[self.adj[i][j]] {
                        ensure(links.insert(f[j], f[(j + 1) % 4]).is_none(), "Pinched band")?;
                    }
                }
            }
        }
        let mut cycles = vec![];
        while let Some(&start) = links.keys().next() {
            let mut a = start;
            let mut cycle = vec![];
            while let Some(b) = links.remove(&a) {
                cycle.push(a);
                a = b;
            }
            ensure(
                a == start && (3..=512).contains(&cycle.len()),
                "Invalid boundary",
            )?;
            cycles.push(cycle);
        }
        ensure(cycles.len() == 2, "Expected two loop boundaries")?;
        cycles.sort_by_key(Vec::len);
        let outer = cycles.pop().unwrap();
        let mut inner = cycles.pop().unwrap();
        inner.reverse();
        Ok([outer, inner])
    }
}
