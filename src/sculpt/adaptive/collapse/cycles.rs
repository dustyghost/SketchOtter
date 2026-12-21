//! Contract short loops and separate pinched fans on a trial mesh.
use super::*;

impl Mesh {
    /// Separate closed face fans that have become pinched together at one
    /// vertex. This is a local topology event: unlike an edge collapse it
    /// repairs a disconnected vertex link without opening either surface.
    #[cfg(test)]
    pub(in crate::sculpt::adaptive) fn split_disconnected_fans(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        limit: usize,
        unmasked_only: bool,
    ) -> usize {
        if limit == 0 || self.triangles.is_empty() {
            return 0;
        }
        let protected = self.adaptive_protected_vertices(unmasked_only);
        let nearby_faces = self.patch_candidates(brush, dabs);
        let mut in_region = vec![false; self.triangles.len()];
        let mut candidates = vec![false; self.vertices.len()];
        for fi in nearby_faces {
            let face = self.triangles[fi];
            if self.face_visible(fi)
                && self.topology_face_in_region(fi, face, brush, dabs, stencils)
            {
                in_region[fi] = true;
                for v in face {
                    candidates[v] = true;
                }
            }
        }

        let mut incident = vec![Vec::new(); self.vertices.len()];
        for (fi, face) in self.triangles.iter().enumerate() {
            for &v in face {
                if candidates[v] {
                    incident[v].push(fi);
                }
            }
        }
        let mut splits = Vec::<(usize, Vec<Vec<usize>>)>::new();
        let mut split_count = 0;
        for vertex in 0..self.vertices.len() {
            if !candidates[vertex] || protected[vertex] || split_count >= limit {
                continue;
            }
            let star = &incident[vertex];
            if star.len() < 4 || star.iter().any(|&fi| !in_region[fi]) {
                continue;
            }

            // Faces in one fan are adjacent across an edge incident to this
            // vertex. A closed fan has exactly two faces on each such edge.
            let mut radial = BTreeMap::<usize, Vec<usize>>::new();
            for &fi in star {
                for &other in &self.triangles[fi] {
                    if other != vertex {
                        radial.entry(other).or_default().push(fi);
                    }
                }
            }
            if radial.values().any(|faces| faces.len() != 2) {
                continue;
            }
            let mut adjacency = HashMap::<usize, Vec<usize>>::new();
            for faces in radial.values() {
                adjacency.entry(faces[0]).or_default().push(faces[1]);
                adjacency.entry(faces[1]).or_default().push(faces[0]);
            }
            let mut unseen: HashSet<_> = star.iter().copied().collect();
            let mut fans = Vec::<Vec<usize>>::new();
            while let Some(&root) = unseen.iter().min() {
                unseen.remove(&root);
                let mut fan = vec![root];
                let mut pending = vec![root];
                while let Some(face) = pending.pop() {
                    let mut neighbors = adjacency.get(&face).cloned().unwrap_or_default();
                    neighbors.sort_unstable();
                    for next in neighbors {
                        if unseen.remove(&next) {
                            fan.push(next);
                            pending.push(next);
                        }
                    }
                }
                fan.sort_unstable();
                fans.push(fan);
            }
            if fans.len() < 2 {
                continue;
            }
            fans.sort_by_key(|fan| fan[0]);
            let duplicates = fans.len().saturating_sub(1).min(limit - split_count);
            split_count += duplicates;
            splits.push((vertex, fans.into_iter().skip(1).take(duplicates).collect()));
        }
        if split_count == 0 {
            return 0;
        }

        // Clone only after a disconnected fan has actually been found. Ordinary
        // Smooth dabs otherwise avoid copying the complete mesh for this check.
        let mut trial = self.clone();
        let mut face_replacements = HashMap::<(usize, usize), usize>::new();
        for (vertex, fans) in splits {
            for fan in fans {
                let duplicate = trial.vertices.len();
                trial.vertices.push(trial.vertices[vertex]);
                trial.mask.push(trial.mask[vertex]);
                if !trial.materials.is_empty() {
                    trial.materials.push(trial.material(vertex));
                }
                for group in &mut trial.vertex_groups {
                    group.weights.push(group.weights[vertex]);
                }
                for &fi in &fan {
                    face_replacements.insert((fi, vertex), duplicate);
                    for corner in &mut trial.triangles[fi] {
                        if *corner == vertex {
                            *corner = duplicate;
                        }
                    }
                }
            }
        }

        // UVs are face-corner data, so their values remain attached to their
        // faces. Retarget seam edges onto each newly separated copy.
        if trial.uv.current(self) {
            let old_seams = trial.uv.seams.clone();
            let mut seams = Vec::new();
            for seam in old_seams {
                let mut mapped = Vec::new();
                for (fi, face) in self.triangles.iter().enumerate() {
                    if seam.iter().all(|v| face.contains(v)) {
                        let edge =
                            seam.map(|v| face_replacements.get(&(fi, v)).copied().unwrap_or(v));
                        mapped.push(crate::sculpt::uv::edge(edge[0], edge[1]));
                    }
                }
                if mapped.is_empty() {
                    seams.push(seam);
                } else {
                    seams.extend(mapped);
                }
            }
            seams.sort_unstable();
            seams.dedup();
            trial.uv.seams = seams;
            trial.uv.topology = trial.triangles.clone();
        }
        trial.shading_seams = None;
        trial.retain_adaptive_quads();
        if trial.validate().is_err() {
            return 0;
        }
        *self = trial;
        split_count
    }
    /// Split a collapsed loop's vertex without building adjacency for the
    /// rest of the mesh. The caller already works on a disposable trial mesh.
    fn split_vertex_fan_at(
        &mut self,
        vertex: usize,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        limit: usize,
        unmasked_only: bool,
    ) -> usize {
        if vertex >= self.vertices.len() || limit == 0 {
            return 0;
        }
        let star: Vec<_> = self
            .triangles
            .iter()
            .enumerate()
            .filter(|(fi, face)| {
                face.contains(&vertex)
                    && self.face_visible(*fi)
                    && self.topology_face_in_region(*fi, **face, brush, dabs, stencils)
                    && (!unmasked_only || face.iter().all(|&v| self.mask[v] == 0.))
            })
            .map(|(fi, _)| fi)
            .collect();
        let complete_star = self
            .triangles
            .iter()
            .filter(|face| face.contains(&vertex))
            .count();
        if star.len() < 4 || star.len() != complete_star {
            return 0;
        }
        let mut radial = BTreeMap::<usize, Vec<usize>>::new();
        for &fi in &star {
            for &other in &self.triangles[fi] {
                if other != vertex {
                    radial.entry(other).or_default().push(fi);
                }
            }
        }
        if radial.values().any(|faces| faces.len() != 2) {
            return 0;
        }
        let mut adjacency = HashMap::<usize, Vec<usize>>::new();
        for faces in radial.values() {
            adjacency.entry(faces[0]).or_default().push(faces[1]);
            adjacency.entry(faces[1]).or_default().push(faces[0]);
        }
        let mut unseen: HashSet<_> = star.iter().copied().collect();
        let mut fans = Vec::<Vec<usize>>::new();
        while let Some(&root) = unseen.iter().min() {
            unseen.remove(&root);
            let mut fan = vec![root];
            let mut pending = vec![root];
            while let Some(face) = pending.pop() {
                for &next in adjacency.get(&face).into_iter().flatten() {
                    if unseen.remove(&next) {
                        fan.push(next);
                        pending.push(next);
                    }
                }
            }
            fan.sort_unstable();
            fans.push(fan);
        }
        if fans.len() < 2 {
            return 0;
        }
        fans.sort_by_key(|fan| fan[0]);

        let uv_current = self.uv.current(self);
        let old_seams = self.uv.seams.clone();
        let mut replacements = HashMap::<(usize, usize), usize>::new();
        let mut split_count = 0;
        for fan in fans.iter().skip(1).take(limit) {
            let duplicate = self.vertices.len();
            self.vertices.push(self.vertices[vertex]);
            self.mask.push(self.mask[vertex]);
            if !self.materials.is_empty() {
                self.materials.push(self.material(vertex));
            }
            for group in &mut self.vertex_groups {
                group.weights.push(group.weights[vertex]);
            }
            for &fi in fan {
                replacements.insert((fi, vertex), duplicate);
            }
            split_count += 1;
        }
        if uv_current {
            let mut seams = Vec::new();
            for seam in old_seams {
                let mut mapped = Vec::new();
                for (fi, face) in self.triangles.iter().enumerate() {
                    if seam.iter().all(|v| face.contains(v)) {
                        let edge = seam.map(|v| replacements.get(&(fi, v)).copied().unwrap_or(v));
                        mapped.push(crate::sculpt::uv::edge(edge[0], edge[1]));
                    }
                }
                if mapped.is_empty() {
                    seams.push(seam);
                } else {
                    seams.extend(mapped);
                }
            }
            seams.sort_unstable();
            seams.dedup();
            self.uv.seams = seams;
        }
        for (&(fi, old_vertex), &new_vertex) in &replacements {
            for corner in &mut self.triangles[fi] {
                if *corner == old_vertex {
                    *corner = new_vertex;
                }
            }
        }
        if uv_current {
            self.uv.topology = self.triangles.clone();
        }
        self.shading_seams = None;
        self.retain_adaptive_quads();
        split_count
    }
    /// Find a compact loop of sub-detail edges and contract it as one event.
    /// A pinched neck separates into closed fans; a terminal fan collapses
    /// into the adjacent surface. Trials must remain closed and non-branching.
    pub(in crate::sculpt::adaptive) fn collapse_short_detail_cycles(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        threshold: f32,
        limit: usize,
        unmasked_only: bool,
    ) -> usize {
        if limit == 0 || !threshold.is_finite() || threshold <= 1e-7 {
            return 0;
        }
        let nearby_faces = self.patch_candidates(brush, dabs);
        let mut edge_faces = HashMap::<(usize, usize), Vec<usize>>::new();
        for fi in nearby_faces {
            let face = self.triangles[fi];
            if !self.face_visible(fi)
                || !self.topology_face_in_region(fi, face, brush, dabs, stencils)
            {
                continue;
            }
            let [a, b, c] = face;
            for (u, v) in [(a, b), (b, c), (c, a)] {
                edge_faces.entry(edge(u, v)).or_default().push(fi);
            }
        }
        if edge_faces.is_empty() {
            return 0;
        }
        let mut vertex_edges = vec![Vec::<f32>::new(); self.vertices.len()];
        for &(a, b) in edge_faces.keys() {
            let length = (self.vertices[a] - self.vertices[b]).len();
            vertex_edges[a].push(length);
            vertex_edges[b].push(length);
        }
        let local_scale: Vec<_> = vertex_edges
            .iter()
            .map(|edges| {
                let mut lengths = edges.clone();
                lengths.sort_by(f32::total_cmp);
                lengths
                    .get(lengths.len() / 2)
                    .copied()
                    .unwrap_or(f32::INFINITY)
            })
            .collect();
        let influenced_in_same_dab = |a: usize, b: usize| {
            dabs.iter().any(|dab| {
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
            })
        };
        let mut adjacency = BTreeMap::<usize, Vec<usize>>::new();
        for (&(a, b), faces) in &edge_faces {
            let length = (self.vertices[a] - self.vertices[b]).len();
            if faces.len() != 2
                || self.mask[a] > 0.95
                || self.mask[b] > 0.95
                || (self.mask[a] - self.mask[b]).abs() > 0.05
                || (unmasked_only && (self.mask[a] > 0. || self.mask[b] > 0.))
                || length >= threshold
                // A contact loop is made from locally collapsed edges, not
                // merely from an ordinarily dense patch below target size.
                || length * 2. >= local_scale[a]
                || length * 2. >= local_scale[b]
                || !influenced_in_same_dab(a, b)
            {
                continue;
            }
            if !self.polygroups.is_empty() && self.polygroups[faces[0]] != self.polygroups[faces[1]]
            {
                continue;
            }
            if !stencils.is_empty() {
                let points: Vec<_> = faces
                    .iter()
                    .flat_map(|&fi| self.triangles[fi].map(|v| self.vertices[v]))
                    .collect();
                if !(Region { dabs, stencils }).permits_reconnection(brush, &points) {
                    continue;
                }
            }
            adjacency.entry(a).or_default().push(b);
            adjacency.entry(b).or_default().push(a);
        }
        for neighbors in adjacency.values_mut() {
            neighbors.sort_unstable();
        }
        let mut unseen: HashSet<_> = adjacency.keys().copied().collect();
        let mut cycles = Vec::<Vec<usize>>::new();
        while let Some(&root) = unseen.iter().min() {
            unseen.remove(&root);
            let mut component = vec![root];
            let mut pending = vec![root];
            while let Some(v) = pending.pop() {
                for &next in &adjacency[&v] {
                    if unseen.remove(&next) {
                        component.push(next);
                        pending.push(next);
                    }
                }
            }
            if component.len() < 4 || component.iter().any(|v| adjacency[v].len() != 2) {
                continue;
            }
            let start = *component.iter().min().unwrap();
            let mut cycle = vec![start];
            let mut previous = start;
            let mut current = adjacency[&start][0];
            while current != start && cycle.len() <= component.len() {
                cycle.push(current);
                let [a, b] = adjacency[&current].as_slice() else {
                    break;
                };
                let next = if *a == previous { *b } else { *a };
                previous = current;
                current = next;
            }
            if current != start || cycle.len() != component.len() {
                continue;
            }
            let diameter = cycle
                .iter()
                .flat_map(|&a| cycle.iter().map(move |&b| (a, b)))
                .map(|(a, b)| (self.vertices[a] - self.vertices[b]).len())
                .fold(0_f32, f32::max);
            if diameter <= threshold * 2. {
                cycles.push(cycle);
            }
        }
        let stroke_distance = |cycle: &[usize]| {
            let center = cycle
                .iter()
                .map(|&v| self.vertices[v])
                .fold(Vec3::default(), |sum, p| sum + p)
                * (1. / cycle.len() as f32);
            dabs.iter()
                .map(|dab| (center - dab.center).len())
                .fold(f32::INFINITY, f32::min)
        };
        cycles.sort_by(|a, b| {
            stroke_distance(a)
                .total_cmp(&stroke_distance(b))
                .then(a.len().cmp(&b.len()))
                .then(a.cmp(b))
        });
        if cycles.is_empty() {
            return 0;
        }
        let protected = self.adaptive_protected_vertices(unmasked_only);
        cycles.retain(|cycle| cycle.iter().all(|&vertex| !protected[vertex]));
        if cycles.is_empty() {
            return 0;
        }

        // A failed transactional trial still needs mesh validation. Keep that
        // expensive fallback to the nearest candidate for each dab.
        for cycle in cycles.into_iter().take(1) {
            let mut trial = self.clone();
            let Some((pinch_position, pinch_vertex)) = trial.contract_short_cycle(&cycle) else {
                continue;
            };
            let split = trial.split_vertex_fan_at(
                pinch_vertex,
                brush,
                dabs,
                stencils,
                limit,
                unmasked_only,
            );
            if split == 0 {
                trial = crate::sculpt::fusion::compact(trial);
            }
            let closed = if split > 0 {
                if trial.remove_sub_detail_pinched_component(
                    pinch_position,
                    threshold,
                    brush,
                    dabs,
                    stencils,
                ) {
                    true
                } else {
                    trial.validate_closed().is_ok()
                }
            } else {
                trial.validate_closed().is_ok()
            };
            if !closed {
                continue;
            }
            *self = trial;
            return 1;
        }
        0
    }
    #[cfg(test)]
    pub(in crate::sculpt::adaptive) fn edge_connected_face_components(&self) -> usize {
        self.edge_connected_face_groups().len()
    }
    fn edge_connected_face_groups(&self) -> Vec<Vec<usize>> {
        let mut edge_faces = HashMap::<(usize, usize), Vec<usize>>::new();
        for (fi, &[a, b, c]) in self.triangles.iter().enumerate() {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                edge_faces.entry(edge(u, v)).or_default().push(fi);
            }
        }
        let mut neighbors = vec![Vec::new(); self.triangles.len()];
        for faces in edge_faces.values() {
            for &a in faces {
                neighbors[a].extend(faces.iter().copied().filter(|&b| b != a));
            }
        }
        let mut visited = vec![false; self.triangles.len()];
        let mut components = Vec::new();
        for root in 0..visited.len() {
            if visited[root] {
                continue;
            }
            visited[root] = true;
            let mut pending = vec![root];
            let mut component = Vec::new();
            while let Some(face) = pending.pop() {
                component.push(face);
                for &next in &neighbors[face] {
                    if !visited[next] {
                        visited[next] = true;
                        pending.push(next);
                    }
                }
            }
            component.sort_unstable();
            components.push(component);
        }
        components
    }
    /// Remove a detached fragment only when its entire surface is below one
    /// adaptive detail cell and the stroke covers every face it would delete.
    pub(in crate::sculpt::adaptive) fn remove_sub_detail_pinched_component(
        &mut self,
        pinch: Vec3,
        threshold: f32,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
    ) -> bool {
        let groups = self.edge_connected_face_groups();
        if groups.len() < 2 {
            return false;
        }
        let areas: Vec<_> = groups
            .iter()
            .map(|faces| {
                faces
                    .iter()
                    .map(|&fi| {
                        let [a, b, c] = self.triangles[fi].map(|v| self.vertices[v]);
                        (b - a).cross(c - a).len() * 0.5
                    })
                    .sum::<f32>()
            })
            .collect();
        let candidate = groups
            .iter()
            .enumerate()
            .filter(|(i, faces)| {
                areas[*i] <= threshold * threshold
                    && faces.iter().any(|&fi| {
                        self.triangles[fi]
                            .iter()
                            .any(|&v| self.vertices[v] == pinch)
                    })
                    && faces.iter().all(|&fi| {
                        self.topology_face_in_region(fi, self.triangles[fi], brush, dabs, stencils)
                            && self.triangles[fi].iter().all(|&v| self.mask[v] <= 0.001)
                    })
            })
            .min_by(|(a, _), (b, _)| areas[*a].total_cmp(&areas[*b]))
            .map(|(i, _)| i);
        let Some(candidate) = candidate else {
            return false;
        };
        if areas
            .iter()
            .enumerate()
            .any(|(i, area)| i != candidate && *area <= areas[candidate])
        {
            return false;
        }

        let removed: HashSet<_> = groups[candidate].iter().copied().collect();
        let kept: Vec<_> = (0..self.triangles.len())
            .filter(|fi| !removed.contains(fi))
            .collect();
        let mut trial = self.clone();
        let uv_current = trial.uv.current(self);
        trial.triangles = kept.iter().map(|&fi| trial.triangles[fi]).collect();
        if !trial.polygroups.is_empty() {
            trial.polygroups = kept.iter().map(|&fi| trial.polygroups[fi]).collect();
        }
        if !trial.hidden_faces.is_empty() {
            trial.hidden_faces = kept.iter().map(|&fi| trial.hidden_faces[fi]).collect();
        }
        if uv_current {
            trial.uv.corners = kept.iter().map(|&fi| trial.uv.corners[fi]).collect();
            if !trial.uv.masks.is_empty() {
                trial.uv.masks = kept.iter().map(|&fi| trial.uv.masks[fi]).collect();
            }
            if !trial.uv.removed.is_empty() {
                trial.uv.removed = kept.iter().map(|&fi| trial.uv.removed[fi]).collect();
            }
            trial.uv.topology = trial.triangles.clone();
        }
        trial.shading_seams = None;
        trial.retain_adaptive_quads();
        trial = crate::sculpt::fusion::compact(trial);
        if trial.validate_closed().is_err() {
            return false;
        }
        *self = trial;
        true
    }
    fn topology_face_in_region(
        &self,
        face: usize,
        triangle: [usize; 3],
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
    ) -> bool {
        let points = triangle.map(|v| self.vertices[v]);
        (Region { dabs, stencils }).permits_reconnection(brush, &points)
            && self.face_visible(face)
            && triangle.iter().all(|&v| self.mask[v] < 0.999)
    }
    /// Contract a short closed edge loop as one event. The subsequent vertex
    /// fan split turns the resulting pinch into separate closed components.
    fn contract_short_cycle(&mut self, cycle: &[usize]) -> Option<(Vec3, usize)> {
        if cycle.len() < 4 {
            return None;
        }
        let mut vertices = cycle.to_vec();
        vertices.sort_unstable();
        vertices.dedup();
        if vertices.len() != cycle.len() {
            return None;
        }
        let representative = vertices[0];
        let count = vertices.len() as f32;
        let position = vertices
            .iter()
            .map(|&v| self.vertices[v])
            .fold(Vec3::default(), |sum, p| sum + p)
            * (1. / count);
        let mask = vertices.iter().map(|&v| self.mask[v]).sum::<f32>() / count;
        self.vertices[representative] = position;
        self.mask[representative] = mask;
        if !self.materials.is_empty() {
            self.materials[representative] = crate::sculpt::Material::blend(
                vertices.iter().map(|&v| (self.material(v), 1. / count)),
            );
        }
        for group in &mut self.vertex_groups {
            group.weights[representative] =
                vertices.iter().map(|&v| group.weights[v]).sum::<f32>() / count;
        }
        let merged: HashMap<_, _> = vertices
            .iter()
            .copied()
            .filter(|&v| v != representative)
            .map(|v| (v, representative))
            .collect();
        self.compact_vertex_merges(&merged);
        Some((position, representative))
    }
}
