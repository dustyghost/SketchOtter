//! Recover simple closed contours from categorical face assignments. The
//! selection weights alone do not uniquely identify a boundary on a cap.
use super::{Mesh, Options, PathSample};
use std::collections::BTreeMap;

pub(crate) struct GroupRim {
    pub name: String,
    pub samples: Vec<PathSample>,
    pub cap: bool,
    min_angle: f64,
    max_angle: f64,
}

#[derive(PartialEq, Eq)]
pub(crate) enum RimRole {
    Loop,
    Crease,
    Mixed,
    OtherSide,
}

impl RimRole {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Loop => "Loop",
            Self::Crease => "Sharp crease",
            Self::Mixed => "Partly sharp · skipped",
            Self::OtherSide => "Outside mirror source · skipped",
        }
    }
}

impl GroupRim {
    pub fn role(&self, options: &Options) -> RimRole {
        if let Some(axis) = options.symmetry_axis {
            let n = axis.vector();
            if self
                .samples
                .iter()
                .any(|p| (p.position - options.symmetry_center).dot(n) <= 0.)
            {
                return RimRole::OtherSide;
            }
        }
        if options.preserve_sharp {
            if self.min_angle >= options.sharp_angle_degrees {
                return RimRole::Crease;
            }
            if self.max_angle >= options.sharp_angle_degrees {
                return RimRole::Mixed;
            }
        }
        RimRole::Loop
    }
}

impl Mesh {
    pub(crate) fn group_rims(&self) -> Vec<GroupRim> {
        if self.polygroups.is_empty() {
            return Vec::new();
        }
        // Interior edges of a group cancel in opposite pairs. Keep the
        // directed boundary and the normals on both sides for crease tests.
        let mut borders = vec![BTreeMap::new(); self.vertex_groups.len()];
        let mut counts = vec![0; self.vertex_groups.len()];
        for (&id, &f) in self.polygroups.iter().zip(&self.triangles) {
            if id == 0 {
                continue;
            }
            counts[id - 1] += 1;
            let edges = &mut borders[id - 1];
            for k in 0..3 {
                let (i, j) = (f[k], f[(k + 1) % 3]);
                if edges.remove(&(j, i)).is_none() {
                    edges.insert((i, j), ());
                }
            }
        }
        let mut edges = BTreeMap::new();
        for border in &borders {
            if (4..=4096).contains(&border.len()) {
                for &(a, b) in border.keys() {
                    edges.insert((a.min(b), a.max(b)), Vec::new());
                }
            }
        }
        if edges.is_empty() {
            return Vec::new();
        }
        for &f in &self.triangles {
            for k in 0..3 {
                let (i, j) = (f[k], f[(k + 1) % 3]);
                if let Some(pair) = edges.get_mut(&(i.min(j), i.max(j))) {
                    let [a, b, c] = f.map(|i| self.vertices[i]);
                    pair.push((b - a).cross(c - a).norm());
                }
            }
        }
        let normals = self.normals();
        let mut result = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for (id, border) in borders.into_iter().enumerate() {
            let size = border.len();
            if !(4..=4096).contains(&size) {
                continue;
            }
            let mut next: BTreeMap<_, _> = border.keys().copied().collect();
            if next.len() != size {
                continue;
            }
            let start = *next.keys().next().unwrap();
            let mut i = start;
            let mut samples = Vec::new();
            let (mut min_angle, mut max_angle) = (180_f64, 0_f64);
            let mut length = 0.;
            while let Some(j) = next.remove(&i) {
                let [a, b] = edges[&(i.min(j), i.max(j))].as_slice() else {
                    break;
                };
                let angle = f64::from(a.dot(*b)).clamp(-1., 1.).acos().to_degrees();
                min_angle = min_angle.min(angle);
                max_angle = max_angle.max(angle);
                let delta = self.vertices[j] - self.vertices[i];
                let tangent = delta.norm();
                samples.push(PathSample {
                    position: self.vertices[i],
                    normal: normals[i],
                    tangent,
                    binormal: normals[i].cross(tangent),
                    distance: length,
                });
                length += delta.len();
                i = j;
            }
            if i != start || samples.len() != size {
                continue;
            }
            let key: std::collections::BTreeSet<_> =
                border.keys().map(|&(a, b)| (a.min(b), a.max(b))).collect();
            if !seen.insert(key) {
                continue;
            }
            samples.push(PathSample {
                distance: length,
                ..samples[0]
            });
            result.push(GroupRim {
                name: self.vertex_groups[id].name.clone(),
                samples,
                cap: counts[id] + 2 == size,
                min_angle,
                max_angle,
            });
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::{Axis, GroupPurpose, Primitive, PrimitiveKind, VertexGroup};

    #[test]
    fn group_rims_use_face_labels_once_and_respect_crease_and_mirror() {
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [1; 3];
        let mut m = p.mesh().unwrap();
        m.vertex_groups = (1..=2)
            .map(|id| VertexGroup {
                purpose: GroupPurpose::Selection,
                name: id.to_string(),
                visible: true,
                weights: vec![1.; m.vertices.len()],
            })
            .collect();
        assert!(m.group_rims().is_empty());
        // Opposite sides of a single shared contour must not produce two guides.
        m.polygroups = m
            .triangles
            .iter()
            .map(|f| {
                if f.iter().all(|&i| m.vertices[i].0 < 0.) {
                    1
                } else {
                    2
                }
            })
            .collect();
        let rims = m.group_rims();
        assert_eq!(rims.len(), 1);
        let rim = &rims[0];
        assert!(rim.cap);
        assert_eq!(rim.samples.len(), 5);
        assert_eq!(rim.samples[0].position, rim.samples[4].position);
        let mut opt = Options::default();
        assert!(rim.role(&opt) == RimRole::Crease);
        opt.preserve_sharp = false;
        assert!(rim.role(&opt) == RimRole::Loop);
        opt.symmetry_axis = Some(Axis::X);
        assert!(rim.role(&opt) == RimRole::OtherSide);
        m.polygroups = m
            .triangles
            .iter()
            .map(|f| {
                if f.iter().all(|&i| m.vertices[i].0 < 0.)
                    || f.iter().all(|&i| m.vertices[i].0 > 0.)
                {
                    1
                } else {
                    0
                }
            })
            .collect();
        assert!(m.group_rims().is_empty());
    }
}
