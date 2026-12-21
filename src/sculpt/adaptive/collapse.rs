//! Select disjoint edges, check their one-rings and compact merged vertices.
use super::*;

mod cycles;

/// Map original vertex indices to buckets for the candidate endpoints and their halo.
pub(super) struct CollapseAdjacency {
    slots: Vec<usize>,
    pub(super) neighbors: Vec<Vec<usize>>,
    incident: Vec<Vec<usize>>,
}

impl CollapseAdjacency {
    pub(super) fn neighbors(&self, vertex: usize) -> &[usize] {
        self.neighbors
            .get(self.slots[vertex])
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn incident(&self, vertex: usize) -> &[usize] {
        self.incident
            .get(self.slots[vertex])
            .map_or(&[], Vec::as_slice)
    }
}

impl Mesh {
    pub(super) fn collapse_local(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        options: CollapseOptions,
    ) -> usize {
        let CollapseOptions {
            threshold,
            limit,
            unmasked_only,
            preserve_surface,
        } = options;
        let mut candidates = BTreeMap::new();
        let mut blocks = CollapseFaceBlocks::default();
        let nearby_faces = self.patch_candidates_impl(brush, dabs, Some(&mut blocks));
        for fi in nearby_faces {
            let t @ [a, b, c] = self.triangles[fi];
            if self.in_patch(fi, t, brush, dabs, stencils) {
                for (a, b) in [(a, b), (b, c), (c, a)] {
                    let length = (self.vertices[a] - self.vertices[b]).len();
                    if length < threshold {
                        candidates.insert(edge(a, b), length);
                    }
                }
            }
        }
        if candidates.is_empty() {
            return 0;
        }
        let protected = self.adaptive_protected_vertices(unmasked_only);
        let mut relevant = vec![false; self.vertices.len()];
        for &(a, b) in candidates.keys() {
            relevant[a] = true;
            relevant[b] = true;
        }
        if preserve_surface {
            let endpoints = relevant.clone();
            let vertices: Vec<_> = endpoints
                .iter()
                .enumerate()
                .filter_map(|(i, &active)| active.then_some(i))
                .collect();
            blocks.for_each_face(self, &vertices, |_, face| {
                if face.iter().any(|&i| endpoints[i]) {
                    for i in face {
                        relevant[i] = true;
                    }
                }
            });
        }
        let adjacency = self.collapse_adjacency(&relevant, &blocks);
        let mut candidates: Vec<_> = candidates.into_iter().collect();
        candidates.sort_by(|(a, x), (b, y)| x.total_cmp(y).then(a.cmp(b)));
        let mut blocked = HashSet::new();
        let mut merged = HashMap::new();
        for ((a, b), _) in candidates {
            if merged.len() >= limit {
                break;
            }
            if brush.kind == Kind::Snake
                && dabs.iter().any(|dab| {
                    (self.vertices[a] - dab.center).len() < dab.radius * 0.35
                        || (self.vertices[b] - dab.center).len() < dab.radius * 0.35
                })
            {
                continue;
            }
            if protected[a]
                || protected[b]
                || blocked.contains(&a)
                || blocked.contains(&b)
                || self.mask[a] > 0.95
                || self.mask[b] > 0.95
                || (self.mask[a] - self.mask[b]).abs() > 0.05
            {
                continue;
            }
            if brush.kind == Kind::Smooth {
                // Smooth uses edge size to decide coarsening, not the amount
                // of positional motion. Require both endpoints to be inside
                // the brush's influenced area, then retain the surface-error
                // and fold guards below.
                let influenced = dabs.iter().any(|dab| {
                    let pressure = if brush.pressure {
                        dab.pressure.powf(brush.pressure_curve)
                    } else {
                        1.
                    };
                    [a, b].into_iter().all(|i| {
                        let offset = self.vertices[i] - dab.center;
                        offset.len() <= dab.radius
                            && brush.weight(
                                offset.dot(dab.right) / dab.radius,
                                offset.dot(dab.up) / dab.radius,
                            ) * pressure
                                * (1. - self.mask[i])
                                > 0.001
                    })
                });
                if !influenced || (self.vertices[a] - self.vertices[b]).len() >= threshold {
                    continue;
                }
            } else if brush.kind == Kind::Decimate {
                // Both endpoints must be inside the same brush copy. A tiny
                // falloff/pressure must not remove full-size edges at the rim.
                let influence = dabs
                    .iter()
                    .map(|dab| {
                        let pressure = if brush.pressure {
                            dab.pressure.powf(brush.pressure_curve)
                        } else {
                            1.
                        };
                        [a, b]
                            .map(|i| {
                                let offset = self.vertices[i] - dab.center;
                                if offset.len() > dab.radius {
                                    return 0.;
                                }
                                brush.weight(
                                    offset.dot(dab.right) / dab.radius,
                                    offset.dot(dab.up) / dab.radius,
                                ) * pressure
                                    * brush.strength
                                    * (1. - self.mask[i])
                            })
                            .into_iter()
                            .fold(f32::INFINITY, f32::min)
                    })
                    .fold(0f32, f32::max);
                if (self.vertices[a] - self.vertices[b]).len()
                    >= threshold * (influence * 4.).clamp(0., 1.).sqrt()
                {
                    continue;
                }
            }
            if adjacency
                .incident(a)
                .iter()
                .chain(adjacency.incident(b))
                .any(|&i| !self.face_visible(i))
            {
                continue;
            }
            if !stencils.is_empty() {
                let points: Vec<_> = adjacency
                    .incident(a)
                    .iter()
                    .chain(adjacency.incident(b))
                    .flat_map(|&i| self.triangles[i].map(|v| self.vertices[v]))
                    .collect();
                if !(Region { dabs, stencils }).permits_reconnection(brush, &points) {
                    continue;
                }
            }
            if !self.polygroups.is_empty() {
                let a_groups: std::collections::HashSet<_> = adjacency
                    .incident(a)
                    .iter()
                    .map(|&i| self.polygroups[i])
                    .collect();
                let b_groups: std::collections::HashSet<_> = adjacency
                    .incident(b)
                    .iter()
                    .map(|&i| self.polygroups[i])
                    .collect();
                if a_groups != b_groups {
                    continue;
                }
            }
            let minimum_quality = if brush.kind == Kind::Smooth {
                0.02
            } else {
                0.2
            };
            if !self.safe_edge_collapse(
                [a, b],
                &adjacency,
                threshold,
                preserve_surface,
                minimum_quality,
            ) {
                continue;
            }
            blocked.extend(adjacency.neighbors(a).iter().copied());
            blocked.extend(adjacency.neighbors(b).iter().copied());
            if preserve_surface {
                // Adjacent changed faces must not pass the fold guard against
                // each other's old positions and then fold in combination.
                for &i in adjacency.neighbors(a).iter().chain(adjacency.neighbors(b)) {
                    blocked.extend(adjacency.neighbors(i).iter().copied());
                }
            }
            blocked.extend([a, b]);
            merged.insert(b, a);
        }
        if merged.is_empty() {
            return 0;
        }
        self.apply_edge_collapses(&merged);
        merged.len()
    }
    /// Callers choose disjoint one-rings and protect boundary and crease endpoints.
    pub(in crate::sculpt) fn apply_edge_collapses(&mut self, merged: &HashMap<usize, usize>) {
        for (&b, &a) in merged {
            self.vertices[a] = (self.vertices[a] + self.vertices[b]) * 0.5;
            self.mask[a] = (self.mask[a] + self.mask[b]) * 0.5;
            if !self.materials.is_empty() {
                self.materials[a] = crate::sculpt::Material::blend([
                    (self.material(a), 0.5),
                    (self.material(b), 0.5),
                ]);
            }
            for g in &mut self.vertex_groups {
                g.weights[a] = (g.weights[a] + g.weights[b]) * 0.5;
            }
        }
        self.compact_vertex_merges(merged);
    }
    fn compact_vertex_merges(&mut self, merged: &HashMap<usize, usize>) {
        let mut indices = vec![0; self.vertices.len()];
        let mut vertices = Vec::with_capacity(self.vertices.len() - merged.len());
        let mut mask = Vec::with_capacity(vertices.capacity());
        for (i, &v) in self.vertices.iter().enumerate() {
            if !merged.contains_key(&i) {
                indices[i] = vertices.len();
                vertices.push(v);
                mask.push(self.mask[i]);
            }
        }
        for (&b, &a) in merged {
            indices[b] = indices[a];
        }
        let old_faces: Vec<_> = self
            .triangles
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let [a, b, c] = t.map(|i| indices[i]);
                a != b && b != c && a != c
            })
            .map(|(i, _)| i)
            .collect();
        let triangles: Vec<[usize; 3]> = old_faces
            .iter()
            .map(|&i| self.triangles[i].map(|v| indices[v]))
            .collect();
        let uv_current = self.uv.current(self);
        if uv_current {
            self.uv.corners = old_faces.iter().map(|&i| self.uv.corners[i]).collect();
            if !self.uv.masks.is_empty() {
                self.uv.masks = old_faces.iter().map(|&i| self.uv.masks[i]).collect();
            }
            if !self.uv.removed.is_empty() {
                self.uv.removed = old_faces.iter().map(|&i| self.uv.removed[i]).collect();
            }
            self.uv.topology = triangles.clone();
            self.uv.seams = self
                .uv
                .seams
                .iter()
                .map(|&e| e.map(|v| indices[v]))
                .filter(|e| e[0] != e[1])
                .map(|e| crate::sculpt::uv::edge(e[0], e[1]))
                .collect();
            self.uv.seams.sort_unstable();
            self.uv.seams.dedup();
        }
        if !self.polygroups.is_empty() {
            self.polygroups = old_faces.iter().map(|&i| self.polygroups[i]).collect();
        }
        if !self.hidden_faces.is_empty() {
            self.hidden_faces = old_faces.iter().map(|&i| self.hidden_faces[i]).collect();
        }
        for g in &mut self.vertex_groups {
            g.weights = g
                .weights
                .iter()
                .enumerate()
                .filter(|(i, _)| !merged.contains_key(i))
                .map(|(_, w)| *w)
                .collect();
        }
        self.materials =
            self.reindex_materials((0..self.vertices.len()).filter(|i| !merged.contains_key(i)));
        self.vertices = vertices;
        self.mask = mask;
        for q in &mut self.quads {
            *q = q.map(|v| indices[v]);
        }
        for crease in &mut self.creases {
            *crease = crease.map(|v| indices[v]);
        }
        for v in &mut self.loose_vertices {
            *v = indices[*v];
        }
        for e in &mut self.loose_edges {
            *e = e.map(|v| indices[v]);
            e.sort_unstable();
        }
        self.loose_edges.sort_unstable();
        self.triangles = triangles;
        self.shading_seams = None;
        self.retain_adaptive_quads();
    }
    fn safe_edge_collapse(
        &self,
        [a, b]: [usize; 2],
        adjacency: &CollapseAdjacency,
        threshold: f32,
        preserve_surface: bool,
        minimum_quality: f32,
    ) -> bool {
        let shared: Vec<_> = adjacency
            .incident(a)
            .iter()
            .copied()
            .filter(|&i| self.triangles[i].contains(&b))
            .collect();
        if shared.len() != 2 {
            return false;
        }
        let opposite: Vec<_> = shared
            .iter()
            .filter_map(|&i| {
                self.triangles[i]
                    .iter()
                    .copied()
                    .find(|&v| v != a && v != b)
            })
            .collect();
        let common: Vec<_> = adjacency
            .neighbors(a)
            .iter()
            .copied()
            .filter(|n| adjacency.neighbors(b).binary_search(n).is_ok())
            .collect();
        if common.len() != 2
            || opposite.len() != 2
            || opposite[0] == opposite[1]
            || !common.iter().all(|v| opposite.contains(v))
        {
            return false;
        }
        let normal = |t: [usize; 3]| {
            let [x, y, z] = t.map(|i| self.vertices[i]);
            (y - x).cross(z - x).norm()
        };
        if normal(self.triangles[shared[0]]).dot(normal(self.triangles[shared[1]])) < 0.85 {
            return false;
        }
        let position = (self.vertices[a] + self.vertices[b]) * 0.5;
        let mut local_keys = HashSet::new();
        let mut affected = adjacency.incident(a).to_vec();
        affected.extend_from_slice(adjacency.incident(b));
        affected.sort_unstable();
        affected.dedup();
        for index in affected {
            let old = self.triangles[index];
            if preserve_surface
                && (position - self.vertices[old[0]]).dot(normal(old)).abs() > threshold * 0.08
            {
                // Local plane-error guard: short edges on a ridge can still
                // carry significant shape. This is not a Hausdorff bound.
                return false;
            }
            if old.contains(&a) && old.contains(&b) {
                continue;
            }
            let new = old.map(|i| if i == b { a } else { i });
            let mut key = new;
            key.sort_unstable();
            if !local_keys.insert(key) {
                return false;
            }
            let [x, y, z] = new.map(|i| if i == a { position } else { self.vertices[i] });
            let cross = (y - x).cross(z - x);
            if preserve_surface {
                let quality = |x: Vec3, y: Vec3, z: Vec3| {
                    let sum = (y - x).dot(y - x) + (z - y).dot(z - y) + (x - z).dot(x - z);
                    2. * 3f32.sqrt() * (y - x).cross(z - x).len() / sum.max(1e-20)
                };
                let [u, v, w] = old.map(|i| self.vertices[i]);
                let minimum = (quality(u, v, w) * 0.8).clamp(minimum_quality, 0.35);
                if quality(x, y, z) < minimum {
                    return false;
                }
            }
            if cross.len() < threshold * threshold * 1e-5 || cross.norm().dot(normal(old)) < 0.8 {
                return false;
            }
        }
        !preserve_surface || self.collapse_preserves_folds(a, b, position, adjacency)
    }
    fn collapse_preserves_folds(
        &self,
        a: usize,
        b: usize,
        position: Vec3,
        adjacency: &CollapseAdjacency,
    ) -> bool {
        let mut faces: Vec<_> = adjacency
            .neighbors(a)
            .iter()
            .chain(adjacency.neighbors(b))
            .chain([&a, &b])
            .flat_map(|&i| adjacency.incident(i).iter().copied())
            .collect();
        faces.sort_unstable();
        faces.dedup();
        let mut edges = HashMap::new();
        for face in faces {
            let old = self.triangles[face];
            if old.contains(&a) && old.contains(&b) {
                continue;
            }
            let new = old.map(|i| if i == b { a } else { i });
            let [x, y, z] = old.map(|i| self.vertices[i]);
            let old_normal = (y - x).cross(z - x).norm();
            let [x, y, z] = new.map(|i| if i == a { position } else { self.vertices[i] });
            let normal = (y - x).cross(z - x).norm();
            for (u, v) in [(new[0], new[1]), (new[1], new[2]), (new[2], new[0])] {
                if let Some((other, before, after)) =
                    edges.insert(edge(u, v), (old, old_normal, normal))
                {
                    let were_neighbors = old.iter().filter(|i| other.contains(i)).count() >= 2;
                    let minimum = if were_neighbors {
                        old_normal.dot(before).min(0.)
                    } else {
                        0.
                    };
                    if normal.dot(after) < minimum - 1e-6 {
                        return false;
                    }
                }
            }
        }
        true
    }
    pub(super) fn collapse_adjacency(
        &self,
        relevant: &[bool],
        blocks: &CollapseFaceBlocks,
    ) -> CollapseAdjacency {
        #[cfg(test)]
        let scan_start = crate::sculpt::topology_benchmarks::scan_start();
        let mut vertices = Vec::new();
        let slots: Vec<_> = relevant
            .iter()
            .enumerate()
            .map(|(i, &relevant)| {
                if relevant {
                    let slot = vertices.len();
                    vertices.push(i);
                    slot
                } else {
                    usize::MAX
                }
            })
            .collect();
        let mut neighbors = vec![Vec::new(); vertices.len()];
        let mut incident = vec![Vec::new(); vertices.len()];
        #[cfg(test)]
        let mut visited = 0;
        blocks.for_each_face(self, &vertices, |index, [a, b, c]| {
            #[cfg(test)]
            {
                visited += 1;
            }
            for (i, j, k) in [(a, b, c), (b, c, a), (c, a, b)] {
                let slot = slots[i];
                if slot != usize::MAX {
                    neighbors[slot].extend([j, k]);
                    incident[slot].push(index);
                }
            }
        });
        for ns in &mut neighbors {
            ns.sort_unstable();
            ns.dedup();
        }
        #[cfg(test)]
        if let Some(start) = scan_start {
            crate::sculpt::topology_benchmarks::record_adjacency_scan(
                start,
                relevant.len() + vertices.len(),
                visited,
            );
        }
        CollapseAdjacency {
            slots,
            neighbors,
            incident,
        }
    }
}
