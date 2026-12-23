//! Cap construction that preserves all original rim edges and vertices.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CapStrategy {
    #[default]
    Basic,
    Quads,
    Grid,
    Adaptive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CapOptions {
    pub strategy: CapStrategy,
    /// Target interior spacing as a percentage of median rim edge length.
    pub spacing: u32,
    pub fairing: u32,
    pub grid_span: usize,
    pub grid_offset: usize,
    /// Sculpt-only height-field repair; Modeling keeps its existing tolerance.
    pub sculpt: bool,
}

impl Default for CapOptions {
    fn default() -> Self {
        Self {
            strategy: CapStrategy::Basic,
            spacing: 100,
            fairing: 30,
            grid_span: 0,
            grid_offset: 0,
            sculpt: false,
        }
    }
}

type Triangle = [usize; 3];
type Quad = [usize; 4];

fn shared_edges(triangles: &[Triangle]) -> BTreeMap<[usize; 2], [usize; 2]> {
    let mut first = BTreeMap::new();
    let mut shared = BTreeMap::new();
    for (face, &[a, b, c]) in triangles.iter().enumerate() {
        for key in [edge(a, b), edge(b, c), edge(c, a)] {
            if let Some(other) = first.insert(key, face) {
                shared.insert(key, [other, face]);
            }
        }
    }
    shared
}

fn joined_quad(mesh: &Mesh, a: Triangle, b: Triangle, rim_normal: Vec3) -> Option<(Quad, f32)> {
    let i = (0..3).find(|&i| !b.contains(&a[i]))?;
    let [tip, u, v] = [a[i], a[(i + 1) % 3], a[(i + 2) % 3]];
    let opposite = b.into_iter().find(|&w| w != u && w != v)?;
    // Keep the old diagonal on corners 0 and 2, matching push_polygon.
    let quad = [u, opposite, v, tip];
    let p = quad.map(|j| mesh.vertices[j]);
    let sides = std::array::from_fn::<_, 4, _>(|j| p[(j + 1) % 4] - p[j]);
    let mut quality = 1_f32;
    for j in 0..4 {
        let s = sides[j];
        let t = sides[(j + 1) % 4];
        let denominator = s.dot(s) + t.dot(t);
        let corner = 2. * s.cross(t).dot(rim_normal) / denominator;
        if !corner.is_finite() || corner <= 0.05 {
            return None;
        }
        quality = quality.min(corner);
    }
    Some((quad, quality))
}

// A triangulated disk with only boundary vertices has a tree for its dual.
// Maximize the number of valid pairs, then their summed corner quality.
fn pair_triangles(
    mesh: &Mesh,
    triangles: &[Triangle],
    rim_normal: Vec3,
) -> ((usize, f32), Vec<Option<usize>>) {
    let mut graph = vec![Vec::new(); triangles.len()];
    for [a, b] in shared_edges(triangles).into_values() {
        if let Some((_, quality)) = joined_quad(mesh, triangles[a], triangles[b], rim_normal) {
            graph[a].push((b, quality));
            graph[b].push((a, quality));
        }
    }
    let mut score = (0, 0.);
    let mut result = vec![None; triangles.len()];
    let mut parent = vec![usize::MAX; triangles.len()];
    let mut free = vec![(0, 0.); triangles.len()];
    let mut blocked = free.clone();
    let mut choice = result.clone();
    for root in 0..triangles.len() {
        if parent[root] != usize::MAX {
            continue;
        }
        parent[root] = root;
        let mut order = vec![root];
        let mut cursor = 0;
        while cursor < order.len() {
            let node = order[cursor];
            cursor += 1;
            for &(next, _) in &graph[node] {
                if parent[next] == usize::MAX {
                    parent[next] = node;
                    order.push(next);
                }
            }
        }
        for &node in order.iter().rev() {
            let children = graph[node]
                .iter()
                .filter(|&&(next, _)| parent[next] == node && next != node);
            let base = children
                .clone()
                .fold((0, 0.), |(count, quality), &(next, _)| {
                    (count + free[next].0, quality + free[next].1)
                });
            blocked[node] = base;
            free[node] = base;
            for &(next, quality) in children {
                let candidate = (
                    base.0 - free[next].0 + blocked[next].0 + 1,
                    base.1 - free[next].1 + blocked[next].1 + quality,
                );
                if candidate > free[node] {
                    free[node] = candidate;
                    choice[node] = Some(next);
                }
            }
        }
        score.0 += free[root].0;
        score.1 += free[root].1;
        for node in order {
            if let (None, Some(next)) = (result[node], choice[node]) {
                result[node] = Some(next);
                result[next] = Some(node);
            }
        }
    }
    (score, result)
}

