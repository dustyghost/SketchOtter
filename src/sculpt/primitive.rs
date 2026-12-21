//! Editable primitive recipes and deterministic, welded triangle generation.
mod bivalve;
mod detail;
mod openings;
mod shapes;
mod spiral;
use super::{Mesh, Transform, Vec3};
pub use bivalve::Valve;
pub(crate) use bivalve::ValveControl;
pub use detail::{Aperture, Growth, Profile as RidgeProfile};
use serde::{Deserialize, Serialize};
pub(crate) use shapes::Dial;
pub use shapes::Shape;
pub(crate) use spiral::SpiralControl;
pub use spiral::{Drive, Head, Spiral, SpiralMode, Thread};
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrimitiveKind {
    Plane,
    Cube,
    Circle,
    UvSphere,
    Icosphere,
    Cylinder,
    Cone,
    Torus,
    Grid,
    Shell,
    Spiral,
    Capsule,
    RoundedBox,
    Pipe,
    Gear,
    Prism,
    Lathe,
}
impl PrimitiveKind {
    pub const ALL: [Self; 17] = [
        Self::Plane,
        Self::Cube,
        Self::Circle,
        Self::UvSphere,
        Self::Icosphere,
        Self::Cylinder,
        Self::Cone,
        Self::Torus,
        Self::Grid,
        Self::Shell,
        Self::Spiral,
        Self::Capsule,
        Self::RoundedBox,
        Self::Pipe,
        Self::Gear,
        Self::Prism,
        Self::Lathe,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Plane => "Plane",
            Self::Cube => "Cube",
            Self::Circle => "Circle",
            Self::UvSphere => "UV sphere",
            Self::Icosphere => "Icosphere",
            Self::Cylinder => "Cylinder",
            Self::Cone => "Cone",
            Self::Torus => "Torus",
            Self::Grid => "Grid",
            Self::Shell => "Shell",
            Self::Spiral => "Spiral",
            Self::Capsule => "Capsule",
            Self::RoundedBox => "Rounded Box",
            Self::Pipe => "Pipe / Elbow",
            Self::Gear => "Gear",
            Self::Prism => "Polygon / Prism",
            Self::Lathe => "Lathe",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Primitive {
    pub kind: PrimitiveKind,
    pub size: Vec3,
    /// Cube spans per axis, plane/grid spans in X/Y, cylinder/cone height spans.
    pub divisions: [u32; 3],
    pub segments: u32,
    pub rings: u32,
    pub subdivisions: u32,
    pub radius: f32,
    pub top_radius: f32,
    pub tube_radius: f32,
    pub widening: f32,
    pub axis_distance: f32,
    pub drop_per_turn: f32,
    pub unfurl: f32,
    // Stored relative to natural growth so existing recipes keep their exact profile.
    pub taper: f32,
    pub turns: f32,
    pub aperture: f32,
    pub bivalve: bool,
    pub valve: Valve,
    pub spiral: Box<Spiral>,
    pub shape: Box<Shape>,
    pub growth: Box<Growth>,
    pub filled: bool,
    pub triangulated: bool,
    pub center: Vec3,
    /// Affine placement preserves world/Action Line edits when regenerating.
    pub basis: [Vec3; 3],
}
impl Default for Primitive {
    fn default() -> Self {
        Self {
            kind: PrimitiveKind::Cube,
            size: Vec3(2., 2., 2.),
            divisions: [8; 3],
            segments: 48,
            rings: 24,
            subdivisions: 3,
            radius: 1.,
            top_radius: 0.,
            tube_radius: 0.25,
            widening: 3.,
            axis_distance: 0.,
            drop_per_turn: 0.,
            unfurl: 0.,
            taper: 0.,
            turns: 3.,
            aperture: 1.,
            bivalve: false,
            valve: Valve::default(),
            spiral: Box::default(),
            shape: Box::default(),
            growth: Box::default(),
            filled: true,
            triangulated: false,
            center: Vec3::default(),
            basis: [Vec3(1., 0., 0.), Vec3(0., 1., 0.), Vec3(0., 0., 1.)],
        }
    }
}
// Keep panel, viewport and saved-recipe bounds in sync. Limit cumulative
// growth to keep the first rings distinct at ordinary model scales.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ShellControl {
    Turns,
    Widening,
    Distance,
    Drop,
    Unfurl,
    Taper,
    Aperture,
}
impl ShellControl {
    pub(crate) fn hint(self) -> &'static str {
        match self {
            Self::Turns => "Coil length before unfurling. Lower widening for more turns",
            Self::Widening => "Growth factor per turn. Reduce turns for faster growth",
            Self::Distance => "Spread the turns away from the axis",
            Self::Drop => "Raise the spire or reverse its direction below zero",
            Self::Unfurl => "Unwind the coil into a straight horn",
            Self::Taper => {
                "0 keeps both ends equally wide, 1 follows coil growth, above 1 narrows the tip"
            }
            Self::Aperture => "Opening height relative to width. 1 gives a round opening",
        }
    }
    pub const ALL: [Self; 7] = [
        Self::Turns,
        Self::Widening,
        Self::Distance,
        Self::Drop,
        Self::Unfurl,
        Self::Taper,
        Self::Aperture,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Turns => "Turns",
            Self::Widening => "Widening / turn",
            Self::Distance => "Axis distance",
            Self::Drop => "Drop / turn",
            Self::Unfurl => "Unfurl",
            Self::Taper => "Taper",
            Self::Aperture => "Mouth aspect",
        }
    }
    pub fn range(self, p: &Primitive) -> std::ops::RangeInclusive<f32> {
        match self {
            Self::Turns => 0.25..=(512_f32.log(p.widening)).min(8.),
            Self::Widening => 1.1..=512_f32.powf(1. / p.turns).min(8.),
            Self::Distance => 0. ..=4.,
            Self::Drop => -6. ..=6.,
            Self::Unfurl => 0. ..=1.,
            Self::Taper => 0. ..=1.9,
            Self::Aperture => 0.2..=3.,
        }
    }
    pub fn value(self, p: &Primitive) -> f32 {
        match self {
            Self::Turns => p.turns,
            Self::Widening => p.widening,
            Self::Distance => p.axis_distance,
            Self::Drop => p.drop_per_turn,
            Self::Unfurl => p.unfurl,
            Self::Taper => p.taper + 1.,
            Self::Aperture => p.aperture,
        }
    }
    pub fn set(self, p: &mut Primitive, value: f32) {
        let range = self.range(p);
        let value = value.clamp(*range.start(), *range.end());
        match self {
            Self::Turns => p.turns = value,
            Self::Widening => p.widening = value,
            Self::Distance => p.axis_distance = value,
            Self::Drop => p.drop_per_turn = value,
            Self::Unfurl => p.unfurl = value,
            Self::Taper => p.taper = value - 1.,
            Self::Aperture => p.aperture = value,
        }
    }
}

