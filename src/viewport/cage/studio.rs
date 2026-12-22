use super::*;
use crate::sculpt::cage::{Preview, Stack, Tool};
use Tool::*;

fn hint(tool: Tool) -> &'static str {
    match tool {
        Lattice => "Drag grid points. Shift-click to add or remove a point.",
        Curve => "Drag the ends to place the curve and the middle points to steer it.",
        Bend => "Drag the arc to bend. Slide the outer gold diamond sideways to turn the bend.",
        Twist => "Drag around the end arc to twist. Slide the gold diamond to fix a section.",
        Taper => "Pull the end ring out to widen it, or in to narrow it evenly.",
        Flare => "Drag the ring to change the width more sharply near the end.",
        Bulge => "Pull the middle ring out to swell the centre, or in to pinch it.",
        Stretch => "Pull the arrow to stretch, or push it back to squash.",
        Shear => "Drag the arrow sideways. Move the outer gold diamond to change direction.",
        Pose => "Slide the gold joint along the model, then drag the arc to rotate.",
    }
}
type Snapshot = (Vec<Modifier>, usize, Option<usize>);
mod handles;
use handles::Movement;
pub(super) struct Session {
    stack: Stack,
    index: usize,
    selected: Vec<usize>,
    lock: Option<Axis>,
    frame: bool,
    movement: Option<Movement>,
    last: Vec<Modifier>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    grouping: bool,
    restoring: bool,
    pub(super) refresh: bool,
    scratch: Option<crate::sculpt::Mesh>,
    fresh: Modifier,
    initial_draft: Option<Modifier>,
    draft_index: Option<usize>,
    stale: bool,
    error: Option<String>,
}