pub(super) fn quad_cap(mesh: &mut Mesh, seed: Vec<Triangle>, rim_normal: Vec3) {
    let (mut score, mut pairs) = pair_triangles(mesh, &seed, rim_normal);
    let mut best = seed.clone();
    // Try alternative diagonals on a bounded sample of convex triangle pairs.
    let interior = shared_edges(&seed);
    let stride = interior.len().div_ceil(24).max(1);
    for [a, b] in interior.into_values().step_by(stride) {
        let Some(([u, w, v, t], _)) = joined_quad(mesh, seed[a], seed[b], rim_normal) else {
            continue;
        };
        let mut candidate = seed.clone();
        candidate[a] = [w, v, t];
        candidate[b] = [w, t, u];
        let (candidate_score, candidate_pairs) = pair_triangles(mesh, &candidate, rim_normal);
        if candidate_score > score {
            (score, pairs, best) = (candidate_score, candidate_pairs, candidate);
        }
    }
    for (face, partner) in pairs.into_iter().enumerate() {
        match partner {
            Some(other) if face < other => {
                let (quad, _) = joined_quad(mesh, best[face], best[other], rim_normal).unwrap();
                mesh.push_polygon(&quad, 0, false);
            }
            None => mesh.push_polygon(&best[face], 0, false),
            _ => {}
        }
    }
}

pub(super) fn adaptive_cap(
    source: &Mesh,
    mesh: &mut Mesh,
    seed: Vec<Triangle>,
    cycle: &[usize],
    options: CapOptions,
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    if !(25..=200).contains(&options.spacing) || options.fairing > 100 {
        return Err("Cap spacing must be 25–200% and fairing 0–100%".into());
    }
    let mut lengths: Vec<_> = (0..cycle.len())
        .map(|i| (source.vertices[cycle[i]] - source.vertices[cycle[(i + 1) % cycle.len()]]).len())
        .collect();
    lengths.sort_by(f32::total_cmp);
    let target = lengths[lengths.len() / 2] * options.spacing as f32 / 100.;
    let target_area = target * target * (3_f32.sqrt() / 4.);
    let first_vertex = mesh.vertices.len();
    let mut pending = Vec::new();
    let mut refined = Vec::new();
    for triangle in seed {
        pending.push((triangle, [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], 0));
        while let Some((face, weights, depth)) = pending.pop() {
            crate::sculpt::fusion::cancelled(cancel)?;
            let [a, b, c] = face.map(|v| mesh.vertices[v]);
            let area = (b - a).cross(c - a).len() * 0.5;
            if area <= target_area || depth == 4 {
                refined.push(face);
                continue;
            }
            if mesh.vertices.len() >= max_vertices()
                || mesh.triangles.len() + refined.len() + pending.len() + 3 > max_triangles()
                || mesh.vertices.len() - first_vertex >= 4096
            {
                return Err(
                    "Adaptive cap exceeds its mesh budget. Increase target spacing.".into(),
                );
            }
            let blend = std::array::from_fn::<_, 3, _>(|i| {
                (weights[0][i] + weights[1][i] + weights[2][i]) / 3.
            });
            let attributes = std::array::from_fn::<_, 3, _>(|i| (triangle[i], blend[i]));
            let center = mesh.append_blend(source, &attributes, (a + b + c) * (1. / 3.));
            for i in 0..3 {
                let j = (i + 1) % 3;
                pending.push((
                    [face[i], face[j], center],
                    [weights[i], weights[j], blend],
                    depth + 1,
                ));
            }
        }
    }
    if mesh.triangles.len() + refined.len() > max_triangles() {
        return Err("Adaptive cap exceeds the mesh triangle limit".into());
    }
    improve_adaptive_triangles(mesh, &mut refined, first_vertex);
    if options.fairing > 0 {
        fair_cap_interior(
            mesh,
            &refined,
            first_vertex,
            target * 0.15,
            options.fairing as f32 / 100.,
        );
        // Dense splits can leave narrow fans. Relax only the new vertices,
        // keeping a pass only if the worst triangle improves.
        let worst = |mesh: &Mesh| {
            refined
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| mesh.vertices[i]);
                    let longest = [b - a, c - a, b - c]
                        .into_iter()
                        .map(|v| v.dot(v))
                        .fold(0_f32, f32::max);
                    longest / (b - a).cross(c - a).len()
                })
                .fold(0_f32, f32::max)
        };
        let mut aspect = worst(mesh);
        for _ in 0..3 {
            if aspect <= 12. {
                break;
            }
            crate::sculpt::fusion::cancelled(cancel)?;
            let saved = mesh.vertices[first_vertex..].to_vec();
            fair_cap_interior(
                mesh,
                &refined,
                first_vertex,
                target * 0.1,
                options.fairing as f32 / 100.,
            );
            let next = worst(mesh);
            if next >= aspect {
                mesh.vertices[first_vertex..].copy_from_slice(&saved);
                break;
            }
            aspect = next;
        }
    }
    for face in refined {
        mesh.push_polygon(&face, 0, false);
    }
    Ok(())
}

