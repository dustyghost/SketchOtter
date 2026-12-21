//! Redistribute vertex positions while constraining surface changes.
use super::*;

impl Mesh {
    // Redistribute dense sampling tangentially after smoothing, or vertices
    // compressed by dragging/pinching. Snake retains its depth; Detail also
    // damps small normal ripples between fresh triangles.
    pub(super) fn relax_surface(
        &mut self,
        brush: &Brush,
        dabs: &[Dab],
        stencils: &[Projection],
        target: f32,
        unmasked_only: bool,
    ) -> bool {
        let protected = self.adaptive_protected_vertices(unmasked_only);
        let mut changed = false;
        let sculptable = self.sculptable_vertices();
        for _ in 0..2 {
            let mut active = vec![false; self.vertices.len()];
            let nearby_faces = self.patch_candidates(brush, dabs);
            for fi in nearby_faces {
                let t = self.triangles[fi];
                if self.in_patch(fi, t, brush, dabs, stencils) {
                    for i in t {
                        active[i] = true;
                    }
                }
            }
            let (normals, sums, counts) =
                self.relaxation_neighborhood(&active, brush.kind == Kind::Smooth);
            let mut moves = vec![Vec3::default(); self.vertices.len()];
            for i in 0..moves.len() {
                if !sculptable[i]
                    || protected[i]
                    || !active[i]
                    || self.mask[i] >= 0.999
                    || counts[i] == 0.
                    || (brush.kind == Kind::Snake
                        && dabs
                            .iter()
                            .any(|dab| (self.vertices[i] - dab.center).len() < dab.radius * 0.35))
                {
                    continue;
                }
                let offset = sums[i] * (1. / counts[i]) - self.vertices[i];
                let tangent = offset - normals[i] * offset.dot(normals[i]);
                let influence = dabs
                    .iter()
                    .map(|dab| {
                        let offset = self.vertices[i] - dab.center;
                        let weight = if brush.kind == Kind::Snake {
                            brush.snake_weight(*dab, offset)
                        } else {
                            brush.weight(
                                offset.dot(dab.right) / dab.radius,
                                offset.dot(dab.up) / dab.radius,
                            )
                        };
                        if brush.kind == Kind::Smooth {
                            weight * brush.dab_pressure(dab) * brush.strength * (1. - self.mask[i])
                        } else {
                            weight
                        }
                    })
                    .fold(0f32, f32::max);
                let motion = if brush.kind == Kind::Detail {
                    // Regularize triangle-scale ridges left by refinement while
                    // keeping most of the incision's normal displacement.
                    tangent + normals[i] * (offset.dot(normals[i]) * 0.3)
                } else {
                    tangent
                };
                moves[i] = motion
                    * if brush.kind == Kind::Smooth {
                        0.5 * influence
                    } else {
                        0.5 * influence * (1. - self.mask[i])
                    };
                let length = moves[i].len();
                if length > target * 0.5 {
                    moves[i] = moves[i] * (target * 0.5 / length);
                }
            }
            self.constrain_surface_moves::<true>(&mut moves);
            for (position, delta) in self.vertices.iter_mut().zip(moves) {
                changed |= delta.len() > 0.;
                *position = *position + delta;
            }
        }
        changed
    }
    pub(super) fn relaxation_neighborhood(
        &self,
        active: &[bool],
        area_weighted: bool,
    ) -> (Vec<Vec3>, Vec<Vec3>, Vec<f32>) {
        let mut normals = vec![Vec3::default(); self.vertices.len()];
        let mut sums = vec![Vec3::default(); self.vertices.len()];
        let mut counts = vec![0.; self.vertices.len()];
        let mut areas = area_weighted.then(|| vec![0.; self.vertices.len()]);
        if let Some(areas) = &mut areas {
            for &[a, b, c] in &self.triangles {
                let area = (self.vertices[b] - self.vertices[a])
                    .cross(self.vertices[c] - self.vertices[a])
                    .len()
                    / 6.;
                areas[a] += area;
                areas[b] += area;
                areas[c] += area;
            }
        }
        // Include all incident faces, even outside the brush. Retain the exact
        // face/addition order used by Mesh::normals and the full neighbor scan.
        for &[a, b, c] in &self.triangles {
            if !active[a] && !active[b] && !active[c] {
                continue;
            }
            let normal =
                (self.vertices[b] - self.vertices[a]).cross(self.vertices[c] - self.vertices[a]);
            for (i, j, k) in [(a, b, c), (b, c, a), (c, a, b)] {
                if active[i] {
                    normals[i] = normals[i] + normal;
                    if let Some(areas) = &areas {
                        sums[i] =
                            sums[i] + self.vertices[j] * areas[j] + self.vertices[k] * areas[k];
                        counts[i] += areas[j] + areas[k];
                    } else {
                        sums[i] = sums[i] + self.vertices[j] + self.vertices[k];
                        counts[i] += 2.;
                    }
                }
            }
        }
        for (i, normal) in normals.iter_mut().enumerate() {
            if active[i] {
                *normal = normal.norm();
            }
        }
        (normals, sums, counts)
    }
    pub(super) fn constrain_surface_moves<const LOCAL: bool>(&self, moves: &mut [Vec3]) {
        // Simultaneous proposals must not invert or flatten any incident face.
        // Later passes only zero proposals, so no additional face can become
        // affected. Preserve face order while avoiding repeated remote scans.
        let affected: Vec<_> = self
            .triangles
            .iter()
            .copied()
            .filter(|t| !LOCAL || t.iter().any(|&i| moves[i].len() != 0.))
            .collect();
        for pass in 0..5 {
            let mut unsafe_vertices = HashSet::new();
            for &t in &affected {
                if t.iter().all(|&i| moves[i].len() == 0.) {
                    continue;
                }
                let [a, b, c] = t.map(|i| self.vertices[i]);
                let [x, y, z] = t.map(|i| self.vertices[i] + moves[i]);
                let old = (b - a).cross(c - a);
                let new = (y - x).cross(z - x);
                if new.len() < old.len() * 0.3 || new.norm().dot(old.norm()) < 0.8 {
                    unsafe_vertices.extend(t);
                }
            }
            if unsafe_vertices.is_empty() {
                break;
            }
            if pass == 4 {
                moves.fill(Vec3::default());
                break;
            }
            for i in unsafe_vertices {
                moves[i] = Vec3::default();
            }
        }
    }
}
