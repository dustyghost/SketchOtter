//! Face-corner UV transport through the exact subdivision hierarchy.
use super::*;
use crate::sculpt::uv::{UvMap, edge};

fn mapped(mesh: &Mesh) -> bool {
    mesh.uv.current(mesh) && (0..mesh.triangles.len()).any(|f| mesh.uv.mapped(f))
}
impl MeshSettings {
    pub(crate) fn texture_uv_level(&self, current: &Mesh) -> Option<usize> {
        if current.uv.current(current) {
            return mapped(current).then_some(self.level());
        }
        self.lower
            .iter()
            .enumerate()
            .rev()
            .find(|(_, mesh)| mesh.uv.current(mesh))
            .and_then(|(i, mesh)| mapped(mesh).then_some(i + 1))
    }
}
impl Geometry {
    pub(crate) fn restore_texture_uvs(&mut self, cancel: &impl Fn() -> bool) -> Result<(), String> {
        check_cancel(cancel)?;
        if self.mesh.uv.current(&self.mesh) {
            return Ok(());
        }
        let level = self.settings.texture_uv_level(&self.mesh).ok_or(
            "Generate UVs on this model or a lower subdivision level before capturing paint",
        )?;
        let mut previous = self.settings.lower[level - 1].clone();
        for next in self
            .settings
            .lower
            .iter()
            .skip(level)
            .chain(std::iter::once(&self.mesh))
        {
            let uv = previous.inherited_texture_uv(next, cancel)?;
            previous = next.clone();
            previous.uv = uv;
        }
        check_cancel(cancel)?;
        self.mesh.uv = previous.uv;
        Ok(())
    }
    pub(crate) fn propagate_texture_uvs(
        &mut self,
        cancel: &impl Fn() -> bool,
    ) -> Result<(), String> {
        check_cancel(cancel)?;
        if !self.mesh.uv.current(&self.mesh) {
            return Ok(());
        }
        let mut previous = self.mesh.clone();
        let mut updates = Vec::new();
        for next in self.settings.upper.iter().rev() {
            let uv = if next.uv.current(next) {
                next.uv.clone()
            } else {
                previous.inherited_texture_uv(next, cancel)?
            };
            previous = next.clone();
            previous.uv = uv.clone();
            updates.push(uv);
        }
        check_cancel(cancel)?;
        for (mesh, uv) in self.settings.upper.iter_mut().rev().zip(updates) {
            mesh.uv = uv;
        }
        Ok(())
    }
}
impl Mesh {
    pub(crate) fn inherited_texture_uv(
        &self,
        higher: &Mesh,
        cancel: &impl Fn() -> bool,
    ) -> Result<UvMap, String> {
        check_cancel(cancel)?;
        if !self.uv.current(self) {
            return Ok(UvMap::default());
        }
        self.uv.validate()?;
        self.validate_subdivision_topology(higher, cancel)?;
        let mut result = UvMap {
            textures: self.uv.textures.clone(),
            topology: higher.triangles.clone(),
            ..Default::default()
        };
        let mut lookup = HashMap::new();
        for (f, t) in self.triangles.iter().enumerate() {
            let mut key = *t;
            key.sort_unstable();
            lookup.insert(key, f);
        }
        let mut midpoints = HashMap::new();
        let mut next_vertex = self.vertices.len();
        let mut append = |p: [[f32; 2]; 3], m: [f32; 3], removed: bool| {
            result.corners.push(p);
            if !self.uv.masks.is_empty() {
                result.masks.push(m);
            }
            if !self.uv.removed.is_empty() {
                result.removed.push(removed);
            }
        };
        self.refine_topology(cancel, |step| {
            match step {
                RefinementStep::Edge([a,b]) => {
                    midpoints.insert(edge(a,b), next_vertex); next_vertex += 1;
                }
                RefinementStep::Center(_) => { next_vertex += 1; }
                RefinementStep::Triangles { parent, .. } => {
                    let p = self.uv.corners[parent]; let m = [self.uv.mask(parent,0),self.uv.mask(parent,1),self.uv.mask(parent,2)];
                    let avg = |a:usize,b:usize| [(p[a][0]+p[b][0])*0.5,(p[a][1]+p[b][1])*0.5];
                    let ab=avg(0,1); let bc=avg(1,2); let ca=avg(2,0);
                    let am=(m[0]+m[1])*0.5;let bm=(m[1]+m[2])*0.5;let cm=(m[2]+m[0])*0.5;
                    for (p,m) in [([p[0],ab,ca],[m[0],am,cm]),([ab,p[1],bc],[am,m[1],bm]),([ca,bc,p[2]],[cm,bm,m[2]]),([ab,bc,ca],[am,bm,cm])] { append(p,m,!self.uv.mapped(parent)); }
                }
                RefinementStep::Quads { parent, .. } => {
                    let q=self.quads[parent];
                    let candidates=[[q[0],q[1],q[2]],[q[0],q[2],q[3]],[q[0],q[1],q[3]],[q[1],q[2],q[3]]];
                    let faces:Vec<_>=candidates.iter().filter_map(|t| {let mut k=*t;k.sort_unstable();lookup.get(&k).copied()}).collect();
                    if faces.len()!=2 { return Err("Quad UV inheritance needs exactly two rendering triangles".into()); }
                    let mut p=[None;4];let mut m=[None;4];
                    for &f in &faces { for (c,&vertex) in self.triangles[f].iter().enumerate() {
                        let k=q.iter().position(|&i| i==vertex).unwrap();let uv=self.uv.corners[f][c];let mask=self.uv.mask(f,c);
                        if p[k].is_some_and(|v| v!=uv) || m[k].is_some_and(|v| v!=mask) || self.uv.mapped(f)!=self.uv.mapped(faces[0]) {
                            return Err("A UV seam, mask or removed face crosses a quad diagonal. Triangulate that quad or unwrap its UVs before inheriting this layout".into());
                        }
                        p[k]=Some(uv);m[k]=Some(mask);
                    }}
                    let p=p.map(|v|v.unwrap());let m=m.map(|v|v.unwrap());
                    let average=|a:usize,b:usize|[(p[a][0]+p[b][0])*0.5,(p[a][1]+p[b][1])*0.5];
                    let e=[average(0,1),average(1,2),average(2,3),average(3,0)];
                    let em=[(m[0]+m[1])*0.5,(m[1]+m[2])*0.5,(m[2]+m[3])*0.5,(m[3]+m[0])*0.5];
                    let center=[p.iter().map(|v|v[0]).sum::<f32>()*0.25,p.iter().map(|v|v[1]).sum::<f32>()*0.25];let cm=m.iter().sum::<f32>()*0.25;
                    for (v,w) in [([p[0],e[0],center,e[3]],[m[0],em[0],cm,em[3]]),([e[0],p[1],e[1],center],[em[0],m[1],em[1],cm]),([center,e[1],p[2],e[2]],[cm,em[1],m[2],em[2]]),([e[3],center,e[2],p[3]],[em[3],cm,em[2],m[3]])] {
                        append([v[0],v[1],v[2]],[w[0],w[1],w[2]],!self.uv.mapped(faces[0]));append([v[0],v[2],v[3]],[w[0],w[2],w[3]],!self.uv.mapped(faces[0]));
                    }
                }
            }
            Ok(())
        })?;
        for &[a, b] in &self.uv.seams {
            if let Some(&m) = midpoints.get(&edge(a, b)) {
                result.seams.extend([edge(a, m), edge(m, b)]);
            }
        }
        result.seams.sort_unstable();
        result.seams.dedup();
        result.validate()?;
        check_cancel(cancel)?;
        Ok(result)
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    fn square() -> Mesh {
        let mut m = Mesh::starting_sphere();
        m.vertices = vec![
            Vec3(0., 0., 0.),
            Vec3(1., 0., 0.),
            Vec3(1., 1., 0.),
            Vec3(0., 1., 0.),
        ];
        m.triangles = vec![[0, 1, 2], [0, 2, 3]];
        m.quads = vec![[0, 1, 2, 3]];
        m.mask = vec![0.; 4];
        m.materials.clear();
        m.vertex_groups.clear();
        m.polygroups.clear();
        m.hidden_faces.clear();
        m.uv = UvMap {
            corners: vec![
                [[0., 0.], [1., 0.], [1., 1.]],
                [[0., 0.], [1., 1.], [0., 1.]],
            ],
            topology: m.triangles.clone(),
            seams: vec![[0, 1]],
            ..Default::default()
        };
        m
    }
    #[test]
    fn inherited_uvs_follow_face_geometry_and_keep_masks_seams_and_images() {
        let mut m = square();
        let texture = crate::sculpt::texture::Texture::new(
            crate::sculpt::texture::Channel::Color,
            32,
            &Default::default(),
        )
        .unwrap();
        m.uv.textures.push(texture.clone());
        m.uv.masks = vec![[0., 1., 1.], [0., 1., 0.]];
        let high = m.subdivide().unwrap();
        assert!(high.uv.current(&high));
        assert_eq!(high.uv.textures, vec![texture]);
        for (t, uv) in high.triangles.iter().zip(&high.uv.corners) {
            for (&i, p) in t.iter().zip(uv) {
                assert_eq!(*p, [high.vertices[i].0, high.vertices[i].1]);
            }
        }
        let area: f32 = high
            .uv
            .corners
            .iter()
            .map(|&t| crate::sculpt::uv::area(t) * 0.5)
            .sum();
        assert_eq!(area, 1.);
        assert_eq!(high.uv.seams.len(), 2);
        for (t, masks) in high.triangles.iter().zip(&high.uv.masks) {
            for (&i, &value) in t.iter().zip(masks) {
                assert_eq!(value, high.vertices[i].0);
            }
        }
        let mut triangles = m.clone();
        triangles.quads.clear();
        let tri = triangles.subdivide().unwrap();
        for (t, uv) in tri.triangles.iter().zip(&tri.uv.corners) {
            for (&i, p) in t.iter().zip(uv) {
                assert_eq!(*p, [tri.vertices[i].0, tri.vertices[i].1]);
            }
        }
    }
    #[test]
    fn inherited_quad_uvs_match_reordered_and_alternate_diagonals() {
        for triangles in [vec![[2, 3, 0], [1, 2, 0]], vec![[0, 1, 3], [1, 2, 3]]] {
            let mut m = square();
            m.triangles = triangles;
            m.uv.topology = m.triangles.clone();
            m.uv.corners = m
                .triangles
                .iter()
                .map(|t| t.map(|i| [m.vertices[i].0, m.vertices[i].1]))
                .collect();
            let high = m.subdivide().unwrap();
            for (t, uv) in high.triangles.iter().zip(&high.uv.corners) {
                for (&i, p) in t.iter().zip(uv) {
                    assert_eq!(*p, [high.vertices[i].0, high.vertices[i].1]);
                }
            }
        }
    }
    #[test]
    fn inherited_uvs_reject_quad_internal_discontinuities_and_preserve_triangle_seams() {
        let mut m = square();
        m.uv.corners[1][0] = [0.1, 0.];
        let original = m.clone();
        assert!(m.subdivide().unwrap_err().contains("quad diagonal"));
        assert_eq!(m, original);
        m.quads.clear();
        assert!(m.subdivide().unwrap().uv.current(&m.subdivide().unwrap()));
        let mut m = square();
        m.uv.removed = vec![true, false];
        assert!(m.subdivide().is_err());
        m.uv.removed = vec![true, true];
        assert!(m.subdivide().unwrap().uv.removed.iter().all(|v| *v));
    }
    #[test]
    fn existing_stack_restores_uvs_without_changing_detailed_paint_or_geometry() {
        let low = square();
        let mut high = low.subdivide().unwrap();
        high.uv = UvMap::default();
        high.vertices[4].2 = 0.3;
        high.materials = vec![Default::default(); high.vertices.len()];
        high.materials[4].base_color = [1., 0., 0.];
        let mut g = Geometry::new(high.clone());
        g.settings.lower.push(low);
        assert_eq!(g.settings.texture_uv_level(&g.mesh), Some(1));
        let before = g.clone();
        let calls = std::cell::Cell::new(0);
        assert!(
            g.restore_texture_uvs(&|| {
                calls.set(calls.get() + 1);
                calls.get() > 8
            })
            .is_err()
        );
        assert_eq!(g, before);
        assert!(g.restore_texture_uvs(&|| true).is_err());
        assert_eq!(g, before);
        g.restore_texture_uvs(&|| false).unwrap();
        assert!(g.mesh.uv.current(&g.mesh));
        let mut restored = g.mesh.clone();
        restored.uv = UvMap::default();
        assert_eq!(restored, high);
        let before = g.clone();
        g.restore_texture_uvs(&|| false).unwrap();
        assert_eq!(g, before);
    }
    #[test]
    fn upper_uv_propagation_preserves_independent_layouts_and_is_atomic() {
        let low = square();
        let mut mid = low.subdivide().unwrap();
        for t in &mut mid.uv.corners {
            for p in t {
                p[0] *= 0.5;
            }
        }
        let independent = mid.uv.clone();
        let mut high = mid.subdivide().unwrap();
        high.uv = UvMap::default();
        let mut g = Geometry::new(low);
        g.settings.upper = vec![high, mid];
        let before = g.clone();
        assert!(g.propagate_texture_uvs(&|| true).is_err());
        assert_eq!(g, before);
        g.propagate_texture_uvs(&|| false).unwrap();
        assert_eq!(g.settings.upper[1].uv, independent);
        assert!(
            g.settings.upper[0]
                .uv
                .corners
                .iter()
                .flatten()
                .all(|p| p[0] <= 0.5)
        );
    }
    #[test]
    fn current_removed_mapping_remains_owned_and_does_not_fall_back() {
        let low = square();
        let mut high = low.subdivide().unwrap();
        high.uv.removed = vec![true; high.triangles.len()];
        let mut g = Geometry::new(high);
        g.settings.lower.push(low);
        assert_eq!(g.settings.texture_uv_level(&g.mesh), None);
        let before = g.clone();
        g.restore_texture_uvs(&|| false).unwrap();
        assert_eq!(g, before);
    }
    #[test]
    fn nonaffine_quad_uv_uses_four_corner_center_and_edge_midpoints() {
        let mut m = square();
        let p = [[0., 0.], [1., 0.], [0.75, 0.5], [0., 1.]];
        m.uv.corners = vec![[p[0], p[1], p[2]], [p[0], p[2], p[3]]];
        let high = m.subdivide().unwrap();
        // Geometry indices: four original corners, four edge midpoints, centre.
        let expected = [
            p[0],
            p[1],
            p[2],
            p[3],
            [0.5, 0.],
            [0.875, 0.25],
            [0.375, 0.75],
            [0., 0.5],
            [0.4375, 0.375],
        ];
        assert_ne!(
            expected[8],
            [0.375, 0.25],
            "centre is not the original diagonal midpoint"
        );
        for (triangle, uv) in high.triangles.iter().zip(&high.uv.corners) {
            for (&vertex, point) in triangle.iter().zip(uv) {
                assert_eq!(*point, expected[vertex]);
            }
        }
    }
    #[test]
    fn neighbouring_quads_keep_distinct_face_corner_uvs_at_shared_seam() {
        let mut m = square();
        m.vertices.extend([Vec3(2., 0., 0.), Vec3(2., 1., 0.)]);
        m.mask.extend([0., 0.]);
        m.quads.push([1, 4, 5, 2]);
        m.triangles.extend([[1, 4, 5], [1, 5, 2]]);
        m.uv.topology = m.triangles.clone();
        m.uv.corners = vec![
            [[0., 0.], [0.4, 0.], [0.4, 1.]],
            [[0., 0.], [0.4, 1.], [0., 1.]],
            [[0.6, 0.], [1., 0.], [1., 1.]],
            [[0.6, 0.], [1., 1.], [0.6, 1.]],
        ];
        m.uv.seams = vec![[1, 2]];
        let high = m.subdivide().unwrap();
        let midpoint = high
            .vertices
            .iter()
            .position(|p| *p == Vec3(1., 0.5, 0.))
            .unwrap();
        let values: Vec<_> = high
            .triangles
            .iter()
            .zip(&high.uv.corners)
            .flat_map(|(t, p)| t.iter().zip(p))
            .filter_map(|(&i, &p)| (i == midpoint).then_some(p))
            .collect();
        assert!(values.contains(&[0.4, 0.5]));
        assert!(values.contains(&[0.6, 0.5]));
        assert_eq!(high.uv.seams, vec![edge(1, midpoint), edge(2, midpoint)]);
    }
    #[test]
    fn removed_lower_layout_blocks_recovery_from_older_mapping() {
        let low = square();
        let mut middle = low.subdivide().unwrap();
        middle.uv.removed = vec![true; middle.triangles.len()];
        let mut high = middle.subdivide().unwrap();
        high.uv = UvMap::default();
        let mut g = Geometry::new(high);
        g.settings.lower = vec![low, middle];
        assert_eq!(g.settings.texture_uv_level(&g.mesh), None);
        let before = g.clone();
        assert!(g.restore_texture_uvs(&|| false).is_err());
        assert_eq!(g, before);
    }
}
