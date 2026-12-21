//! End treatments for capped profiles. Keep legacy vertex and triangle order
//! when old recipes are loaded so their stored previews still match exactly.
use super::{Mesh, Primitive, PrimitiveKind as K, Vec3, vertex};
impl Primitive {
    pub(crate) fn has_caps(&self) -> bool {
        matches!(
            self.kind,
            K::Cylinder | K::Cone | K::Lathe | K::Prism | K::Gear | K::Pipe | K::Spiral
        )
    }
    pub(crate) fn adjustable_hole(&self) -> bool {
        match self.kind {
            K::Circle => self.filled,
            K::Shell => !self.bivalve,
            K::Spiral => !matches!(
                self.spiral.mode,
                super::SpiralMode::Nut | super::SpiralMode::Washer
            ),
            _ => self.has_caps(),
        }
    }
    pub(crate) fn hole(&self) -> f32 {
        match self.kind {
            K::Pipe => 1. - self.shape.wall,
            K::Gear => self.shape.bore,
            K::Shell if self.growth.hollow && !self.filled => 1. - self.growth.wall,
            K::Shell => 0.,
            _ => self.shape.hole,
        }
    }
    pub(crate) fn hole_limit(&self) -> f32 {
        match self.kind {
            K::Gear => 0.86,
            K::Shell => 0.99,
            _ => 0.97,
        }
    }
    pub(crate) fn set_hole(&mut self, value: f32) {
        let ratio = if value < 0.01 {
            0.
        } else {
            value.min(self.hole_limit())
        };
        match self.kind {
            K::Pipe => self.shape.wall = 1. - ratio,
            K::Gear => self.shape.bore = ratio,
            K::Shell => {
                self.growth.hollow = ratio > 0.;
                if self.growth.hollow {
                    self.filled = false;
                    self.growth.wall = (1. - ratio).max(0.01);
                }
            }
            _ => self.shape.hole = ratio,
        }
    }
    pub(crate) fn caps(&self) -> [bool; 2] {
        self.shape.caps.unwrap_or([self.filled; 2])
    }
    pub(crate) fn cup(&self) -> bool {
        matches!(self.kind, K::Lathe | K::Prism | K::Cone | K::Cylinder) && self.hole() > 0.
    }
    pub(crate) fn cone_top(&self) -> f32 {
        if self.kind == K::Cylinder {
            self.radius
        } else if self.hole() > 0. {
            self.top_radius.max(self.radius * 0.05)
        } else {
            self.top_radius
        }
    }
}

