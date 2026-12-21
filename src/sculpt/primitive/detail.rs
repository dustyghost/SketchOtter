//! Shared shell ornament, aperture and growth profiles.
use super::super::instances::{Thickness, ThicknessMode};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aperture {
    Oval,
    Triangle,
    Teardrop,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Profile {
    Round,
    Point,
    Flat,
    Lean,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub ribs: u32,
    pub relief: f32,
    pub rings: u32,
    pub ridge: f32,
    pub profile: Profile,
    pub width: f32,
    pub sharp: f32,
    pub variation: f32,
    pub bias: f32,
    pub twist: f32,
    pub fade: f32,
    pub noise: f32,
    pub seed: u32,
    pub spines: f32,
    pub flare: f32,
    pub lip: f32,
    pub wave: f32,
    pub smooth_inside: f32,
    pub aperture: Aperture,
    pub rotation: f32,
    pub canal: f32,
    pub hollow: bool,
    pub wall: f32,
    pub left: bool,
    pub pitch_bias: f32,
    pub overlap: f32,
    pub pair: bool,
    pub opening: f32,
    pub ears: f32,
    pub offset: f32,
    pub cup_pos: f32,
    pub teeth: f32,
    pub curves: [Thickness; 5],
}
impl Default for Growth {
    fn default() -> Self {
        Self {
            ribs: 0,
            relief: 0.08,
            rings: 0,
            ridge: 0.07,
            profile: Profile::Round,
            width: 1.,
            sharp: 1.,
            variation: 0.,
            bias: 0.,
            twist: 0.,
            fade: 0.,
            noise: 0.,
            seed: 1,
            spines: 0.,
            flare: 0.,
            lip: 0.,
            wave: 0.,
            smooth_inside: 0.,
            aperture: Aperture::Oval,
            rotation: 0.,
            canal: 0.,
            hollow: false,
            wall: 0.16,
            left: false,
            pitch_bias: 0.,
            overlap: 0.,
            pair: false,
            opening: 55.,
            ears: 0.,
            offset: 0.,
            cup_pos: 0.5,
            teeth: 0.,
            curves: std::array::from_fn(|_| Thickness {
                mode: ThicknessMode::Profile,
                ..Default::default()
            }),
        }
    }
}
impl Growth {
    pub fn valid(&self) -> bool {
        self.ribs <= 24
            && self.rings <= 64
            && self.seed <= 9999
            && [
                self.relief,
                self.ridge,
                self.width,
                self.variation,
                self.fade,
                self.noise,
                self.spines,
                self.flare,
                self.lip,
                self.wave,
                self.smooth_inside,
                self.canal,
                self.wall,
                self.overlap,
                self.ears,
                self.teeth,
            ]
            .into_iter()
            .all(|x| (0. ..=1.).contains(&x))
            && self.wall >= 0.01
            && self.width >= 0.1
            && (0.2..=6.).contains(&self.sharp)
            && (-1. ..=1.).contains(&self.bias)
            && (-3. ..=3.).contains(&self.twist)
            && (-360. ..=360.).contains(&self.rotation)
            && (-1. ..=1.).contains(&self.pitch_bias)
            && (0. ..=180.).contains(&self.opening)
            && (-1. ..=1.).contains(&self.offset)
            && (0.1..=0.9).contains(&self.cup_pos)
            && self
                .curves
                .iter()
                .all(|c| c.mode == ThicknessMode::Profile && c.validate().is_ok())
    }
    pub fn factor(&self, i: usize, t: f32) -> f32 {
        self.curves[i].at(t, false)
    }
    // Integrate local frequency so changing spacing never reverses a ring.
    pub fn stations(&self, steps: usize) -> Vec<f32> {
        let mut x = vec![0.];
        for i in 0..steps {
            let t = (i as f32 + 0.5) / steps as f32;
            x.push(x[i] + (self.bias * (t - 0.5) * 4.).exp() / self.factor(2, t));
        }
        let total = x[steps];
        for s in &mut x {
            *s /= total;
        }
        x
    }
    fn wave_at(&self, phase: f32) -> f32 {
        let x = phase.rem_euclid(1.);
        let y = if self.profile == Profile::Lean {
            if x < 0.8 { x / 0.8 } else { (1. - x) / 0.2 }
        } else {
            1. - (2. * x - 1.).abs()
        };
        let y = ((y - 1.) / self.width + 1.).max(0.);
        let value = match self.profile {
            Profile::Round => (1. - (PI * y).cos()) * 0.5,
            Profile::Flat => (y * 2.).min(1.),
            _ => y,
        };
        value.powf(self.sharp)
    }
    pub fn detail(&self, t: f32, u: f32, station: f32, ribs: u32, rings: u32) -> (f32, f32, f32) {
        let seed = self.seed as f32;
        let twist = self.twist * t * self.factor(3, t);
        let jitter = self.variation * (TAU * u + seed + 4. * t).sin();
        let a = if ribs > 0 {
            self.wave_at((u + twist) * ribs as f32 + 0.32 * jitter)
        } else {
            0.
        };
        let b = if rings > 0 {
            self.wave_at(station * rings as f32 + 0.24 * jitter + 0.5)
        } else {
            0.
        };
        let envelope = (1. - self.fade + self.fade * (PI * t).sin().max(0.))
            * self.factor(1, t)
            * (1. + 0.4 * jitter);
        let texture = self.noise
            * 0.1
            * ((TAU * 9. * u + seed + 17. * t).sin() * (TAU * 4. * u - seed - 41. * t).cos());
        let spikes = self.spines
            * a.powi(4)
            * if rings > 0 {
                b.powi(3)
            } else {
                self.wave_at(t * 9.).powi(3)
            };
        (a * envelope, b * envelope, spikes + texture)
    }
    pub fn spans(&self, p: &super::Primitive) -> (usize, usize) {
        let twist = (self.twist.abs() * self.ribs as f32 * 8.).ceil() as usize;
        let rows = ((p.turns * p.segments as f32).round() as usize)
            .max(self.rings as usize * 8)
            .max(twist);
        let sides = (p.rings as usize).max(self.ribs as usize * 8);
        if self.noise > 0. || self.spines > 0. || self.lip > 0. || self.canal > 0. || self.wave > 0.
        {
            (rows.max(96), sides.max(64))
        } else {
            (rows, sides)
        }
    }
}

impl super::Primitive {
    pub fn shell_preset(&mut self, name: &str) {
        let mut p = Self::for_kind(super::PrimitiveKind::Shell);
        p.center = self.center;
        p.basis = self.basis;
        p.size = self.size;
        p.triangulated = self.triangulated;
        let g = &mut p.growth;
        let v = &mut p.valve;
        match name {
            "Nautilus" => {}
            "Ammonite" => {
                g.rings = 56;
                g.ridge = 0.18;
                g.sharp = 1.6;
                p.axis_distance = 0.1;
            }
            "Conch" => {
                p.turns = 2.5;
                p.drop_per_turn = 1.0;
                g.overlap = 0.30;
                p.aperture = 1.35;
                g.flare = 0.28;
                g.canal = 0.38;
                g.ribs = 7;
                g.rings = 17;
                g.spines = 0.42;
                g.hollow = true;
            }
            "Whelk" => {
                p.turns = 4.;
                p.widening = 2.4;
                p.drop_per_turn = 0.88;
                p.aperture = 1.45;
                g.overlap = 0.62;
                g.aperture = Aperture::Teardrop;
                g.ribs = 12;
                g.rings = 24;
                g.hollow = true;
            }
            "Turritella" => {
                p.turns = 8.;
                p.widening = 1.6;
                p.drop_per_turn = 0.48;
                p.aperture = 1.6;
                g.overlap = 0.59;
                g.ribs = 6;
                g.rings = 48;
                g.hollow = true;
            }
            "Scallop" => {
                p.bivalve = true;
                v.roundness = 0.08;
                g.ears = 0.6;
            }
            "Mussel" => {
                p.bivalve = true;
                v.roundness = 0.9;
                v.fan = 38.;
                v.skew = 0.45;
                v.ribs = 0;
            }
            "Oyster" => {
                p.bivalve = true;
                v.roundness = 1.;
                v.cup = 0.65;
                v.skew = 0.28;
                v.ribs = 0;
                v.rings = 18;
                g.wave = 0.36;
                g.noise = 0.3;
                g.variation = 0.45;
            }
            "Clam" => {
                p.bivalve = true;
                v.roundness = 1.;
                v.fan = 126.;
                v.ribs = 0;
            }
            _ => return,
        }
        *self = p;
    }
}