impl Primitive {
    pub fn for_kind(kind: PrimitiveKind) -> Self {
        let mut result = Self {
            kind,
            ..Default::default()
        };
        if kind == PrimitiveKind::Plane {
            result.divisions = [1; 3];
        }

        if kind == PrimitiveKind::Shell {
            result.filled = false;
        }
        match kind {
            PrimitiveKind::Prism => {
                result.segments = 6;
                result.rings = 8;
            }
            PrimitiveKind::Gear => {
                result.segments = 16;
                result.rings = 3;
            }
            PrimitiveKind::Lathe => result.rings = 6,
            PrimitiveKind::Capsule => result.rings = 10,
            _ => {}
        }
        result
    }
    pub fn validate(&self) -> Result<(), String> {
        let finite = |p: Vec3| p.0.is_finite() && p.1.is_finite() && p.2.is_finite();
        if !finite(self.size)
            || [self.size.0, self.size.1, self.size.2]
                .iter()
                .any(|v| !(0.01..=100.).contains(v))
            || self.divisions.iter().any(|v| !(1..=128).contains(v))
            || !(3..=256).contains(&self.segments)
            || !(2..=128).contains(&self.rings)
            || !(1..=6).contains(&self.subdivisions)
            || !self.radius.is_finite()
            || !(0.01..=50.).contains(&self.radius)
            || !self.top_radius.is_finite()
            || !(0. ..=50.).contains(&self.top_radius)
            || !self.tube_radius.is_finite()
            || !(0.01..=25.).contains(&self.tube_radius)
            || (self.kind == PrimitiveKind::Torus
                && (self.tube_radius >= self.radius || self.rings < 3))
            || !(1.1..=8.).contains(&self.widening)
            || !(0.25..=8.).contains(&self.turns)
            || self.widening.powf(self.turns) > 512.001
            || !(0. ..=4.).contains(&self.axis_distance)
            || !(-6. ..=6.).contains(&self.drop_per_turn)
            || !(0. ..=1.).contains(&self.unfurl)
            || !(-1. ..=0.9).contains(&self.taper)
            || !(0.2..=3.).contains(&self.aperture)
            || !self.valve.valid()
            || !self.spiral.valid()
            || !(0. ..=0.97).contains(&self.shape.hole)
            || (self.kind == PrimitiveKind::Gear && !(0. ..=0.86).contains(&self.shape.bore))
            || (self.kind == PrimitiveKind::Pipe && !(0.02999..=1.).contains(&self.shape.wall))
            || Dial::list(self.kind).iter().any(|d| {
                let (_, lo, hi, _) = d.spec();
                !(lo..=hi).contains(&d.value(self))
            })
            || (self.kind == PrimitiveKind::Pipe && self.rings < 4)
            || (self.kind == PrimitiveKind::Gear && (self.segments > 96 || self.rings > 32))
            || (self.kind == PrimitiveKind::Lathe && self.rings > 32)
            || !self.growth.valid()
            || (self.kind == PrimitiveKind::Spiral
                && (!(12..=128).contains(&self.segments) || !(6..=96).contains(&self.rings)))
            || (self.kind == PrimitiveKind::Shell && (self.segments < 12 || self.rings < 6))
            || !finite(self.center)
            || self.basis.iter().any(|v| !finite(*v))
        {
            return Err("Invalid primitive dimensions or resolution".into());
        }
        let determinant = self.basis[0].cross(self.basis[1]).dot(self.basis[2]);
        if !determinant.is_finite() || determinant <= 1e-12 {
            return Err("Primitive placement is too small or invalid".into());
        }
        Ok(())
    }
    pub fn control_point(&self, point: Vec3) -> Vec3 {
        let p = point;
        self.center
            + self.basis[0] * (p.0 * self.size.0 * 0.5)
            + self.basis[1] * (p.1 * self.size.1 * 0.5)
            + self.basis[2] * (p.2 * self.size.2 * 0.5)
    }

