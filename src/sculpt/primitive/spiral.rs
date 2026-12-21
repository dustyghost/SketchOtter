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
    Bolt,
    Nut,
    Washer,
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
    Square,
    Countersunk,
    Pan,
    Button,
    Raised,
    Wing,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Drive {
    None,
    Slot,
    Phillips,
    Pozidriv,
    Allen,
    Torx,
    Robertson,
    TriWing,
    Security,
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
    // Pre-drive projects stored a checkbox, ignored for headless screws.
    pub socket: bool,
    pub drive: Option<Drive>,
    pub drive_width: f32,
    pub drive_depth: f32,
    pub rotation: f32,
    pub bevel: f32,
    pub roundness: f32,
    pub angle: f32,
    pub shank: f32,
    pub clearance: f32,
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
            drive: None,
            drive_width: 0.46,
            drive_depth: 0.58,
            rotation: 0.,
            bevel: 0.07,
            roundness: 0.9,
            angle: 90.,
            shank: 0.,
            clearance: 0.025,
        };
        match mode {
            SpiralMode::Flat => {}
            SpiralMode::Spring => {
                s.start = 0.58;
                s.end = 0.58;
                s.turns = 5.;
                s.wire = 0.10;
            }
            SpiralMode::Screw | SpiralMode::Bolt | SpiralMode::Nut | SpiralMode::Washer => {
                s.start = 0.28;
                s.end = 0.28;
                s.turns = 8.;
                s.pitch = 0.22;
                if mode == SpiralMode::Screw {
                    s.tip = 0.10;
                }
                if mode != SpiralMode::Screw {
                    s.drive = Some(Drive::None);
                }
                if mode == SpiralMode::Bolt {
                    s.shank = 0.32;
                }
                if mode == SpiralMode::Nut {
                    s.turns = 2.;
                    s.head_size = 1.55;
                }
                if mode == SpiralMode::Washer {
                    s.head_height = 0.1;
                    s.head_size = 1.8;
                }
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
        if self.mode == SpiralMode::Washer {
            return (1, columns.max(36));
        }
        if self.mode.hardware() {
            let sides = if self.mode.shaft()
                && (self.head == Head::Square
                    || self.rotation != 0.
                    || !matches!(self.drive_kind(), Drive::None | Drive::Allen))
            {
                columns.max(72).div_ceil(12) * 12
            } else {
                columns.max(36).div_ceil(6) * 6
            };
            // Resolve sharp profiles and sample every hex corner.
            (rows.max((32. * self.turns).ceil() as usize), sides)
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
        if matches!(self.mode, SpiralMode::Nut | SpiralMode::Washer) {
            return self.collar(rows, n, p.caps());
        }
        let screw = self.mode.shaft();
        let mut centers = Vec::new();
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
            if !screw && p.hole() > 0. {
                centers.push(center);
            }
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
                    let shank = if self.mode == SpiralMode::Bolt {
                        self.shank
                    } else {
                        0.
                    };
                    let runout = (t.min(1. - t - shank) * self.turns * 2.).clamp(0., 1.);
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
        if screw {
            ends[1] = self.head_mesh(&mut mesh, n, height * 0.5);
        }
        let outer = mesh.vertices.len() / n;
        if p.hole() == 0. {
            return super::openings::rings(mesh, n, Some(ends), outer, p.caps());
        }
        if screw {
            // Keep a straight bore within the narrowest shaft, point or drive.
            let r = mesh
                .vertices
                .iter()
                .map(|v| v.0.hypot(v.2))
                .fold(f32::INFINITY, f32::min)
                * p.hole();
            for center in ends.into_iter().rev() {
                for j in 0..n {
                    let a = TAU * j as f32 / n as f32;
                    vertex(&mut mesh, center + Vec3(r * a.cos(), 0., r * a.sin()));
                }
            }
        } else {
            for (i, &center) in centers.iter().enumerate().rev() {
                for j in 0..n {
                    let v = center + (mesh.vertices[i * n + j] - center) * p.hole();
                    vertex(&mut mesh, v);
                }
            }
        }
        super::openings::rings(mesh, n, None, outer, p.caps())
    }
}
impl SpiralMode {
    pub fn shaft(self) -> bool {
        matches!(self, Self::Screw | Self::Bolt)
    }
    pub fn hardware(self) -> bool {
        self.shaft() || matches!(self, Self::Nut | Self::Washer)
    }
}
impl Spiral {
    pub fn change_mode(&mut self, mode: SpiralMode) {
        if self.mode == mode {
            return;
        }
        let mut next = Self::new(mode);
        if self.mode.hardware() && mode.hardware() {
            next.start = self.start;
            next.end = if mode.shaft() && self.mode.shaft() {
                self.end
            } else {
                self.start
            };
            next.pitch = self.pitch;
            next.left = self.left;
            next.starts = self.starts;
            next.depth = self.depth;
            next.thread = self.thread;
            next.crest = self.crest;
            next.phase = self.phase;
            next.clearance = self.clearance;
        }
        *self = next;
    }
    pub fn drive_kind(&self) -> Drive {
        self.drive
            .unwrap_or(if self.socket && self.head != Head::None {
                Drive::Allen
            } else {
                Drive::None
            })
    }
    pub fn shoulder_rows(&self) -> usize {
        match self.head {
            Head::None => 0,
            Head::Button | Head::Pan | Head::Raised => 10,
            _ => 3,
        }
    }
    fn collar(&self, rows: usize, n: usize, caps: [bool; 2]) -> Mesh {
        let mut m = empty();
        let washer = self.mode == SpiralMode::Washer;
        let half = if washer {
            self.head_height
        } else {
            self.pitch * self.turns
        } * 0.5;
        let core = self.start + self.depth + self.clearance;
        let outer = core * self.head_size;
        let mut ring = |y: f32, r: f32| {
            for j in 0..n {
                let a = TAU * j as f32 / n as f32;
                let d = if washer { r } else { r * polygon(a, 6.) };
                vertex(&mut m, Vec3(d * a.cos(), y, d * a.sin()));
            }
        };
        for (y, r) in [
            (-half, 0.94),
            (-half * 0.82, 1.),
            (half * 0.82, 1.),
            (half, 0.94),
        ] {
            ring(y, outer * r)
        }
        for i in (0..=rows).rev() {
            let t = i as f32 / rows as f32;
            for j in 0..n {
                let u = j as f32 / n as f32;
                let phase = t * self.turns
                    + (if self.left { -1. } else { 1. }) * u * self.starts as f32
                    - self.phase / 360.;
                let r = if washer {
                    core
                } else {
                    self.start + self.clearance + self.depth * self.thread_height(phase)
                };
                let (sin, cos) = (TAU * u).sin_cos();
                vertex(&mut m, Vec3(cos * r, (2. * t - 1.) * half, sin * r));
            }
        }
        super::openings::rings(m, n, None, 4, caps)
    }
    fn head_mesh(&self, mesh: &mut Mesh, n: usize, top: f32) -> Vec3 {
        use Head::*;
        let head = self.head;
        let r = self.end * self.head_size;
        let h = self.head_height;
        let mut ring = |y: f32, radius: f32, outline: Head| {
            for j in 0..n {
                let a = TAU * j as f32 / n as f32;
                let scale = match outline {
                    Hex => polygon(a, 6.),
                    Square => polygon(a, 4.) * 1.15,
                    Wing => 1. + 1.45 * a.cos().powi(8),
                    _ => 1.,
                };
                vertex(
                    mesh,
                    Vec3(a.cos() * radius * scale, y, a.sin() * radius * scale),
                );
            }
        };
        let sink = if matches!(head, Countersunk | Raised) {
            (r - self.end) / (self.angle.to_radians() / 2.).tan()
        } else {
            0.
        };
        let base = top + sink;
        let crown = if head == None { top } else { base + h };
        if head != None {
            ring(base, r, head);
            if matches!(head, Button | Pan | Raised) {
                let rise = match head {
                    Button => 0.85,
                    Pan => 0.45,
                    _ => 0.74,
                } * self.roundness;
                for i in 0..=8 {
                    let a = PI * 0.5 * i as f32 / 8.;
                    ring(
                        base + h * (1. - rise + rise * a.sin()),
                        r * (1. - (1. - a.cos()) * (self.bevel + 0.3 * rise)),
                        head,
                    );
                }
            } else {
                ring(base + h * 0.88, r, head);
                ring(crown, r * (1. - self.bevel), head);
            }
        }
        let drive = self.drive_kind();
        if drive == Drive::None {
            return Vec3(0., crown, 0.);
        }
        // A headless drive must stay inside even a tapered shaft.
        let (radius, floor) = if head == None {
            (
                self.end.min(self.start) * self.drive_width,
                top - 0.2 * top * self.drive_depth,
            )
        } else {
            let limit = match head {
                Button | Pan | Raised => 1. - self.bevel - 0.3 * self.roundness,
                Square => 0.81 * (1. - self.bevel),
                Hex => 0.86 * (1. - self.bevel),
                _ => 1. - self.bevel,
            };
            let floor = if self.drive_depth == 0.58 {
                base + h * 0.42
            } else {
                base + h * (1. - self.drive_depth)
            };
            (r * self.drive_width.min(limit * 0.95), floor)
        };
        for y in [crown, floor] {
            for j in 0..n {
                let a = TAU * j as f32 / n as f32;
                let scale = drive.radius(a - self.rotation.to_radians());
                vertex(
                    mesh,
                    Vec3(a.cos() * radius * scale, y, a.sin() * radius * scale),
                );
            }
        }
        if drive == Drive::Security {
            for y in [floor, crown] {
                for j in 0..n {
                    let a = TAU * j as f32 / n as f32;
                    vertex(
                        mesh,
                        Vec3(a.cos() * radius * 0.23, y, a.sin() * radius * 0.23),
                    );
                }
            }
            Vec3(0., crown, 0.)
        } else {
            Vec3(0., floor, 0.)
        }
    }
}
fn polygon(a: f32, sides: f32) -> f32 {
    let half = PI / sides;
    half.cos() / ((a.rem_euclid(2. * half)) - half).cos()
}
impl Drive {
    fn radius(self, a: f32) -> f32 {
        let arm = |angle: f32, w: f32| (w / angle.sin().abs()).min(1.);
        let cross = |angle: f32| arm(angle, 0.21).max(arm(angle + PI / 2., 0.21));
        match self {
            Self::None => 0.,
            Self::Allen => polygon(a, 6.),
            Self::Slot => arm(a, 0.17),
            Self::Phillips => cross(a),
            Self::Pozidriv => cross(a).max(cross(a + PI / 4.) * 0.63),
            Self::Robertson => polygon(a, 4.),
            Self::Torx | Self::Security => 0.82 + 0.18 * (6. * a).cos(),
            Self::TriWing => {
                let b = (a + PI / 3.).rem_euclid(TAU / 3.) - PI / 3.;
                arm(b, if b < 0. { 0.11 } else { 0.32 }).max(0.35)
            }
        }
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
    Shank,shank,"Shank fraction",0.,0.95;
    Clearance,clearance,"Clearance",0.,0.3;
    HeadSize,head_size,"Head radius ×",1.3,4.;
    HeadHeight,head_height,"Head height",0.03,1.5;
    Bevel,bevel,"Head bevel",0.01,0.22;
    Roundness,roundness,"Roundness",0.1,1.;
    Angle,angle,"Countersink (°)",50.,140.;
    Width,drive_width,"Drive width",0.12,0.78;
    Recess,drive_depth,"Drive depth",0.08,0.9;
    Rotation,rotation,"Drive rotation (°)",0.,360.;
}
impl SpiralControl {
    pub fn visible(self, s: &Spiral) -> bool {
        use SpiralMode::*;
        let head = s.mode.shaft() && s.head != Head::None;
        match self {
            Self::Wire | Self::Taper | Self::Aspect => !s.mode.hardware(),
            Self::Pitch => !matches!(s.mode, Flat | Washer),
            Self::Depth => s.mode.hardware(),
            Self::Crest => s.mode.hardware() && s.mode != Washer,
            Self::Tip => s.mode == Screw,
            Self::Shank => s.mode == Bolt,
            Self::Clearance => matches!(s.mode, Nut | Washer),
            Self::HeadSize => head || matches!(s.mode, Nut | Washer),
            Self::HeadHeight => head || s.mode == Washer,
            Self::Bevel => head,
            Self::Roundness => head && matches!(s.head, Head::Button | Head::Pan | Head::Raised),
            Self::Angle => head && matches!(s.head, Head::Countersunk | Head::Raised),
            Self::Width | Self::Recess | Self::Rotation => {
                s.mode.shaft() && s.drive_kind() != Drive::None
            }
            Self::End => !matches!(s.mode, Nut | Washer),
            Self::Turns | Self::Phase => s.mode != Washer,
            Self::Start => true,
        }
    }
    pub fn title(self, s: &Spiral) -> &'static str {
        match (s.mode, self) {
            (SpiralMode::Nut | SpiralMode::Washer, Self::HeadSize) => "Outer radius ×",
            (SpiralMode::Washer, Self::HeadHeight) => "Thickness",
            (SpiralMode::Nut | SpiralMode::Washer, Self::Start) => "Inner hole",
            _ => self.label(),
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
    #[test]
    fn fastener_combinations_and_forms_are_closed() {
        let mut p = Primitive::for_kind(PrimitiveKind::Spiral);
        *p.spiral = Spiral::new(SpiralMode::Screw);
        p.spiral.turns = 0.5;
        for head in [
            Head::None,
            Head::Round,
            Head::Hex,
            Head::Square,
            Head::Pan,
            Head::Button,
            Head::Countersunk,
            Head::Raised,
            Head::Wing,
        ] {
            p.spiral.head = head;
            let mut signatures = std::collections::HashSet::new();
            for drive in [
                Drive::None,
                Drive::Slot,
                Drive::Phillips,
                Drive::Pozidriv,
                Drive::Allen,
                Drive::Torx,
                Drive::Robertson,
                Drive::TriWing,
                Drive::Security,
            ] {
                p.spiral.drive = Some(drive);
                closed(&p);
                let mesh = p.mesh().unwrap();
                let signature: Vec<_> = mesh
                    .vertices
                    .iter()
                    .rev()
                    .take(180)
                    .map(|v| [v.0.to_bits(), v.1.to_bits(), v.2.to_bits()])
                    .collect();
                assert!(signatures.insert(signature), "{head:?} {drive:?}");
            }
        }
        for kind in [
            PrimitiveKind::Pipe,
            PrimitiveKind::Lathe,
            PrimitiveKind::Prism,
            PrimitiveKind::Gear,
            PrimitiveKind::Capsule,
            PrimitiveKind::RoundedBox,
        ] {
            let mut shape = Primitive::for_kind(kind);
            closed(&shape);
            for &d in super::super::Dial::list(kind) {
                let (_, lo, hi, _) = d.spec();
                d.set(&mut shape, lo);
                closed(&shape);
                let before = shape.mesh().unwrap();
                d.set(&mut shape, hi);
                closed(&shape);
                assert_ne!(shape.mesh().unwrap().vertices, before.vertices);
            }
        }
    }
    #[test]
    fn matching_bolt_nut_and_washer() {
        let mut p = Primitive::for_kind(PrimitiveKind::Spiral);
        *p.spiral = Spiral::new(SpiralMode::Bolt);
        p.spiral.starts = 2;
        p.spiral.left = true;
        p.spiral.pitch = 0.31;
        p.spiral.phase = 37.;
        closed(&p);
        let bolt = p.mesh().unwrap();
        let (rows, n) = p.spiral.spans(&p);
        assert!(
            bolt.vertices[(rows - 12) * n..(rows - 11) * n]
                .iter()
                .all(|v| (v.0.hypot(v.2) - p.spiral.start).abs() < 1e-5)
        );
        p.spiral.change_mode(SpiralMode::Nut);
        assert_eq!(p.spiral.pitch, 0.31);
        closed(&p);
        let nut = p.mesh().unwrap();
        let nr = p.spiral.spans(&p).0;
        for j in 0..n {
            let a = bolt.vertices[(nr / 2) * n + j];
            let b = nut.vertices[(4 + nr / 2) * n + j];
            assert!((b.0.hypot(b.2) - a.0.hypot(a.2) - p.spiral.clearance).abs() < 1e-5);
        }
        p.spiral.change_mode(SpiralMode::Washer);
        closed(&p);
        assert!(
            p.mesh()
                .unwrap()
                .vertices
                .iter()
                .all(|v| v.0.hypot(v.2) > p.spiral.start + p.spiral.depth)
        );
    }
}
