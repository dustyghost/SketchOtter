//! Direct manipulation of parametric shape controls.
use super::{controls, scene::Scene};
use crate::{
    document::Document,
    sculpt::{Primitive, PrimitiveKind as Kind, ShellControl, SpiralControl, ValveControl, Vec3},
};
use eframe::egui::{self, Pos2, Vec2};
#[derive(Clone, Copy, PartialEq)]
enum Control {
    Dimension(usize),
    Uniform,
    Shell(ShellControl),
    MouthCap,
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
            Self::Wall => ("Wall fraction", g.wall, 0.01, 0.9),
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
        Pos2::new(
            (anchor.x + 24.).clamp(
                scene.rect.left() + 20.,
                (scene.rect.right() - 155.).max(scene.rect.left() + 20.),
            ),
            (anchor.y + 16. + h.offset.y).clamp(
                scene.rect.top() + 20.,
                (scene.rect.bottom() - 90. + h.offset.y).max(scene.rect.top() + 20.),
            ),
        )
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
                    Vec3(p.top_radius, 1., 0.),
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
    if !matches!(p.kind, Kind::Shell | Kind::Spiral) {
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
    let mut attach = |control, label, fraction: f32, across: f32, angle: f32| {
        let index = (fraction * rows as f32).round() as usize * (columns + usize::from(valve))
            + (across * columns as f32) as usize;
        let Some(&point) = vertices.get(index) else {
            return;
        };
        let anchor = scene.project(point);
        let origin = clear_gizmo(clip.clamp(anchor));
        let position = (0..48)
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
            .unwrap_or(origin);
        result.push(Handle {
            point,
            axis: Vec3(1., 0., 0.),
            control,
            label,
            offset: position - anchor,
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
                S::HeadSize => (1., 0.25, 7.),
                S::HeadHeight => (1., 0.75, 5.),
            };
            attach(Control::Spiral(c), c.label(), t, u, angle);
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
            && self.drag.is_none_or(|h| h.control == Control::MouthCap)
            && self
                .hit(document, scene, point)
                .is_some_and(|h| h.control == Control::MouthCap)
            && let Some(mut p) = document.primitive().cloned()
        {
            p.filled = !p.filled;
            if p.filled {
                p.growth.hollow = false;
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
            Control::MouthCap => return,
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
        let hovered = pointer.and_then(|p| self.hit(document, scene, p));
        for h in placed_handles(params, document, scene) {
            let anchor = scene.project(h.point);
            let point = screen_point(h, scene);
            let hot =
                self.drag.is_none() && hovered.is_some_and(|hover| hover.control == h.control);
            let active = self.drag.is_some_and(|drag| drag.control == h.control);
            let (color, marker) = match h.control {
                Control::Resolution(Resolution::Spans(axis)) => {
                    (controls::AXES[axis], controls::Marker::Diamond)
                }
                Control::Dimension(axis) => (controls::AXES[axis], controls::Marker::Square),
                Control::Resolution(_) => (controls::TOPOLOGY, controls::Marker::Diamond),
                Control::MouthCap => (controls::ACTION, controls::Marker::Square),
                Control::Uniform => (controls::SHAPE, controls::Marker::Square),
                _ => (controls::SHAPE, controls::Marker::Circle),
            };
            if h.offset != Vec2::ZERO
                && !matches!(h.control, Control::Resolution(_))
                && (scene.rect.contains(anchor) || hot || active)
            {
                painter.line_segment(
                    [anchor, point],
                    egui::Stroke::new(1_f32, color.gamma_multiply(0.6)),
                );
            }
            controls::marker(painter, point, marker, color, hot || active);
            if let Control::Resolution(control) = h.control {
                controls::label(
                    painter,
                    point + Vec2::new(14., -7.),
                    &format!("{} · {}", h.label, control.value(params)),
                    color,
                );
            }
            if (hot || active) && h.control == Control::MouthCap {
                controls::label(painter, point + Vec2::new(14., -8.), h.label, color);
            } else if hot || active {
                let axis = h.axis.norm();
                let projected = if matches!(
                    h.control,
                    Control::Resolution(_)
                        | Control::Shell(_)
                        | Control::Valve(_)
                        | Control::Spiral(_)
                        | Control::Ornament(_)
                ) {
                    Vec2::X
                } else {
                    scene.axis_direction(h.point, axis)
                };
                let direction = if projected.length_sq() > 0.04 {
                    projected.normalized()
                } else {
                    Vec2::X
                };
                painter.line_segment(
                    [point - direction * 28., point - direction * 12.],
                    egui::Stroke::new(1_f32, color),
                );
                if !matches!(h.control, Control::Resolution(_)) {
                    painter.line_segment(
                        [point + direction * 12., point + direction * 28.],
                        egui::Stroke::new(1_f32, color),
                    );
                }
                let caption = if let Control::Spiral(c) = h.control {
                    format!("{}  {:.3}  ↔", h.label, c.value(&params.spiral))
                } else if let Control::Ornament(o) = h.control {
                    format!("{}  {:.3}  ↔", h.label, o.info(params).1)
                } else if let Control::Valve(control) = h.control {
                    let precision = if control.count() { 0 } else { 3 };
                    format!(
                        "{}  {:.*}  ↔",
                        h.label,
                        precision,
                        control.value(&params.valve)
                    )
                } else if let Control::Shell(control) = h.control {
                    format!("{}  {:.3}  ↔", h.label, control.value(params))
                } else if matches!(h.control, Control::Resolution(_)) {
                    "Drag left / right · 12 px per span".to_owned()
                } else {
                    h.label.to_owned()
                };
                let caption_point = if matches!(h.control, Control::Resolution(_)) {
                    point + Vec2::new(14., -30. - h.offset.y)
                } else {
                    point + Vec2::new(14., -30.)
                };
                controls::label(painter, caption_point, &caption, color);
            }
        }
        painter.text(
            super::navigation::inner(scene.rect).left_bottom() + Vec2::new(8., if matches!(params.kind,Kind::Shell|Kind::Spiral) {-42.}else{-8.}),
            egui::Align2::LEFT_BOTTOM,
            if params.kind==Kind::Spiral {"Spiral · drag circles left / right to shape · diamonds for resolution"} else if params.kind==Kind::Shell && params.bivalve {"Bivalve · hover for names · drag circles left / right to shape"} else if params.kind==Kind::Shell {"Spiral · drag circles to shape · gold square to cap · diamonds for resolution"} else {"Primitive · teal: shape · axis-colored diamonds: spans (drag left / right) · convert to sculpt"},
            egui::FontId::proportional(13.),
            controls::NEUTRAL,
        );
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
    fn spiral_modes_and_shell_ridges_drag_and_undo() {
        use crate::sculpt::{Spiral, SpiralMode};
        for mode in [
            None,
            Some(SpiralMode::Flat),
            Some(SpiralMode::Spring),
            Some(SpiralMode::Screw),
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
                Kind::Circle | Kind::Icosphere => 1,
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
                        .is_some_and(|h| h.control == handle.control)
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