    pub fn transformed(&self, transform: Transform) -> Result<Self, String> {
        transform.validate()?;
        let mut result = self.clone();
        result.center = transform.point(self.center);
        result.basis = self.basis.map(|v| transform.vector(v));
        result.validate()?;
        Ok(result)
    }
    pub fn mesh(&self) -> Result<Mesh, String> {
        self.validate()?;
        if self.kind == PrimitiveKind::Shell && !self.bivalve && self.growth.hollow {
            let (rows, cols) = self.growth.spans(self);
            if 2 * (rows + 1) * cols + 2 > super::capacity::max_vertices() {
                return Err("Hollow shell exceeds mesh capacity. Reduce Per turn or Sides.".into());
            }
        }
        let mut mesh = match self.kind {
            PrimitiveKind::Cube => cube(self.divisions),
            PrimitiveKind::Plane | PrimitiveKind::Grid => {
                grid(self.divisions[0], self.divisions[1])
            }
            PrimitiveKind::Circle => circle(self.segments, self.radius, self.filled, self.hole()),
            PrimitiveKind::UvSphere => uv_sphere(self.segments, self.rings),

            PrimitiveKind::Icosphere => icosphere(self.subdivisions)?,
            PrimitiveKind::Cylinder | PrimitiveKind::Cone => cylinder(self),
            PrimitiveKind::Spiral => self.spiral.mesh(self),
            PrimitiveKind::Capsule
            | PrimitiveKind::RoundedBox
            | PrimitiveKind::Pipe
            | PrimitiveKind::Gear
            | PrimitiveKind::Prism
            | PrimitiveKind::Lathe => shapes::mesh(self),
            PrimitiveKind::Shell if self.bivalve => self.valve.mesh(&self.growth)?,
            PrimitiveKind::Shell => shell(self),
            PrimitiveKind::Torus => torus(self.segments, self.rings, self.radius, self.tube_radius),
        };

        for vertex in &mut mesh.vertices {
            let p = *vertex;
            let p = Vec3(
                p.0 * self.size.0 * 0.5,
                p.1 * self.size.1 * 0.5,
                p.2 * self.size.2 * 0.5,
            );
            *vertex = self.center + self.basis[0] * p.0 + self.basis[1] * p.1 + self.basis[2] * p.2;
        }
        if self.triangulated {
            mesh.quads.clear();
        }
        mesh.validate()?;
        Ok(mesh)
    }
}
fn empty() -> Mesh {
    Mesh {
        loose_edges: Vec::new(),
        loose_vertices: Vec::new(),
        uv: Default::default(),
        creases: Vec::new(),
        shading_seams: None,
        materials: Vec::new(),
        vertex_groups: Vec::new(),
        hidden_faces: Vec::new(),
        polygroups: Vec::new(),
        quads: Vec::new(),
        vertices: vec![],
        triangles: vec![],
        mask: vec![],
    }
}
fn vertex(mesh: &mut Mesh, p: Vec3) -> usize {
    let index = mesh.vertices.len();
    mesh.vertices.push(p);
    mesh.mask.push(0.);
    index
}
fn triangle(mesh: &mut Mesh, mut indices: [usize; 3], normal: Vec3) {
    let [a, b, c] = indices.map(|i| mesh.vertices[i]);
    if (b - a).cross(c - a).dot(normal) < 0. {
        indices.swap(1, 2);
    }
    mesh.triangles.push(indices);
}
fn quad(mesh: &mut Mesh, indices: [usize; 4], normal: Vec3) {
    let [a, b, c, d] = indices;
    let mut polygon = indices;
    if (mesh.vertices[b] - mesh.vertices[a])
        .cross(mesh.vertices[c] - mesh.vertices[a])
        .dot(normal)
        < 0.
    {
        polygon.swap(1, 3);
    }
    mesh.quads.push(polygon);
    triangle(mesh, [a, b, c], normal);
    triangle(mesh, [a, c, d], normal);
}
fn cube(spans: [u32; 3]) -> Mesh {
    let mut mesh = empty();
    let mut shared = HashMap::new();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for side in [0, spans[axis]] {
            let mut normal = [0.; 3];
            normal[axis] = if side == 0 { -1. } else { 1. };
            for j in 0..spans[v] {
                for i in 0..spans[u] {
                    let mut face = [0; 4];
                    for (corner, (du, dv)) in
                        [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate()
                    {
                        let mut key = [0; 3];
                        key[axis] = side;
                        key[u] = i + du;
                        key[v] = j + dv;
                        face[corner] = *shared.entry(key).or_insert_with(|| {
                            let p = std::array::from_fn::<_, 3, _>(|k| {
                                key[k] as f32 / spans[k] as f32 * 2. - 1.
                            });
                            vertex(&mut mesh, Vec3(p[0], p[1], p[2]))
                        });
                    }
                    quad(&mut mesh, face, Vec3(normal[0], normal[1], normal[2]));
                }
            }
        }
    }
    mesh
}
fn grid(x: u32, y: u32) -> Mesh {
    let mut mesh = empty();
    for j in 0..=y {
        for i in 0..=x {
            vertex(
                &mut mesh,
                Vec3(
                    i as f32 / x as f32 * 2. - 1.,
                    j as f32 / y as f32 * 2. - 1.,
                    0.,
                ),
            );
        }
    }
    for j in 0..y {
        for i in 0..x {
            let a = (j * (x + 1) + i) as usize;
            let b = a + 1;
            let d = a + (x + 1) as usize;
            quad(&mut mesh, [a, b, d + 1, d], Vec3(0., 0., 1.));
        }
    }
    mesh
}
fn circle(n: u32, radius: f32, filled: bool, hole: f32) -> Mesh {
    let mut mesh = empty();
    for i in 0..n {
        let a = TAU * i as f32 / n as f32;
        vertex(&mut mesh, Vec3(radius * a.cos(), radius * a.sin(), 0.));
    }
    if filled && hole > 0. {
        let n = n as usize;
        for j in 0..n {
            let v = mesh.vertices[j] * hole;
            vertex(&mut mesh, v);
        }
        for j in 0..n {
            let k = (j + 1) % n;
            quad(&mut mesh, [j, k, k + n, j + n], Vec3(0., 0., 1.));
        }
    } else if filled {
        let c = vertex(&mut mesh, Vec3::default());
        for i in 0..n {
            triangle(
                &mut mesh,
                [c, i as usize, ((i + 1) % n) as usize],
                Vec3(0., 0., 1.),
            );
        }
    }
    mesh
}
fn uv_sphere(segments: u32, rings: u32) -> Mesh {
    let n = segments as usize;
    let r = rings as usize;
    let mut mesh = empty();
    vertex(&mut mesh, Vec3(0., 1., 0.));
    for j in 1..r {
        let theta = PI * j as f32 / r as f32;
        for i in 0..n {
            let phi = TAU * i as f32 / n as f32;
            vertex(
                &mut mesh,
                Vec3(
                    theta.sin() * phi.cos(),
                    theta.cos(),
                    theta.sin() * phi.sin(),
                ),
            );
        }
    }
    let bottom = vertex(&mut mesh, Vec3(0., -1., 0.));
    for i in 0..n {
        mesh.triangles.push([0, 1 + (i + 1) % n, 1 + i]);
        for j in 0..r - 2 {
            let a = 1 + j * n + i;
            let b = 1 + j * n + (i + 1) % n;
            mesh.quads.push([a, b, b + n, a + n]);
            mesh.triangles.extend([[a, b, a + n], [b, b + n, a + n]]);
        }
        mesh.triangles
            .push([bottom, 1 + (r - 2) * n + i, 1 + (r - 2) * n + (i + 1) % n]);
    }
    mesh
}

