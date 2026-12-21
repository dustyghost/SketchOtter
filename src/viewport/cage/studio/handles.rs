//! Inline shape controls and a projected rail for the influence interval.
use super::*;
use controls::{ACTION, AXES, HIT_RADIUS, Marker, SHAPE, TOPOLOGY};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Point(usize),
    Amount,
    Direction,
    Origin,
    Start,
    End,
    Falloff,
}
use Part::*;

#[derive(Clone, Copy)]
enum Motion {
    Plane(Vec3),
    // Projected travel that changes the value by one unit.
    Linear(Vec2),
    Rotate(Pos2),
    Pivot(Vec2),
}
#[derive(Clone, Copy)]
struct Handle {
    part: Part,
    pos: Pos2,
    motion: Motion,
}
pub(super) struct Movement {
    handle: Handle,
    start: Pos2,
    previous: Pos2,
    degrees: f32,
    before: Modifier,
}
impl Movement {
    fn update(
        &mut self,
        m: &mut Modifier,
        pos: Pos2,
        scene: &Scene,
        selected: &[usize],
        lock: Option<Axis>,
    ) {
        let old = &self.before;
        let change = match self.handle.motion {
            Motion::Plane(anchor) => {
                let mut delta = old
                    .cage
                    .local_vector(scene.at_depth(pos, anchor) - scene.at_depth(self.start, anchor));
                if let Some(a) = lock {
                    delta = a.vector() * delta.dot(a.vector());
                }
                for &i in selected {
                    if m.tool == Curve {
                        m.curve[i] = old.curve[i] + delta;
                    } else {
                        m.offsets[i] = old.offsets[i] + delta;
                    }
                }
                return;
            }
            Motion::Linear(unit) => (pos - self.start).dot(unit) / unit.length_sq().max(1e-8),
            Motion::Pivot(unit) => {
                let p = old.origin(old.start + old.pivot * (old.end - old.start));
                let travel = pos - self.start;
                let along = unit.normalized() * travel.dot(unit.normalized());
                scene
                    .axis_parameter(
                        self.handle.pos + along,
                        old.cage.world(p),
                        old.cage.vector(old.axis.vector()),
                    )
                    .map(|distance| distance / (old.length() * (old.end - old.start)))
                    .unwrap_or_else(|| travel.dot(unit) / unit.length_sq().max(1e-8))
            }
            Motion::Rotate(center) => {
                let a = self.previous - center;
                let b = pos - center;
                if b.length() > 5. {
                    self.degrees += a.rot90().dot(b).atan2(a.dot(b)).to_degrees();
                    self.previous = pos;
                }
                self.degrees
            }
        };
        match self.handle.part {
            Amount => {
                let range = amount_control(m.tool).3;
                m.amount = (old.amount + change).clamp(*range.start(), *range.end());
            }
            Direction => m.direction = old.direction + change,
            Start => m.start = (old.start + change).clamp(0., (old.end - 0.01).max(0.)),
            End => m.end = (old.end + change).clamp((old.start + 0.01).min(1.), 1.),
            Origin => m.pivot = (old.pivot + change).clamp(0., 1.),
            Falloff => m.feather = (old.feather + change).clamp(0., 0.5),
            Point(_) => unreachable!(),
        }
    }
}

impl Part {
    fn style(self, m: &Modifier) -> (Color32, Marker) {
        match self {
            Start | End => (AXES[m.axis as usize], Marker::Square),
            Falloff => (TOPOLOGY, Marker::Diamond),
            Direction | Origin => (ACTION, Marker::Diamond),
            _ => (SHAPE, Marker::Circle),
        }
    }
    fn label(self, m: &Modifier) -> String {
        match self {
            Start => format!("Start · {:.1}%", 100. * m.start),
            End => format!("End · {:.1}%", 100. * m.end),
            Falloff => format!("Falloff · {:.1}%", 100. * m.feather),
            Origin => format!(
                "{} · {:.1}%",
                if m.tool == Pose { "Joint" } else { "Origin" },
                100. * m.pivot
            ),
            Direction => format!("Direction · {:.1}°", m.direction),
            Amount if m.safe && m.limited() => {
                format!("Bend · {:.1}° limit", m.bend_limit().copysign(m.amount))
            }
            Amount => format!("{:?} · {:.1}{}", m.tool, m.amount, amount_control(m.tool).1),
            Point(i) => {
                let d = if m.tool == Curve {
                    m.curve[i]
                } else {
                    m.offsets[i]
                };
                format!("{} · X {:+.2}  Y {:+.2}  Z {:+.2}", i + 1, d.0, d.1, d.2)
            }
        }
    }
}

