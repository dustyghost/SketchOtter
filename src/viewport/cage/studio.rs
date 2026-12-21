use super::*;
use crate::sculpt::cage::{Stack, Tool};
use Tool::*;

pub(super) fn open(ui: &egui::Ui, scene: &Scene, enabled: bool) -> bool {
    egui::Area::new("open_deformations".into())
        .order(egui::Order::Foreground)
        .default_size(Vec2::new(120., 32.))
        .movable(false)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(scene.rect.right_bottom() - Vec2::splat(18.))
        .show(ui.ctx(), |ui| {
            ui.add_enabled(enabled, egui::Button::new("Edit modifiers"))
                .clicked()
        })
        .inner
}
struct Movement {
    start: Pos2,
    anchor: Vec3,
    before: Modifier,
}
pub(super) struct Session {
    stack: Stack,
    index: usize,
    selected: Vec<usize>,
    lock: Option<Axis>,
    frame: bool,
    movement: Option<Movement>,
    last: Vec<Modifier>,
    scratch: Option<crate::sculpt::Mesh>,
    fresh: Modifier,
    stale: bool,
    error: Option<String>,
}

impl Session {
    pub fn new(doc: &Document, cage: Cage, axis: Axis, mask: bool) -> Self {
        let mut stack = doc.deformation_stack();
        let fresh = Modifier::new(cage, axis, mask);
        let stale = stack.edits.is_empty() && doc.mesh_settings().deformations.is_some();
        if stack.edits.is_empty() {
            stack.edits.push(fresh.clone())
        }
        Self {
            index: stack.edits.len() - 1,
            stack,
            selected: vec![0],
            lock: None,
            frame: true,
            movement: None,
            last: vec![],
            scratch: None,
            fresh,
            stale,
            error: None,
        }
    }
    pub fn dragging(&self) -> bool {
        self.movement.is_some()
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        if self.stale {
            ui.label("Mesh or mask changed. Starting from the current shape.");
        }
        let edits = &mut self.stack.edits;
        let old = self.index;
        ui.horizontal_wrapped(|ui| {
            for (i, m) in edits.iter().enumerate() {
                ui.selectable_value(
                    &mut self.index,
                    i,
                    format!(
                        "{} · {:?}{}",
                        i + 1,
                        m.tool,
                        if m.enabled { "" } else { " (off)" }
                    ),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(edits.len() < 64, egui::Button::new("Add"))
                .clicked()
            {
                self.index = edits.len();
                edits.push(self.fresh.clone())
            }
            if !edits.is_empty() {
                if ui
                    .add_enabled(self.index > 0, egui::Button::new("Earlier"))
                    .clicked()
                {
                    edits.swap(self.index, self.index - 1);
                    self.index -= 1;
                }
                if ui
                    .add_enabled(self.index + 1 < edits.len(), egui::Button::new("Later"))
                    .clicked()
                {
                    edits.swap(self.index, self.index + 1);
                    self.index += 1;
                }
                if ui.button("Remove").clicked() {
                    edits.remove(self.index);
                    self.index = self.index.saturating_sub(1);
                    self.selected = vec![0];
                }
            }
        });
        if self.index != old {
            self.selected = vec![0]
        }
        let Some(m) = edits.get_mut(self.index) else {
            ui.label("Apply to restore the original shape.");
            return;
        };
        ui.separator();
        let previous = m.tool;
        ui.horizontal_wrapped(|ui| {
            for t in [
                Lattice, Bend, Twist, Taper, Bulge, Stretch, Shear, Flare, Pose, Curve,
            ] {
                ui.selectable_value(&mut m.tool, t, format!("{t:?}"));
            }
        });
        if previous != m.tool {
            m.amount = 0.;
            self.selected = vec![0];
            m.pivot = if m.tool == Pose { 0.5 } else { 0. };
        }
        ui.horizontal(|ui| {
            ui.label("Axis");
            for a in Axis::ALL {
                ui.selectable_value(&mut m.axis, a, format!("{a:?}"));
            }
        });
        if !matches!(m.tool, Lattice | Curve | Bulge) {
            ui.horizontal_wrapped(|ui| {
                ui.label("Origin");
                for (p, label) in [(0., "Start"), (0.5, "Centre"), (1., "End")] {
                    ui.selectable_value(&mut m.pivot, p, label);
                }
                percent(ui, &mut m.pivot, 0., 1.);
            });
        }
        if matches!(m.tool, Bend | Pose | Shear) {
            ui.horizontal(|ui| {
                ui.label("Direction");
                ui.add(egui::DragValue::new(&mut m.direction).suffix("°"));
                if ui.button("Flip").clicked() {
                    m.direction = (m.direction + 180.).rem_euclid(360.)
                }
            });
        }
        if matches!(m.tool, Lattice | Curve) {
            if m.tool == Lattice {
                ui.horizontal(|ui| {
                    ui.label("Grid");
                    for n in 2..=4 {
                        if ui.selectable_label(m.n == n, format!("{n}³")).clicked() && m.n != n {
                            m.resize_grid(n);
                            self.selected = vec![0];
                        }
                    }
                });
            }
            ui.label("Drag points · Shift selects several");
            ui.horizontal(|ui| {
                ui.label("Motion");
                axis_option(ui, &mut self.lock);
            });
            let offsets = if m.tool == Curve {
                &mut m.curve[..]
            } else {
                &mut m.offsets[..]
            };
            let mut index = self.selected[0] + 1;
            ui.horizontal(|ui| {
                ui.label("Point");
                if ui
                    .add(egui::DragValue::new(&mut index).range(1..=offsets.len()))
                    .changed()
                {
                    self.selected = vec![index - 1];
                }
                ui.label(format!("of {}", offsets.len()));
            });
            let before = offsets[index - 1];
            let mut d = before;
            ui.horizontal_wrapped(|ui| {
                for (name, v) in [("X", &mut d.0), ("Y", &mut d.1), ("Z", &mut d.2)] {
                    ui.add(egui::DragValue::new(v).speed(0.01).prefix(name));
                }
            });
            if before != d {
                for &i in &self.selected {
                    offsets[i] = offsets[i] + (d - before)
                }
            }
        } else {
            let (label, suffix, speed, range) = amount_control(m.tool);
            ui.horizontal(|ui| {
                ui.label(label);
                ui.add(
                    egui::DragValue::new(&mut m.amount)
                        .suffix(suffix)
                        .speed(speed)
                        .range(range),
                );
            });
        }
        if m.tool == Stretch {
            ui.checkbox(&mut m.volume, "Preserve volume");
        }
        if m.tool == Bend {
            ui.checkbox(&mut m.safe, "Limit bend to avoid folding");
            if m.limited() {
                ui.colored_label(
                    Color32::YELLOW,
                    if m.safe {
                        format!("Limited to {:.1}°", m.bend_limit())
                    } else {
                        "Inside of bend may fold".into()
                    },
                );
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Start");
            percent(ui, &mut m.start, 0., m.end - 0.01);
            ui.label("End");
            percent(ui, &mut m.end, m.start + 0.01, 1.);
        });
        ui.horizontal(|ui| {
            ui.label("Soft falloff");
            percent(ui, &mut m.feather, 0., 0.5);
        });
        ui.horizontal(|ui| {
            ui.label("Mirror");
            axis_option(ui, &mut m.symmetry);
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut m.enabled, "Enabled");
            ui.checkbox(&mut m.mask, "Respect mask");
            ui.checkbox(&mut self.frame, "Show frame");
        });
    }
    fn handles(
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
        let teal = Color32::from_rgb(78, 224, 207);
        let line = |a, b| {
            if let Some(seg) = scene.clip_segment([a, b]) {
                painter.line_segment(seg, (1.3, teal));
            }
        };
        let mut points = Vec::new();
        if m.tool == Lattice {
            for i in 0..m.offsets.len() {
                points.push(m.control(i) + m.offsets[i]);
            }
            for (i, &p) in points.iter().enumerate() {
                for stride in [1, m.n, m.n * m.n] {
                    if i / stride % m.n != 0 {
                        line(p, points[i - stride]);
                    }
                }
            }
        } else if m.tool == Curve {
            for (i, &d) in m.curve.iter().enumerate() {
                points.push(m.origin(m.start + (m.end - m.start) * i as f32 / 3.) + d);
            }
            for pair in points.windows(2) {
                line(pair[0], pair[1]);
            }
            let mut last = points[0];
            for j in 1..=32 {
                let q = m.point(m.origin(m.start + (m.end - m.start) * j as f32 / 32.));
                line(last, q);
                last = q;
            }
        } else {
            let origin = m.origin(m.start + m.pivot * (m.end - m.start));
            line(m.origin(m.start), m.origin(m.end));
            if matches!(m.tool, Bend | Shear | Pose) {
                points.push(origin + m.toward() * (m.cage.high - m.cage.low).len() * 0.35);
                line(origin, points[0]);
            }
            points.push(m.point(m.origin(if m.pivot > 0.5 { m.start } else { m.end })));
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let mut hit = None;
        let mut positions = Vec::<Pos2>::new();
        for (i, &p) in points.iter().enumerate() {
            if !scene.visible_depth(p) {
                continue;
            }
            let anchor = scene.project(p);
            let mut pos = anchor;
            while positions.iter().any(|q| q.distance(pos) < 15.) {
                pos.x += 16.;
            }
            positions.push(pos);
            painter.line_segment([anchor, pos], (1., teal));
            let over = pointer.is_some_and(|q| q.distance(pos) < 9.);
            if over {
                hit = Some(i)
            }
            let color = if over {
                Color32::WHITE
            } else if self.selected.contains(&i) {
                controls::ACTION
            } else {
                teal
            };
            painter.circle_filled(pos, 6., color);
            painter.circle_stroke(pos, 6., (1., Color32::BLACK));
            if !matches!(m.tool, Lattice | Curve) {
                painter.text(
                    pos + Vec2::new(9., 0.),
                    egui::Align2::LEFT_CENTER,
                    if i + 1 == points.len() {
                        "Amount"
                    } else {
                        "Direction"
                    },
                    egui::FontId::proportional(13.),
                    Color32::WHITE,
                );
            }
        }
        if allow
            && response.contains_pointer()
            && ui.input(|i| i.pointer.primary_pressed())
            && let (Some(i), Some(start)) = (hit, pointer)
        {
            if !ui.input(|i| i.modifiers.shift) || !matches!(m.tool, Lattice | Curve) {
                if !self.selected.contains(&i) || !matches!(m.tool, Lattice | Curve) {
                    self.selected = vec![i]
                }
            } else if !self.selected.contains(&i) {
                self.selected.push(i)
            }
            self.movement = Some(Movement {
                start,
                anchor: points[i],
                before: m.clone(),
            });
        }
        if let Some(drag) = &self.movement {
            if let Some(pos) = pointer {
                let dx = pos.x - drag.start.x;
                if matches!(m.tool, Lattice | Curve) {
                    let mut delta =
                        scene.at_depth(pos, drag.anchor) - scene.at_depth(drag.start, drag.anchor);
                    if let Some(a) = self.lock {
                        delta = a.vector() * delta.dot(a.vector());
                    }
                    for &i in &self.selected {
                        if m.tool == Curve {
                            m.curve[i] = drag.before.curve[i] + delta
                        } else {
                            m.offsets[i] = drag.before.offsets[i] + delta
                        }
                    }
                } else if self.selected[0] == 0 && points.len() == 2 {
                    m.direction = drag.before.direction + dx;
                } else {
                    let (_, _, speed, range) = amount_control(m.tool);
                    m.amount = (drag.before.amount + dx * speed as f32)
                        .clamp(*range.start(), *range.end());
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.movement = None
            }
            return true;
        }
        false
    }
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        scene: &Scene,
        doc: &mut Document,
        preview: &mut Option<Arc<DisplayMesh>>,
        allow: bool,
    ) -> Result<(bool, bool), String> {
        let mut apply = false;
        let mut cancel = false;
        let win = egui::Window::new("Deform")
            .default_pos(scene.rect.right_top() + Vec2::new(-310., 76.))
            .constrain_to(scene.rect)
            .default_width(280.)
            .default_height((scene.rect.height() - 120.).clamp(160., 640.))
            .resizable(false)
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                ui.set_max_width(280.);
                ui.spacing_mut().item_spacing.y = 4.;
                ui.add_enabled_ui(allow && !self.dragging(), |ui| {
                    ui.horizontal(|ui| {
                        apply = ui.button("Apply").clicked();
                        cancel = ui.button("Cancel").clicked();
                        if ui.button("Reset").clicked()
                            && let Some(m) = self.stack.edits.get_mut(self.index)
                        {
                            let tool = m.tool;
                            *m = Modifier::new(m.cage, m.axis, m.mask);
                            m.tool = tool;
                            self.selected = vec![0];
                        }
                    });
                    if let Some(message) = &self.error {
                        ui.colored_label(Color32::YELLOW, message);
                    }
                    egui::ScrollArea::vertical()
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                        )
                        .max_height((scene.rect.height() - 180.).max(100.))
                        .show(ui, |ui| self.controls(ui));
                });
            });
        if cancel {
            return Ok((true, true));
        }
        if apply {
            match doc.commit_deformations(self.stack.clone(), false) {
                Ok(()) => return Ok((true, true)),
                Err(e) => self.error = Some(e),
            }
        }
        let covered = win.is_some_and(|w| w.response.contains_pointer());
        let dragging = self.frame && self.handles(ui, response, painter, scene, allow && !covered);
        if self.last != self.stack.edits {
            self.last = self.stack.edits.clone();
            match self
                .stack
                .evaluate(doc.mesh_settings().level() - 1, &doc.mesh().mask)
            {
                Ok(vertices) => {
                    if let Some(cage) = Cage::fit_positions(&vertices) {
                        self.fresh.cage = cage;
                    }
                    self.error = None;
                    *preview = Some(Arc::new(scene.geometry.cage_preview(
                        doc,
                        vertices,
                        &mut self.scratch,
                    )));
                }
                Err(e) => {
                    self.error = Some(e);
                    *preview = None;
                }
            }
            ui.ctx().request_repaint();
        }
        Ok((false, dragging || covered))
    }
}
fn percent(ui: &mut egui::Ui, value: &mut f32, min: f32, max: f32) {
    let mut v = *value * 100.;
    if ui
        .add(
            egui::DragValue::new(&mut v)
                .range(min * 100.0..=max * 100.0)
                .suffix("%"),
        )
        .changed()
    {
        *value = v / 100.;
    }
}
fn axis_option(ui: &mut egui::Ui, a: &mut Option<Axis>) {
    ui.selectable_value(a, None, "Off");
    for axis in Axis::ALL {
        ui.selectable_value(a, Some(axis), format!("{axis:?}"));
    }
}

fn amount_control(
    tool: Tool,
) -> (
    &'static str,
    &'static str,
    f64,
    std::ops::RangeInclusive<f32>,
) {
    match tool {
        Bend | Twist | Pose => ("Angle", "°", 0.5, -1080.0..=1080.0),
        Shear => ("Distance", "", 0.01, -1e6..=1e6),
        _ => ("Change", "%", 0.5, -99.0..=1000.0),
    }
}
