use super::*;
use egui::{Color32, Rect, Stroke};

pub(crate) fn names_id() -> egui::Id {
    egui::Id::new("primitive_handle_names")
}
fn names(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(names_id()).unwrap_or(false))
}
impl Handle {
    pub(super) fn readout(self, p: &Primitive) -> String {
        use Control::*;
        let v = match self.control {
            Shape(d) => d.value(p),
            Uniform => {
                return format!("Size   {:.2} × {:.2} × {:.2}", p.size.0, p.size.1, p.size.2);
            }
            Dimension(i) => [p.size.0, p.size.1, p.size.2][i],
            Radius => p.radius,
            TopRadius => p.top_radius,
            TubeRadius => p.tube_radius,
            Resolution(r) => return format!("{}   {}", self.label, r.value(p)),
            MouthCap => return self.label.into(),
            Cap(i) => {
                return format!(
                    "{}   {}",
                    self.label,
                    if p.caps()[i] { "On" } else { "Off" }
                );
            }
            Hole => return format!("Inner hole   {:.1}%", 100. * p.hole()),
            Shell(c) => c.value(p),
            Spiral(c) => c.value(&p.spiral),
            Valve(c) => c.value(&p.valve),
            Ornament(o) => o.info(p).1,
        };
        let value = format!("{v:.3}");
        format!(
            "{}   {}",
            self.label,
            value.trim_end_matches('0').trim_end_matches('.')
        )
    }
    pub(super) fn effect(self, p: &Primitive) -> &'static str {
        use Control::*;
        use SpiralControl as S;
        match self.control {
            Shape(d) => d.spec().3,
            Dimension(0) => "Change the width along the local X axis.",
            Dimension(1) => "Change the height along the local Y axis.",
            Dimension(_) => "Change the depth along the local Z axis.",
            Uniform => "Resize all three dimensions together.",
            Radius if p.kind == Kind::Torus => {
                "Move the tube closer to or farther from the centre."
            }
            Radius if p.kind == Kind::Cylinder => "Resize both ends of the cylinder together.",
            Radius if p.kind == Kind::Cone => "Resize the base without changing the top.",
            Radius => "Change the distance from the centre to the rim.",
            TopRadius => "Resize the upper rim. Zero makes a point.",
            TubeRadius => "Thicken or thin the tube around the ring.",
            Cap(i) if p.caps()[i] => "Click to remove this end face and leave open edges.",
            Cap(_) => "Click to cap this end around any opening.",
            Hole if p.kind == Kind::Circle => "Widen the centre cutout. Zero fills the disc.",
            Hole if p.kind == Kind::Shell => "Hollow the mouth. Open tip makes a through-hole.",
            Hole if p.kind == Kind::Spiral && p.spiral.mode.shaft() => {
                "Drill along the shaft within the narrowest section."
            }
            Hole => "Widen the opening inside the rim. Zero removes the inner wall.",
            MouthCap if p.filled => "Click to remove the cap from the mouth.",
            MouthCap if p.growth.hollow => "Click to seal the mouth and turn off Hollow wall.",
            MouthCap => "Click to seal the mouth.",
            Resolution(r) => r.effect(p),
            Valve(c) => c.spec().2,
            Shell(c) => c.hint(),
            Ornament(o) => o.effect(),
            Spiral(c) => match c {
                S::HeadSize if !p.spiral.mode.shaft() => "Scale the outside relative to the bore.",
                S::HeadHeight if !p.spiral.mode.shaft() => "Change the thickness of the washer.",
                S::Start if !p.spiral.mode.shaft() && p.spiral.mode.hardware() => {
                    "Match the shaft radius of the bolt."
                }
                S::Shank => "Leave a smooth section below the head. Zero threads the full bolt.",
                S::Clearance => "Add space around the matching thread.",
                S::Angle => "Widen the included angle under the head.",
                S::Roundness => "Increase the curved portion of the crown.",
                S::Width => "Widen the recess within the top face.",
                S::Rotation => "Turn the drive around the shaft.",
                S::Recess => "Cut the drive farther into the head or shaft.",
                S::Bevel => "Widen the bevel at the top edge.",
                S::Depth if p.spiral.mode == SpiralMode::Washer => {
                    "Match the thread height for the washer opening."
                }
                S::Depth if p.spiral.mode == SpiralMode::Nut => "Cut deeper threads into the bore.",
                S::Turns => "Change the number of revolutions.",
                S::Start if p.spiral.mode.hardware() => "Resize the shaft at the point end.",
                S::End if p.spiral.mode.hardware() => "Resize the shaft at the head end.",
                S::Start => "Move the first coil away from the centre.",
                S::End => "Move the last coil away from the centre.",
                S::Wire => "Change the thickness of the wire.",
                S::Pitch if p.spiral.mode.hardware() => {
                    "Change the spacing between adjacent threads."
                }
                S::Pitch => "Change the distance along the axis per turn.",
                S::Phase => "Rotate the starting angle around the axis.",
                S::Taper => "Scale the wire at the end. 1 keeps it even.",
                S::Aspect => "Flatten or stretch the wire section. 1 is round.",
                S::Depth => "Raise the thread above the shaft.",
                S::Crest => "Widen the thread across each turn.",
                S::Tip => "Extend the tapered point along the shaft.",
                S::HeadSize => "Scale the head radius relative to the shaft.",
                S::HeadHeight => "Change how far the head rises above the shaft.",
            },
        }
    }
    pub(super) fn direction(self, scene: &Scene) -> Vec2 {
        if matches!(
            self.control,
            Control::Dimension(_)
                | Control::Radius
                | Control::TopRadius
                | Control::TubeRadius
                | Control::Uniform
        ) {
            let v = scene.axis_direction(self.point, self.axis.norm());
            if v.length_sq() > 0.04 {
                return v.normalized();
            }
        }
        Vec2::X
    }
}