#[derive(Default)]
struct Layout {
    markers: Vec<Handle>,
    strokes: Vec<(Pos2, Pos2, Handle)>,
}
impl Layout {
    fn add(&mut self, part: Part, pos: Pos2, motion: Motion) {
        self.markers.push(Handle { part, pos, motion });
    }
    fn hit(&self, p: Pos2) -> Option<Handle> {
        let nearest = self
            .markers
            .iter()
            .min_by(|a, b| a.pos.distance(p).total_cmp(&b.pos.distance(p)));
        if let Some(h) = nearest
            && h.pos.distance(p) <= HIT_RADIUS
        {
            return Some(*h);
        }
        self.strokes
            .iter()
            .filter_map(|&(a, b, h)| {
                let v = b - a;
                let q = a + v * ((p - a).dot(v) / v.length_sq().max(1e-6)).clamp(0., 1.);
                let d = q.distance(p);
                (d <= 7.).then_some((d, Handle { pos: q, ..h }))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| h)
    }
    fn draw(
        &self,
        painter: &egui::Painter,
        m: &Modifier,
        active: Option<Part>,
        selected: &[usize],
    ) {
        for &(a, b, h) in &self.strokes {
            painter.line_segment(
                [a, b],
                (
                    if active == Some(h.part) { 3. } else { 1.8 },
                    h.part.style(m).0,
                ),
            );
        }
        for h in &self.markers {
            let (mut color, marker) = h.part.style(m);
            if let Point(i) = h.part
                && selected.contains(&i)
            {
                color = ACTION;
            }
            controls::marker(painter, h.pos, marker, color, active == Some(h.part));
        }
        // Keep dense point grids readable. Show precise offsets on hover or drag.
        if let Some(h) = self
            .markers
            .iter()
            .find(|h| Some(h.part) == active)
            .or_else(|| self.markers.iter().find(|h| h.part == Amount))
        {
            controls::label(
                painter,
                h.pos + Vec2::new(14., -24.),
                &h.part.label(m),
                h.part.style(m).0,
            );
        }
    }
    fn points(&mut self, m: &Modifier, scene: &Scene, painter: &egui::Painter) {
        let line = |a, b| {
            if let Some(seg) = scene.clip_segment([a, b]) {
                painter.line_segment(seg, (1.3, SHAPE));
            }
        };
        let points: Vec<_> = if m.tool == Lattice {
            (0..m.offsets.len())
                .map(|i| m.cage.world(m.control(i) + m.offsets[i]))
                .collect()
        } else {
            m.curve
                .iter()
                .enumerate()
                .map(|(i, &d)| {
                    m.cage
                        .world(m.origin(m.start + (m.end - m.start) * i as f32 / 3.) + d)
                })
                .collect()
        };
        if m.tool == Lattice {
            for (i, &p) in points.iter().enumerate() {
                for stride in [1, m.n, m.n * m.n] {
                    if i / stride % m.n != 0 {
                        line(p, points[i - stride]);
                    }
                }
            }
        } else {
            for pair in points.windows(2) {
                line(pair[0], pair[1]);
            }
            let mut last = m.point(m.cage.world(m.origin(m.start)));
            for j in 1..=32 {
                let p = m.point(
                    m.cage
                        .world(m.origin(m.start + (m.end - m.start) * j as f32 / 32.)),
                );
                line(last, p);
                last = p;
            }
        }
        for (i, p) in points.into_iter().enumerate() {
            if !scene.visible_depth(p) {
                continue;
            }
            let anchor = scene.project(p);
            let mut pos = anchor;
            while self.markers.iter().any(|h| h.pos.distance(pos) < 17.) {
                pos.x += 18.;
            }
            painter.line_segment([anchor, pos], (1., SHAPE));
            self.add(Point(i), pos, Motion::Plane(p));
        }
    }
    fn arc(&mut self, part: Part, center: Pos2, radius: f32, degrees: f32) {
        let motion = Motion::Rotate(center);
        let start = Vec2::angled(-degrees.to_radians());
        let pos = center + start * radius;
        self.add(part, pos, motion);
        let mut last = pos;
        for j in 1..=36 {
            let angle = -degrees.to_radians() + PI * 1.5 * j as f32 / 36.;
            let next = center + Vec2::angled(angle) * radius;
            self.strokes
                .push((last, next, Handle { part, pos, motion }));
            last = next;
        }
    }
    fn ring(&mut self, center: Pos2, side: Vec2, base: f32, gain: f32, amount: f32, tilt: f32) {
        let radius = (base * (1. + gain * amount * 0.01)).max(10.);
        let depth = (radius * tilt).max(12.);
        let motion = |v: Vec2| Motion::Linear(v.normalized() * (base * gain * 0.01));
        for sign in [-1., 1.] {
            self.add(Amount, center + side * (radius * sign), motion(side * sign));
        }
        let mut last = center + side * radius;
        for j in 1..=64 {
            let (s, c) = (TAU * j as f32 / 64.).sin_cos();
            let next = center + side * (radius * c) + side.rot90() * (depth * s);
            self.strokes.push((
                last,
                next,
                Handle {
                    part: Amount,
                    pos: next,
                    motion: motion(next - center),
                },
            ));
            last = next;
        }
    }
    fn build(m: &Modifier, scene: &Scene, painter: &egui::Painter) -> Self {
        let mut layout = Self::default();
        let project = |t| scene.project(m.cage.world(m.origin(t)));
        let delta = project(1.) - project(0.);
        // A short screen-space rail keeps end-on axes editable.
        let axis = if delta.length() < 20. {
            Vec2::new(0., -1.)
        } else {
            delta.normalized()
        };
        let mut side = axis.rot90();
        if side.x < 0. || (side.x.abs() < 0.01 && side.y > 0.) {
            side = -side;
        }
        let span = axis * delta.length().max(150.);
        let root = project(0.5) - span * 0.5;
        let width = (0..8)
            .map(|i| (scene.project(m.cage.corner(i)) - root).dot(side).abs())
            .fold(0_f32, f32::max);
        // Keep the interval endpoints reachable as the width ring expands.
        let gain = match m.tool {
            Bulge => 1.,
            Taper => m.pivot.max(1. - m.pivot),
            Flare => m.pivot.max(1. - m.pivot).powi(2),
            _ => 0.,
        };
        let reach = width.max(32.) * (1. + gain * m.amount * 0.01);
        // In short views the preview panel occupies the left of the model.
        let rail_side = if scene.rect.height() < 600. && side.x > 0.5 {
            -side
        } else {
            side
        };
        let rail = root
            - rail_side
                * (width + 40.)
                    .max(reach + 26.)
                    .clamp(65., scene.rect.width().max(240.) * 0.38);
        let range = m.end - m.start;
        let low = rail + span * m.start;
        let mut high = rail + span * m.end;
        if low.distance(high) < 22. {
            high += rail_side * 22.;
        }
        let tint = AXES[m.axis as usize];
        painter.line_segment([rail, rail + span], (1., controls::NEUTRAL));
        painter.line_segment([low, high], (2.5, tint));
        for (part, p, t) in [(Start, low, m.start), (End, high, m.end)] {
            painter.line_segment([p, project(t)], (1., tint.gamma_multiply(0.55)));
            layout.add(part, p, Motion::Linear(span));
        }
        let length = span * range;
        let fade = low + length * m.feather - rail_side * 22.;
        painter.line_segment([fade, fade + rail_side * 22.], (1., TOPOLOGY));
        painter.line_segment(
            [
                high - length * m.feather,
                high - length * m.feather - rail_side * 12.,
            ],
            (2., TOPOLOGY),
        );
        layout.add(Falloff, fade, Motion::Linear(length));
        if matches!(m.tool, Lattice | Curve) {
            layout.points(m, scene, painter);
            return layout;
        }
        let pivot = m.start + m.pivot * range;
        let origin = if delta.length() < 20. {
            root + span * pivot
        } else {
            project(pivot)
        };
        if m.tool != Bulge {
            layout.add(
                Origin,
                origin,
                if delta.length() < 20. {
                    Motion::Linear(length)
                } else {
                    Motion::Pivot(delta * range)
                },
            );
        }
        let far = if m.pivot > 0.5 { m.start } else { m.end };
        let tip = if delta.length() < 20. {
            root + span * far
        } else {
            project(far)
        };
        let sign = if far == m.start { -1. } else { 1. };
        let arrow = |start: Pos2, d: Vec2| {
            painter.arrow(start, d, (2., SHAPE));
        };
        match m.tool {
            Bend | Twist | Pose => {
                let center = if m.tool == Twist { tip } else { origin };
                layout.arc(Amount, center, 53., m.amount);
            }
            Taper | Flare | Bulge => {
                let t = if m.tool == Bulge {
                    (m.start + m.end) * 0.5
                } else {
                    far
                };
                layout.ring(
                    project(t),
                    side,
                    width.max(32.),
                    gain,
                    m.amount,
                    m.cage.vector(m.axis.vector()).dot(scene.view).abs(),
                );
            }
            Stretch => {
                let travel = axis * sign * ((tip - origin).length().max(55.));
                let end = origin + travel * (1. + m.amount * 0.01) + axis * sign * 23.;
                arrow(origin, end - origin);
                layout.add(Amount, end, Motion::Linear(travel * 0.01));
            }
            Shear => {
                let direction =
                    scene.axis_direction(m.cage.world(m.origin(far)), m.cage.vector(m.toward()));
                let travel = if direction.length() < 0.1 {
                    side
                } else {
                    direction
                } * scene.scale_at(m.cage.world(m.origin(far)))
                    * sign
                    * m.pivot.max(1. - m.pivot);
                let end = tip + travel * m.amount + travel.normalized() * 35.;
                let start = end - travel.normalized() * 35.;
                painter.line_segment([tip, start], (1.5, SHAPE));
                arrow(start, end - start);
                layout.add(Amount, end, Motion::Linear(travel));
            }
            _ => unreachable!(),
        }
        if matches!(m.tool, Bend | Pose | Shear) {
            let d = scene.axis_direction(m.cage.world(m.origin(pivot)), m.cage.vector(m.toward()));
            let end = origin
                + if d.length() < 0.1 {
                    side
                } else {
                    d.normalized()
                } * 85.;
            painter.line_segment([origin, end], (1.5, ACTION));
            layout.add(Direction, end, Motion::Linear(Vec2::X));
        }
        layout
    }
}

impl Session {
    pub(super) fn handles(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        scene: &Scene,
        allow: bool,
    ) -> bool {
        let Some(m) = self.stack.edits.get_mut(self.index) else {
            return false;
        };
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let layout = Layout::build(m, scene, painter);
        let hit = pointer
            .filter(|_| allow && response.contains_pointer())
            .and_then(|p| layout.hit(p));
        let active = self
            .movement
            .as_ref()
            .map(|d| d.handle.part)
            .or_else(|| hit.map(|h| h.part));
        layout.draw(painter, m, active, &self.selected);
        if ui.input(|i| i.pointer.primary_pressed())
            && let (Some(handle), Some(start)) = (hit, pointer)
        {
            if let Point(i) = handle.part {
                let shift = ui.input(|i| i.modifiers.shift);
                if shift && self.selected.len() > 1 && self.selected.contains(&i) {
                    self.selected.retain(|&j| j != i);
                    return true;
                }
                if !self.selected.contains(&i) {
                    if !shift {
                        self.selected.clear();
                    }
                    self.selected.push(i);
                }
            }
            self.movement = Some(Movement {
                handle,
                start,
                previous: start,
                degrees: 0.,
                before: m.clone(),
            });
        }
        if let Some(drag) = &mut self.movement {
            if let Some(pos) = pointer {
                drag.update(m, pos, scene, &self.selected, self.lock);
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.movement = None;
            }
            ui.ctx().request_repaint();
            return true;
        }
        false
    }
}
