//! Pen controls drawn over the viewport without changing the active tool.
use super::*;
use egui::{Align2, CursorIcon, FontId, Rect};

impl PathNavigation {
    fn label(self) -> &'static str {
        match self {
            Self::Orbit => "Orbit",
            Self::Pan => "Pan",
            Self::Zoom => "Zoom",
        }
    }
}
impl PathBrush {
    fn label(self) -> &'static str {
        match self {
            Self::Surface => "Surface",
            Self::Free => "Free",
            Self::Ring => "Ring",
        }
    }
}

pub(super) fn camera_targets(gizmo: Rect) -> [(PathNavigation, Rect); 3] {
    [
        PathNavigation::Orbit,
        PathNavigation::Pan,
        PathNavigation::Zoom,
    ]
    .map(|mode| {
        let index = match mode {
            PathNavigation::Orbit => 0.,
            PathNavigation::Pan => 1.,
            PathNavigation::Zoom => 2.,
        };
        let origin = gizmo.left_bottom() + Vec2::new(index * 46., 5.);
        (mode, Rect::from_min_size(origin, Vec2::new(44., 30.)))
    })
}

pub(super) fn paint_camera_targets(
    painter: &egui::Painter,
    targets: &[(PathNavigation, Rect)],
    active: Option<PathNavigation>,
    pointer: Option<Pos2>,
) {
    for &(mode, rect) in targets {
        let highlighted = active == Some(mode) || pointer.is_some_and(|p| rect.contains(p));
        painter.rect_filled(
            rect,
            5.,
            Color32::from_gray(if highlighted { 74 } else { 38 }),
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            mode.label(),
            FontId::proportional(12.),
            Color32::WHITE,
        );
    }
}

pub(super) fn paint_camera_status(
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: Rect,
    mode: PathNavigation,
) {
    ctx.set_cursor_icon(CursorIcon::Grabbing);
    let at = rect.center_top() + Vec2::new(0., 58.);
    let background = Rect::from_center_size(at, Vec2::new(130., 28.));
    painter.rect_filled(background, 5., Color32::from_gray(35));
    painter.text(
        at,
        Align2::CENTER_CENTER,
        format!("Camera · {}", mode.label()),
        FontId::proportional(14.),
        Color32::WHITE,
    );
}

impl PathEditor {
    pub(crate) fn tube_dimensions_settings(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        show_size: bool,
    ) {
        let Some(id) = self.draft.as_ref().map(|path| path.id) else {
            return;
        };
        let Some(radius) = document.tube_radius(id) else {
            return;
        };
        let selected = self.selected;
        if let Some(tube) = &mut self.tube {
            tube.saved_controls(ui, id, radius, document, selected, show_size);
        }
    }

    pub(crate) fn smoothing_active(&self) -> bool {
        self.smoothing.is_some()
    }

    pub(crate) fn start_smoothing(&mut self, document: &Document) {
        if let Some(path) = &self.draft {
            let amount = 0.65;
            self.smoothing = Some(Smoothing {
                amount,
                preview: path.smoothed(document.mesh(), amount),
            });
        }
    }

    pub(crate) fn smoothing_controls(&mut self, ui: &mut egui::Ui, document: &Document) {
        let (Some(preview), Some(path)) = (&mut self.smoothing, &self.draft) else {
            return;
        };
        ui.strong("Smooth path");
        if ui
            .add(egui::Slider::new(&mut preview.amount, 0.0..=1.0).text("Strength"))
            .changed()
        {
            preview.preview = path.smoothed(document.mesh(), preview.amount);
        }
        if let Err(reason) = &preview.preview {
            ui.weak(reason);
        }
        let mut keep = false;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            keep = ui
                .add_enabled(preview.preview.is_ok(), egui::Button::new("Keep smoothing"))
                .clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if keep
            && let Some(Smoothing {
                preview: Ok(next), ..
            }) = self.smoothing.take()
        {
            self.commit_gesture = self.brush.is_some() && next.id != 0;
            if next.ring_orientation.is_none() {
                self.clear_section();
            }
            self.draft = Some(next);
        } else if cancel {
            self.smoothing = None;
        }
    }