impl Session {
    pub fn new(doc: &Document, cage: Cage, axis: Axis, mask: bool, request: Preview) -> Self {
        let mut stack = doc.deformation_stack();
        let fresh = Modifier::new(cage, axis, mask);
        let stale = stack.edits.is_empty() && doc.mesh_settings().deformations.is_some();
        let mut initial_draft = None;
        let full = stack.edits.len() == 64 && matches!(request, Preview::New(_));
        if !full && (matches!(request, Preview::New(_)) || stack.edits.is_empty()) {
            let mut next = fresh.clone();
            next.tool = match request {
                Preview::New(t) | Preview::Resume(t) => t,
            };
            if next.tool == Pose {
                next.pivot = 0.5;
            }
            initial_draft = Some(next.clone());
            stack.edits.push(next);
        }
        Self {
            draft_index: initial_draft.as_ref().map(|_| stack.edits.len() - 1),
            index: stack.edits.len() - 1,
            last: stack.edits.clone(),
            stack,
            selected: vec![0],
            lock: None,
            frame: true,
            movement: None,
            undo: vec![],
            redo: vec![],
            grouping: false,
            restoring: false,
            refresh: false,
            scratch: None,
            fresh,
            initial_draft,
            stale,
            error: full
                .then(|| "All 64 slots are in use. Select a modifier to replace or remove.".into()),
        }
    }
    pub(super) fn counts(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
    pub(super) fn history(&mut self, redo: bool) -> bool {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some((edits, index, draft)) = from.pop() else {
            return false;
        };
        to.push((
            std::mem::replace(&mut self.stack.edits, edits),
            self.index,
            std::mem::replace(&mut self.draft_index, draft),
        ));
        self.index = index.min(self.stack.edits.len().saturating_sub(1));
        self.movement = None;
        self.selected = vec![0];
        self.grouping = false;
        self.restoring = true;
        true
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
            ui.strong("Modifiers");
            ui.weak(format!("{} / 64", edits.len()));
        });
        egui::ScrollArea::vertical()
            .id_salt("modifier_list")
            .max_height(76.)
            .show(ui, |ui| {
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
                })
            });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(edits.len() < 64, egui::Button::new("Add"))
                .on_hover_text("Keep this shape and add a new modifier at the end")
                .clicked()
            {
                self.index = edits.len();
                edits.push(self.fresh.clone())
            }
            if !edits.is_empty() {
                for (label, step) in [("Earlier", -1), ("Later", 1)] {
                    let target = self
                        .index
                        .checked_add_signed(step)
                        .filter(|&i| i < edits.len());
                    if ui
                        .add_enabled(target.is_some(), egui::Button::new(label))
                        .clicked()
                        && let Some(target) = target
                    {
                        edits.swap(self.index, target);
                        self.draft_index = self.draft_index.map(|i| {
                            if i == self.index {
                                target
                            } else if i == target {
                                self.index
                            } else {
                                i
                            }
                        });
                        self.index = target;
                    }
                }
                if ui.button("Remove").clicked() {
                    edits.remove(self.index);
                    self.draft_index = self
                        .draft_index
                        .filter(|&i| i != self.index)
                        .map(|i| i - usize::from(i > self.index));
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
        ui.label(format!(
            "Edit {} · {:?}  —  Add to combine",
            self.index + 1,
            m.tool
        ));
        let previous = m.tool;
        ui.horizontal_wrapped(|ui| {
            for t in Tool::ALL {
                ui.selectable_value(&mut m.tool, t, format!("{t:?}"))
                    .on_hover_text(hint(t));
            }
        });
        if previous != m.tool {
            m.amount = 0.;
            self.selected = vec![0];
            m.pivot = if m.tool == Pose { 0.5 } else { 0. };
        }
        if !m.enabled {
            ui.colored_label(
                controls::ACTION,
                "This modifier is off. Enable it to see changes.",
            );
        } else if !self.frame {
            ui.weak("Show frame to drag handles on the model.");
        } else {
            ui.weak(hint(m.tool));
        }
        ui.horizontal(|ui| {
            ui.label("Axis");
            for a in Axis::ALL {
                ui.selectable_value(&mut m.axis, a, format!("{a:?}"));
            }
        });
        crate::ui::frame_rotation(ui, &mut m.cage.rotation);
        if !matches!(m.tool, Lattice | Curve | Bulge) {
            ui.horizontal_wrapped(|ui| {
                ui.label(if m.tool == Pose { "Joint" } else { "Origin" });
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
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} selected", self.selected.len()));
                if ui.small_button("Select all").clicked() {
                    self.selected =
                        (0..if m.tool == Curve { 4 } else { m.offsets.len() }).collect();
                }
                if ui
                    .small_button("Only first")
                    .on_hover_text("Keep only the first selected point")
                    .clicked()
                {
                    self.selected.truncate(1);
                }
            });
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
                    ui.visuals().warn_fg_color,
                    if m.safe {
                        format!("Limited to {:.1}°", m.bend_limit())
                    } else {
                        "Inside of bend may fold".into()
                    },
                );
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Start")
                .on_hover_text("Drag the square at the start of the coloured line");
            percent(ui, &mut m.start, 0., m.end - 0.01);
            ui.label("End");
            percent(ui, &mut m.end, m.start + 0.01, 1.);
        });
        ui.horizontal(|ui| {
            ui.label("Soft falloff").on_hover_text("Drag the purple diamond to soften both ends. A value of 25% blends the outer quarter at each end.");
            percent(ui, &mut m.feather, 0., 0.5);
        });
        ui.horizontal(|ui| {
            ui.label("Mirror").on_hover_text(
                "Edit the positive side. The other side follows across the centre of the frame.",
            );
            axis_option(ui, &mut m.symmetry);
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut m.enabled, "Enabled")
                .on_hover_text("Compare with and without this modifier");
            ui.checkbox(&mut m.mask, "Respect mask")
                .on_hover_text("Fully masked points stay fixed. Soft masks reduce movement.");
            ui.checkbox(&mut self.frame, "Show frame");
        });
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
        let previous_index = self.index;
        let previous_draft = self.draft_index;
        let mut apply = false;
        let mut cancel = false;
        let win = egui::Window::new("Deform · Preview")
            .default_pos(scene.rect.left_top() + Vec2::splat(12.))
            .constrain_to(scene.rect)
            .default_width(280.)
            .default_height((scene.rect.height() - 120.).clamp(160., 640.))
            .resizable(false)
            .collapsible(true)
            .show(ui.ctx(), |ui| {
                ui.set_max_width(280.);
                ui.spacing_mut().item_spacing.y = 4.;
                ui.add_enabled_ui(allow && !self.dragging(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        apply = crate::ui::design::workflow_action(
                            ui,
                            crate::ui::design::Glyph::Transform,
                            "Apply",
                            true,
                            true,
                        )
                        .on_hover_text(
                            "Apply the preview. Undo steps back through individual shape changes.",
                        )
                        .clicked();
                        cancel = ui
                            .button("Cancel")
                            .on_hover_text("Discard this preview (Esc)")
                            .clicked();
                        if ui
                            .add_enabled(!self.stack.edits.is_empty(), egui::Button::new("Reset"))
                            .on_hover_text("Reset only the selected modifier")
                            .clicked()
                            && let Some(m) = self.stack.edits.get_mut(self.index)
                        {
                            let tool = m.tool;
                            *m = Modifier::new(m.cage, m.axis, m.mask);
                            m.tool = tool;
                            if tool == Pose {
                                m.pivot = 0.5;
                            }
                            self.selected = vec![0];
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo edit"))
                            .clicked()
                        {
                            self.history(false);
                        }
                        if ui
                            .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo edit"))
                            .clicked()
                        {
                            self.history(true);
                        }
                        ui.weak(format!("{} / {}", self.undo.len(), self.redo.len()))
                            .on_hover_text("Available undo / redo steps in this preview");
                    });
                    if let Some(message) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    }
                    egui::ScrollArea::vertical()
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                        )
                        .max_height((scene.rect.height() - 165.).max(80.))
                        .show(ui, |ui| self.controls(ui));
                });
            });
        if cancel {
            return Ok((true, true));
        }
        if apply {
            let mut stack = self.stack.clone();
            // Opening a tool just to revisit an earlier row must not consume a slot.
            if let (Some(index), Some(draft)) = (self.draft_index, &self.initial_draft)
                && stack.edits.get(index) == Some(draft)
            {
                stack.edits.remove(index);
            }
            let steps = self.undo.iter().map(|(edits, _, draft_index)| {
                let mut edits = edits.clone();
                if let (Some(index), Some(draft)) = (draft_index, &self.initial_draft)
                    && edits.get(*index) == Some(draft)
                {
                    edits.remove(*index);
                }
                edits
            });
            match doc.commit_deformations(stack, false, steps) {
                Ok(()) => return Ok((true, true)),
                Err(e) => self.error = Some(e),
            }
        }
        let covered = win.is_some_and(|w| w.response.contains_pointer());
        let dragging = self.frame && self.handles(ui, response, painter, scene, allow && !covered);
        let changed = self.last != self.stack.edits;
        if std::mem::take(&mut self.refresh) || changed {
            if changed && !self.grouping && !self.restoring {
                if self.undo.len() >= doc.history_retention().edits.max(32) {
                    self.undo.remove(0);
                }
                self.undo.push((
                    std::mem::take(&mut self.last),
                    previous_index,
                    previous_draft,
                ));
                self.redo.clear();
                self.grouping = true;
            }
            self.last = self.stack.edits.clone();
            match self
                .stack
                .evaluate(doc.mesh_settings().level() - 1, &doc.mesh().mask)
            {
                Ok(vertices) => {
                    if let Some(cage) = Cage::fit_positions(&vertices) {
                        self.fresh.cage = Cage {
                            rotation: self.fresh.cage.rotation,
                            ..cage
                        };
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
        self.restoring = false;
        if !ui.input(|i| i.pointer.primary_down()) {
            self.grouping = false;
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
