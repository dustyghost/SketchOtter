//! Tube-only controls. Curve geometry is edited on the canvas, chart keys here.
use crate::{
    app::paths::TubeChartNotice,
    command::{Command, PathCommand},
    document::Document,
    sculpt::instances::{
        MAX_TWIST_DEGREES, MAX_TWIST_POINTS, Thickness, ThicknessMode, ThicknessPoint, TwistPoint,
        TwistProfile,
    },
};
use eframe::egui;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Chart {
    #[default]
    Thickness,
    Rotation,
}

#[derive(Clone)]
struct Draft {
    original: (Thickness, TwistProfile),
    thickness: Thickness,
    twist: TwistProfile,
    chart: Chart,
    sent_thickness: Option<Thickness>,
    sent_twist: Option<TwistProfile>,
    awaiting: Option<Chart>,
    thickness_notice: Option<(String, bool)>,
    twist_notice: Option<(String, bool)>,
}

impl Draft {
    fn sync(&mut self, thickness: &Thickness, twist: &TwistProfile) {
        if self.original.0 != *thickness {
            self.original.0 = thickness.clone();
            self.thickness = thickness.clone();
            self.sent_thickness = None;
            self.thickness_notice = None;
        }
        if self.original.1 != *twist {
            self.original.1 = twist.clone();
            self.twist = twist.clone();
            self.sent_twist = None;
            self.twist_notice = None;
        }
    }

    fn receive(&mut self, notice: TubeChartNotice) {
        match self.awaiting.take() {
            Some(Chart::Thickness) if self.thickness != self.original.0 => {
                self.thickness_notice = Some((notice.message, notice.offer_fit));
            }
            Some(Chart::Rotation) if self.twist != self.original.1 => {
                self.twist_notice = Some((notice.message, notice.offer_fit));
            }
            _ => {}
        }
    }

    fn reset_chart(&mut self) {
        match self.chart {
            Chart::Thickness => {
                self.thickness = Thickness::default();
                self.sent_thickness = None;
                self.thickness_notice = None;
            }
            Chart::Rotation => {
                self.twist = TwistProfile::default();
                self.sent_twist = None;
                self.twist_notice = None;
            }
        }
    }

    fn take_command(&mut self, path: u64, fit_to_bends: bool) -> Option<Command> {
        let (thickness, twist) = match self.chart {
            Chart::Thickness => {
                if self.thickness == self.original.0 {
                    self.sent_thickness = None;
                    self.thickness_notice = None;
                    return None;
                }
                if !fit_to_bends && self.sent_thickness.as_ref() == Some(&self.thickness) {
                    return None;
                }
                self.sent_thickness = Some(self.thickness.clone());
                self.thickness_notice = None;
                (self.thickness.clone(), self.original.1.clone())
            }
            Chart::Rotation => {
                if self.twist == self.original.1 {
                    self.sent_twist = None;
                    self.twist_notice = None;
                    return None;
                }
                if self.sent_twist.as_ref() == Some(&self.twist) {
                    return None;
                }
                self.sent_twist = Some(self.twist.clone());
                self.twist_notice = None;
                (self.original.0.clone(), self.twist.clone())
            }
        };
        self.awaiting = Some(self.chart);
        Some(Command::Path(PathCommand::SetTubeCurves {
            path,
            thickness: Box::new(thickness),
            twist: Box::new(twist),
            fit_to_bends,
        }))
    }
}

/// Keep the chosen view local to this curve. Opening a chart must not
/// convert a taper into keys or change the document history.
pub(super) fn tabs(
    ui: &mut egui::Ui,
    document: &Document,
    path: u64,
    placing: bool,
) -> Option<Chart> {
    let key = ui.make_persistent_id((
        "tube_view",
        document.layer_snapshot_form_session(),
        document.active_model_id(),
        path,
    ));
    let mut view = ui
        .data(|data| data.get_temp::<Option<Chart>>(key))
        .flatten();
    if placing {
        view = None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding.x = 5.;
        ui.spacing_mut().item_spacing.x = 3.;
        ui.selectable_value(&mut view, None, "Shape");
        ui.selectable_value(&mut view, Some(Chart::Thickness), "Thickness (×)");
        ui.selectable_value(&mut view, Some(Chart::Rotation), "Rotation (°)");
    });
    ui.data_mut(|data| data.insert_temp(key, view));
    view
}

