use super::{Adjustment, Axis, Cage, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Tool {
    Lattice,
    Bend,
    Twist,
    Taper,
    Bulge,
    Stretch,
    Shear,
    Flare,
    Pose,
    Curve,
}
use Tool::*;
impl Tool {
    pub const ALL: [Self; 10] = [
        Lattice, Bend, Twist, Taper, Bulge, Stretch, Shear, Flare, Pose, Curve,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Modifier {
    pub cage: Cage,
    pub tool: Tool,
    pub axis: Axis,
    pub mask: bool,
    pub enabled: bool,
    pub safe: bool,
    pub volume: bool,
    pub symmetry: Option<Axis>,
    pub start: f32,
    pub end: f32,
    pub pivot: f32,
    pub feather: f32,
    pub direction: f32,
    pub amount: f32,
    pub n: usize,
    pub offsets: Vec<Vec3>,
    pub curve: [Vec3; 4],
}

impl Modifier {
    pub fn new(cage: Cage, axis: Axis, mask: bool) -> Self {
        Self {
            cage,
            axis,
            mask,
            tool: Bend,
            enabled: true,
            safe: true,
            volume: true,
            symmetry: None,
            start: 0.,
            end: 1.,
            pivot: 0.,
            feather: 0.,
            direction: 0.,
            amount: 0.,
            n: 2,
            offsets: vec![Vec3::default(); 8],
            curve: [Vec3::default(); 4],
        }
    }
    pub fn quick(cage: Cage, edit: Adjustment, mask: bool) -> Self {
        let mut m = Self::new(cage, Axis::Y, mask);
        match edit {
            Adjustment::Pull(i, d) => {
                m.tool = Lattice;
                m.offsets[i] = cage.local_vector(d);
            }
            Adjustment::Bend(a, r) | Adjustment::Twist(a, r) => {
                m.axis = a;
                m.amount = r.to_degrees();
                if matches!(edit, Adjustment::Twist(..)) {
                    m.tool = Twist;
                }
            }
        }
        m
    }
    pub fn length(&self) -> f32 {
        (self.cage.high - self.cage.low).dot(self.axis.vector())
    }
    pub fn center(&self) -> Vec3 {
        (self.cage.low + self.cage.high) * 0.5
    }
    pub fn origin(&self, t: f32) -> Vec3 {
        self.center() + self.axis.vector() * ((t - 0.5) * self.length())
    }
    pub fn toward(&self) -> Vec3 {
        let d = if self.axis == Axis::X {
            Axis::Y
        } else {
            Axis::X
        };
        self.axis.rotate(d.vector(), self.direction.to_radians())
    }
    pub fn bend_limit(&self) -> f32 {
        let d = self.toward();
        let width = (self.cage.high - self.cage.low).dot(Vec3(d.0.abs(), d.1.abs(), d.2.abs()));
        (1.98 * self.length() * (self.end - self.start) / width).to_degrees()
    }
    pub fn limited(&self) -> bool {
        self.tool == Bend && self.amount.abs() > self.bend_limit()
    }
    pub fn control(&self, i: usize) -> Vec3 {
        let n = self.n;
        let span = self.cage.high - self.cage.low;
        self.cage.low
            + Vec3(
                span.0 * (i % n) as f32,
                span.1 * (i / n % n) as f32,
                span.2 * (i / n / n) as f32,
            ) * (1. / (n - 1) as f32)
    }
    pub fn valid(&self) -> bool {
        let s = self.cage.high - self.cage.low;
        (2..=4).contains(&self.n)
            && self.offsets.len() == self.n.pow(3)
            && [
                self.cage.rotation.0,
                self.cage.rotation.1,
                self.cage.rotation.2,
            ]
            .into_iter()
            .all(f32::is_finite)
            && s.0 > 0.
            && s.1 > 0.
            && s.2 > 0.
            && self.start >= 0.
            && self.end <= 1.
            && self.end > self.start
            && (0.0..=1.).contains(&self.pivot)
            && (0.0..=0.5).contains(&self.feather)
    }
    pub fn resize_grid(&mut self, n: usize) {
        // Elevate each tensor-product Bernstein basis one degree at a time.
        while self.n < n {
            let k = self.n;
            let mut offsets = Vec::with_capacity((k + 1).pow(3));
            for i in 0..(k + 1).pow(3) {
                let mut d = Vec3::default();
                for bits in 0..8 {
                    let mut index = 0;
                    let mut weight = 1.;
                    for a in 0..3 {
                        let j = i / (k + 1).pow(a) % (k + 1);
                        let t = j as f32 / k as f32;
                        let prev = bits & (1 << a) != 0;
                        weight *= if prev { t } else { 1. - t };
                        index += k.pow(a)
                            * if prev {
                                j.saturating_sub(1)
                            } else {
                                j.min(k - 1)
                            };
                    }
                    d = d + self.offsets[index] * weight;
                }
                offsets.push(d);
            }
            self.offsets = offsets;
            self.n += 1;
        }
        if n < self.n {
            let old = self.clone();
            self.n = n;
            self.offsets = (0..n.pow(3))
                .map(|i| {
                    let p = self.control(i);
                    old.lattice(p) - p
                })
                .collect();
        }
    }
    fn lattice(&self, p: Vec3) -> Vec3 {
        let v = p - self.cage.low;
        let s = self.cage.high - self.cage.low;
        let basis = |t: f32| {
            let t = t.clamp(0., 1.);
            let u = 1. - t;
            match self.n {
                2 => [u, t, 0., 0.],
                3 => [u * u, 2. * u * t, t * t, 0.],
                _ => [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t],
            }
        };
        let (x, y, z) = (basis(v.0 / s.0), basis(v.1 / s.1), basis(v.2 / s.2));
        let mut q = Vec3::default();
        let n = self.n;
        for (i, &d) in self.offsets.iter().enumerate() {
            q = q + d * (x[i % n] * y[i / n % n] * z[i / n / n]);
        }
        p + q
    }
    pub fn point(&self, p: Vec3) -> Vec3 {
        if !self.enabled || (self.amount == 0. && !matches!(self.tool, Lattice | Curve)) {
            return p;
        }
        if self.cage.rotation == Vec3::default() {
            return self.local_point(p);
        }
        // Rotate the displacement only. A neutral edit must leave vertices bit-exact.
        let local = self.center() + self.cage.local_vector(p - self.center());
        p + self.cage.vector(self.local_point(local) - local)
    }
    fn local_point(&self, p: Vec3) -> Vec3 {
        let Some(a) = self.symmetry else {
            return self.map(p);
        };
        let normal = a.vector();
        let distance = (p - self.center()).dot(normal);
        let mirror = |d: Vec3| d - normal * (2. * d.dot(normal));
        let reflected = p - normal * (2. * distance);
        let delta = self.map(p) - p;
        let other = mirror(self.map(reflected) - reflected);
        // Mirror the positive side, keeping the mid-plane fixed in its normal direction.
        if distance.abs() < 1e-6 {
            p + (delta + other) * 0.5
        } else if distance < 0. {
            p + other
        } else {
            p + delta
        }
    }
    fn map(&self, p: Vec3) -> Vec3 {
        let axis = self.axis.vector();
        let t = (p - self.cage.low).dot(axis) / self.length();
        let range = self.end - self.start;
        let u = (t - self.start) / range;
        if (self.start > 0. && u < 0.) || (self.end < 1. && u > 1.) {
            return p;
        }
        let u = u.clamp(0., 1.);
        let smooth = |v: f32| {
            let x = v.clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let weight = if self.feather > 0. {
            smooth(u.min(1. - u) / self.feather)
        } else {
            1.
        };
        let length = self.length() * range;
        let base = self.origin(self.start + self.pivot * range);
        let h = (p - base).dot(axis);
        let radial = p - base - axis * h;
        let f = h / length;
        let k = self.amount * 0.01;
        let q = match self.tool {
            Lattice => self.lattice(p),
            Twist => p + (radial.rotated(axis, self.amount.to_radians() * f) - radial),
            Bend => {
                let angle = if self.safe && self.limited() {
                    self.bend_limit().copysign(self.amount)
                } else {
                    self.amount
                }
                .to_radians();
                if angle == 0. {
                    return p;
                }
                let d = self.toward();
                let a = angle * f;
                let r = length / angle;
                p + d * (2. * r * (a * 0.5).sin().powi(2))
                    + axis * (r * a.sin() - h)
                    + (radial.rotated(axis.cross(d), a) - radial)
            }
            Taper => p + radial * (k * (u - self.pivot).abs()),
            Flare => p + radial * (k * (u - self.pivot).powi(2)),
            Bulge => p + radial * (k * 4. * u * (1. - u)),
            Stretch => {
                let scale = (1. + k).max(0.01);
                p + axis * (h * (scale - 1.))
                    + radial
                        * (if self.volume {
                            1. / scale.sqrt() - 1.
                        } else {
                            0.
                        })
            }
            Shear => p + self.toward() * (self.amount * f),
            Pose => {
                let progress = if self.pivot == 1. {
                    -f
                } else {
                    f / (1. - self.pivot)
                };
                let a = self.amount.to_radians() * smooth(progress * 3.);
                if a == 0. {
                    p
                } else {
                    base + (p - base).rotated(axis.cross(self.toward()), a)
                }
            }
            Curve => {
                let [a, b, c, d] = self.curve;
                let v = 1. - u;
                let offset =
                    a * (v * v * v) + b * (3. * v * v * u) + c * (3. * v * u * u) + d * (u * u * u);
                let tangent = (axis * length
                    + ((b - a) * (v * v) + (c - b) * (2. * v * u) + (d - c) * (u * u)) * 3.)
                    .norm();
                let cross = axis.cross(tangent);
                let turned = if cross.len() > 1e-6 {
                    radial.rotated(cross.norm(), cross.len().atan2(axis.dot(tangent)))
                } else if axis.dot(tangent) < 0. {
                    radial.rotated(axis.cross(self.toward()), std::f32::consts::PI)
                } else {
                    radial
                };
                p + offset + (turned - radial)
            }
        };
        p + (q - p) * weight
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Stack {
    pub source: Arc<Vec<Vec<Vec3>>>,
    pub edits: Vec<Modifier>,
    pub signature: Vec<u64>,
}
impl Stack {
    pub fn source_bytes(&self) -> usize {
        self.source
            .iter()
            .map(|v| std::mem::size_of_val(v.as_slice()))
            .sum()
    }
    pub fn bytes(&self) -> usize {
        self.source_bytes()
            + self
                .edits
                .iter()
                .map(|m| std::mem::size_of::<Modifier>() + m.offsets.len() * 12)
                .sum::<usize>()
    }
    pub fn evaluate(&self, level: usize, mask: &[f32]) -> Result<Vec<Vec3>, String> {
        let source = self
            .source
            .get(level)
            .filter(|v| v.len() == mask.len())
            .ok_or("Subdivision levels changed")?;
        if self.edits.len() > 64 || !self.edits.iter().all(Modifier::valid) {
            return Err("Invalid deformation or more than 64 modifiers".into());
        }
        let mut out = source.clone();
        for m in self.edits.iter().filter(|m| m.enabled) {
            for (p, &w) in out.iter_mut().zip(mask) {
                let q = m.point(*p);
                *p = if m.mask { *p + (q - *p) * (1. - w) } else { q };
                if ![p.0, p.1, p.2].into_iter().all(f32::is_finite) {
                    return Err("Deformation exceeds coordinate range".into());
                }
            }
        }
        Ok(out)
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn cage_real_bounds_and_bend_safety() {
        for height in [1., 0.1] {
            let mut mesh = crate::sculpt::Mesh::default();
            mesh.vertices
                .extend([Vec3(-0.5, 0., -0.5), Vec3(0.5, height, 0.5)]);
            let c = Cage::fit(&mesh).unwrap();
            let mut m = Modifier::new(c, Axis::Y, false);
            m.tool = Twist;
            m.amount = 90.;
            assert_eq!(m.point(Vec3(0.5, 0., 0.)), Vec3(0.5, 0., 0.));
            assert!((m.point(Vec3(0.5, height, 0.)) - Vec3(0., height, -0.5)).len() < 1e-5);
            m.tool = Bend;
            m.amount = 180.;
            assert!(m.limited());
            assert!(m.point(Vec3(0.5, height * 0.1, 0.)).1 > 0.);
            m.safe = false;
            assert!(m.point(Vec3(0.5, height * 0.1, 0.)).1 < 0.);
        }
    }
    #[test]
    fn cage_modifiers_match_independent_landmarks() {
        let c = Cage {
            rotation: Vec3::default(),
            low: Vec3(-1., 0., -1.),
            high: Vec3(1., 2., 1.),
        };
        let mut m = Modifier::new(c, Axis::Y, false);
        let top = Vec3(1., 2., 0.);
        let mid = Vec3(1., 1., 0.);
        m.amount = 50.;
        for (tool, p, expected) in [
            (Taper, top, Vec3(1.5, 2., 0.)),
            (Flare, mid, Vec3(1.125, 1., 0.)),
            (Bulge, mid, Vec3(1.5, 1., 0.)),
            (Stretch, top, Vec3(1. / 1.5_f32.sqrt(), 3., 0.)),
            (Shear, top, Vec3(51., 2., 0.)),
        ] {
            m.tool = tool;
            assert!((m.point(p) - expected).len() < 1e-5);
        }
        m.pivot = 1.;
        m.amount = 100.;
        for tool in [Taper, Flare] {
            m.tool = tool;
            assert_eq!(m.point(Vec3(1., 0., 0.)), Vec3(2., 0., 0.));
            assert_eq!(m.point(top), top);
        }
        m.tool = Pose;
        m.pivot = 0.5;
        m.amount = 90.;
        assert!((m.point(Vec3(0., 2., 0.)) - mid).len() < 1e-5);
        assert_eq!(m.point(Vec3::default()), Vec3::default());
        m.tool = Curve;
        m.curve = [Vec3(1., 0., 0.); 4];
        assert_eq!(m.point(top), Vec3(2., 2., 0.));
        m.tool = Lattice;
        m.n = 3;
        m.offsets = vec![Vec3::default(); 27];
        m.offsets[13] = Vec3(0., 1., 0.);
        assert_eq!(m.point(Vec3(0., 1., 0.)), Vec3(0., 1.125, 0.));
        m.resize_grid(4);
        assert!((m.point(Vec3(0., 1., 0.)) - Vec3(0., 1.125, 0.)).len() < 1e-5);
        m.offsets = vec![Vec3::default(); 64];
        m.offsets[63] = Vec3(1., 0., 0.);
        m.symmetry = Some(Axis::X);
        assert_eq!(m.point(c.corner(6)), Vec3(-2., 2., 1.));
        m.end = 0.8;
        assert_eq!(m.point(c.corner(6)), c.corner(6));
    }
}
