//! Rounded positions on the same refinement topology as ordinary division.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// References belong to the transition from level N to N+1, in lowest-first order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmoothedLevel {
    pub amount: f32,
    pub coarse_reference: Vec<Vec3>,
    pub fine_prefix_reference: Vec<Vec3>,
    pub creases: Vec<[usize; 2]>,
}
impl SmoothedLevel {
    pub(super) fn validate(&self, parent: &Mesh) -> Result<(), String> {
        let count = parent.vertices.len();
        if !self.amount.is_finite()
            || !(0. ..=1.).contains(&self.amount)
            || self.amount == 0.
            || self.coarse_reference.len() != count
            || self.fine_prefix_reference.len() != count
            || self
                .coarse_reference
                .iter()
                .chain(&self.fine_prefix_reference)
                .any(|p| !finite(*p))
            || self.creases.iter().any(|&[a, b]| a >= b || b >= count)
            || self.creases.windows(2).any(|p| p[0] >= p[1])
        {
            return Err("Invalid smooth subdivision reference".into());
        }
        if !self.creases.is_empty() {
            let mut edges = std::collections::HashSet::new();
            for face in parent.sculpt_faces() {
                let vertices = face.vertices();
                for i in 0..vertices.len() {
                    let a = vertices[i];
                    let b = vertices[(i + 1) % vertices.len()];
                    edges.insert([a.min(b), a.max(b)]);
                }
            }
            if self.creases.iter().any(|edge| !edges.contains(edge)) {
                return Err("Smooth subdivision reference contains a missing crease edge".into());
            }
        }
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        (self.coarse_reference.len() + self.fine_prefix_reference.len())
            * std::mem::size_of::<Vec3>()
            + self.creases.len() * std::mem::size_of::<[usize; 2]>()
    }
}
fn fan_root(parent: &mut [usize], mut vertex: usize) -> usize {
    while parent[vertex] != vertex {
        parent[vertex] = parent[parent[vertex]];
        vertex = parent[vertex];
    }
    vertex
}
fn finite(p: Vec3) -> bool {
    p.0.is_finite() && p.1.is_finite() && p.2.is_finite()
}
impl MeshSettings {
    /// Restore the shading intent of projects saved before it was explicit.
    pub(crate) fn restore_smooth_surfaces(&mut self, mesh: &mut Mesh) {
        let Some(first) = self.smooth_levels.iter().position(Option::is_some) else {
            return;
        };
        for (index, level) in self
            .lower
            .iter_mut()
            .chain(std::iter::once(mesh))
            .chain(self.upper.iter_mut().rev())
            .enumerate()
        {
            if index > first {
                level.mark_smooth_surface();
            }
        }
    }

