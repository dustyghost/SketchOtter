//! Direct manipulation of parametric shape controls.
mod guidance;
use super::{controls, scene::Scene};
use crate::{
    document::Document,
    sculpt::{
        Dial, Primitive, PrimitiveKind as Kind, ShellControl, SpiralControl, SpiralMode,
        ValveControl, Vec3,
    },
};
use eframe::egui::{self, Pos2, Vec2};
pub(crate) use guidance::names_id;
#[derive(Clone, Copy, PartialEq)]
enum Control {
    Shape(Dial),
    Dimension(usize),
    Uniform,
    Shell(ShellControl),
    MouthCap,
    Cap(usize),
    Hole,
    Spiral(SpiralControl),
    Ornament(Ornament),
    Valve(ValveControl),
    Radius,
    TopRadius,
    TubeRadius,
    Resolution(Resolution),
}
#[derive(Clone, Copy, PartialEq)]
enum Ornament {
    Ribs,
    Rings,
    Height,
    Flare,
    Wall,
    Opening,
}
impl Ornament {
    fn info(self, p: &Primitive) -> (&'static str, f32, f32, f32) {
        let g = &p.growth;
        match self {
            Self::Ribs => ("Longitudinal ribs", g.ribs as f32, 0., 24.),
            Self::Rings => ("Growth ridges", g.rings as f32, 0., 64.),
            Self::Height => ("Rib height", g.relief, 0., 0.5),
            Self::Flare => ("Lip flare", g.flare, 0., 1.),
            Self::Wall => ("Wall fraction", g.wall, 0.01, 0.99),
            Self::Opening => ("Opening (°)", g.opening, 0., 180.),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Resolution {
    Spans(usize),
    Segments,
    Rings,
    Subdivisions,
}
impl Resolution {
    fn value(self, p: &Primitive) -> u32 {
        match self {
            Self::Spans(i) => p.divisions[i],
            Self::Segments => p.segments,
            Self::Rings => p.rings,
            Self::Subdivisions => p.subdivisions,
        }
    }
    fn limits(self, p: &Primitive) -> (u32, u32) {
        match self {
            Self::Spans(_) => (1, 128),
            Self::Segments if p.kind == Kind::Spiral => (12, 128),
            Self::Rings if p.kind == Kind::Spiral => (6, 96),
            Self::Segments if p.kind == Kind::Shell => (12, 256),
            Self::Rings if p.kind == Kind::Shell => (6, 128),
            Self::Segments if p.kind == Kind::Gear => (3, 96),
            Self::Rings if p.kind == Kind::Pipe => (4, 128),
            Self::Rings if matches!(p.kind, Kind::Gear | Kind::Lathe) => (2, 32),
            Self::Segments => (3, 256),
            Self::Rings => (if p.kind == Kind::Torus { 3 } else { 2 }, 128),
            Self::Subdivisions => (1, 6),
        }
    }
    fn set(self, p: &mut Primitive, value: u32) {
        match self {
            Self::Spans(i) => p.divisions[i] = value,
            Self::Segments => p.segments = value,
            Self::Rings => p.rings = value,
            Self::Subdivisions => p.subdivisions = value,
        }
    }
}
fn screen_point(h: Handle, scene: &Scene) -> Pos2 {
    if matches!(h.control, Control::Resolution(_)) {
        let anchor = scene.active_bounds.right_top();
        let x = (anchor.x + 24.).clamp(
            scene.rect.left() + 20.,
            (scene.rect.right() - 155.).max(scene.rect.left() + 20.),
        );
        let top = scene.rect.top()
            + if scene.rect.height() > 275. && x > scene.rect.right() - 160. {
                160.
            } else {
                20.
            };
        // Clamp the stack as a unit so a cropped model never collapses two rows.
        let y = (anchor.y + 16.).clamp(top, (scene.rect.bottom() - 90.).max(top));
        Pos2::new(x, y + h.offset.y)
    } else {
        scene.project(h.point) + h.offset
    }
}
#[derive(Clone, Copy)]
struct Handle {
    point: Vec3,
    axis: Vec3,
    control: Control,
    label: &'static str,
    offset: Vec2,
    section: Option<(usize, usize, bool)>,
}
impl Handle {
    fn style(self) -> (egui::Color32, controls::Marker) {
        match self.control {
            Control::Resolution(Resolution::Spans(axis)) => {
                (controls::AXES[axis], controls::Marker::Diamond)
            }
            Control::Dimension(axis) => (controls::AXES[axis], controls::Marker::Square),
            Control::Resolution(_) => (controls::TOPOLOGY, controls::Marker::Diamond),
            Control::MouthCap | Control::Cap(_) => (controls::ACTION, controls::Marker::Square),
            Control::Uniform => (controls::SHAPE, controls::Marker::Square),
            _ => (controls::SHAPE, controls::Marker::Circle),
        }
    }
}
#[derive(Default)]
pub(super) struct PrimitiveControls {
    drag: Option<Handle>,
    last: Option<Pos2>,
    span_remainder: f32,
    pub(super) error: Option<String>,
}
fn handles(p: &Primitive) -> Vec<Handle> {
    let mut result = Vec::new();
    let mut add = |local: Vec3, axis: Vec3, control, label, offset| {
        let world_axis = p.basis[0] * axis.0 + p.basis[1] * axis.1 + p.basis[2] * axis.2;
        result.push(Handle {
            point: p.control_point(local),
            axis: world_axis,
            control,
            label,
            offset,
            section: None,
        });
    };
    match p.kind {
        Kind::Circle => add(
            Vec3(p.radius, 0., 0.),
            Vec3(1., 0., 0.),
            Control::Radius,
            "Radius",
            Vec2::ZERO,
        ),
        Kind::Cylinder | Kind::Cone => {
            add(
                Vec3(p.radius, -1., 0.),
                Vec3(1., 0., 0.),
                Control::Radius,
                "Base radius",
                Vec2::ZERO,
            );
            add(
                Vec3(0., 1., 0.),
                Vec3(0., 1., 0.),
                Control::Dimension(1),
                "Height",
                Vec2::new(-16., 0.),
            );
            if p.kind == Kind::Cone {
                add(
                    Vec3(p.cone_top(), 1., 0.),
                    Vec3(1., 0., 0.),
                    Control::TopRadius,
                    "Top radius",
                    Vec2::new(16., 0.),
                );
            }
        }
        Kind::Torus => {
            add(
                Vec3(p.radius + p.tube_radius, 0., 0.),
                Vec3(1., 0., 0.),
                Control::Radius,
                "Ring radius",
                Vec2::ZERO,
            );
            add(
                Vec3(p.radius, p.tube_radius, 0.),
                Vec3(0., 1., 0.),
                Control::TubeRadius,
                "Tube",
                Vec2::ZERO,
            );
        }
        _ => {
            add(
                Vec3(-1., 0., 0.),
                Vec3(-1., 0., 0.),
                Control::Dimension(0),
                "Width",
                Vec2::ZERO,
            );
            add(
                Vec3(0., 1., 0.),
                Vec3(0., 1., 0.),
                Control::Dimension(1),
                "Height",
                Vec2::ZERO,
            );
            if !matches!(p.kind, Kind::Plane | Kind::Grid) {
                add(
                    Vec3(0., 0., 1.),
                    Vec3(0., 0., 1.),
                    Control::Dimension(2),
                    "Depth",
                    Vec2::ZERO,
                );
            }
            if matches!(p.kind, Kind::UvSphere | Kind::Icosphere | Kind::Cube) {
                add(
                    Vec3(1., 1., 0.).norm(),
                    Vec3(1., 1., 0.).norm(),
                    Control::Uniform,
                    "Size",
                    Vec2::ZERO,
                );
            }
        }
    }

    let resolution: Vec<(Resolution, &str)> = match p.kind {
        Kind::Cube => vec![
            (Resolution::Spans(0), "X spans"),
            (Resolution::Spans(1), "Y spans"),
            (Resolution::Spans(2), "Z spans"),
        ],
        Kind::Plane | Kind::Grid => vec![
            (Resolution::Spans(0), "X spans"),
            (Resolution::Spans(1), "Y spans"),
        ],
        Kind::Cylinder | Kind::Cone => vec![
            (Resolution::Segments, "Sides"),
            (Resolution::Spans(1), "Height spans"),
        ],
        Kind::Circle => vec![(Resolution::Segments, "Vertices")],
        Kind::UvSphere => vec![
            (Resolution::Segments, "Segments"),
            (Resolution::Rings, "Rings"),
        ],
        Kind::Spiral if p.spiral.mode == SpiralMode::Washer => vec![(Resolution::Rings, "Sides")],
        Kind::RoundedBox => vec![(Resolution::Subdivisions, "Corner steps")],
        Kind::Gear => vec![
            (Resolution::Segments, "Teeth"),
            (Resolution::Rings, "Height spans"),
        ],
        Kind::Capsule => vec![
            (Resolution::Segments, "Sides"),
            (Resolution::Rings, "Cap steps"),
        ],
        Kind::Prism => vec![
            (Resolution::Segments, "Sides"),
            (Resolution::Rings, "Height spans"),
        ],
        Kind::Pipe => vec![
            (Resolution::Segments, "Tube sides"),
            (Resolution::Rings, "Bend steps"),
        ],
        Kind::Lathe => vec![
            (Resolution::Segments, "Sides"),
            (Resolution::Rings, "Profile steps"),
        ],
        Kind::Spiral => vec![
            (Resolution::Segments, "Per turn"),
            (Resolution::Rings, "Sides"),
        ],
        Kind::Shell if p.bivalve => vec![],
        Kind::Shell => vec![
            (Resolution::Segments, "Per turn"),
            (Resolution::Rings, "Sides"),
        ],
        Kind::Torus => vec![
            (Resolution::Segments, "Ring spans"),
            (Resolution::Rings, "Tube spans"),
        ],
        Kind::Icosphere => vec![(Resolution::Subdivisions, "Subdivisions")],
    };
    for (row, (control, label)) in resolution.into_iter().enumerate() {
        add(
            Vec3(1., 1., 0.),
            Vec3(1., 0., 0.),
            Control::Resolution(control),
            label,
            Vec2::new(0., row as f32 * 28.),
        );
    }
    result
}
// Attach each dial to a ring of the actual transformed preview. Fan
// overlapping handles apart in screen space, including end-on views.
fn placed_handles(p: &Primitive, document: &Document, scene: &Scene) -> Vec<Handle> {
    let mut result = handles(p);
    if !matches!(p.kind, Kind::Shell | Kind::Spiral)
        && Dial::list(p.kind).is_empty()
        && !p.adjustable_hole()
    {
        return result;
    }
    let vertices = &document.mesh().vertices;
    let valve = p.kind == Kind::Shell && p.bivalve;
    let (columns, rows) = if valve {
        p.valve.spans()
    } else {
        let (rows, cols) = if p.kind == Kind::Spiral {
            p.spiral.spans(p)
        } else {
            p.growth.spans(p)
        };
        (cols, rows)
    };
    let clip = super::navigation::inner(scene.rect).shrink(controls::HIT_RADIUS);
    if clip.is_negative() {
        return result;
    }
    // Keep the top right clear for the orientation gizmo.
    let clear_gizmo = |mut pos: Pos2| {
        if pos.x > scene.rect.right() - 160.
            && pos.y < scene.rect.top() + 160.
            && clip.height() > 160.
        {
            pos.y = scene.rect.top() + 160.;
        }
        pos
    };
    let place = |point: Vec3, angle: f32, result: &[Handle]| {
        let anchor = scene.project(point);
        let origin = clear_gizmo(clip.clamp(anchor));
        (0..48)
            .map(|i| {
                let direction = Vec2::angled((angle + i as f32) * std::f32::consts::FRAC_PI_4);
                clip.clamp(origin + direction * (24. + 32. * (i / 8) as f32))
            })
            .find(|pos| {
                clear_gizmo(*pos) == *pos
                    && result
                        .iter()
                        .all(|h| pos.distance(screen_point(*h, scene)) >= 28.)
            })
            .unwrap_or(origin)
            - anchor
    };
    for &d in Dial::list(p.kind) {
        let point = p.control_point(d.anchor(p));
        let offset = place(point, 0., &result);
        result.push(Handle {
            point,
            axis: Vec3(1., 0., 0.),
            control: Control::Shape(d),
            label: d.spec().0,
            offset,
            section: None,
        });
    }
    if p.adjustable_hole() || p.has_caps() {
        let (stride, end_row) = match p.kind {
            Kind::Circle => (p.segments as usize, 0),
            Kind::Cylinder | Kind::Cone => (p.segments as usize, p.divisions[1] as usize),
            Kind::Gear => (4 * p.segments as usize, p.rings as usize),
            Kind::Pipe => (p.segments as usize, p.rings as usize),
            Kind::Lathe | Kind::Prism => (p.segments as usize, p.profile_steps()),
            Kind::Spiral if matches!(p.spiral.mode, SpiralMode::Nut | SpiralMode::Washer) => {
                (columns, 3)
            }
            Kind::Spiral if p.spiral.mode.shaft() => {
                use crate::sculpt::Drive;
                let drive = match p.spiral.drive_kind() {
                    Drive::None => 0,
                    Drive::Security => 4,
                    _ => 2,
                };
                (columns, rows + p.spiral.shoulder_rows() + drive)
            }
            _ => (columns, rows),
        };
        let pointed = p.kind == Kind::Cone && p.cone_top() == 0.;
        let mut marker = |control, label, row: usize, angle: f32| {
            let start = row * stride;
            if let Some(&point) = vertices.get(start + stride / 4) {
                let offset = place(point, angle, &result);
                result.push(Handle {
                    point,
                    axis: Vec3(1., 0., 0.),
                    control,
                    label,
                    offset,
                    section: Some((start, stride, true)),
                });
            }
        };
        if p.adjustable_hole() {
            let row = if p.hole() > 0. {
                if p.kind == Kind::Shell {
                    2 * end_row + 1
                } else {
                    end_row + 1
                }
            } else if pointed {
                0
            } else {
                end_row
            };
            marker(Control::Hole, "Inner hole", row, 7.);
        }
        if p.has_caps() {
            let labels = if matches!(p.kind, Kind::Spiral | Kind::Pipe) {
                ["Cap start", "Cap end"]
            } else {
                ["Cap bottom", "Cap top"]
            };
            marker(Control::Cap(0), labels[0], 0, 3.);
            if !pointed {
                marker(Control::Cap(1), labels[1], end_row, 5.);
            }
        }
    }
    if !matches!(p.kind, Kind::Shell | Kind::Spiral) {
        return result;
    }
    let mut attach = |control, label, fraction: f32, across: f32, angle: f32| {
        let stride = columns + usize::from(valve);
        let base_row = (fraction * rows as f32).round() as usize;
        // Both shell forms append the inner surface after the outer layer.
        // Screw heads append shoulder, bevel and top rings after the shaft.
        let row = match control {
            Control::Valve(ValveControl::Wall) | Control::Ornament(Ornament::Wall) => {
                base_row + rows + 1
            }
            Control::Spiral(c) => {
                use SpiralControl as S;
                let last = rows + p.spiral.shoulder_rows();
                match (p.spiral.mode, c) {
                    (SpiralMode::Nut | SpiralMode::Washer, S::HeadSize) => 1,
                    (SpiralMode::Nut | SpiralMode::Washer, S::HeadHeight) => 3,
                    (SpiralMode::Nut | SpiralMode::Washer, _) => 4 + rows - base_row,
                    (_, S::HeadSize | S::Angle) => rows + 1,
                    (_, S::HeadHeight | S::Bevel) => last,
                    (_, S::Roundness) => last - 4,
                    (_, S::Width | S::Rotation) => last + 1,
                    (_, S::Recess) => last + 2,
                    _ => base_row,
                }
            }
            _ => base_row,
        };
        let index = row * stride + (across * columns as f32) as usize;
        let Some(&point) = vertices.get(index) else {
            return;
        };
        let offset = place(point, angle, &result);
        result.push(Handle {
            point,
            axis: Vec3(1., 0., 0.),
            control,
            label,
            offset,
            section: Some((row * stride, stride, !valve)),
        });
    };
    if p.kind == Kind::Spiral {
        use SpiralControl as S;
        for &c in S::ALL {
            if !c.visible(&p.spiral) {
                continue;
            }
            let (t, u, angle) = match c {
                S::Turns => (1., 0., 0.),
                S::Start => (0., 0., 4.),
                S::End => (1., 0.5, 4.),
                S::Wire | S::Depth => (0.45, 0., 0.),
                S::Pitch => (0.28, 0.5, 4.),
                S::Phase => (0., 0.5, 2.),
                S::Taper | S::Crest => (0.72, 0.25, 1.),
                S::Aspect | S::Tip => (0.13, 0.25, 3.),
                S::Shank => (1. - p.spiral.shank, 0., 0.),
                S::Clearance => (1., 0.8, 7.),
                S::Bevel => (1., 0., 0.),
                S::Roundness => (1., 0.5, 4.),
                S::Angle => (1., 0.5, 3.),
                S::Width => (1., 0., 7.),
                S::Recess => (1., 0.25, 1.),
                S::Rotation => (1., 0.5, 5.),
                S::HeadSize => (1., 0.25, 7.),
                S::HeadHeight => (1., 0.75, 5.),
            };
            attach(Control::Spiral(c), c.title(&p.spiral), t, u, angle);
        }
        return result;
    }
    let mut ornament =
        |o: Ornament, t, u, angle| attach(Control::Ornament(o), o.info(p).0, t, u, angle);
    ornament(Ornament::Flare, 1., 0.625, 7.);
    if valve {
        if p.growth.pair {
            ornament(Ornament::Opening, 0.05, 0.9, 6.);
        }
    } else {
        ornament(Ornament::Ribs, 0.95, 0.375, 6.);
        ornament(Ornament::Rings, 0.8, 0.875, 3.);
        if p.growth.ribs > 0 {
            ornament(Ornament::Height, 0.85, 0.25, 5.);
        }
        if p.growth.hollow {
            ornament(Ornament::Wall, 1., 0.125, 1.);
        }
    }
    if valve {
        use ValveControl as V;
        for c in V::ALL {
            let (t, u, angle) = match c {
                V::Fan => (1., 1., 0.),
                V::Roundness => (0.73, 0., 3.),
                V::Cup => (0.52, 0.5, 6.),
                V::Hinge => (0., 0., 5.),
                V::Skew => (0.9, 0.5, 2.),
                V::Ribs => (0.86, 0.23, 3.),
                V::Relief => (0.67, 0.77, 0.),
                V::Rings => (0.52, 0., 4.),
                V::Ridge => (0.38, 1., 7.),
                V::Wall => (1., 0., 4.),
            };
            attach(Control::Valve(c), c.spec().0, t, u, angle);
        }
        return result;
    }
    for control in ShellControl::ALL {
        let (fraction, side, angle) = match control {
            ShellControl::Taper => (0., 0, 3.),
            ShellControl::Turns => (0., 2, 4.),
            ShellControl::Drop => (0.25, 1, 5.),
            ShellControl::Widening => (0.75, 0, 2.),
            ShellControl::Distance => (0.9, 0, 1.),
            ShellControl::Unfurl => (1., 0, 0.),
            ShellControl::Aperture => (1., 1, 6.),
        };
        attach(
            Control::Shell(control),
            control.label(),
            fraction,
            side as f32 / 4.,
            angle,
        );
    }
    attach(
        Control::MouthCap,
        if p.filled {
            "Open mouth"
        } else {
            "Close mouth"
        },
        1.,
        0.75,
        2.,
    );
    result
}
impl PrimitiveControls {
    fn hit(&self, document: &Document, scene: &Scene, point: Pos2) -> Option<Handle> {
        placed_handles(document.primitive()?, document, scene)
            .into_iter()
            .filter(|h| screen_point(*h, scene).distance(point) <= controls::HIT_RADIUS)
            .min_by(|a, b| {
                screen_point(*a, scene)
                    .distance(point)
                    .total_cmp(&screen_point(*b, scene).distance(point))
            })
    }
    pub fn can_drag(&self, document: &Document, scene: &Scene, point: Pos2) -> bool {
        document.active_visible() && self.hit(document, scene, point).is_some()
    }
    pub fn click_cap(
        &self,
        document: &mut Document,
        scene: &Scene,
        point: Pos2,
    ) -> Result<(), String> {
        if document.active_visible()
            && let Some(h) = self.hit(document, scene, point)
            && self.drag.is_none_or(|drag| drag.control == h.control)
            && let Some(mut p) = document.primitive().cloned()
        {
            match h.control {
                Control::MouthCap => {
                    p.filled = !p.filled;
                    if p.filled {
                        p.growth.hollow = false;
                    }
                }
                Control::Cap(i) => {
                    let mut caps = p.caps();
                    caps[i] = !caps[i];
                    p.shape.caps = Some(caps);
                }
                _ => return Ok(()),
            }
            document.update_primitive(p)?;
            document.end_primitive_edit();
        }
        Ok(())
    }
    pub fn update(
        &mut self,
        document: &mut Document,
        scene: &Scene,
        pointer: Option<Pos2>,
        dragging: bool,
    ) {
        if !dragging {
            if self.drag.take().is_some() {
                document.end_primitive_edit();
            }
            self.last = None;
            self.span_remainder = 0.;
            return;
        }
        let Some(point) = pointer else {
            return;
        };
        if self.drag.is_none() {
            self.drag = self.hit(document, scene, point);
            self.last = Some(point);
            return;
        }
        let h = self.drag.unwrap();
        let delta = point - self.last.unwrap_or(point);
        self.last = Some(point);
        if delta.length_sq() == 0. {
            return;
        }
        let Some(mut p) = document.primitive().cloned() else {
            return;
        };
        let length = h.axis.len().max(0.001);
        let axis = h.axis.norm();
        let projected = scene.axis_direction(h.point, axis);
        let amount = if projected.length_sq() > 0.04 {
            delta.dot(projected) / projected.length_sq()
        } else {
            delta.x
        };
        let world = amount / scene.scale_at(h.point) / length;
        match h.control {
            Control::Resolution(control) => {
                self.span_remainder += delta.x / 12.;
                let steps = self.span_remainder.trunc() as i32;
                if steps == 0 {
                    return;
                }
                self.span_remainder -= steps as f32;
                let (min, max) = control.limits(&p);
                let value = (control.value(&p) as i32 + steps).clamp(min as i32, max as i32) as u32;
                control.set(&mut p, value);
            }
            Control::MouthCap | Control::Cap(_) => return,
            Control::Hole => {
                let next =
                    (p.hole() + self.span_remainder + delta.x / 240.).clamp(0., p.hole_limit());
                p.set_hole(next);
                self.span_remainder = next - p.hole();
            }
            Control::Shape(c) => {
                let (_, min, max, _) = c.spec();
                let next = c.value(&p) + delta.x * (max - min) / 260.;
                c.set(&mut p, next);
            }
            Control::Spiral(c) => {
                let range = c.range();
                let next = c.value(&p.spiral) + delta.x * (range.end() - range.start()) / 320.;
                c.set(&mut p.spiral, next);
            }
            Control::Ornament(o) => {
                use Ornament as O;
                let (_, v, min, max) = o.info(&p);
                let change = if matches!(o, O::Ribs | O::Rings) {
                    self.span_remainder += delta.x / 8.;
                    let steps = self.span_remainder.trunc();
                    self.span_remainder -= steps;
                    steps
                } else {
                    delta.x * (max - min) / 240.
                };
                let next = (v + change).clamp(min, max);
                match o {
                    O::Ribs => p.growth.ribs = next as u32,
                    O::Rings => p.growth.rings = next as u32,
                    O::Height => p.growth.relief = next,
                    O::Flare => p.growth.flare = next,
                    O::Wall => p.growth.wall = next,
                    O::Opening => p.growth.opening = next,
                }
            }
            Control::Valve(c) => {
                let (_, range, _) = c.spec();
                let delta = if c.count() {
                    self.span_remainder += delta.x / 10.;
                    let steps = self.span_remainder.trunc();
                    self.span_remainder -= steps;
                    steps
                } else {
                    delta.x * (range.end() - range.start()) / 240.
                };
                let next = c.value(&p.valve) + delta;
                c.set(&mut p.valve, next);
            }
            Control::Shell(control) => {
                let range = control.range(&p);
                let change = delta.x * (range.end() - range.start()) / 240.;
                let next = control.value(&p) + change;
                control.set(&mut p, next);
            }
            Control::Dimension(index) => {
                let value = match index {
                    0 => &mut p.size.0,
                    1 => &mut p.size.1,
                    _ => &mut p.size.2,
                };
                *value = (*value + world * 2.).clamp(0.05, 100.);
            }
            Control::Uniform => {
                p.size = p.size * (amount * 0.01).clamp(-0.5, 0.5).exp();
                p.size = Vec3(
                    p.size.0.clamp(0.05, 100.),
                    p.size.1.clamp(0.05, 100.),
                    p.size.2.clamp(0.05, 100.),
                );
            }
            Control::Radius => {
                p.radius = (p.radius + world).clamp(0.05, 50.);
                if p.kind == Kind::Torus {
                    p.tube_radius = p.tube_radius.min(p.radius - 0.01);
                }
            }
            Control::TopRadius => p.top_radius = (p.top_radius + world).clamp(0., 50.),
            Control::TubeRadius => {
                p.tube_radius = (p.tube_radius + world).clamp(0.01, (p.radius - 0.01).min(25.))
            }
        }
        self.error = document.update_primitive(p).err();
    }
    pub fn paint(
        &self,
        document: &Document,
        scene: &Scene,
        painter: &egui::Painter,
        pointer: Option<Pos2>,
    ) {
        let Some(params) = document.primitive().filter(|_| document.active_visible()) else {
            return;
        };
        let focus = self
            .drag
            .or_else(|| pointer.and_then(|pt| self.hit(document, scene, pt)))
            .map(|h| h.control);
        let handles = placed_handles(params, document, scene);
        guidance::paint(painter, scene, document, params, &handles, focus);
        if focus.is_none() && scene.rect.width() > 455. {
            painter.text(
                super::navigation::inner(scene.rect).left_bottom() + Vec2::new(8., -42.),
                egui::Align2::LEFT_BOTTOM,
                if params.kind == Kind::Shell && params.bivalve {
                    "Hover for help · Drag to adjust"
                } else {
                    "Hover for help · Drag to adjust · Diamonds change resolution"
                },
                egui::FontId::proportional(13.),
                controls::NEUTRAL,
            );
        }
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::camera::Camera;
    fn scene(document: &Document) -> Scene {
        let ctx = egui::Context::default();
        let mut result = None;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            result = Some(Scene::paint(
                &painter,
                egui::Rect::from_min_size(Pos2::ZERO, Vec2::splat(800.)),
                document,
                &Camera::default(),
                false,
                crate::viewport::WireMode::Visible,
                false,
            ));
        });
        result.unwrap()
    }
    #[test]
    fn lathe_opening_drag_and_cap_click_undo() {
        let mut doc = Document::default();
        let p = Primitive::for_kind(Kind::Lathe);
        doc.initialize_shape(p.clone()).unwrap();
        let before = doc.geometry_snapshot();
        let scene = scene(&doc);
        let mut c = PrimitiveControls::default();
        let point = |control| {
            screen_point(
                placed_handles(&p, &doc, &scene)
                    .into_iter()
                    .find(|h| h.control == control)
                    .unwrap(),
                &scene,
            )
        };
        let hole = point(Control::Hole);
        let cap = point(Control::Cap(1));
        for i in 0..=8 {
            c.update(&mut doc, &scene, Some(hole + Vec2::X * i as f32), true);
        }
        c.update(&mut doc, &scene, None, false);
        assert!(doc.primitive().unwrap().hole() > 0.03);
        doc.undo();
        assert_eq!(doc.geometry_snapshot(), before);
        c.click_cap(&mut doc, &scene, cap).unwrap();
        assert_eq!(doc.primitive().unwrap().caps(), [true, false]);
        doc.undo();
        assert_eq!(doc.geometry_snapshot(), before);
    }
    #[test]
    fn every_handle_explains_its_effect_and_shows_current_values() {
        for kind in Kind::ALL {
            let mut doc = Document::default();
            doc.initialize_primitive().unwrap();
            let p = Primitive::for_kind(kind);
            doc.update_primitive(p.clone()).unwrap();
            let view = scene(&doc);
            for h in placed_handles(&p, &doc, &view) {
                assert!(!h.effect(&p).is_empty());
                assert!(h.readout(&p).starts_with(h.label));
                if !matches!(h.control, Control::MouthCap | Control::Cap(_)) {
                    assert!(h.readout(&p).contains(|c: char| c.is_ascii_digit()));
                    assert!((h.direction(&view).length() - 1.).abs() < 0.001);
                }
            }
        }
    }
    #[test]
    fn spiral_modes_and_shell_ridges_drag_and_undo() {
        use crate::sculpt::{Spiral, SpiralMode};
        for mode in [
            None,
            Some(SpiralMode::Flat),
            Some(SpiralMode::Spring),
            Some(SpiralMode::Screw),
            Some(SpiralMode::Bolt),
            Some(SpiralMode::Nut),
            Some(SpiralMode::Washer),
        ] {
            let mut doc = Document::default();
            doc.initialize_primitive().unwrap();
            let mut p = Primitive::for_kind(if mode.is_some() {
                Kind::Spiral
            } else {
                Kind::Shell
            });
            if let Some(m) = mode {
                *p.spiral = Spiral::new(m);
            }
            doc.update_primitive(p.clone()).unwrap();
            doc.end_primitive_edit();
            let view = scene(&doc);
            let before = doc.geometry_snapshot();
            let mut controls = PrimitiveControls::default();
            let mut count = 0;
            for h in placed_handles(&p, &doc, &view) {
                if !matches!(h.control, Control::Spiral(_) | Control::Ornament(_)) {
                    continue;
                }
                let start = screen_point(h, &view);
                assert!(
                    controls
                        .hit(&doc, &view, start)
                        .is_some_and(|v| v.control == h.control),
                    "{}",
                    h.label
                );
                controls.update(&mut doc, &view, Some(start), true);
                controls.update(&mut doc, &view, Some(start + Vec2::X * 12.), true);
                controls.update(&mut doc, &view, None, false);
                assert_ne!(doc.primitive(), Some(&p), "{}", h.label);
                doc.undo();
                assert_eq!(doc.geometry_snapshot(), before);
                count += 1;
            }
            assert!(count >= 3);
        }
    }
    #[test]
    fn bivalve_handles_drag_and_undo() {
        let mut doc = Document::default();
        doc.initialize_primitive().unwrap();
        let mut p = Primitive::for_kind(Kind::Shell);
        p.bivalve = true;
        doc.update_primitive(p.clone()).unwrap();
        doc.end_primitive_edit();
        let view = scene(&doc);
        let mut controls = PrimitiveControls::default();
        for c in ValveControl::ALL {
            let h = placed_handles(&p, &doc, &view)
                .into_iter()
                .find(|h| h.control == Control::Valve(c))
                .unwrap();
            let start = screen_point(h, &view);
            let before = doc.geometry_snapshot();
            for i in 0..=3 {
                controls.update(
                    &mut doc,
                    &view,
                    Some(start + Vec2::X * (i as f32 * 5.)),
                    true,
                );
            }
            controls.update(&mut doc, &view, None, false);
            assert!(
                c.value(&doc.primitive().unwrap().valve) > c.value(&p.valve),
                "{c:?}"
            );
            assert_ne!(doc.mesh(), &before.mesh);
            doc.undo();
            assert_eq!(doc.geometry_snapshot(), before);
        }
    }
    #[test]
    fn shell_handles_drag_and_undo() {
        let mut doc = Document::default();
        doc.initialize_primitive().unwrap();
        let p = Primitive::for_kind(Kind::Shell);
        doc.update_primitive(p.clone()).unwrap();
        doc.end_primitive_edit();
        let view = scene(&doc);
        let mut controls = PrimitiveControls::default();
        for control in ShellControl::ALL {
            let h = placed_handles(&p, &doc, &view)
                .into_iter()
                .find(|h| h.control == Control::Shell(control))
                .unwrap();
            let start = screen_point(h, &view);
            assert!(
                controls
                    .hit(&doc, &view, start)
                    .is_some_and(|v| v.control == h.control)
            );
            let before = doc.geometry_snapshot();
            for i in 0..=3 {
                controls.update(
                    &mut doc,
                    &view,
                    Some(start + Vec2::X * (i as f32 * 5.)),
                    true,
                );
            }
            controls.update(&mut doc, &view, None, false);
            assert!(
                control.value(doc.primitive().unwrap()) > control.value(&p),
                "{control:?}"
            );
            assert_ne!(doc.mesh(), &before.mesh);
            doc.undo();
            assert_eq!(doc.geometry_snapshot(), before);
        }
    }
    #[test]
    fn shell_cap_toggles_on_click_with_or_without_prior_press() {
        let mut doc = Document::default();
        doc.initialize_primitive().unwrap();
        doc.update_primitive(Primitive::for_kind(Kind::Shell))
            .unwrap();
        doc.end_primitive_edit();
        let before = doc.geometry_snapshot();
        let view = scene(&doc);
        let handle = placed_handles(doc.primitive().unwrap(), &doc, &view)
            .into_iter()
            .find(|h| h.control == Control::MouthCap)
            .unwrap();
        let start = screen_point(handle, &view);
        let mut controls = PrimitiveControls::default();
        for prior_press in [true, false] {
            if prior_press {
                controls.update(&mut doc, &view, Some(start), true);
            }
            assert!(!doc.primitive().unwrap().filled);
            controls.click_cap(&mut doc, &view, start).unwrap();
            controls.update(&mut doc, &view, None, false);
            doc.mesh().validate_closed().unwrap();
            doc.undo();
            assert_eq!(doc.geometry_snapshot(), before);
        }
    }
    #[test]
    fn every_primitive_has_resolution_handles_that_preserve_shape_and_undo() {
        for kind in Kind::ALL {
            let mut params = Primitive::for_kind(kind);
            params.segments = 24;
            params.rings = 16;
            let expected = match kind {
                Kind::Cube => 3,
                Kind::Circle | Kind::Icosphere | Kind::RoundedBox => 1,
                _ => 2,
            };
            let resolution: Vec<_> = handles(&params)
                .into_iter()
                .filter(|h| matches!(h.control, Control::Resolution(_)))
                .collect();
            assert_eq!(resolution.len(), expected, "{}", kind.label());
            for handle in resolution {
                let Control::Resolution(control) = handle.control else {
                    unreachable!()
                };
                let mut document = Document::default();
                document.initialize_primitive().unwrap();
                document.update_primitive(params.clone()).unwrap();
                document.end_primitive_edit();
                let before = document.geometry_snapshot();
                let history = document.history_counts().0;
                let view = scene(&document);
                let point = screen_point(handle, &view);
                let mut controls = PrimitiveControls::default();
                assert!(controls.can_drag(&document, &view, point));
                assert!(
                    controls
                        .hit(&document, &view, point)
                        .is_some_and(|h| h.control == handle.control),
                    "{} {}",
                    kind.label(),
                    handle.label
                );
                controls.update(&mut document, &view, Some(point), true);
                for step in 1..=6 {
                    controls.update(
                        &mut document,
                        &view,
                        Some(point + Vec2::new(step as f32 * 4., 0.)),
                        true,
                    );
                }
                controls.update(&mut document, &view, None, false);
                let mut expected = params.clone();
                let (_, max) = control.limits(&params);
                control.set(&mut expected, (control.value(&params) + 2).min(max));
                assert_eq!(
                    document.primitive(),
                    Some(&expected),
                    "{} {}",
                    kind.label(),
                    handle.label
                );
                assert_eq!(document.history_counts().0, history + 1);
                document.mesh_settings().validate(document.mesh()).unwrap();
                document.undo();
                assert_eq!(document.geometry_snapshot(), before);
            }
        }
    }
    #[test]
    fn spans_accumulate_small_drags_reverse_and_clamp_without_empty_undo() {
        let mut params = Primitive::for_kind(Kind::Plane);
        params.divisions = [2; 3];
        let mut document = Document::default();
        document.initialize_primitive().unwrap();
        document.update_primitive(params).unwrap();
        document.end_primitive_edit();
        let view = scene(&document);
        let handle = handles(document.primitive().unwrap())
            .into_iter()
            .find(|h| h.control == Control::Resolution(Resolution::Spans(0)))
            .unwrap();
        let point = screen_point(handle, &view);
        let mut controls = PrimitiveControls::default();
        let history = document.history_counts().0;
        controls.update(&mut document, &view, Some(point), true);
        controls.update(&mut document, &view, Some(point + Vec2::new(4., 0.)), true);
        controls.update(&mut document, &view, None, false);
        assert_eq!(document.history_counts().0, history);
        controls.update(&mut document, &view, Some(point), true);
        controls.update(&mut document, &view, Some(point - Vec2::new(24., 0.)), true);
        assert_eq!(document.primitive().unwrap().divisions[0], 1);
        controls.update(&mut document, &view, Some(point - Vec2::new(12., 0.)), true);
        assert_eq!(document.primitive().unwrap().divisions[0], 2);
        controls.update(
            &mut document,
            &view,
            Some(point + Vec2::new(4000., 0.)),
            true,
        );
        assert_eq!(document.primitive().unwrap().divisions[0], 128);
        controls.update(&mut document, &view, None, false);
        assert_eq!(document.history_counts().0, history + 1);
        document.undo();
        assert_eq!(document.primitive().unwrap().divisions[0], 2);
    }
}