fn icosphere(level: u32) -> Result<Mesh, String> {
    let mut mesh = empty();
    let g = (1. + 5f32.sqrt()) * 0.5;
    for p in [
        Vec3(-1., g, 0.),
        Vec3(1., g, 0.),
        Vec3(-1., -g, 0.),
        Vec3(1., -g, 0.),
        Vec3(0., -1., g),
        Vec3(0., 1., g),
        Vec3(0., -1., -g),
        Vec3(0., 1., -g),
        Vec3(g, 0., -1.),
        Vec3(g, 0., 1.),
        Vec3(-g, 0., -1.),
        Vec3(-g, 0., 1.),
    ] {
        vertex(&mut mesh, p.norm());
    }
    for a in 0..12 {
        for b in a + 1..12 {
            for c in b + 1..12 {
                let p = mesh.vertices[a];
                let normal = (mesh.vertices[b] - p).cross(mesh.vertices[c] - p);
                if normal.len() < 1e-5 {
                    continue;
                }
                let mut positive = false;
                let mut negative = false;
                for i in 0..12 {
                    if [a, b, c].contains(&i) {
                        continue;
                    }
                    let d = (mesh.vertices[i] - p).dot(normal);
                    positive |= d > 1e-5;
                    negative |= d < -1e-5;
                }
                if !(positive && negative) {
                    triangle(&mut mesh, [a, b, c], p);
                }
            }
        }
    }
    for _ in 1..level {
        mesh = mesh.subdivide()?;
        for v in &mut mesh.vertices {
            *v = v.norm();
        }
    }
    Ok(mesh)
}
fn cylinder(p: &Primitive) -> Mesh {
    let (n, spans, bottom_radius, top_radius, caps) =
        (p.segments, p.divisions[1], p.radius, p.cone_top(), p.caps());
    let mut mesh = empty();
    let mut rows = Vec::new();
    for j in 0..=spans {
        let t = j as f32 / spans as f32;
        let radius = bottom_radius + (top_radius - bottom_radius) * t;
        let y = t * 2. - 1.;
        if radius <= 1e-7 {
            rows.push(vec![vertex(&mut mesh, Vec3(0., y, 0.))]);
        } else {
            rows.push(
                (0..n)
                    .map(|i| {
                        let a = TAU * i as f32 / n as f32;
                        vertex(&mut mesh, Vec3(radius * a.cos(), y, radius * a.sin()))
                    })
                    .collect::<Vec<_>>(),
            );
        }
    }
    if p.hole() > 0. {
        return openings::profile(p, mesh, n as usize, [Vec3(0., -1., 0.), Vec3(0., 1., 0.)]);
    }
    for j in 0..spans as usize {
        for i in 0..n as usize {
            let next = (i + 1) % n as usize;
            let low = &rows[j];
            let high = &rows[j + 1];
            let a = TAU * (i as f32 + 0.5) / n as f32;
            let normal = Vec3(a.cos(), 0., a.sin());
            if high.len() == 1 {
                triangle(&mut mesh, [low[i], low[next], high[0]], normal);
            } else if low.len() == 1 {
                triangle(&mut mesh, [low[0], high[next], high[i]], normal);
            } else {
                quad(&mut mesh, [low[i], low[next], high[next], high[i]], normal);
            }
        }
    }
    {
        for (j, sign, cap) in [(0, -1., caps[0]), (spans as usize, 1., caps[1])] {
            if !cap {
                continue;
            }
            let row = &rows[j];
            if row.len() == 1 {
                continue;
            }
            let c = vertex(&mut mesh, Vec3(0., sign, 0.));
            for i in 0..n as usize {
                triangle(
                    &mut mesh,
                    [c, row[i], row[(i + 1) % n as usize]],
                    Vec3(0., sign, 0.),
                );
            }
        }
    }
    mesh
}
// Integrate a rotating tangent with exponentially increasing speed. Unfurl
// changes only its angular rate, so even a straight horn retains its length.
fn shell(p: &Primitive) -> Mesh {
    let mut mesh = empty();
    let g = &p.growth;
    let (steps, sides) = g.spans(p);
    let stations = g.stations(steps);
    let k = p.widening.ln();
    let omega = TAU * (1. - p.unfurl);
    let speed = TAU * 0.68 * (1. + p.axis_distance);
    // Leave clearance between adjacent turns at zero axis distance.
    let mouth = 0.64 * (p.widening - 1.) / (p.widening + 1.);
    let path = |turn: f32| {
        let scale = (k * turn).exp();
        let (sin, cos) = (omega * turn).sin_cos();
        let radial = Vec3(cos, sin, 0.);
        let tangent = Vec3(-sin, cos, 0.);
        let xy = (radial * omega + tangent * k) * (speed * scale / (k * k + omega * omega));
        let center = xy + Vec3(0., 0., -p.drop_per_turn * (scale - 1.) / k);
        (center, radial, scale)
    };
    // Centre the path independently of taper and tessellation.
    let (mut low, mut high) = (path(0.).0, path(0.).0);
    let samples = (p.turns * 32.).ceil() as usize;
    for i in 1..=samples {
        let Vec3(x, y, z) = path(-p.turns * i as f32 / samples as f32).0;
        low = Vec3(low.0.min(x), low.1.min(y), low.2.min(z));
        high = Vec3(high.0.max(x), high.1.max(y), high.2.max(z));
    }
    let offset = (low + high) * 0.5;
    // A constant bore would overlap inside a logarithmic spiral. Blend
    // towards an Archimedean spiral with a full diameter of clearance
    // per turn, keeping the mouth fixed. Evaluate (cos(a)-1) via sin² so
    // the curve remains stable as the rotation tends to zero.
    let uniform = (-p.taper).max(0.);
    let mouth_center = path(0.).0;
    let ring = |t: f32| {
        let turn = p.turns * (t - 1.);
        let (center, radial, scale) = path(turn);
        let radius = mouth * scale * (1. - p.taper.max(0.) * (1. - t));
        if uniform == 0. {
            return (center, radial, radius);
        }
        let curl = 1. - p.unfurl;
        let pitch = 2.2 * mouth * (1. + p.axis_distance);
        let r = speed / TAU + pitch * p.turns * t * curl * curl;
        let angle = omega * turn;
        let arc = if curl == 0. {
            Vec3(0., TAU * turn, 0.)
        } else {
            Vec3(-2. * (angle * 0.5).sin().powi(2), radial.1, 0.) * (1. / curl)
        };
        let spiral =
            mouth_center + arc * r + Vec3(pitch * turn * curl, 0., -p.drop_per_turn * turn);
        (
            center * (1. - uniform) + spiral * uniform,
            radial,
            radius * (1. - uniform) + mouth * uniform,
        )
    };
    let legacy = **g == Growth::default();
    let hollow = g.hollow && !p.filled;
    let layer = (steps + 1) * sides;
    let mut centers = Vec::with_capacity(steps + 1);
    for (i, &station) in stations.iter().enumerate() {
        let t = i as f32 / steps as f32;
        let (mut center, radial, radius) = ring(t);
        center.2 *= 1. + 0.9 * g.pitch_bias * t;
        let center = center - offset;
        centers.push(center);
        let rim = t.powi(12);
        let size = radius * g.factor(0, t) * (1. + g.overlap * 0.65);
        let (sr, cr) = (g.rotation.to_radians() * t).sin_cos();
        for j in 0..sides {
            let u = j as f32 / sides as f32;
            let angle = TAU * j as f32 / sides as f32;
            let (sin, cos) = angle.sin_cos();
            if legacy {
                vertex(
                    &mut mesh,
                    center + (radial * cos + Vec3(0., 0., sin * p.aperture)) * radius,
                );
                continue;
            }
            let shape = match g.aperture {
                Aperture::Oval => 1.,
                Aperture::Triangle => {
                    0.5 / ((angle + PI / 3.).rem_euclid(TAU / 3.) - PI / 3.).cos()
                }
                Aperture::Teardrop => 1. - 0.42 * sin,
            };
            let (a, b, texture) = g.detail(t, u, station, g.ribs, g.rings);
            let detail = a * g.relief + b * g.ridge + texture;
            let mouth = 1.
                + g.flare * rim
                + g.lip * t.powi(32)
                + rim
                    * (g.wave * 0.22 * (angle * 7.).cos() + g.canal * 2. * (-sin).max(0.).powi(16));
            let x = cos * cr - sin * p.aperture * sr;
            let z = cos * sr + sin * p.aperture * cr;
            let direction = radial * x + Vec3(0., 0., z);
            vertex(
                &mut mesh,
                center + direction * (size * shape * (mouth + detail)),
            );
        }
    }
    if hollow {
        for (i, &center) in centers.iter().enumerate() {
            let t = i as f32 / steps as f32;
            let thickness = (g.wall * g.factor(4, t) + g.lip * t.powi(32) * 0.35)
                .clamp(0.01, 0.95_f32.max(g.wall));
            for j in 0..sides {
                let u = j as f32 / sides as f32;
                let (a, b, d) = g.detail(t, u, stations[i], g.ribs, g.rings);
                let attenuation = 1. + g.smooth_inside * (a * g.relief + b * g.ridge + d).max(0.);
                let delta = mesh.vertices[i * sides + j] - center;
                let recess = if i == 0 && !p.shape.open_tip {
                    (centers[1] - centers[0]) * 0.35
                } else {
                    Vec3::default()
                };
                vertex(
                    &mut mesh,
                    center + recess + delta * ((1. - thickness) / attenuation),
                );
            }
        }
    }
    let mut face = |[a, b, c, d]: [usize; 4]| {
        mesh.quads.push([a, b, c, d]);
        mesh.triangles.extend([[a, b, c], [a, c, d]]);
    };
    for i in 0..steps {
        for j in 0..sides {
            let a = i * sides + j;
            let d = i * sides + (j + 1) % sides;
            let (b, c) = (a + sides, d + sides);
            face([a, b, c, d]);
            if hollow {
                face([a + layer, d + layer, c + layer, b + layer]);
                if i == 0 && p.shape.open_tip {
                    face([a, d, d + layer, a + layer]);
                }
                if i + 1 == steps {
                    face([c, b, b + layer, c + layer]);
                }
            }
        }
    }
    let mut cap = |row: usize, center: Vec3, reverse: bool| {
        let k = vertex(&mut mesh, center);
        for j in 0..sides {
            let a = row + j;
            let b = row + (j + 1) % sides;
            mesh.triangles
                .push(if reverse { [k, b, a] } else { [k, a, b] });
        }
    };
    if !p.shape.open_tip {
        cap(0, centers[0], false);
    }
    if p.filled {
        cap(steps * sides, centers[steps], true);
    }
    if hollow && !p.shape.open_tip {
        // Recess the inside bottom to leave a solid tip.
        let bottom = centers[0] + (centers[1] - centers[0]) * 0.35;
        cap(layer, bottom, true);
    }
    if g.left {
        for v in &mut mesh.vertices {
            v.0 = -v.0;
        }
        for tri in &mut mesh.triangles {
            tri.swap(1, 2);
        }
        for q in &mut mesh.quads {
            q.swap(1, 3);
        }
    }
    mesh
}