pub(super) fn show(
    ui: &mut egui::Ui,
    document: &Document,
    path: u64,
    chart: Chart,
    enabled: bool,
    commands: &mut Vec<Command>,
    notice: &mut Option<TubeChartNotice>,
) {
    let Some((thickness, twist)) = document.tube_curves(path) else {
        return;
    };
    let Some(curve) = document.path(path) else {
        return;
    };
    let closed = curve.closed;
    let key = egui::Id::new((
        "tube_around_curve",
        document.layer_snapshot_form_session(),
        document.active_model_id(),
        path,
    ));
    let mut draft = ui
        .ctx()
        .data(|data| data.get_temp::<Draft>(key))
        .unwrap_or_else(|| Draft {
            original: (thickness.clone(), twist.clone()),
            thickness: thickness.clone(),
            twist: twist.clone(),
            chart: Chart::default(),
            sent_thickness: None,
            sent_twist: None,
            awaiting: None,
            thickness_notice: None,
            twist_notice: None,
        });
    draft.sync(thickness, twist);
    if draft.awaiting.is_some()
        && notice.as_ref().is_some_and(|info| info.path == path)
        && let Some(result) = notice.take()
    {
        draft.receive(result);
    }
    draft.chart = chart;
    ui.push_id(key, |ui| {
        ui.weak(match (chart, closed) {
            (_, true) => "The ends of the chart meet at the loop seam.",
            (Chart::Thickness, false) => "Drag keys to vary thickness from start to end. 1× keeps the original radius.",
            (Chart::Rotation, false) => "Drag keys to twist the profile from start to end.",
        });
        ui.add_enabled_ui(enabled, |ui| match draft.chart {
            Chart::Thickness => {
                // Showing a graph is not an edit. A taper is only converted
                // into keys if the user actually changes the graph.
                let mut graph = thickness_graph(&draft.thickness, closed);
                let before = graph.clone();
                crate::ui::instances::tube_profile_chart(ui, &mut graph, closed);
                if graph != before {
                    draft.thickness = graph;
                }
            }
            Chart::Rotation => {
                if document.tube_profile(path) == Some(crate::sculpt::instances::tube::Profile::Round) {
                    ui.weak("Choose an oval or custom profile to see the twist.");
                }
                rotation_graph(ui, &mut draft.twist, closed);
            }
        });
        let label = match chart {
            Chart::Thickness => "Reset thickness",
            Chart::Rotation => "Reset rotation",
        };
        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
            draft.reset_chart();
        }
        let gesture_active = ui.input(|i| i.pointer.primary_down());
        if enabled && !gesture_active
            && let Some(command) = draft.take_command(path, false)
        {
            commands.push(command);
        }
        let feedback = match draft.chart {
            Chart::Thickness => draft.thickness_notice.as_ref(),
            Chart::Rotation => draft.twist_notice.as_ref(),
        };
        let mut fit = false;
        if let Some((message, offer_fit)) = feedback {
            ui.colored_label(ui.visuals().warn_fg_color, message);
            fit = draft.chart == Chart::Thickness && *offer_fit &&
                ui.add_enabled(enabled, egui::Button::new("Fit thickness"))
                    .on_hover_text("Scales this requested thickness down to fit the bends. Curve and rotation stay unchanged.")
                    .clicked();
        }
        if fit && let Some(command) = draft.take_command(path, true) {
            commands.push(command);
        }
    });
    ui.ctx().data_mut(|data| data.insert_temp(key, draft));
}

fn thickness_graph(thickness: &Thickness, closed: bool) -> Thickness {
    if thickness.mode == ThicknessMode::Profile {
        return thickness.clone();
    }
    let stations: &[f32] = if closed { &[0., 0.5, 1.] } else { &[0., 1.] };
    Thickness {
        mode: ThicknessMode::Profile,
        points: stations
            .iter()
            .map(|&position| ThicknessPoint {
                position,
                factor: thickness.at(position, closed),
            })
            .collect(),
        ..thickness.clone()
    }
}

