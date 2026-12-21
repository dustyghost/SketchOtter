//! One valve grown from a short hinge towards a curved lip.
use super::{Growth, Mesh, Vec3, empty, vertex};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Valve {
    pub fan: f32,
    pub roundness: f32,
    pub cup: f32,
    pub hinge: f32,
    pub skew: f32,
    pub ribs: u32,
    pub relief: f32,
    pub rings: u32,
    pub ridge: f32,
    pub wall: f32,
}
impl Default for Valve {
    fn default() -> Self {
        Self {
            fan: 112.,
            roundness: 0.72,
            cup: 0.48,
            hinge: 0.32,
            skew: 0.,
            ribs: 14,
            relief: 0.035,
            rings: 8,
            ridge: 0.008,
            wall: 0.065,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ValveControl {
    Fan,
    Roundness,
    Cup,
    Hinge,
    Skew,
    Ribs,
    Relief,
    Rings,
    Ridge,
    Wall,
}
impl ValveControl {
    pub const ALL: [Self; 10] = [
        Self::Fan,
        Self::Roundness,
        Self::Cup,
        Self::Hinge,
        Self::Skew,
        Self::Ribs,
        Self::Relief,
        Self::Rings,
        Self::Ridge,
        Self::Wall,
    ];
    pub fn spec(self) -> (&'static str, std::ops::RangeInclusive<f32>, &'static str) {
        match self {
            Self::Roundness => (
                "Roundness",
                0. ..=1.,
                "Soften the corners of the fan into a rounded clam",
            ),
            Self::Fan => (
                "Fan angle",
                24. ..=166.,
                "Spread the lip in degrees, from narrow mussel to broad scallop",
            ),
            Self::Cup => (
                "Cupping",
                0. ..=1.2,
                "Raise the dome above the rim. Orbit to see the hollow underside",
            ),
            Self::Hinge => (
                "Hinge width",
                0.06..=1.2,
                "Widen the straight edge where the two halves would meet",
            ),
            Self::Skew => (
                "Asymmetry",
                -0.8..=0.8,
                "Bend growth to the left or right of the hinge",
            ),
            Self::Ribs => (
                "Radial ribs",
                0. ..=32.,
                "Count folds radiating from the hinge. Zero removes them",
            ),
            Self::Relief => (
                "Rib height",
                0. ..=0.12,
                "Raise the folds and scallop the lip when Radial ribs is above zero",
            ),
            Self::Rings => (
                "Growth rings",
                0. ..=24.,
                "Count growth lines across the fan. Zero removes them",
            ),
            Self::Ridge => (
                "Ring height",
                0. ..=0.045,
                "Raise the ridges when Growth rings is above zero",
            ),
            Self::Wall => (
                "Wall thickness",
                0.01..=0.3,
                "Separate the inner and outer surfaces along the local depth axis",
            ),
        }
    }
    pub fn count(self) -> bool {
        matches!(self, Self::Ribs | Self::Rings)
    }
    pub fn value(self, v: &Valve) -> f32 {
        match self {
            Self::Fan => v.fan,
            Self::Roundness => v.roundness,
            Self::Cup => v.cup,
            Self::Hinge => v.hinge,
            Self::Skew => v.skew,
            Self::Ribs => v.ribs as f32,
            Self::Relief => v.relief,
            Self::Rings => v.rings as f32,
            Self::Ridge => v.ridge,
            Self::Wall => v.wall,
        }
    }
    pub fn set(self, v: &mut Valve, value: f32) {
        let (_, range, _) = self.spec();
        let value = value.clamp(*range.start(), *range.end());
        match self {
            Self::Fan => v.fan = value,
            Self::Roundness => v.roundness = value,
            Self::Cup => v.cup = value,
            Self::Hinge => v.hinge = value,
            Self::Skew => v.skew = value,
            Self::Ribs => v.ribs = value.round() as u32,
            Self::Relief => v.relief = value,
            Self::Rings => v.rings = value.round() as u32,
            Self::Ridge => v.ridge = value,
            Self::Wall => v.wall = value,
        }
    }
}
impl Valve {
    pub(super) fn valid(&self) -> bool {
        ValveControl::ALL
            .into_iter()
            .all(|c| c.spec().1.contains(&c.value(self)))
    }
    // Keep enough samples per wave even when dragging a count handle.
    pub(crate) fn spans(&self) -> (usize, usize) {
        (
            (self.ribs as usize * 8).max(48),
            (self.rings as usize * 8).max(32),
        )
    }
    fn surface(&self, g: &Growth, u: f32, t: f32, station: f32, legacy: bool) -> (Vec3, f32) {
        let half = self.fan.to_radians() * 0.5;
        // Pull the two lip corners inward without shrinking the hinge.
        // The angular and radial remapping retains positive area at full rounding.
        let angle = u * half * (1. - 0.27 * self.roundness * t.powi(3));
        let radial = t * (1. - 0.25 * self.roundness * u * u);
        let arc = angle.sin() / half.sin();
        let length = radial * (0.35 + 1.35 * angle.cos());
        let width = (self.hinge * 0.5 + 1.18 * half.sin() * radial)
            * (1. + 0.5 * self.roundness * (PI * length / 1.7).sin());
        // Shear horizontal slices together so skew never folds the fan back.
        // Saved primitive previews are checked vertex for vertex. Keep
        // the exact evaluation order of the original valve when unmodified.
        if legacy {
            let x = width * arc + self.skew * (length / 1.7).powi(2);
            let dome = self.cup * (1. - u * u) * (PI * t).sin();
            let ribs = if self.ribs == 0 {
                0.
            } else {
                -self.relief * t * (PI * self.ribs as f32 * (1. + u)).cos()
            };
            let growth = self.ridge * t * (TAU * self.rings as f32 * t).sin();
            return (
                Vec3(x, 0.85 - length, dome + ribs + growth - self.cup * 0.4),
                ribs + growth,
            );
        }
        let lip = t.powi(12);
        // Transform entire horizontal slices together. Scaling by row t
        // instead can reverse narrow faces where a row curves into the lip.
        let y = length / 1.7;
        let widen = 1. + g.flare * y.powi(5);
        let ears = 1. + g.ears * 2.5 * (1. - y).powi(10);
        let x = width * arc * g.factor(0, y) * widen * ears
            + self.skew * y * y
            + g.offset * 0.5 * (1. - y);
        let progress = if t < g.cup_pos {
            0.5 * t / g.cup_pos
        } else {
            0.5 + 0.5 * (t - g.cup_pos) / (1. - g.cup_pos)
        };
        let dome = self.cup * (1. - u * u) * (PI * progress).sin();
        let (a, _, texture) = g.detail(t, (u + 1.) * 0.5, station, self.ribs, self.rings);
        let (_, b, _) = g.detail(
            t,
            (u + 1.) * 0.5,
            station - 0.25 / self.rings.max(1) as f32,
            self.ribs,
            self.rings,
        );
        let envelope = g.factor(1, t) * (1. - g.fade + g.fade * (PI * t).sin().max(0.));
        let rib = if self.ribs == 0 {
            0.
        } else {
            self.relief * t * (2. * a - envelope)
        };
        let growth = if self.rings == 0 {
            0.
        } else {
            self.ridge * t * (2. * b - envelope)
        };
        let detail = rib + growth + t * texture * 0.25 + lip * g.wave * 0.12 * (u * PI * 8.).cos();
        let teeth = g.teeth * y.powi(3) * 0.024 * (x * PI * 12.).cos();
        (
            Vec3(x, 0.85 - length - teeth, dome + detail - self.cup * 0.4),
            detail,
        )
    }
    pub(super) fn mesh(&self, g: &Growth) -> Result<Mesh, String> {
        let mut mesh = empty();
        let (nx, ny) = self.spans();
        let stride = nx + 1;
        let layer = stride * (ny + 1);
        let legacy = *g == Growth::default();
        let stations = g.stations(ny);
        let mut inside = Vec::with_capacity(layer);
        for (i, &station) in stations.iter().enumerate() {
            let t = i as f32 / ny as f32;
            let wall = if legacy {
                self.wall
            } else {
                self.wall * g.factor(4, t) * (1. + g.lip * t.powi(16) * 3.)
            };
            for j in 0..=nx {
                let (point, detail) =
                    self.surface(g, 2. * j as f32 / nx as f32 - 1., t, station, legacy);
                vertex(&mut mesh, point);
                inside
                    .push(point - Vec3(0., 0., (wall + detail * g.smooth_inside).max(wall * 0.15)));
            }
        }
        for point in inside {
            vertex(&mut mesh, point);
        }
        // Match diagonals on both skins and bridge each perimeter edge once.
        let mut face = |[a, b, c, d]: [usize; 4]| {
            mesh.quads.push([a, b, c, d]);
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        };
        for i in 0..ny {
            for j in 0..nx {
                let a = i * stride + j;
                let b = a + stride;
                let (c, d) = (b + 1, a + 1);
                let [pa, pb, pc, pd] = [a, b, c, d].map(|k| mesh.vertices[k]);
                if (pb - pa).cross(pc - pa).2 <= 0. || (pc - pa).cross(pd - pa).2 <= 0. {
                    return Err(
                        "This would fold the valve. Ease the width curve, hinge or rim settings."
                            .into(),
                    );
                }
                face([a, b, c, d]);
                face([a + layer, d + layer, c + layer, b + layer]);
                for (boundary, x, y) in [
                    (j == 0, a, b),
                    (i + 1 == ny, b, c),
                    (j + 1 == nx, c, d),
                    (i == 0, d, a),
                ] {
                    if boundary {
                        face([y, x, x + layer, y + layer]);
                    }
                }
            }
        }
        if g.pair {
            // Hinge at local Y = 0.85. Reflect the second valve and
            // reverse the surface winding, leaving two separate solids.
            let count = mesh.vertices.len();
            let (sin, cos) = (g.opening.to_radians() * 0.5).sin_cos();
            let floor = mesh
                .vertices
                .iter()
                .map(|v| v.2)
                .fold(f32::INFINITY, f32::min)
                - 0.002;
            for i in 0..count {
                let Vec3(x, y, z) = mesh.vertices[i];
                let p = Vec3(
                    x,
                    0.85 + (y - 0.85) * cos + (z - floor) * sin,
                    (0.85 - y) * sin + (z - floor) * cos.max(0.) + 0.001,
                );
                mesh.vertices[i] = p;
                vertex(&mut mesh, Vec3(p.0, p.1, -p.2));
            }
            for i in 0..mesh.triangles.len() {
                let [a, b, c] = mesh.triangles[i];
                mesh.triangles.push([count + a, count + c, count + b]);
            }
            for i in 0..mesh.quads.len() {
                let [a, b, c, d] = mesh.quads[i];
                mesh.quads
                    .push([count + a, count + d, count + c, count + b]);
            }
        }
        Ok(mesh)
    }
}