fn torus(n: u32, r: u32, major: f32, minor: f32) -> Mesh {
    let mut mesh = empty();
    for i in 0..n {
        let u = TAU * i as f32 / n as f32;
        for j in 0..r {
            let v = TAU * j as f32 / r as f32;
            let radius = major + minor * v.cos();
            vertex(
                &mut mesh,
                Vec3(radius * u.cos(), minor * v.sin(), radius * u.sin()),
            );
        }
    }
    for i in 0..n {
        for j in 0..r {
            let a = (i * r + j) as usize;
            let b = (((i + 1) % n) * r + j) as usize;
            let c = (((i + 1) % n) * r + (j + 1) % r) as usize;
            let d = (i * r + (j + 1) % r) as usize;
            let u = TAU * (i as f32 + 0.5) / n as f32;
            let v = TAU * (j as f32 + 0.5) / r as f32;
            quad(
                &mut mesh,
                [a, b, c, d],
                Vec3(v.cos() * u.cos(), v.sin(), v.cos() * u.sin()),
            );
        }
    }
    mesh
}
#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn bivalve_closed_wall_and_winding() {
        let mut p = Primitive::for_kind(PrimitiveKind::Shell);
        p.bivalve = true;
        for (fan, skew, hinge, ribs, rings) in [
            (112., 0., 0.32, 14, 8),
            (24., -0.8, 1.2, 0, 0),
            (166., 0.8, 0.06, 32, 24),
        ] {
            p.valve = Valve {
                fan,
                skew,
                hinge,
                ribs,
                rings,
                ..Default::default()
            };
            let mesh = p.mesh().unwrap();
            mesh.validate_closed().unwrap();
            let n = mesh.vertices.len() / 2;
            for i in 0..n {
                let delta = mesh.vertices[i] - mesh.vertices[n + i];
                assert!((delta - Vec3(0., 0., p.valve.wall)).len() < 1e-6);
            }
            for face in &mesh.triangles {
                let [a, b, c] = face.map(|i| mesh.vertices[i]);
                let normal = (b - a).cross(c - a);
                assert!(normal.len() > 1e-9);
                if face.iter().all(|i| *i < n) {
                    assert!(normal.2 > 0.);
                }
                if face.iter().all(|i| *i >= n) {
                    assert!(normal.2 < 0.);
                }
            }
        }
        p.valve.wall = f32::NAN;
        assert!(p.mesh().is_err());
    }
    #[test]
    fn shell_loads_legacy_growth_and_limits_combined_ranges() {
        let old: Primitive = serde_json::from_str(r#"{"kind":"Shell","taper":0.5}"#).unwrap();
        assert!(!old.bivalve);
        assert_eq!(old.turns, 3.);
        assert_eq!(old.aperture, 1.);
        assert_eq!(ShellControl::Taper.value(&old), 1.5);
        let mesh = old.mesh().unwrap();
        let n = old.rings as usize;
        let rim = mesh.vertices.len() - 1 - n;
        let width = |i: usize| (mesh.vertices[i] - mesh.vertices[i + n / 2]).len();
        assert!((width(0) / width(rim) - 0.5 / 27.).abs() < 1e-6);
        let mut p = old;
        for c in ShellControl::ALL {
            c.set(&mut p, 100.);
            p.validate().unwrap();
            c.set(&mut p, -100.);
            p.validate().unwrap();
        }
        p.turns = 8.;
        p.widening = 8.;
        assert!(p.validate().is_err());
    }
    #[test]
    fn shell_equal_width_and_oval_mouth_survive_unfurl() {
        let mut p = Primitive::for_kind(PrimitiveKind::Shell);
        p.aperture = 2.;
        p.turns = 2.5;
        p.filled = true;
        for unfurl in [0., 0.5, 0.99999, 1.] {
            p.unfurl = unfurl;
            ShellControl::Taper.set(&mut p, 1.);
            let natural = p.mesh().unwrap();
            ShellControl::Taper.set(&mut p, 0.);
            let mesh = p.mesh().unwrap();
            mesh.validate_closed().unwrap();
            let n = p.rings as usize;
            let rim = mesh.vertices.len() - 2 - n;
            assert_eq!(
                &mesh.vertices[rim..rim + n],
                &natural.vertices[rim..rim + n]
            );
            let width = (mesh.vertices[rim] - mesh.vertices[rim + n / 2]).len();
            for row in mesh.vertices.chunks_exact(n) {
                assert!(((row[0] - row[n / 2]).len() - width).abs() < 1e-5);
                assert!(((row[n / 4] - row[3 * n / 4]).len() - 2. * width).abs() < 1e-5);
            }
        }
    }
    #[test]
    fn shell_taper_preserves_mouth_and_cap_closes_coil_and_horn() {
        let mut p = Primitive::for_kind(PrimitiveKind::Shell);
        let n = p.rings as usize;
        for unfurl in [0., 0.5, 1.] {
            p.unfurl = unfurl;
            p.filled = false;
            p.taper = 0.;
            let open = p.mesh().unwrap();
            assert!(open.validate_closed().is_err());
            let rim = open.vertices.len() - 1 - n;
            let diameter =
                |m: &Mesh, start: usize| (m.vertices[start] - m.vertices[start + n / 2]).len();
            assert!(
                (diameter(&open, rim) / diameter(&open, rim - n * p.segments as usize) - 3.).abs()
                    < 1e-4
            );
            if unfurl == 1. {
                let tip = *open.vertices.last().unwrap();
                assert!(open.vertices.chunks_exact(n).all(|ring| {
                    let center = (ring[0] + ring[n / 2]) * 0.5;
                    (center.0 - tip.0).abs() < 1e-5 && (center.2 - tip.2).abs() < 1e-5
                }));
            }
            p.taper = 0.8;
            let tapered = p.mesh().unwrap();
            assert!(diameter(&tapered, 0) < diameter(&open, 0) * 0.21);
            assert_eq!(tapered.vertices[rim..], open.vertices[rim..]);
            p.filled = true;
            let closed = p.mesh().unwrap();
            closed.validate_closed().unwrap();
            assert_eq!(closed.triangles.len(), tapered.triangles.len() + n);
            assert!(closed.triangles.starts_with(&tapered.triangles));
            let mut volume = 0.;
            for face in &closed.triangles {
                let [a, b, c] = face.map(|i| closed.vertices[i]);
                assert!((b - a).cross(c - a).len() > 1e-9);
                volume += a.dot(b.cross(c));
            }
            assert!(volume > 0.);
        }
        p.unfurl = f32::NAN;
        assert!(p.mesh().is_err());
    }
    #[test]
    fn solid_primitives_are_closed_outward_and_have_no_collapsed_faces() {
        for kind in [
            PrimitiveKind::Cube,
            PrimitiveKind::UvSphere,
            PrimitiveKind::Icosphere,
            PrimitiveKind::Cylinder,
            PrimitiveKind::Cone,
            PrimitiveKind::Torus,
        ] {
            let mesh = Primitive::for_kind(kind).mesh().unwrap();
            mesh.validate_closed()
                .unwrap_or_else(|error| panic!("{kind:?}: {error}"));
            let mut volume = 0.;
            for face in &mesh.triangles {
                let [a, b, c] = face.map(|i| mesh.vertices[i]);
                assert!(
                    (b - a).cross(c - a).len() > 1e-8,
                    "{kind:?}: collapsed face"
                );
                volume += a.dot(b.cross(c)) / 6.;
            }
            assert!(volume > 0., "{kind:?}: inward surface");
        }
    }
    #[test]
    fn cube_axis_resolution_welds_edges_and_icosphere_counts_follow_levels() {
        let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
        cube.divisions = [1; 3];
        let mesh = cube.mesh().unwrap();
        assert_eq!((mesh.vertices.len(), mesh.triangles.len()), (8, 12));
        cube.divisions = [2, 3, 4];
        let mesh = cube.mesh().unwrap();
        assert_eq!(mesh.triangles.len(), 4 * (2 * 3 + 2 * 4 + 3 * 4));
        mesh.validate_closed().unwrap();
        for level in 1..=4 {
            let mut sphere = Primitive::for_kind(PrimitiveKind::Icosphere);
            sphere.subdivisions = level;
            let mesh = sphere.mesh().unwrap();
            assert_eq!(mesh.triangles.len(), 20 * 4usize.pow(level - 1));
            assert!(mesh.vertices.iter().all(|v| (v.len() - 1.).abs() < 1e-5));
        }
        let plane = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
        assert_eq!((plane.vertices.len(), plane.triangles.len()), (4, 2));
    }
    #[test]
    fn resolution_and_nonfinite_inputs_fail_before_generation_and_open_shapes_are_supported() {
        let mut p = Primitive::default();
        p.divisions[0] = u32::MAX;
        assert!(p.mesh().is_err());
        p = Primitive::default();
        p.size.0 = f32::NAN;
        assert!(p.mesh().is_err());
        p = Primitive::for_kind(PrimitiveKind::Torus);
        p.rings = 2;
        assert!(p.mesh().is_err());
        p = Primitive::for_kind(PrimitiveKind::Circle);
        p.filled = false;
        let ring = p.mesh().unwrap();
        assert_eq!(ring.vertices.len(), 48);
        assert!(ring.triangles.is_empty());
        p = Primitive::for_kind(PrimitiveKind::Cylinder);
        p.filled = false;
        let tube = p.mesh().unwrap();
        tube.validate().unwrap();
        assert!(tube.validate_closed().is_err());
        p = Primitive::for_kind(PrimitiveKind::Cone);
        p.top_radius = 0.7;
        p.mesh().unwrap().validate_closed().unwrap();
    }
}