    pub(crate) fn clear_levels(&mut self) {
        self.lower.clear();
        self.upper.clear();
        self.smooth_levels.clear();
    }
    pub(crate) fn trim_level_references(&mut self, delete_lower: bool) {
        if self.smooth_levels.is_empty() {
            return;
        }
        let boundary = self.level() - 1;
        if delete_lower {
            self.smooth_levels.drain(..boundary);
        } else {
            self.smooth_levels.truncate(boundary);
        }
        if self.smooth_levels.iter().all(Option::is_none) {
            self.smooth_levels.clear();
        }
    }
    pub(crate) fn smooth_reference_bytes(&self) -> usize {
        self.smooth_levels.len() * std::mem::size_of::<Option<SmoothedLevel>>()
            + self
                .smooth_levels
                .iter()
                .flatten()
                .map(SmoothedLevel::retained_bytes)
                .sum::<usize>()
    }
}
impl Mesh {
    pub(super) fn rounded_refinement_positions(
        &self,
        positions: &[Vec3],
        amount: f32,
        creases: &[[usize; 2]],
        cancel: &impl Fn() -> bool,
    ) -> Result<Vec<Vec3>, String> {
        check_cancel(cancel)?;
        if positions.len() != self.vertices.len()
            || !amount.is_finite()
            || !(0. ..=1.).contains(&amount)
            || positions.iter().any(|&p| !finite(p))
        {
            return Err("Invalid subdivision smoothing input".into());
        }
        let polygons = self.polygons();
        let mut edges = BTreeMap::<[usize; 2], Vec<(usize, bool)>>::new();
        let mut vertex_faces = vec![Vec::new(); positions.len()];
        let mut centers = Vec::with_capacity(polygons.len());
        for (face, p) in polygons.iter().enumerate() {
            if face % 256 == 0 {
                check_cancel(cancel)?;
            }
            centers.push(
                p.vertices
                    .iter()
                    .fold(Vec3::default(), |sum, &i| sum + positions[i])
                    * (1. / p.vertices.len() as f32),
            );
            for &i in &p.vertices {
                vertex_faces[i].push(face);
            }
            for (a, b) in p.edges() {
                edges
                    .entry([a.min(b), a.max(b)])
                    .or_default()
                    .push((face, a < b));
            }
        }
        let creases: BTreeSet<_> = creases.iter().copied().collect();
        let mut starts = Vec::with_capacity(polygons.len());
        let mut corners = 0;
        for p in &polygons {
            starts.push(corners);
            corners += p.vertices.len();
        }
        let mut fan_parent: Vec<_> = (0..corners).collect();
        let mut fan_rank = vec![0u8; corners];
        let corner = |face: usize, vertex: usize| {
            starts[face]
                + polygons[face]
                    .vertices
                    .iter()
                    .position(|&v| v == vertex)
                    .expect("incident polygon vertex")
        };
        let mut neighbors = vec![Vec::new(); positions.len()];
        let mut sharp = vec![Vec::new(); positions.len()];
        let mut edge_positions = BTreeMap::new();
        for (&edge, faces) in &edges {
            check_cancel(cancel)?;
            if faces.len() > 2 || (faces.len() == 2 && faces[0].1 == faces[1].1) {
                return Err("Smooth Divide needs consistently oriented manifold faces. Repair the mesh or turn Smooth off.".into());
            }
            let [a, b] = edge;
            if faces.len() == 2 {
                for vertex in [a, b] {
                    let mut a = fan_root(&mut fan_parent, corner(faces[0].0, vertex));
                    let mut b = fan_root(&mut fan_parent, corner(faces[1].0, vertex));
                    if a != b {
                        if fan_rank[a] < fan_rank[b] {
                            std::mem::swap(&mut a, &mut b);
                        }
                        fan_parent[b] = a;
                        if fan_rank[a] == fan_rank[b] {
                            fan_rank[a] += 1;
                        }
                    }
                }
            }
            neighbors[a].push(b);
            neighbors[b].push(a);
            let hard = faces.len() == 1 || creases.contains(&edge);
            if hard {
                sharp[a].push(b);
                sharp[b].push(a);
            }
            let linear = (positions[a] + positions[b]) * 0.5;
            let rounded = if hard {
                linear
            } else {
                (positions[a] + positions[b] + centers[faces[0].0] + centers[faces[1].0]) * 0.25
            };
            edge_positions.insert(edge, linear * (1. - amount) + rounded * amount);
        }
        let mut result = positions.to_vec();
        for (i, &p) in positions.iter().enumerate() {
            if i % 1024 == 0 {
                check_cancel(cancel)?;
            }
            if let Some(&first) = vertex_faces[i].first() {
                let root = fan_root(&mut fan_parent, corner(first, i));
                if vertex_faces[i]
                    .iter()
                    .any(|&face| fan_root(&mut fan_parent, corner(face, i)) != root)
                {
                    return Err("Smooth Divide cannot join disconnected vertex fans. Split the shared vertex or turn Smooth off.".into());
                }
            }
            let n = neighbors[i].len();
            let rounded = if sharp[i].len() >= 3 || n < 2 {
                p
            } else if sharp[i].len() == 2 {
                (p * 6. + positions[sharp[i][0]] + positions[sharp[i][1]]) * 0.125
            } else {
                let f = vertex_faces[i]
                    .iter()
                    .fold(Vec3::default(), |sum, &face| sum + centers[face])
                    * (1. / vertex_faces[i].len() as f32);
                let r = neighbors[i]
                    .iter()
                    .fold(Vec3::default(), |sum, &j| sum + (p + positions[j]) * 0.5)
                    * (1. / n as f32);
                (f + r * 2. + p * (n as f32 - 3.)) * (1. / n as f32)
            };
            result[i] = p * (1. - amount) + rounded * amount;
        }
        self.refine_topology(cancel, |step| {
            match step {
                RefinementStep::Edge([a, b]) => result.push(edge_positions[&[a.min(b), a.max(b)]]),
                RefinementStep::Center(ids) => result.push(
                    ids.iter()
                        .fold(Vec3::default(), |sum, &i| sum + positions[i])
                        * 0.25,
                ),
                _ => {}
            }
            Ok(())
        })?;
        if result.iter().any(|&p| !finite(p)) {
            return Err("Smooth Divide would produce invalid vertex coordinates".into());
        }
        check_cancel(cancel)?;
        Ok(result)
    }
}

