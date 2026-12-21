//! Additional base shapes and their shared panel / viewport parameters.
use super::{Mesh, PI, Primitive, PrimitiveKind as K, TAU, Vec3, cube, empty, vertex};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    pub caps: Option<[bool; 2]>,
    pub solid_base: bool,
    pub open_tip: bool,
    pub hole: f32,
    pub rounding: f32,
    pub length: f32,
    pub bend: f32,
    pub wall: f32,
    pub teeth_height: f32,
    pub bore: f32,
    pub tooth_width: f32,
    pub taper: f32,
    pub twist: f32,
    pub profile: [f32; 6],
}
impl Default for Shape {
    fn default() -> Self {
        Self {
            caps: None,
            solid_base: false,
            open_tip: false,
            hole: 0.,
            rounding: 0.26,
            length: 1.4,
            bend: 90.,
            wall: 0.24,
            teeth_height: 0.2,
            bore: 0.32,
            tooth_width: 0.42,
            taper: 1.,
            twist: 0.,
            profile: [0.54, 0.81, 0.86, 0.63, 0.28, 0.35],
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Dial {
    Round,
    Length,
    Bend,
    Tube,
    Teeth,
    Width,
    Taper,
    Twist,
    Key(usize),
}
impl Dial {
    pub fn list(k: K) -> &'static [Self] {
        use Dial::*;
        match k {
            K::RoundedBox => &[Round],
            K::Capsule => &[Length],
            K::Pipe => &[Bend, Tube],
            K::Gear => &[Teeth, Width],
            K::Prism => &[Taper, Twist],
            K::Lathe => &[Key(0), Key(1), Key(2), Key(3), Key(4), Key(5)],
            _ => &[],
        }
    }
    pub fn spec(self) -> (&'static str, f32, f32, &'static str) {
        use Dial::*;
        match self {
            Round => (
                "Corner radius",
                0.01,
                0.98,
                "Round all edges and corners together.",
            ),
            Length => (
                "Straight length",
                0.05,
                4.,
                "Extend the middle between the round ends.",
            ),
            Bend => ("Bend (°)", 0., 270., "Bend a straight pipe into an elbow."),
            Tube => ("Pipe radius", 0.04, 0.75, "Resize the outside of the pipe."),
            Teeth => (
                "Tooth height",
                0.02,
                0.6,
                "Raise teeth above the root circle.",
            ),
            Width => (
                "Tooth width",
                0.12,
                0.72,
                "Widen the flat end of each tooth.",
            ),
            Taper => (
                "Top scale",
                0.05,
                2.,
                "Scale the top polygon relative to the base.",
            ),
            Twist => (
                "Twist (°)",
                -150.,
                150.,
                "Rotate the top around the vertical axis.",
            ),
            Key(i) => (
                ["Foot", "Lower body", "Belly", "Shoulder", "Neck", "Rim"][i],
                0.04,
                1.6,
                "Move this profile point in or out around the lathe axis.",
            ),
        }
    }
    fn field(self, p: &mut Primitive) -> &mut f32 {
        use Dial::*;
        let s = &mut p.shape;
        match self {
            Round => &mut s.rounding,
            Length => &mut s.length,
            Bend => &mut s.bend,
            Tube => &mut p.tube_radius,
            Teeth => &mut s.teeth_height,
            Width => &mut s.tooth_width,
            Taper => &mut s.taper,
            Twist => &mut s.twist,
            Key(i) => &mut s.profile[i],
        }
    }
    pub fn value(self, p: &Primitive) -> f32 {
        use Dial::*;
        let s = &p.shape;
        match self {
            Round => s.rounding,
            Length => s.length,
            Bend => s.bend,
            Tube => p.tube_radius,
            Teeth => s.teeth_height,
            Width => s.tooth_width,
            Taper => s.taper,
            Twist => s.twist,
            Key(i) => s.profile[i],
        }
    }
    pub fn set(self, p: &mut Primitive, v: f32) {
        let (_, min, max, _) = self.spec();
        *self.field(p) = v.clamp(min, max);
    }
    pub fn anchor(self, p: &Primitive) -> Vec3 {
        use Dial::*;
        let s = &p.shape;
        match self {
            Round => Vec3(1., 1., 1.) * (1. - s.rounding * (1. - 1. / 3_f32.sqrt())),
            Length => Vec3(0.55, s.length / 2., 0.),
            Bend => pipe(p, 1., 0., p.tube_radius),
            Tube => pipe(p, 0., 0., p.tube_radius),
            Teeth => Vec3(1. + s.teeth_height, 0., 0.),
            Width => Vec3(0., 0.27, 1. + s.teeth_height),
            Taper => Vec3(
                s.twist.to_radians().cos() * s.taper,
                1.,
                s.twist.to_radians().sin() * s.taper,
            ),
            Twist => {
                let a = s.twist.to_radians() + TAU * (p.segments / 2) as f32 / p.segments as f32;
                Vec3(s.taper * a.cos(), 1., s.taper * a.sin())
            }
            Key(i) => Vec3(s.profile[i], i as f32 * 0.4 - 1., 0.),
        }
    }
}
fn pipe(p: &Primitive, t: f32, a: f32, r: f32) -> Vec3 {
    let bend = p.shape.bend.to_radians();
    let b = (t - 0.5) * bend;
    // Maintain a straight section in the zero-angle limit. The centreline
    // radius always exceeds the tube radius, even for tight elbows.
    let k = if bend == 0. { 0. } else { 1. + 2. / bend };
    let y = if bend == 0. { 2. * t - 1. } else { k * b.sin() };
    Vec3(
        k * (b.cos() - 0.5 * (1. + (bend / 2.).cos())) + r * a.cos() * b.cos(),
        y + r * a.cos() * b.sin(),
        r * a.sin(),
    )
}
impl Primitive {
    pub(crate) fn profile_steps(&self) -> usize {
        let rows = self.rings as usize;
        // Keep side diagonals away from the axis even for triangular prisms.
        if self.kind == K::Lathe {
            rows * 5
        } else {
            rows.max((self.shape.twist.abs() / 30.).ceil() as usize)
                + usize::from(
                    self.shape.twist != 0. && self.cup() && self.shape.solid_base && self.caps()[0],
                )
        }
    }
}
pub(super) fn mesh(p: &Primitive) -> Mesh {
    let s = &p.shape;
    if p.kind == K::RoundedBox {
        let spans = 2 * p.subdivisions + 1;
        let mut m = cube([spans; 3]);
        for v in &mut m.vertices {
            let map = |x: f32| {
                let edge = 1. - s.rounding;
                let core = edge * x.signum();
                (
                    core,
                    core + (x.signum() * (x.abs() * spans as f32 - 1.).max(0.)
                        / (spans - 1) as f32)
                        * s.rounding,
                )
            };
            let (x, u) = map(v.0);
            let (y, w) = map(v.1);
            let (z, q) = map(v.2);
            let core = Vec3(x, y, z);
            *v = core + (Vec3(u, w, q) - core).norm() * s.rounding;
        }
        return m;
    }
    let n = p.segments as usize;
    let rows = p.rings as usize;
    let mut m = empty();
    let ends;
    let mut ring = |y: f32, r: f32, offset: f32| {
        for j in 0..n {
            let a = TAU * j as f32 / n as f32 + offset;
            vertex(&mut m, Vec3(r * a.cos(), y, r * a.sin()));
        }
    };
    match p.kind {
        K::Capsule => {
            let h = s.length * 0.5;
            for sign in [-1., 1.] {
                for j in 0..rows {
                    let i = if sign < 0. { rows - 1 - j } else { j };
                    let a = PI * 0.5 * i as f32 / rows as f32;
                    ring(sign * (h + 0.55 * a.sin()), 0.55 * a.cos(), 0.);
                }
            }
            ends = [Vec3(0., -h - 0.55, 0.), Vec3(0., h + 0.55, 0.)];
        }
        K::Lathe | K::Prism => {
            let steps = p.profile_steps();
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let (r, angle) = if p.kind == K::Prism {
                    // Keep the floor inset within an untwisted strip.
                    let turn = if p.cup() && s.solid_base && p.caps()[0] {
                        i.saturating_sub(1) as f32 / (steps - 1) as f32
                    } else {
                        t
                    };
                    (1. + (s.taper - 1.) * t, s.twist.to_radians() * turn)
                } else {
                    let j = (i / rows).min(4);
                    let u = (i - j * rows) as f32 / rows as f32;
                    (
                        s.profile[j] + (s.profile[j + 1] - s.profile[j]) * u * u * (3. - 2. * u),
                        0.,
                    )
                };
                ring(2. * t - 1., r, angle);
            }
            ends = [Vec3(0., -1., 0.), Vec3(0., 1., 0.)];
        }
        K::Pipe => {
            for inner in [false, true] {
                if inner && p.hole() == 0. {
                    break;
                }
                let r = p.tube_radius * if inner { 1. - s.wall } else { 1. };
                for i in 0..=rows {
                    let t = (if inner { rows - i } else { i }) as f32 / rows as f32;
                    for j in 0..n {
                        vertex(&mut m, pipe(p, t, TAU * j as f32 / n as f32, r));
                    }
                }
            }
            let centers = (p.hole() == 0.).then(|| [pipe(p, 0., 0., 0.), pipe(p, 1., 0., 0.)]);
            return super::openings::rings(m, n, centers, rows + 1, p.caps());
        }
        K::Gear => {
            for inside in [false, true] {
                if inside && p.hole() == 0. {
                    break;
                }
                for i in 0..=rows {
                    let y = 0.54 * (if inside { rows - i } else { i }) as f32 / rows as f32 - 0.27;
                    for j in 0..n {
                        let w = s.tooth_width / 2.;
                        for (phase, high) in
                            [(-w - 0.11, false), (-w, true), (w, true), (w + 0.11, false)]
                        {
                            let a = TAU * (j as f32 + phase) / n as f32;
                            let r = if inside {
                                s.bore
                            } else if high {
                                1. + s.teeth_height
                            } else {
                                1.
                            };
                            vertex(&mut m, Vec3(a.cos() * r, y, a.sin() * r));
                        }
                    }
                }
            }
            let centers = (p.hole() == 0.).then_some([Vec3(0., -0.27, 0.), Vec3(0., 0.27, 0.)]);
            return super::openings::rings(m, n * 4, centers, rows + 1, p.caps());
        }
        _ => unreachable!(),
    }
    if p.kind == K::Capsule {
        super::openings::rings(m, n, Some(ends), 0, [true; 2])
    } else {
        super::openings::profile(p, m, n, ends)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn twisted_triangle_never_crosses_the_axis() {
        let mut p = Primitive::for_kind(K::Prism);
        p.segments = 3;
        p.rings = 2;
        for twist in [-150., 120., 150.] {
            p.shape.twist = twist;
            let m = p.mesh().unwrap();
            for &[a, _, c, _] in &m.quads {
                let mid = (m.vertices[a] + m.vertices[c]) * 0.5;
                assert!(mid.0.hypot(mid.2) > 0.24);
            }
        }
    }
}
