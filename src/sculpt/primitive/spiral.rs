//! Coils sweep a cross section. Screws sample a continuous helical radius
//! field on the shaft, so the thread roots never form disconnected parts.
use super::{Mesh, Primitive, Vec3, empty, vertex};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpiralMode {
    Flat,
    Spring,
    Screw,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Thread {
    V,
    Round,
    Trapezoid,
    Square,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Head {
    None,
    Round,
    Hex,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spiral {
    pub mode: SpiralMode,
    pub turns: f32,
    pub start: f32,
    pub end: f32,
    pub wire: f32,
    pub pitch: f32,
    pub phase: f32,
    pub left: bool,
    pub taper: f32,
    pub aspect: f32,
    pub depth: f32,
    pub crest: f32,
    pub starts: u32,
    pub thread: Thread,
    pub tip: f32,
    pub head: Head,
    pub head_size: f32,
    pub head_height: f32,
    pub socket: bool,
}
impl Default for Spiral {
    fn default() -> Self {
        Self::new(SpiralMode::Flat)
    }
}
impl Spiral {
    pub fn new(mode: SpiralMode) -> Self {
        let mut s = Self {
            mode,
            turns: 3.,
            start: 0.16,
            end: 1.,
            wire: 0.075,
            pitch: 0.35,
            phase: 0.,
            left: false,
            taper: 1.,
            aspect: 1.,
            depth: 0.08,
            crest: 0.7,
            starts: 1,
            thread: Thread::V,
            tip: 0.,
            head: Head::Hex,
            head_size: 1.95,
            head_height: 0.26,
            socket: true,
        };
        match mode {
            SpiralMode::Flat => {}
            SpiralMode::Spring => {
                s.start = 0.58;
                s.end = 0.58;
                s.turns = 5.;
                s.wire = 0.10;
            }
            SpiralMode::Screw => {
                s.start = 0.28;
                s.end = 0.28;
                s.turns = 8.;
                s.pitch = 0.22;
            }
        }
        s
    }
    pub(super) fn valid(&self) -> bool {
        (1..=4).contains(&self.starts)
            && SpiralControl::ALL
                .iter()
                .all(|c| c.range().contains(&c.value(self)))
    }
    pub fn spans(&self, p: &Primitive) -> (usize, usize) {
        let rows = (p.segments as f32 * self.turns).ceil() as usize;
        let columns = p.rings as usize;
        if self.mode == SpiralMode::Screw {
            // Resolve sharp profiles and sample every hex corner.
            (
                rows.max((32. * self.turns).ceil() as usize),
                columns.max(36).div_ceil(6) * 6,
            )
        } else {
            (rows.max(4), columns)
        }
    }
    fn thread_height(&self, phase: f32) -> f32 {
        let d = (phase.rem_euclid(1.) - 0.5).abs() * 2. / self.crest;
        match self.thread {
            Thread::V => (1. - d).max(0.),
            Thread::Round => 0.5 + 0.5 * (PI * d.min(1.)).cos(),
            Thread::Trapezoid => ((1. - d) * 1.8).clamp(0., 1.),
            Thread::Square => ((1. - d) * 6.).clamp(0., 1.),
        }
    }
    pub(super) fn mesh(&self, p: &Primitive) -> Mesh {
        let (rows, n) = self.spans(p);
        let mut mesh = empty();
        let mut ends = [Vec3::default(); 2];
        let sign = if self.left { -1. } else { 1. };
        let height = self.turns * self.pitch;
        let screw = self.mode == SpiralMode::Screw;
        for i in 0..=rows {
            let t = i as f32 / rows as f32;
            let theta = self.phase.to_radians() + sign * TAU * t * self.turns;
            let (sin, cos) = theta.sin_cos();
            let radius = self.start + (self.end - self.start) * t;
            let y = (t - 0.5) * height;
            let flat = self.mode == SpiralMode::Flat;
            let (radial, azimuth, axis) = if flat {
                (Vec3(cos, sin, 0.), Vec3(-sin, cos, 0.), Vec3(0., 0., 1.))
            } else {
                (Vec3(cos, 0., -sin), Vec3(-sin, 0., -cos), Vec3(0., 1., 0.))
            };
            let rise = if flat { 0. } else { height };
            let center = if screw {
                axis * y
            } else {
                radial * radius + axis * ((t - 0.5) * rise)
            };
            if i == 0 {
                ends[0] = center;
            }
            if i == rows {
                ends[1] = center;
            }
            let tangent = (radial * (self.end - self.start)
                + azimuth * (sign * TAU * self.turns * radius)
                + axis * rise)
                .norm();
            let binormal = radial.cross(tangent).norm();
            let normal = tangent.cross(binormal);
            for j in 0..n {
                let u = j as f32 / n as f32;
                let (s, c) = (TAU * u).sin_cos();
                let offset = if screw {
                    let phase = t * self.turns + sign * u * self.starts as f32 - self.phase / 360.;
                    let runout = (t.min(1. - t) * self.turns * 2.).min(1.);
                    let point = if self.tip > 0. {
                        0.035 + 0.965 * (t / self.tip).min(1.)
                    } else {
                        1.
                    };
                    Vec3(c, 0., s)
                        * ((radius + self.depth * runout * self.thread_height(phase)) * point)
                } else {
                    (normal * c + binormal * (s * self.aspect))
                        * (self.wire * (1. + (self.taper - 1.) * t))
                };
                vertex(&mut mesh, center + offset);
            }
        }
        if screw && self.head != Head::None {
            let top = height * 0.5;
            let r = self.end * self.head_size;
            let h = self.head_height;
            let mut ring = |y: f32, radius: f32, hex: bool| {
                for j in 0..n {
                    let angle = TAU * j as f32 / n as f32;
                    let scale = if hex {
                        (PI / 6.).cos() / ((angle.rem_euclid(PI / 3.)) - PI / 6.).cos()
                    } else {
                        1.
                    };
                    vertex(
                        &mut mesh,
                        Vec3(
                            angle.cos() * radius * scale,
                            y,
                            angle.sin() * radius * scale,
                        ),
                    );
                }
            };
            let hex = self.head == Head::Hex;
            ring(top, r, hex);
            ring(top + h * 0.88, r, hex);
            ring(top + h, r * 0.93, hex);
            let floor = if self.socket {
                ring(top + h, r * 0.46, true);
                ring(top + h * 0.42, r * 0.46, true);
                top + h * 0.42
            } else {
                top + h
            };
            ends[1] = Vec3(0., floor, 0.);
        }
        let last = mesh.vertices.len() / n - 1;
        for i in 0..last {
            for j in 0..n {
                let a = i * n + j;
                let d = i * n + (j + 1) % n;
                let (b, c) = (a + n, d + n);
                mesh.quads.push([a, b, c, d]);
                mesh.triangles.extend([[a, b, c], [a, c, d]]);
            }
        }
        for (row, center) in [(0, ends[0]), (last, ends[1])] {
            let k = vertex(&mut mesh, center);
            for j in 0..n {
                let a = row * n + j;
                let b = row * n + (j + 1) % n;
                mesh.triangles
                    .push(if row == 0 { [k, a, b] } else { [k, b, a] });
            }
        }
        mesh
    }
}
macro_rules! controls{
    ($($name:ident,$field:ident,$label:literal,$min:literal,$max:literal);+ $(;)?)=>{
        #[derive(Clone,Copy,Debug,PartialEq)]
        pub(crate) enum SpiralControl{$($name),+}
        impl SpiralControl{
            pub const ALL:&'static [Self]=&[$(Self::$name),+];
            pub fn label(self)->&'static str{match self{$(Self::$name=>$label),+}}
            pub fn range(self)->std::ops::RangeInclusive<f32>{match self{$(Self::$name=>$min..=$max),+}}
            pub fn value(self,s:&Spiral)->f32{match self{$(Self::$name=>s.$field),+}}
            pub fn set(self,s:&mut Spiral,x:f32){
                let range=self.range();
                let value=x.clamp(*range.start(),*range.end());
                match self{$(Self::$name=>s.$field=value),+}
            }
        }
    }
}
controls! {
    Turns,turns,"Turns",0.25,32.;
    Start,start,"Start radius",0.02,3.;
    End,end,"End radius",0.02,3.;
    Wire,wire,"Wire radius",0.005,0.8;
    Pitch,pitch,"Pitch",0.025,2.;
    Phase,phase,"Phase (°)",0.,360.;
    Taper,taper,"End scale",0.05,4.;
    Aspect,aspect,"Wire aspect",0.1,4.;
    Depth,depth,"Thread depth",0.005,0.6;
    Crest,crest,"Thread width",0.25,1.;
    Tip,tip,"Point length",0.,0.75;
    HeadSize,head_size,"Head radius ×",1.3,4.;
    HeadHeight,head_height,"Head height",0.03,1.5;
}
impl SpiralControl {
    pub fn visible(self, s: &Spiral) -> bool {
        match self {
            Self::Wire | Self::Taper | Self::Aspect => s.mode != SpiralMode::Screw,
            Self::Pitch => s.mode != SpiralMode::Flat,
            Self::Depth | Self::Crest | Self::Tip => s.mode == SpiralMode::Screw,
            Self::HeadSize | Self::HeadHeight => {
                s.mode == SpiralMode::Screw && s.head != Head::None
            }
            _ => true,
        }
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::PrimitiveKind;
    fn closed(p: &Primitive) {
        let m = p.mesh().unwrap();
        m.validate_closed().unwrap();
        let mut volume = 0.;
        for face in &m.triangles {
            let [a, b, c] = face.map(|i| m.vertices[i]);
            assert!((b - a).cross(c - a).len() > 0., "collapsed face {face:?}");
            volume += a.dot(b.cross(c));
        }
        assert!(volume > 0.);
    }
    #[test]
    fn wire_and_screw_profiles_are_closed_and_outward() {
        let mut p = Primitive::for_kind(PrimitiveKind::Spiral);
        for mode in [SpiralMode::Flat, SpiralMode::Spring, SpiralMode::Screw] {
            *p.spiral = Spiral::new(mode);
            closed(&p);
            p.spiral.left = true;
            closed(&p);
        }
        for (profile, head) in [
            (Thread::Round, Head::None),
            (Thread::Square, Head::Round),
            (Thread::Trapezoid, Head::Hex),
        ] {
            p.spiral.thread = profile;
            p.spiral.head = head;
            p.spiral.tip = 0.24;
            p.spiral.starts = 3;
            closed(&p);
        }
        p.spiral.pitch = f32::NAN;
        assert!(p.mesh().is_err());
    }
    #[test]
    fn wide_serrated_valve_and_full_opening() {
        let mut p = Primitive::for_kind(PrimitiveKind::Shell);
        p.bivalve = true;
        p.valve.fan = 166.;
        p.growth.teeth = 1.;
        p.growth.pair = true;
        p.growth.opening = 180.;
        let m = p.mesh().unwrap();
        assert!(m.vertices[..m.vertices.len() / 2].iter().all(|v| v.2 > 0.));
        m.validate_closed().unwrap();
        p.growth.teeth = 0.;
        p.valve.fan = 112.;
        p.growth.curves[0].smooth = false;
        p.growth.curves[0].points[1].factor = 0.65;
        p.growth.curves[0].points[2].factor = 0.3;
        closed(&p);
    }
    #[test]
    fn screw_pitch_and_thread_radius() {
        let mut p = Primitive::for_kind(PrimitiveKind::Spiral);
        *p.spiral = Spiral::new(SpiralMode::Screw);
        let m = p.mesh().unwrap();
        let n = p.spiral.spans(&p).1;
        let a = m.vertices[48 * n];
        let b = m.vertices[96 * n];
        assert!((b.1 - a.1 - p.spiral.pitch).abs() < 1e-5);
        assert!((a.0 - p.spiral.start).abs() < 1e-5);
        assert!((m.vertices[72 * n].0 - a.0 - p.spiral.depth).abs() < 1e-5);
    }
    #[test]
    fn shell_presets_curves_hollow_and_pair() {
        let mut p = Primitive::for_kind(PrimitiveKind::Shell);
        for name in [
            "Nautilus",
            "Ammonite",
            "Whelk",
            "Conch",
            "Turritella",
            "Scallop",
            "Mussel",
            "Clam",
            "Oyster",
        ] {
            p.shell_preset(name);
            if !p.bivalve {
                p.growth.hollow = true;
            }
            closed(&p);
        }
        let single = p.mesh().unwrap();
        p.growth.pair = true;
        let pair = p.mesh().unwrap();
        assert_eq!(pair.vertices.len(), 2 * single.vertices.len());
        closed(&p);
        p.shell_preset("Whelk");
        p.growth.left = true;
        p.growth.curves[0].points[1].factor = 0.7;
        closed(&p);
        p.growth.curves[1].points.clear();
        assert!(p.mesh().is_err());
    }
}