impl Ornament {
    fn effect(self) -> &'static str {
        match self {
            Self::Ribs => "Count ribs running from tip to mouth. Zero removes them.",
            Self::Rings => "Count ridges across the coil. Zero removes them.",
            Self::Height => "Raise the ribs above the surface.",
            Self::Flare => "Spread the lip outwards at the rim.",
            Self::Wall => "Change the thickness of the hollow shell.",
            Self::Opening => "Swing the paired halves apart at the hinge.",
        }
    }
}
impl Resolution {
    fn effect(self, p: &Primitive) -> &'static str {
        match self {
            Self::Spans(0) => "Divide the width into more or fewer strips.",
            Self::Spans(1) => "Divide the height into more or fewer strips.",
            Self::Spans(_) => "Divide the depth into more or fewer strips.",
            Self::Subdivisions if p.kind == Kind::RoundedBox => {
                "Add steps around the rounded corners."
            }
            Self::Segments if p.kind == Kind::Gear => "Change the number of teeth on the gear.",
            Self::Rings if p.kind == Kind::Pipe => "Add steps along the pipe bend.",
            Self::Rings if p.kind == Kind::Lathe => "Add steps between the profile points.",
            Self::Rings if matches!(p.kind, Kind::Prism | Kind::Gear) => {
                "Divide the height into more strips."
            }
            Self::Rings if p.kind == Kind::Capsule => "Add steps to the rounded ends.",
            Self::Subdivisions => "Split each triangle into four per level.",
            Self::Segments if matches!(p.kind, Kind::Shell | Kind::Spiral) => {
                "Set the number of steps along each turn."
            }
            Self::Segments => "Set the number of steps around the centre.",
            Self::Rings if p.kind == Kind::UvSphere => "Divide the sphere from pole to pole.",
            Self::Rings => "Set the number of sides around each section.",
        }
    }
}

fn guide(
    painter: &egui::Painter,
    scene: &Scene,
    doc: &Document,
    p: &Primitive,
    h: Handle,
    color: Color32,
) {
    let stroke = Stroke::new(2_f32, color);
    let anchor = if h.control == Control::Radius && p.kind == Kind::Torus {
        scene.project(p.control_point(Vec3(p.radius, 0., 0.)))
    } else {
        scene.project(h.point)
    };
    if let Some((start, count, closed)) = h.section {
        if let Some(row) = doc.mesh().vertices.get(start..start + count) {
            let points = row.iter().map(|&v| scene.project(v)).collect();
            painter.add(if closed {
                egui::Shape::closed_line(points, stroke)
            } else {
                egui::Shape::line(points, stroke)
            });
        }
    } else if matches!(h.control, Control::Uniform | Control::Resolution(_)) {
        painter.rect_stroke(scene.active_bounds, 4., stroke, egui::StrokeKind::Middle);
        return;
    } else {
        let from = match h.control {
            Control::Shape(Dial::Key(i)) => p.control_point(Vec3(0., i as f32 * 0.4 - 1., 0.)),
            Control::Dimension(_) => p.center * 2. - h.point,
            Control::TopRadius => p.control_point(Vec3(0., 1., 0.)),
            Control::Radius if matches!(p.kind, Kind::Cylinder | Kind::Cone) => {
                p.control_point(Vec3(0., -1., 0.))
            }
            Control::TubeRadius => p.control_point(Vec3(p.radius, 0., 0.)),
            _ => p.center,
        };
        painter.line_segment([scene.project(from), anchor], stroke);
    }
    painter.circle_filled(anchor, 4., color);
}

// Try all four sides, then move farther out for clustered handles.
fn place(size: Vec2, at: Pos2, clip: Rect, occupied: &[Rect], gap: f32) -> Rect {
    let mut best = Rect::NOTHING;
    let mut score = f32::INFINITY;
    for i in 0..8 {
        let d = gap + i as f32 * 24.;
        for offset in [
            Vec2::new(d + size.x / 2., 0.),
            Vec2::new(-d - size.x / 2., 0.),
            Vec2::new(0., -d - size.y / 2.),
            Vec2::new(0., d + size.y / 2.),
        ] {
            let center = at + offset;
            let mut r = Rect::from_center_size(center, size);
            r = r.translate(clip.clamp(r.min) - r.min);
            r = r.translate(clip.clamp(r.max) - r.max);
            let overlap = occupied
                .iter()
                .filter(|o| r.intersects(**o))
                .map(|o| r.intersect(*o).area())
                .sum::<f32>();
            if overlap == 0. {
                return r;
            }
            if overlap < score {
                score = overlap;
                best = r
            }
        }
    }
    best
}