#[cfg(all(test, any(not(feature = "focused-retopology"), feature = "qa-divide")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Material, Primitive, PrimitiveKind,
        texture::{Channel, Texture},
    };
    fn cube() -> Mesh {
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [1; 3];
        let mut m = p.mesh().unwrap();
        assert_eq!(m.vertices.len(), 8);
        m.mask = (0..8).map(|i| (1u32 << i) as f32 / 256.).collect();
        m.materials = (0..8)
            .map(|i| Material::from_srgb([i as f32 / 8., 0.2, 0.5], 0.4, 0.1))
            .collect();
        m.uv = m.unwrap_uv(true, 0.01, &|| false).unwrap();
        m.uv.textures
            .push(Texture::new(Channel::Color, 16, &Material::default()).unwrap());
        m
    }
    fn bits(mesh: &Mesh) -> Vec<[u32; 3]> {
        mesh.vertices
            .iter()
            .map(|p| [p.0.to_bits(), p.1.to_bits(), p.2.to_bits()])
            .collect()
    }
    fn close(a: Vec3, b: Vec3) {
        assert!((a - b).len() < 2e-6, "{a:?} != {b:?}");
    }
    #[test]
    fn unified_divide_off_matches_linear_and_on_preserves_cage_uvs_and_attributes() {
        let m = cube();
        let mut linear = Geometry::new(m.clone());
        linear.subdivide().unwrap();
        let mut off = Geometry::new(m.clone());
        off.divide(0.).unwrap();
        assert_eq!(linear, off);
        let mut smooth = Geometry::new(m.clone());
        smooth.divide(1.).unwrap();
        assert_eq!(smooth.settings.levels(), 2);
        assert_eq!(smooth.settings.lower[0], m);
        assert_eq!(smooth.mesh.triangles, linear.mesh.triangles);
        assert_eq!(smooth.mesh.quads, linear.mesh.quads);
        assert_eq!(smooth.mesh.uv, linear.mesh.uv);
        assert_eq!(smooth.mesh.mask, linear.mesh.mask);
        assert_eq!(smooth.mesh.materials, linear.mesh.materials);
        for (actual, p) in smooth.mesh.vertices[..8].iter().zip(&m.vertices) {
            close(*actual, *p * (5. / 9.));
        }
        let high = smooth.mesh.clone();
        for _ in 0..10 {
            smooth.set_level(1).unwrap();
            assert_eq!(bits(&smooth.mesh), bits(&m));
            smooth.set_level(2).unwrap();
            assert_eq!(bits(&smooth.mesh), bits(&high));
            assert_eq!(smooth.mesh.uv, high.uv);
        }
    }
    #[test]
    fn unified_divide_mixed_levels_and_fine_edits_do_not_drift_on_repeated_navigation() {
        let mut g = Geometry::new(cube());
        g.divide(0.).unwrap();
        g.divide(0.6).unwrap();
        g.divide(0.).unwrap();
        let original = g.settings.lower[0].clone();
        let high = g.mesh.clone();
        for _ in 0..8 {
            g.set_level(1).unwrap();
            assert_eq!(bits(&g.mesh), bits(&original));
            g.set_level(4).unwrap();
            assert_eq!(bits(&g.mesh), bits(&high));
        }
        g.set_level(3).unwrap();
        g.mesh.vertices[0] = g.mesh.vertices[0] + Vec3(0.03, -0.02, 0.01);
        let prefix = g.settings.lower.last().unwrap().vertices.len();
        g.mesh.vertices[prefix + 1].2 += 0.04;
        let edited = g.mesh.clone();
        let coarse = g.settings.lower.last().unwrap().vertices.clone();
        let delta = edited.vertices[0]
            - g.settings.smooth_levels[1]
                .as_ref()
                .unwrap()
                .fine_prefix_reference[0];
        g.set_level(2).unwrap();
        close(g.mesh.vertices[0], coarse[0] + delta);
        let base = g.mesh.clone();
        for _ in 0..8 {
            g.set_level(3).unwrap();
            assert_eq!(bits(&g.mesh), bits(&edited));
            g.set_level(2).unwrap();
            assert_eq!(bits(&g.mesh), bits(&base));
        }
    }
    #[test]
    fn unified_divide_coarse_edits_follow_independent_rounding_oracle_and_keep_fine_detail() {
        let base = cube();
        let old_oracle = base.smooth_subdivide(1., &|| false).unwrap();
        let mut g = Geometry::new(base.clone());
        g.divide(1.).unwrap();
        let count = base.vertices.len();
        g.mesh.vertices[count + 2] = g.mesh.vertices[count + 2] + Vec3(0.02, 0.03, 0.04);
        let detailed = g.mesh.clone();
        g.set_level(1).unwrap();
        g.mesh.vertices[0] = g.mesh.vertices[0] + Vec3(0.1, 0.02, -0.03);
        let new_oracle = g.mesh.smooth_subdivide(1., &|| false).unwrap();
        g.set_level(2).unwrap();
        for (i, &weight) in detailed.mask.iter().enumerate() {
            let j = old_oracle
                .mask
                .iter()
                .position(|w| w.to_bits() == weight.to_bits())
                .unwrap();
            close(
                g.mesh.vertices[i],
                detailed.vertices[i] + (new_oracle.vertices[j] - old_oracle.vertices[j]),
            );
        }
        assert_eq!(g.mesh.uv, detailed.uv);
        assert_eq!(g.mesh.mask, detailed.mask);
        assert_eq!(g.mesh.materials, detailed.materials);
        let result = g.mesh.clone();
        for _ in 0..6 {
            g.set_level(1).unwrap();
            g.set_level(2).unwrap();
            assert_eq!(bits(&g.mesh), bits(&result));
        }
    }
    #[test]
    fn unified_divide_creases_and_amount_match_rounding_rules_on_canonical_topology() {
        let mut m = cube();
        let vertex = 0;
        let mut edges = BTreeSet::new();
        for p in m.polygons() {
            for (a, b) in p.edges() {
                if a == vertex || b == vertex {
                    edges.insert([a.min(b), a.max(b)]);
                }
            }
        }
        m.creases = edges.into_iter().collect();
        let mut g = Geometry::new(m.clone());
        g.divide(1.).unwrap();
        assert_eq!(g.mesh.vertices[vertex], m.vertices[vertex]);
        assert_eq!(g.mesh.creases.len(), m.creases.len() * 2);
        let mut half = Geometry::new(cube());
        half.divide(0.5).unwrap();
        for (actual, p) in half.mesh.vertices[..8].iter().zip(cube().vertices) {
            close(*actual, p * (7. / 9.));
        }
    }
    #[test]
    fn unified_divide_snapshots_cancellation_validation_and_legacy_data_are_safe() {
        let mut g = Geometry::new(cube());
        let initial = g.clone();
        let calls = std::cell::Cell::new(0);
        assert!(
            g.divide_cancellable(1., &|| {
                calls.set(calls.get() + 1);
                calls.get() > 8
            })
            .is_err()
        );
        assert_eq!(g, initial);
        assert!(g.divide(f32::NAN).is_err());
        assert_eq!(g, initial);
        g.divide(1.).unwrap();
        g.mesh.vertices[0].0 += 0.02;
        let before = g.clone();
        let snap = g.settings.snapshot_level(&g.mesh, 1).unwrap();
        let mut explicit = g.clone();
        explicit.set_level(1).unwrap();
        assert_eq!(snap, explicit.mesh);
        assert_eq!(g, before);
        let mut bad = g.settings.clone();
        bad.smooth_levels[0]
            .as_mut()
            .unwrap()
            .coarse_reference
            .pop();
        assert!(bad.validate(&g.mesh).is_err());
        let mut bad = g.settings.clone();
        bad.smooth_levels[0].as_mut().unwrap().fine_prefix_reference[0].0 = f32::NAN;
        assert!(bad.validate(&g.mesh).is_err());
        let mut legacy = Geometry::new(cube());
        legacy.subdivide().unwrap();
        let mut json = serde_json::to_value(&legacy.settings).unwrap();
        json.as_object_mut().unwrap().remove("smooth_levels");
        let settings: MeshSettings = serde_json::from_value(json).unwrap();
        assert!(settings.smooth_levels.is_empty());
        settings.validate(&legacy.mesh).unwrap();
    }
    #[test]
    fn unified_divide_rejects_disconnected_vertex_fans_without_changing_the_source() {
        let mut m = Mesh::starting_sphere();
        m.vertices = vec![
            Vec3(0., 0., 0.),
            Vec3(1., 0., 0.),
            Vec3(0., 1., 0.),
            Vec3(0., 0., 1.),
            Vec3(-1., 0., 0.),
            Vec3(0., -1., 0.),
            Vec3(0., 0., -1.),
        ];
        m.triangles = vec![
            [0, 2, 1],
            [0, 1, 3],
            [0, 3, 2],
            [1, 2, 3],
            [0, 5, 4],
            [0, 4, 6],
            [0, 6, 5],
            [4, 5, 6],
        ];
        m.quads.clear();
        m.mask = vec![0.; 7];
        m.vertex_groups.clear();
        m.polygroups.clear();
        m.hidden_faces.clear();
        m.materials.clear();
        m.uv = Default::default();
        m.validate().unwrap();
        let mut g = Geometry::new(m);
        let before = g.clone();
        assert!(g.divide(1.).unwrap_err().contains("fans"));
        assert_eq!(g, before);
        g.divide(0.).unwrap();
        assert_eq!(g.settings.levels(), 2);
    }
    #[test]
    fn unified_divide_triangle_levels_keep_four_way_refinement_and_cage() {
        let mut m = Mesh::starting_sphere();
        m.vertices = vec![
            Vec3(0., 0., 0.),
            Vec3(1., 0., 0.),
            Vec3(0., 1., 0.),
            Vec3(0., 0., 1.),
        ];
        m.triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
        m.quads.clear();
        m.mask = vec![0.; 4];
        m.vertex_groups.clear();
        m.polygroups.clear();
        m.hidden_faces.clear();
        m.materials.clear();
        m.uv = m.unwrap_uv(true, 0.01, &|| false).unwrap();
        m.validate_closed().unwrap();
        let mut g = Geometry::new(m.clone());
        g.divide(1.).unwrap();
        assert_eq!(g.mesh.triangles.len(), 16);
        assert!(g.mesh.quads.is_empty());
        g.mesh.validate_closed().unwrap();
        let high = g.mesh.clone();
        g.set_level(1).unwrap();
        assert_eq!(bits(&g.mesh), bits(&m));
        g.set_level(2).unwrap();
        assert_eq!(bits(&g.mesh), bits(&high));
    }
    #[test]
    fn unified_divide_retains_the_transition_crease_rule_when_later_marks_change() {
        let mut m = cube();
        let mut edges = BTreeSet::new();
        for p in m.polygons() {
            for (a, b) in p.edges() {
                if a == 0 || b == 0 {
                    edges.insert([a.min(b), a.max(b)]);
                }
            }
        }
        m.creases = edges.into_iter().collect();
        let mut g = Geometry::new(m);
        g.divide(1.).unwrap();
        let before = g.mesh.clone();
        g.set_level(1).unwrap();
        g.mesh.creases.clear();
        let delta = Vec3(0.1, 0.02, 0.03);
        g.mesh.vertices[0] = g.mesh.vertices[0] + delta;
        g.set_level(2).unwrap();
        close(g.mesh.vertices[0], before.vertices[0] + delta);
        g.settings.validate(&g.mesh).unwrap();
        let mut broken = g.settings.clone();
        let edges = g.settings.lower[0].polygon_edges();
        let missing = (0..g.settings.lower[0].vertices.len())
            .flat_map(|a| (a + 1..g.settings.lower[0].vertices.len()).map(move |b| [a, b]))
            .find(|edge| !edges.contains(edge))
            .unwrap();
        broken.smooth_levels[0].as_mut().unwrap().creases = vec![missing];
        assert!(broken.validate(&g.mesh).is_err());
    }
    #[test]
    #[ignore = "manual bounded level-4 smooth Divide and navigation memory review"]
    fn unified_divide_dense_level4_review() {
        let mut mesh = Mesh::starting_sphere();
        mesh.uv = mesh.unwrap_uv(true, 0.01, &|| false).unwrap();
        let original = mesh.clone();
        let mut g = Geometry::new(mesh);
        let start = std::time::Instant::now();
        for _ in 0..3 {
            g.divide(1.).unwrap();
        }
        assert_eq!(g.mesh.vertices.len(), 301058);
        assert_eq!(g.settings.levels(), 4);
        g.settings.validate(&g.mesh).unwrap();
        let high = g.mesh.clone();
        for _ in 0..4 {
            g.set_level(1).unwrap();
            assert_eq!(bits(&g.mesh), bits(&original));
            g.set_level(4).unwrap();
            assert_eq!(bits(&g.mesh), bits(&high));
        }
        println!(
            "vertices={},triangles={},levels={},reference_bytes={},total_ms={:.2}",
            g.mesh.vertices.len(),
            g.mesh.triangles.len(),
            g.settings.levels(),
            g.settings.smooth_reference_bytes(),
            start.elapsed().as_secs_f64() * 1000.
        );
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines().filter(|line| line.starts_with("VmHWM:")) {
                println!("{line}");
            }
        }
    }
}