fn rotation_graph(ui: &mut egui::Ui, twist: &mut TwistProfile, closed: bool) {
    let selected_id = ui.make_persistent_id("rotation_key");
    let mut selected = ui
        .ctx()
        .data(|d| d.get_temp::<usize>(selected_id))
        .unwrap_or(0)
        .min(twist.points.len() - 1);
    let interior = |index: usize, len: usize| index > 0 && index + 1 < len;
    ui.horizontal_wrapped(|ui| {
        let add_key = ui.add_enabled(
            twist.points.len() < MAX_TWIST_POINTS,
            egui::Button::new("Add key"),
        );
        if add_key.clicked()
            && let Some((index, pair)) =
                twist
                    .points
                    .windows(2)
                    .enumerate()
                    .max_by(|(_, a), (_, b)| {
                        (a[1].position - a[0].position).total_cmp(&(b[1].position - b[0].position))
                    })
        {
            let position = (pair[0].position + pair[1].position) * 0.5;
            if position > pair[0].position && position < pair[1].position {
                selected = index + 1;
                let angle = twist.at(position, closed);
                twist.points.insert(
                    selected,
                    TwistPoint {
                        position,
                        degrees: angle,
                    },
                );
            }
        }
        if ui
            .add_enabled(
                interior(selected, twist.points.len()),
                egui::Button::new("Remove key"),
            )
            .clicked()
        {
            twist.points.remove(selected);
            selected = selected.min(twist.points.len() - 1);
        }
    });
    let width = ui.available_width().clamp(80., 360.);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, 116.), egui::Sense::click_and_drag());
    let plot = rect.shrink(10.);
    let scale_id = response.id.with("vertical_scale");
    let max = twist
        .points
        .iter()
        .map(|p| p.degrees.abs())
        .fold(180_f32, f32::max)
        * 1.08;
    if response.drag_started() {
        ui.ctx().data_mut(|d| d.insert_temp(scale_id, max));
    }
    let max = if response.dragged() || response.drag_stopped() {
        ui.ctx()
            .data(|d| d.get_temp::<f32>(scale_id))
            .unwrap_or(max)
    } else {
        max
    };
    let gauge = |position: f32, degrees: f32| {
        egui::pos2(
            plot.left() + position * plot.width(),
            plot.center().y - degrees * plot.height() / (2. * max),
        )
    };
    let degrees = |i: usize, curve: &TwistProfile| {
        if closed && i + 1 == curve.points.len() {
            curve.end_degrees(true)
        } else {
            curve.points[i].degrees
        }
    };
    if (response.clicked() || response.drag_started())
        && let Some(cursor) = if response.drag_started() {
            ui.input(|i| i.pointer.press_origin())
                .or(response.interact_pointer_pos())
        } else {
            response.interact_pointer_pos()
        }
    {
        selected = (0..twist.points.len())
            .min_by(|&a, &b| {
                gauge(twist.points[a].position, degrees(a, twist))
                    .distance_sq(cursor)
                    .total_cmp(
                        &gauge(twist.points[b].position, degrees(b, twist)).distance_sq(cursor),
                    )
            })
            .unwrap_or(0);
    }
    if (response.dragged() || response.drag_stopped())
        && let Some(cursor) = response.interact_pointer_pos()
    {
        let angle = ((plot.center().y - cursor.y) * 2. * max / plot.height())
            .clamp(-MAX_TWIST_DEGREES, MAX_TWIST_DEGREES);
        twist.points[selected].degrees = angle;
        if interior(selected, twist.points.len()) {
            twist.points[selected].position = ((cursor.x - plot.left()) / plot.width()).clamp(
                rotation_range(twist, selected).0,
                rotation_range(twist, selected).1,
            );
        }
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4., ui.visuals().extreme_bg_color);
    painter.line_segment(
        [gauge(0., 0.), gauge(1., 0.)],
        egui::Stroke::new(1_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
    painter.add(egui::Shape::line(
        (0..=100)
            .map(|i| {
                let fraction = i as f32 / 100.;
                gauge(
                    fraction,
                    if i == 100 {
                        twist.end_degrees(closed)
                    } else {
                        twist.at(fraction, closed)
                    },
                )
            })
            .collect(),
        egui::Stroke::new(2_f32, ui.visuals().selection.stroke.color),
    ));
    for (i, key) in twist.points.iter().enumerate() {
        painter.circle_filled(
            gauge(key.position, degrees(i, twist)),
            if i == selected { 6. } else { 4. },
            if i == selected {
                ui.visuals().selection.stroke.color
            } else {
                ui.visuals().text_color()
            },
        );
    }
    response.on_hover_text(
        "Click a key to select it. Drag to change its angle and distance along the curve.",
    );
    ui.horizontal_wrapped(|ui| {
        let mut angle = degrees(selected, twist);
        if ui
            .add(
                egui::DragValue::new(&mut angle)
                    .update_while_editing(false)
                    .prefix("Angle ")
                    .suffix("°")
                    .range(-MAX_TWIST_DEGREES..=MAX_TWIST_DEGREES)
                    .speed(1.),
            )
            .changed()
        {
            twist.points[selected].degrees = angle;
        }
        if interior(selected, twist.points.len()) {
            let (lo, hi) = rotation_range(twist, selected);
            let mut percent = twist.points[selected].position * 100.;
            if ui
                .add(
                    egui::DragValue::new(&mut percent)
                        .update_while_editing(false)
                        .prefix("Position ")
                        .suffix("%")
                        .range(lo * 100. ..=hi * 100.)
                        .speed(0.1),
                )
                .changed()
            {
                twist.points[selected].position = percent / 100.;
            }
        }
    });
    if closed {
        ui.weak("The final key shares the start angle at the seam, plus any full turns.");
    }
    crate::ui::design::checkbox(ui, &mut twist.smooth, "Smooth transitions");
    ui.ctx().data_mut(|d| d.insert_temp(selected_id, selected));
}

fn rotation_range(twist: &TwistProfile, index: usize) -> (f32, f32) {
    let (a, b) = (
        twist.points[index - 1].position,
        twist.points[index + 1].position,
    );
    let gap = ((b - a) * 0.25).min(0.001);
    (a + gap, b - gap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tube_chart_matches_taper_until_edited() {
        let taper = Thickness {
            mode: ThicknessMode::Taper,
            start: 0.25,
            end: 1.37,
            ..Default::default()
        };
        for closed in [true, false] {
            let graph = thickness_graph(&taper, closed);
            for i in 0..=100 {
                let t = i as f32 / 100.;
                assert!((graph.at(t, closed) - taper.at(t, closed)).abs() < 1e-5);
            }
        }
    }
}