pub(super) fn paint(
    painter: &egui::Painter,
    scene: &Scene,
    doc: &Document,
    p: &Primitive,
    handles: &[Handle],
    focus: Option<Control>,
) {
    let show = names(painter.ctx());
    let clip = super::super::navigation::inner(scene.rect).shrink(5.);
    if clip.width() < 60. || clip.height() < 40. {
        return;
    }
    let mut occupied: Vec<_> = handles
        .iter()
        .map(|h| Rect::from_center_size(screen_point(*h, scene), Vec2::splat(26.)))
        .collect();
    occupied.push(Rect::from_min_size(
        scene.rect.right_top() - Vec2::new(150., 0.),
        Vec2::splat(150.),
    ));
    let selected = handles.iter().find(|h| Some(h.control) == focus);
    if let Some(&h) = selected {
        guide(painter, scene, doc, p, h, h.style().0);
    }
    for &h in handles {
        let point = screen_point(h, scene);
        let (color, marker) = h.style();
        let active = Some(h.control) == focus;
        if h.offset != Vec2::ZERO && !matches!(h.control, Control::Resolution(_)) {
            painter.line_segment(
                [scene.project(h.point), point],
                Stroke::new(
                    if active { 2_f32 } else { 1_f32 },
                    if active {
                        color
                    } else {
                        color.gamma_multiply(0.6)
                    },
                ),
            );
        }
        controls::marker(painter, point, marker, color, active);
    }
    let font = egui::FontId::proportional(13.);
    let bg = Color32::from_rgb(22, 28, 37);
    if let Some(&h) = selected {
        let point = screen_point(h, scene);
        let color = h.style().0;
        let mut lines = vec![
            (h.readout(p), color),
            (h.effect(p).into(), controls::NEUTRAL),
        ];
        if !matches!(h.control, Control::MouthCap | Control::Cap(_)) {
            let dir = h.direction(scene);
            for (sign, symbol) in [(1., "+"), (-1., "−")] {
                let v = dir * sign;
                painter.arrow(point + v * 13., v * 18., Stroke::new(2_f32, color));
                let end = point + v * 40.;
                painter.circle_filled(end, 8., bg);
                painter.text(
                    end,
                    egui::Align2::CENTER_CENTER,
                    symbol,
                    font.clone(),
                    color,
                );
                occupied.push(Rect::from_center_size(end, Vec2::splat(18.)));
            }
            let tip = match h.control {
                Control::Hole => "− Smaller     Larger +",
                Control::Shell(ShellControl::Taper) => "− Equal widths at 0     Narrower tip +",
                Control::Spiral(SpiralControl::Pitch) => "− Closer     Wider spacing +",
                Control::Resolution(_) => "− Fewer     More +",
                _ if dir == Vec2::X => "− Decrease     Increase +",
                _ => "Drag toward + to increase",
            };
            lines.push((tip.into(), color));
        }
        let rows: Vec<_> = lines
            .into_iter()
            .map(|(s, c)| painter.layout(s, font.clone(), c, (clip.width() - 24.).min(265.)))
            .collect();
        let width = rows.iter().map(|g| g.size().x).fold(0., f32::max);
        let height = rows.iter().map(|g| g.size().y + 4.).sum::<f32>();
        let card = place(
            Vec2::new(width + 20., height + 12.),
            point,
            clip,
            &occupied,
            20.,
        );
        painter.rect_filled(card, 6., bg);
        painter.rect_stroke(
            card,
            6.,
            Stroke::new(1_f32, color),
            egui::StrokeKind::Inside,
        );
        let mut pos = card.min + Vec2::new(10., 8.);
        for row in rows {
            let y = row.size().y;
            painter.galley(pos, row, controls::NEUTRAL);
            pos.y += y + 4.;
        }
        occupied.push(card.expand(5.));
    }
    for &h in handles {
        let pt = screen_point(h, scene);
        if Some(h.control) == focus || !scene.rect.contains(pt) {
            continue;
        }
        let label = if let Control::Resolution(r) = h.control {
            format!("{} · {}", h.label, r.value(p))
        } else if show {
            h.label.into()
        } else {
            continue;
        };
        let color = h.style().0;
        let galley = painter.layout_no_wrap(label, egui::FontId::proportional(12.), color);
        let r = place(galley.size() + Vec2::new(10., 6.), pt, clip, &occupied, 14.);
        if occupied.iter().any(|o| o.intersects(r)) {
            continue;
        }
        occupied.push(r.expand(3.));
        let to = r.clamp(pt);
        painter.line_segment(
            [pt + (to - pt).normalized() * 7., to],
            Stroke::new(1_f32, color),
        );
        painter.rect_filled(r, 3., bg);
        painter.galley(r.min + Vec2::new(5., 3.), galley, color);
    }
}