    fn brush_controls_enabled(&self) -> bool {
        !self.gesture_active()
            && !self.frozen
            && self.confirm_delete.is_none()
            && self.camera_drag.is_none()
    }

    pub(super) fn brush_hud(&mut self, ctx: &egui::Context, viewport: Rect, document: &Document) {
        let can_complete = !self.smoothing_active()
            && self.editable_draft()
            && self
                .draft
                .as_ref()
                .is_some_and(|p| p.points.len() >= if p.closed { 3 } else { 2 })
            && self.tube.as_ref().is_none_or(|tube| tube.error.is_none());
        self.commit_gesture |= self.brush_controls_enabled()
            && can_complete
            && !ctx.wants_keyboard_input()
            && ctx.input(|input| input.key_pressed(egui::Key::Enter));
        if self.tube.is_some() {
            return;
        }
        egui::Area::new(egui::Id::new("path_brush_hud"))
            .order(egui::Order::Foreground)
            .fixed_pos(viewport.left_top() + Vec2::new(24., 12.))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 28.;
                    ui.set_max_width((viewport.width() - 48.).clamp(160., 540.));
                    self.brush_controls(ui, document);
                });
            });
    }

    /// The shared brush controls can live in the viewport HUD or the Tube panel.
    pub(crate) fn brush_controls(&mut self, ui: &mut egui::Ui, document: &Document) {
        if let Some(t) = &mut self.topology {
            self.exit_brush |= t.controls(ui, document);
            return;
        }
        let Some(mut brush) = self.brush else { return };
        let drawing = self.editable_draft();
        let can_complete = drawing
            && self
                .draft
                .as_ref()
                .is_some_and(|p| p.points.len() >= if p.closed { 3 } else { 2 });
        let can_complete =
            can_complete && self.tube.as_ref().is_none_or(|tube| tube.error.is_none());
        let saved = self.draft.as_ref().is_some_and(|p| p.id != 0);
        let enabled = self.brush_controls_enabled();
        let editing = drawing || self.suspended.is_some() || self.dirty(document);
        let tube_active = self.tube.is_some();
        if self.smoothing_active() {
            self.smoothing_controls(ui, document);
            return;
        }
        if self.circle {
            ui.horizontal_wrapped(|ui| {
                ui.label("Drag from the centre of the opening to its rim.");
                if ui
                    .add_enabled(enabled, egui::Button::new("Cancel"))
                    .clicked()
                {
                    self.circle = false;
                }
            });
            return;
        }
        if !tube_active && brush == PathBrush::Surface {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.show_cells, "Preview path intersections")
                    .on_hover_text(
                        "Preview faces after each stroke. Finish in Modeling → Manual retopology.",
                    );
                if self.show_cells {
                    if self.join_distance == 0. {
                        self.join_distance = 0.02;
                    }
                    ui.add(
                        egui::DragValue::new(&mut self.join_distance)
                            .speed(0.001)
                            .range(0.00001..=10.)
                            .prefix("Join tolerance "),
                    );
                    if let Some(cache) = &self.cells
                        && let Err(error) = &cache.result
                    {
                        ui.weak(error);
                    }
                }
            });
        }
        let mut new_axis = None;
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{} · {}", if tube_active { "Tube" } else { "Path Brush" }, brush.label()));
                egui::ComboBox::from_id_salt("path_brush_mode")
                    .selected_text("Mode")
                    .show_ui(ui, |ui| {
                        ui.add_enabled_ui(!editing, |ui| {
                            for mode in
                                [PathBrush::Surface, PathBrush::Free, PathBrush::Ring]
                            {
                                if !tube_active || mode != PathBrush::Ring {
                                    ui.selectable_value(&mut brush, mode, mode.label());
                                }
                            }
                        });
                    });
                if !tube_active && !editing && ui.button("Draw circle")
                    .on_hover_text("Drag over a local opening. Ring cuts through the whole model.")
                    .clicked() {
                    self.start_circle();
                    brush = PathBrush::Surface;
                }
                if let Some(tube) = &mut self.tube
                    && ui.add_enabled(!editing, egui::Checkbox::new(&mut tube.place_points, "Place points"))
                        .on_hover_text("The second tap creates the tube. Each additional tap extends it.")
                        .changed() {
                    self.placing_more = false;
                }
                if drawing && (!tube_active || can_complete)
                    && ui
                        .add_enabled(can_complete, egui::Button::new(if tube_active { "Apply tube" } else { "Complete path" }))
                        .clicked()
                {
                    self.commit_gesture = true;
                }
                if drawing && ui.button("Cancel").clicked() {
                    self.clear_selection();
                }
                if self.suspended.is_some() && ui.button("Resume draft").clicked() {
                    self.resume_draft();
                }
                if !tube_active && ui.button("Paths…").clicked() {
                    self.panel = !self.panel;
                }
                let exit_in_sidebar = tube_active
                    && self.draft.as_ref().is_some_and(|p| document.tube_radius(p.id).is_some());
                if !exit_in_sidebar && ui
                    .add_enabled(!editing, egui::Button::new("Exit"))
                    .clicked()
                {
                    self.exit_brush = true;
                }
            });
            if let Some(tube) = &mut self.tube {
                if self.draft.as_ref().is_some_and(|path| document.tube_radius(path.id).is_some()) {
                    if self.placing_more {
                        ui.label("Tap to extend. Undo removes the last point.");
                        if ui.button("Stop placing").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter) && !ui.ctx().wants_keyboard_input()) {
                            self.placing_more = false;
                        }
                    } else if !self.insert_on_path && !self.extend_on_path {
                        ui.label("Drag a point or tap a tube to switch.");
                    }
                } else {
                    tube.drawing_controls(ui, self.draft.as_ref());
                    if self.draft.as_ref().is_none_or(|path| path.points.is_empty()) {
                        ui.weak(if tube.place_points {
                            "Tap twice to create a tube. Keep tapping to extend it."
                        } else {
                            "Draw one stroke, then lift to create the tube."
                        });
                    }
                }
            }
            if brush == PathBrush::Ring {
                egui::ComboBox::from_id_salt("new_ring_axis")
                    .selected_text(format!("New ring · {:?}", self.ring_axis))
                    .show_ui(ui, |ui| {
                        for axis in
                            [RingAxis::Auto, RingAxis::X, RingAxis::Y, RingAxis::Z]
                        {
                            ui.selectable_value(
                                &mut self.ring_axis,
                                axis,
                                format!("{axis:?}"),
                            );
                        }
                    });
            }
            if !tube_active && let Some(path) = &self.draft && path.points.len() >= 2 {
                let surface = path.mode == PathMode::Surface;
                let can_smooth = path.points.len() >= 3 && document.tube_radius(path.id).is_none();
                let mut smooth_path = false;
                ui.horizontal_wrapped(|ui| {
                    if drawing { ui.strong("Draft"); }
                    if surface && self.suspended.is_none() {
                        if ui.button(if editing { "Save & guide" } else { "Use as guide" })
                            .on_hover_text("Select this path in Guided retopology. Closed paths request an edge loop.")
                            .clicked() {
                            self.use_as_guide = true;
                        }
                    } else if !surface {
                        ui.weak("Free path · Attach to surface in Paths… to guide edges.");
                    }
                    for (op, label) in [
                        (transform::Operation::Move, "Move whole"),
                        (transform::Operation::Scale, "Resize"),
                        (transform::Operation::Rotate, "Rotate"),
                    ] {
                        if ui.selectable_label(self.tool == PathTool::Whole && self.transform.operation == op, label).clicked() {
                            self.transform.operation = op;
                            self.transform.pivot = transform::Pivot::Centre;
                            self.tool = PathTool::Whole;
                            self.ring_move = false;
                            self.insert_on_path = false;
                            self.extend_on_path = false;
                            self.selected = None;
                        }
                    }
                    if can_smooth {
                        smooth_path = ui.button("Smooth path").on_hover_text("Reduce bumps by moving the points. Preview before keeping.").clicked();
                    }
                    if self.tool == PathTool::Whole && ui.button("Edit points").clicked() {
                        self.tool = PathTool::Move;
                    }
                });
                if smooth_path {self.start_smoothing(document); return;}
                if self.tool == PathTool::Whole {
                    ui.weak(match self.transform.operation {
                        transform::Operation::Move => "Drag the centre to move, or a coloured handle for one axis.",
                        transform::Operation::Scale => "Drag Width or Height to squash. The diagonal square scales both.",
                        transform::Operation::Rotate => "Drag the outer ring to turn in view, or a coloured ring to tilt.",
                    });
                    return;
                }
            }
            if !(drawing || saved) || self.draft.is_none() {
                return;
            }
            let inline_curve = tube_active && saved;
            ui.scope(|ui| {
                ui.separator();
                if inline_curve {
                    if let Some(index) = self.selected {
                        ui.strong(format!("Curve points · Point {}", index + 1));
                    } else {
                        ui.strong("Curve points");
                    }
                }
                if let Some(plane) = self.ring_plane {
                    ui.horizontal_wrapped(|ui| {
                        if self.ring_move {
                            ui.label("Tap to replace the ring with a new section");
                            if ui.button("Cancel").clicked() {
                                self.ring_move = false;
                            }
                        } else if ui.button("Refit ring").on_hover_text("Replace this loop with a new section through the model").clicked() {
                            self.ring_move = true;
                        }
                        egui::ComboBox::from_id_salt("ring_orientation")
                            .selected_text(format!("{:?}", plane.orientation))
                            .show_ui(ui, |ui| {
                                for axis in
                                    [RingAxis::Auto, RingAxis::X, RingAxis::Y, RingAxis::Z]
                                {
                                    if ui
                                        .selectable_label(
                                            plane.orientation == axis,
                                            format!("{axis:?}"),
                                        )
                                        .clicked()
                                    {
                                        new_axis = Some((plane.hit, axis));
                                    }
                                }
                            });
                    });
                }
                if tube_active && drawing {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.tool, PathTool::Add, "Draw");
                        ui.selectable_value(&mut self.tool, PathTool::Move, "Move points");
                    });
                }
                let live_tube = self.draft.as_ref().is_some_and(|path| document.tube_radius(path.id).is_some());
                let Some(path) = self.draft.as_mut() else {
                    return;
                };
                ui.horizontal_wrapped(|ui| {
                    if saved && !inline_curve {
                        ui.weak(&path.name);
                    } else if !saved {
                        ui.weak(format!("{} points", path.points.len()));
                    }
                    if path.ring_orientation.is_none() {
                        let smooth = path.smoothing == 1. && path.corner_rounding.is_empty();
                        if ui.selectable_label(smooth, if tube_active {"Smooth"} else {"Curve"})
                            .on_hover_text("Curve the whole path. Replaces individual corner rounding; Undo restores it.")
                            .clicked()
                        {
                            path.smoothing = if smooth { 0. } else { 1. };
                            path.corner_rounding.clear();
                            self.commit_gesture |= saved;
                        }
                        let label = if path.closed { "Open loop" } else { "Close loop" };
                        if ui.add_enabled(path.closed || path.points.len() >= 3, egui::Button::new(label))
                            .on_disabled_hover_text("Place at least three points to close the loop")
                            .clicked()
                        {
                            match path.set_closed(!path.closed) {
                                Ok(()) => {
                                    self.selected = None;
                                    self.commit_gesture |= saved;
                                }
                                Err(error) => self.notice = Some(error),
                            }
                        }
                    }
                    if tube_active {
                        let corner = self.selected.filter(|&i| path.corner_limit(i) > 1e-6);
                        let (label, help) = if live_tube {
                            (
                                "Sharpen corner",
                                "Reduce rounding as far as this section’s thickness allows.",
                            )
                        } else {
                            ("Make corner sharp", "Remove rounding at the selected control point")
                        };
                        if ui
                            .add_enabled(corner.is_some(), egui::Button::new(label))
                            .on_hover_text(help)
                            .on_disabled_hover_text("Select a bend point first")
                            .clicked()
                            && let Some(index) = corner
                        {
                            match path.set_sharp_corner(index) {
                                Ok(()) => self.commit_gesture |= saved,
                                Err(error) => self.notice = Some(error),
                            }
                        }
                    }
                    if path.mode == PathMode::Surface {
                        let edit = ui.add(
                            egui::DragValue::new(&mut path.offset)
                                .speed(0.005)
                                .range(-1000. ..=1000.)
                                .prefix("Offset "),
                        );
                        self.commit_gesture |= saved && edit_finished(&edit);
                    }
                    if saved && !live_tube && ui.button("Delete…").clicked() {
                        self.confirm_delete = Some(path.id);
                    }
                    if path.ring_orientation.is_none() {
                        // Saved Tube sections use the junction-aware sidebar point tools.
                        if !inline_curve && tube_active
                            && !path.closed
                            && ui.selectable_label(
                                self.extend_on_path,
                                if self.extend_on_path { "Tap to extend" } else { "Extend end" },
                            )
                            .on_hover_text("Add a new curve point after the last one")
                            .clicked()
                        {
                            self.extend_on_path = !self.extend_on_path;
                            self.insert_on_path = false;
                        }
                        if !inline_curve
                            && (saved || tube_active && path.points.len() >= 2)
                            && ui
                                .selectable_label(
                                    self.insert_on_path,
                                    if self.insert_on_path {
                                        "Tap guide to insert"
                                    } else {
                                        "Insert point"
                                    },
                                )
                                .clicked()
                        {
                            self.insert_on_path = !self.insert_on_path;
                            self.extend_on_path = false;
                        }
                        let minimum = if path.closed { 3 } else { 2 };
                        if !inline_curve
                            && (tube_active || self.selected.is_some())
                            && ui
                                .add_enabled(
                                    self.selected.is_some() && path.points.len() > minimum,
                                    egui::Button::new("Remove point"),
                                )
                                .on_disabled_hover_text("Select a curve point first; keep at least two points (three for a loop)")
                                .clicked()
                            && let Some(index) = self.selected
                        {
                            match path.remove_point(index) {
                                Ok(()) => {
                                    self.selected = None;
                                    self.extend_on_path = false;
                                    self.insert_on_path = false;
                                    self.commit_gesture |= saved;
                                }
                                Err(error) => self.notice = Some(error),
                            }
                        }
                        if saved
                            && path.closed
                            && path.mode == PathMode::Surface
                            && ui.button("Fit as ring").on_hover_text("Replace the drawn points with a section through the seam. Undo restores them.").clicked()
                        {
                            new_axis = Some((path.points[path.seam], self.ring_axis));
                        }
                    }
                });
                if path.mode == PathMode::Free
                    && let Some(point) = self.selected.and_then(|i| path.points.get_mut(i))
                {
                    ui.horizontal_wrapped(|ui| {
                        for (label, value) in [
                            ("X ", &mut point.position.0),
                            ("Y ", &mut point.position.1),
                            ("Z ", &mut point.position.2),
                        ] {
                            let edit = ui
                                .add(egui::DragValue::new(value).speed(0.01).prefix(label));
                            self.commit_gesture |= saved && edit_finished(&edit);
                        }
                    });
                }
            });
        });

        if self.brush != Some(brush) && !editing {
            self.brush = Some(brush);
            self.ring_move = false;
            self.tool = PathTool::Add;
        }
        if let Some((hit, axis)) = new_axis {
            let previous = self.ring_plane;
            self.update_ring(document, hit, axis, None);
            self.commit_gesture |= saved && previous != self.ring_plane;
        }
    }
}

pub(super) fn edit_finished(response: &egui::Response) -> bool {
    response.drag_stopped()
        || response.lost_focus()
        || (response.changed() && !response.dragged() && !response.has_focus())
}