// Closed hollow parts bridge both rims. With either rim disabled retain
// both boundary loops so further modelling can use either edge.
pub(super) fn rings(
    mesh: Mesh,
    n: usize,
    ends: Option<[Vec3; 2]>,
    outer: usize,
    caps: [bool; 2],
) -> Mesh {
    join(mesh, n, ends, outer, caps, false)
}
fn join(
    mut mesh: Mesh,
    n: usize,
    ends: Option<[Vec3; 2]>,
    outer: usize,
    caps: [bool; 2],
    match_inner: bool,
) -> Mesh {
    let rows = mesh.vertices.len() / n;
    for i in 0..rows - usize::from(ends.is_some()) {
        let next = (i + 1) % rows;
        if (next == 0 && !caps[0]) || (next == outer && !caps[1]) {
            continue;
        }
        for j in 0..n {
            let k = (j + 1) % n;
            let (a, b, c, d) = (i * n + j, next * n + j, next * n + k, i * n + k);
            // Reversing row order reverses the diagonal too. Match both
            // skins on twisted sections to keep thin walls from crossing.
            let [a, b, c, d] = if match_inner && i >= outer && next != 0 {
                [b, c, d, a]
            } else {
                [a, b, c, d]
            };
            mesh.quads.push([a, b, c, d]);
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    if let Some(ends) = ends {
        // With an inner layer and a floor, both centre fans close the base.
        // Only the bridge between the two walls is controlled by the top cap.
        let last_cap = if outer > 0 && outer < rows {
            caps[0]
        } else {
            caps[1]
        };
        for (row, center, cap) in [(0, ends[0], caps[0]), (rows - 1, ends[1], last_cap)] {
            if !cap {
                continue;
            }
            let k = vertex(&mut mesh, center);
            for j in 0..n {
                let a = row * n + j;
                let b = row * n + (j + 1) % n;
                mesh.triangles
                    .push(if row == 0 { [k, a, b] } else { [k, b, a] });
            }
        }
    }
    mesh
}

pub(super) fn profile(p: &Primitive, mut mesh: Mesh, n: usize, ends: [Vec3; 2]) -> Mesh {
    let rows = mesh.vertices.len() / n;
    let ratio = p.hole();
    let caps = p.caps();
    if ratio == 0. {
        return rings(mesh, n, Some(ends), rows, caps);
    }
    let floor = p.shape.solid_base && caps[0];
    for i in (0..rows).rev() {
        for j in 0..n {
            let mut v = mesh.vertices[i * n + j];
            if floor && i == 0 {
                // Recess the inside floor into the first strip so a narrow
                // or twisted foot always has positive thickness.
                let next = mesh.vertices[n + j];
                v = v + (next - v) * 0.3;
            }
            vertex(&mut mesh, Vec3(v.0 * ratio, v.1, v.2 * ratio));
        }
    }
    let centers = floor.then(|| [ends[0], Vec3(0., mesh.vertices[rows * n * 2 - n].1, 0.)]);
    join(mesh, n, centers, rows, caps, true)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::{Spiral, SpiralMode};
    #[test]
    fn rims_caps_and_floor() {
        for kind in [K::Lathe, K::Prism, K::Gear, K::Pipe, K::Cylinder, K::Cone] {
            let mut p = Primitive::for_kind(kind);
            p.set_hole(0.);
            p.mesh().unwrap().validate_closed().unwrap();
            p.set_hole(0.7);
            let hole = p.mesh().unwrap();
            hole.validate_closed().unwrap();
            if p.cup() {
                assert!(hole.vertices.iter().all(|v| v.0.hypot(v.2) > 0.));
                p.shape.solid_base = true;
                let cup = p.mesh().unwrap();
                cup.validate_closed().unwrap();
                assert_eq!(cup.vertices.len(), hole.vertices.len() + 2);
                p.shape.caps = Some([true, false]);
                let open = cup.vertices.len();
                let no_rim = p.mesh().unwrap();
                assert_eq!(no_rim.vertices.len(), open);
                assert_eq!(
                    cup.triangles.len() - no_rim.triangles.len(),
                    2 * p.segments as usize
                );
                assert_eq!(
                    no_rim
                        .vertices
                        .iter()
                        .filter(|v| v.0 == 0. && v.2 == 0.)
                        .count(),
                    2
                );
                p.shape.solid_base = false;
            }
            for caps in [[false, true], [true, false], [false, false]] {
                p.shape.caps = Some(caps);
                assert!(
                    p.mesh().unwrap().validate_closed().is_err(),
                    "{kind:?} {caps:?}"
                );
            }
        }
        let mut p = Primitive::for_kind(K::Circle);
        p.set_hole(0.4);
        let m = p.mesh().unwrap();
        assert_eq!(m.quads.len(), p.segments as usize);
        assert!(m.vertices.iter().all(|v| v.len() > 0.39));
    }
    #[test]
    fn prism_inner_diagonals_follow_the_outer_surface() {
        let mut p = Primitive::for_kind(K::Prism);
        p.segments = 3;
        p.rings = 2;
        p.shape.twist = 60.;
        p.set_hole(0.94);
        let m = p.mesh().unwrap();
        let rows = p.profile_steps() + 1;
        let n = p.segments as usize;
        for i in 0..rows - 1 {
            for j in 0..n {
                let [a, _, c, _] = m.quads[i * n + j];
                let [b, _, d, _] = m.quads[(2 * rows - 2 - i) * n + j];
                for (outer, inner) in [(a, b), (c, d)] {
                    let v = m.vertices[outer];
                    assert!((m.vertices[inner] - Vec3(v.0 * 0.94, v.1, v.2 * 0.94)).len() < 1e-5);
                }
            }
        }
    }
    #[test]
    fn opening_sweeps_and_fasteners() {
        let mut p = Primitive::for_kind(K::Shell);
        p.set_hole(0.8);
        p.shape.open_tip = true;
        p.mesh().unwrap().validate_closed().unwrap();
        for mode in [
            SpiralMode::Flat,
            SpiralMode::Spring,
            SpiralMode::Screw,
            SpiralMode::Bolt,
            SpiralMode::Washer,
            SpiralMode::Nut,
        ] {
            let mut p = Primitive::for_kind(K::Spiral);
            *p.spiral = Spiral::new(mode);
            p.spiral.turns = 1.;
            if p.adjustable_hole() {
                p.set_hole(0.45);
            }
            p.mesh().unwrap().validate_closed().unwrap();
            p.shape.caps = Some([true, false]);
            assert!(p.mesh().unwrap().validate_closed().is_err());
        }
    }
}
