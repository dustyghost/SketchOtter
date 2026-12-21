//! Reconnect diagonals and split long edges in the brush footprint.
use super::*;

// Face index followed by its directed edge and opposite vertex.
type OrientedFaceEdge = (usize, usize, usize, usize);

impl Mesh {
    // Reconnect diagonals instead of repeatedly subdividing skinny triangles.
    // No vertex positions or mask values change, and distant faces stay intact.
    pub(super) fn improve_edges(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        limit: usize,
        unmasked_only: bool,
        optimize_valence: bool,
    ) -> usize {
        self.improve_edges_impl::<true>(
            brush,
            dabs,
            stencils,
            limit,
            unmasked_only,
            optimize_valence,
        )
    }
    pub(super) fn improve_edges_impl<const FLAT: bool>(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        limit: usize,
        unmasked_only: bool,
        optimize_valence: bool,
    ) -> usize {
        let nearby_faces = self.patch_candidates(brush, dabs);
        if nearby_faces.is_empty() {
            return 0;
        }
        let protected = self.adaptive_protected_vertices(unmasked_only);
        let mut edges: Vec<((usize, usize), OrientedFaceEdge)> = Vec::new();
        let mut local_vertices = vec![false; self.vertices.len()];
        let valences = optimize_valence.then(|| {
            let mut valences = vec![0; self.vertices.len()];
            for &vertex in self.triangles.iter().flatten() {
                valences[vertex] += 1;
            }
            valences
        });
        for i in nearby_faces {
            let [a, b, c] = self.triangles[i];
            if !self.in_patch(i, [a, b, c], brush, dabs, stencils) {
                continue;
            }
            for (a, b, c) in [(a, b, c), (b, c, a), (c, a, b)] {
                local_vertices[a] = true;
                edges.push((edge(a, b), (i, a, b, c)));
            }
        }
        // Stable sorting retains the original face order within each edge,
        // matching the former ordered map without per-edge vector allocations.
        if FLAT {
            edges.sort_by_key(|(key, _)| *key);
        } else {
            let mut reference: BTreeMap<_, Vec<_>> = BTreeMap::new();
            for (key, record) in edges {
                reference.entry(key).or_default().push(record);
            }
            edges = reference
                .into_iter()
                .flat_map(|(key, records)| records.into_iter().map(move |record| (key, record)))
                .collect();
        }
        // Every queried replacement diagonal has two local endpoints. Scan all
        // faces so an edge outside the patch still prevents a duplicate, but do
        // not populate the hash table with unrelated distant edges.
        let existing = self.existing_patch_edges(&local_vertices);
        let quality = |t: [usize; 3]| {
            let [a, b, c] = t.map(|i| self.vertices[i]);
            let sum = (b - a).dot(b - a) + (c - b).dot(c - b) + (a - c).dot(a - c);
            2. * 3f32.sqrt() * (b - a).cross(c - a).len() / sum.max(1e-20)
        };
        let normal = |t: [usize; 3]| {
            let [a, b, c] = t.map(|i| self.vertices[i]);
            (b - a).cross(c - a).norm()
        };
        let mut used = HashSet::new();
        let mut replacements = Vec::new();
        for pair in edges.chunk_by(|a, b| a.0 == b.0) {
            let [(_, (i, a, b, c)), (_, (j, x, y, d))] = pair else {
                continue;
            };
            if !self.polygroups.is_empty() && self.polygroups[*i] != self.polygroups[*j] {
                continue;
            }
            if replacements.len() >= limit {
                break;
            }
            if a != y
                || b != x
                || c == d
                || [*a, *b, *c, *d].iter().any(|&v| protected[v])
                || used.contains(i)
                || used.contains(j)
                || existing.contains(&edge(*c, *d))
                || [*a, *b, *c, *d]
                    .iter()
                    .any(|&v| self.mask[v] > 0.95 || (self.mask[v] - self.mask[*a]).abs() > 0.05)
            {
                continue;
            }
            if !(Region { dabs, stencils })
                .permits_reconnection(brush, &[*a, *b, *c, *d].map(|v| self.vertices[v]))
            {
                continue;
            }
            let old = [self.triangles[*i], self.triangles[*j]];
            let new = [[*c, *d, *b], [*d, *c, *a]];
            let n = normal(old[0]);
            let old_quality = quality(old[0]).min(quality(old[1]));
            let new_quality = quality(new[0]).min(quality(new[1]));
            let shape_improves = new_quality > old_quality + 0.03;
            let quad = [*a, *b, *c, *d];
            let valence_improves = optimize_valence
                && valences
                    .as_ref()
                    .is_some_and(|valences| valence_flip_improves(valences, quad));
            let objective_improves = if optimize_valence {
                valence_improves
            } else {
                shape_improves
            };
            if n.dot(normal(old[1])) < 0.85
                || new.iter().any(|&t| normal(t).dot(n) < 0.85)
                || (optimize_valence && (new_quality < old_quality * 0.8 || new_quality < 0.02))
                || !objective_improves
            {
                continue;
            }
            // Block the whole quadrilateral so simultaneous flips cannot
            // introduce a duplicate diagonal or conflicting connectivity.
            if [*a, *b, *c, *d]
                .iter()
                .any(|v| used.contains(&(self.triangles.len() + v)))
            {
                continue;
            }
            used.extend([*i, *j]);
            used.extend([*a, *b, *c, *d].map(|v| self.triangles.len() + v));
            replacements.push((*i, *j, new));
        }
        let count = replacements.len();
        for (i, j, [a, b]) in replacements {
            self.triangles[i] = a;
            self.triangles[j] = b;
        }
        if count > 0 {
            self.retain_adaptive_quads();
        }
        count
    }
    pub(super) fn existing_patch_edges(&self, local_vertices: &[bool]) -> HashSet<(usize, usize)> {
        let mut existing = HashSet::new();
        for &[a, b, c] in &self.triangles {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                if local_vertices[a] && local_vertices[b] {
                    existing.insert(edge(a, b));
                }
            }
        }
        existing
    }
    pub(super) fn split_local(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        target: f32,
        limit: usize,
        unmasked_only: bool,
    ) -> usize {
        self.split_local_impl::<true>(
            brush,
            dabs,
            stencils,
            target,
            limit,
            SplitOptions {
                relief: false,
                unmasked_only,
            },
        )
    }
    pub(super) fn split_local_impl<const LOCAL_MIDPOINTS: bool>(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        target: f32,
        limit: usize,
        options: SplitOptions,
    ) -> usize {
        if limit == 0 {
            return 0;
        }
        let relief = options.relief
            && brush.kind == Kind::Standard
            && (matches!(brush.alpha, Alpha::Image { .. }) || !stencils.is_empty());
        let mut sampling =
            relief.then(|| relief::Sampling::new(brush, Region { dabs, stencils }, target));
        let mut candidates = BTreeMap::new();
        let nearby_faces = self.patch_candidates(brush, dabs);
        for fi in nearby_faces {
            let t = self.triangles[fi];
            if !self.in_patch(fi, t, brush, dabs, stencils) {
                continue;
            }
            let [a, b, c] = t;
            for (x, y) in [(a, b), (b, c), (c, a)] {
                let length =
                    (self.vertices[x] - self.vertices[y]).dot(self.vertices[x] - self.vertices[y]);
                // Spend extra resolution where a placed alpha changes sharply.
                // The midpoint also catches a narrow feature between two endpoints.
                let stamp = matches!(
                    brush.effective_stroke_mode(),
                    crate::sculpt::StrokeMode::DragRect | crate::sculpt::StrokeMode::DragDot
                );
                let boundary = (stamp || !stencils.is_empty())
                    && dabs.iter().enumerate().any(|(index, dab)| {
                        let weights = [
                            self.vertices[x],
                            self.vertices[y],
                            (self.vertices[x] + self.vertices[y]) * 0.5,
                        ]
                        .map(|p| {
                            let d = p - dab.center;
                            brush.weight(d.dot(dab.right) / dab.radius, d.dot(dab.up) / dab.radius)
                                * stencils.get(index).map_or(1., |s| s.weight(p))
                        });
                        let low = weights.into_iter().fold(f32::INFINITY, f32::min);
                        let high = weights.into_iter().fold(0_f32, f32::max);
                        high - low > 0.15
                    });
                let mut edge_target = if boundary { target * 0.5 } else { target };
                if brush.kind == Kind::Detail {
                    for dab in dabs {
                        let a = self.vertices[x] - dab.center;
                        let edge = self.vertices[y] - self.vertices[x];
                        let t = (-a.dot(edge) / edge.dot(edge).max(1e-20)).clamp(0., 1.);
                        // Resolve the narrow incision and shoulders before they
                        // move. Prioritize these edges over the broad outer falloff.
                        if (a + edge * t).len()
                            < dab.radius * crate::sculpt::detail::FEATURE_RADIUS_FRACTION
                        {
                            edge_target = edge_target
                                .min(dab.radius * crate::sculpt::detail::CORE_EDGE_FRACTION);
                        }
                    }
                }
                let ratio = length / (edge_target * edge_target);
                if ratio > 1. {
                    candidates
                        .entry(edge(x, y))
                        .and_modify(|old: &mut f32| *old = old.max(ratio))
                        .or_insert(ratio);
                }
            }
            if let Some((key, ratio)) = sampling
                .as_mut()
                .and_then(|sampling| sampling.candidate(self, t))
            {
                candidates
                    .entry(key)
                    .and_modify(|old| *old = old.max(ratio))
                    .or_insert(ratio);
            }
        }
        if options.unmasked_only || self.has_hidden_faces() {
            let protected = self.adaptive_protected_vertices(options.unmasked_only);
            candidates.retain(|&(a, b), _| !protected[a] && !protected[b]);
        }
        let mut candidates: Vec<_> = candidates.into_iter().collect();
        // Each manifold edge adds one vertex and two faces. Leave headroom for
        // malformed/nonmanifold inputs as well; adaptive mode validates closure.
        let capacity = limit
            .min(max_vertices().saturating_sub(self.vertices.len()))
            .min(max_triangles().saturating_sub(self.triangles.len()) / 2);
        retain_split_candidates(&mut candidates, capacity);
        if candidates.is_empty() {
            return 0;
        }
        candidates.sort_by_key(|(edge, _)| *edge);
        let mut mids = HashMap::new();
        let mut split_vertices = vec![false; self.vertices.len()];
        for &((a, b), _) in &candidates {
            split_vertices[a] = true;
            split_vertices[b] = true;
            let index = self.vertices.len();
            self.vertices
                .push((self.vertices[a] + self.vertices[b]) * 0.5);
            self.mask.push((self.mask[a] + self.mask[b]) * 0.5);
            if !self.materials.is_empty() {
                self.materials.push(crate::sculpt::Material::blend([
                    (self.material(a), 0.5),
                    (self.material(b), 0.5),
                ]));
            }
            for g in &mut self.vertex_groups {
                g.weights.push((g.weights[a] + g.weights[b]) * 0.5);
            }
            mids.insert((a, b), index);
        }
        let mut faces = Vec::with_capacity(self.triangles.len() + candidates.len() * 2);
        let mut new_groups = Vec::new();
        let mut new_hidden = Vec::new();
        for (fi, &[a, b, c]) in self.triangles.iter().enumerate() {
            let start = faces.len();
            let m = [(a, b), (b, c), (c, a)].map(|(a, b)| {
                if !LOCAL_MIDPOINTS || (split_vertices[a] && split_vertices[b]) {
                    mids.get(&edge(a, b)).copied()
                } else {
                    None
                }
            });
            match m.iter().flatten().count() {
                0 => faces.push([a, b, c]),
                1 => {
                    for i in 0..3 {
                        if let Some(mid) = m[i] {
                            let v = [a, b, c];
                            let (x, y, z) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
                            faces.extend([[x, mid, z], [mid, y, z]]);
                        }
                    }
                }
                2 => {
                    let i = (0..3)
                        .find(|&i| m[i].is_some() && m[(i + 1) % 3].is_some())
                        .unwrap();
                    let v = [a, b, c];
                    let (x, y, z) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
                    let p = m[i].unwrap();
                    let q = m[(i + 1) % 3].unwrap();
                    faces.push([y, q, p]);
                    if (self.vertices[x] - self.vertices[q]).len()
                        < (self.vertices[p] - self.vertices[z]).len()
                    {
                        faces.extend([[x, p, q], [x, q, z]]);
                    } else {
                        faces.extend([[x, p, z], [p, q, z]]);
                    }
                }
                _ => {
                    let [p, q, r] = m.map(Option::unwrap);
                    faces.extend([[a, p, r], [p, b, q], [r, q, c], [p, q, r]]);
                }
            }
            if !self.hidden_faces.is_empty() {
                new_hidden.resize(faces.len(), self.hidden_faces[fi]);
            }
            if !self.polygroups.is_empty() {
                new_groups.resize(faces.len(), self.polygroups[fi]);
                debug_assert!(faces.len() > start);
            }
        }
        self.polygroups = new_groups;
        self.hidden_faces = new_hidden;
        self.triangles = faces;
        self.retain_adaptive_quads();
        candidates.len()
    }
}

pub(super) fn retain_split_candidates(
    candidates: &mut Vec<((usize, usize), f32)>,
    capacity: usize,
) {
    if capacity < candidates.len() {
        // Edge keys break every ratio tie, giving precisely the same retained
        // edges as a full sort, without sorting discarded candidates.
        candidates.select_nth_unstable_by(capacity, |(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
        candidates.truncate(capacity);
    }
}

pub(super) fn valence_flip_improves(valences: &[usize], [a, b, c, d]: [usize; 4]) -> bool {
    let error = |valence: usize| (valence as isize - 6).pow(2) as usize;
    let before = error(valences[a]) + error(valences[b]) + error(valences[c]) + error(valences[d]);
    let after = error(valences[a].saturating_sub(1))
        + error(valences[b].saturating_sub(1))
        + error(valences[c] + 1)
        + error(valences[d] + 1);
    after < before
}