// Flips remove the long interior diagonals left by centroid insertion.
fn improve_adaptive_triangles(mesh: &Mesh, triangles: &mut [Triangle], first_vertex: usize) {
    let normal_and_quality = |face: Triangle| {
        let [a, b, c] = face.map(|v| mesh.vertices[v]);
        let normal = (b - a).cross(c - a);
        let denominator = [(b - a), (c - b), (a - c)]
            .into_iter()
            .map(|side| side.dot(side))
            .sum::<f32>();
        (normal.norm(), normal.len() / denominator)
    };
    for _ in 0..6 {
        let mut changed = BTreeSet::new();
        let mut diagonals = shared_edges(triangles);
        for (edge_to_flip, [a, b]) in diagonals.clone() {
            if changed.contains(&a) || changed.contains(&b) {
                continue;
            }
            let face = triangles[a];
            let i = (0..3).find(|&i| !edge_to_flip.contains(&face[i])).unwrap();
            let [t, u, v] = [face[i], face[(i + 1) % 3], face[(i + 2) % 3]];
            let w = triangles[b]
                .into_iter()
                .find(|v| !edge_to_flip.contains(v))
                .unwrap();
            let replacement = edge(t, w);
            if t.max(w) < first_vertex || diagonals.contains_key(&replacement) {
                continue;
            }
            let (na, qa) = normal_and_quality(face);
            let (nb, qb) = normal_and_quality(triangles[b]);
            let new_a = [w, v, t];
            let new_b = [w, t, u];
            let (nc, qc) = normal_and_quality(new_a);
            let (nd, qd) = normal_and_quality(new_b);
            if na.dot(nb) > 0.995
                && nc.dot(na) > 0.995
                && nd.dot(nb) > 0.995
                && qc.min(qd) > qa.min(qb) + 0.005
            {
                triangles[a] = new_a;
                triangles[b] = new_b;
                diagonals.remove(&edge_to_flip);
                diagonals.insert(replacement, [a, b]);
                changed.extend([a, b]);
            }
        }
        if changed.is_empty() {
            break;
        }
    }
}

// One bounded fairing pass. Only vertices created by this cap can move.
pub(super) fn fair_cap_interior(
    mesh: &mut Mesh,
    triangles: &[Triangle],
    first_vertex: usize,
    limit: f32,
    strength: f32,
) {
    let mut incident = vec![Vec::new(); mesh.vertices.len() - first_vertex];
    for &face in triangles {
        for v in face {
            if let Some(index) = v.checked_sub(first_vertex) {
                incident[index].push(face);
            }
        }
    }
    for (index, faces) in incident.into_iter().enumerate() {
        let vertex = index + first_vertex;
        let mut neighbors = BTreeSet::new();
        for face in &faces {
            neighbors.extend(face.iter().copied().filter(|&v| v != vertex));
        }
        let original = mesh.vertices[vertex];
        let mean_delta = neighbors
            .iter()
            .map(|&v| mesh.vertices[v] - original)
            .fold(Vec3::default(), |sum, delta| sum + delta)
            * (1. / neighbors.len() as f32);
        let length = mean_delta.len();
        if length <= 1e-8 {
            continue;
        }
        let proposed = original + mean_delta * (strength.min(limit / length));
        let preserves_faces = faces.iter().all(|face| {
            let [a, b, c] = face.map(|v| mesh.vertices[v]);
            let old = (b - a).cross(c - a);
            let [a, b, c] = face.map(|v| {
                if v == vertex {
                    proposed
                } else {
                    mesh.vertices[v]
                }
            });
            let new = (b - a).cross(c - a);
            old.dot(new) >= 0.5 * old.dot(old)
        });
        if preserves_faces {
            mesh.vertices[vertex] = proposed;
        }
    }
}
