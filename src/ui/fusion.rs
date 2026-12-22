use super::*;
use crate::sculpt::fusion::{Boundary, JoinOptions};

pub(crate) struct FusionControls {
    pub open: bool,
    pub intersections: bool,
    pub collar: usize,
    pub sources: [usize; 2],
    pub loops: [Vec<Boundary>; 2],
    pub selected: [Option<usize>; 2],
    pub picking: usize,
    pub options: JoinOptions,
    pub busy: bool,
    pub ready: bool,
    pub show_patch: bool,
    pub show_removed: bool,
    pub has_removed_faces: bool,
    pub notice: String,
    pub notice_is_error: bool,
}
impl Default for FusionControls {
    fn default() -> Self {
        Self {
            open: false,
            intersections: false,
            collar: 1,
            sources: [0, 0],
            loops: Default::default(),
            selected: [None, None],
            picking: 0,
            options: Default::default(),
            busy: false,
            ready: false,
            show_patch: true,
            show_removed: false,
            has_removed_faces: false,
            notice: String::new(),
            notice_is_error: false,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct FusionKey {
    pub sources: [usize; 2],
    pub selected: [Option<usize>; 2],
    pub options: JoinOptions,
    pub intersections: bool,
    pub collar: usize,
}
impl FusionControls {
    pub(crate) fn show_error(&mut self, reason: String) {
        self.notice = reason;
        self.notice_is_error = true;
    }

    pub(crate) fn key(&self) -> FusionKey {
        FusionKey {
            sources: self.sources,
            selected: self.selected,
            options: self.options,
            intersections: self.intersections,
            collar: self.collar,
        }
    }

    fn source_selector(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        side: usize,
        show_loops: bool,
    ) {
        ui.separator();
        ui.horizontal(|ui| {
            let label = if side == 0 {
                "First source"
            } else {
                "Second source"
            };
            ui.radio_value(&mut self.picking, side, label);
            egui::ComboBox::from_id_salt(("join_model", side))
                .selected_text(
                    document
                        .model(self.sources[side])
                        .map_or("Missing model", |m| m.name),
                )
                .show_ui(ui, |ui| {
                    for i in 0..document.model_count() {
                        let model = document.model(i).unwrap();
                        if model.metadata.visible {
                            ui.selectable_value(
                                &mut self.sources[side],
                                i,
                                format!("{} · {}", model.name, i + 1),
                            );
                        }
                    }
                });
        });
        if !self.intersections && show_loops {
            egui::ComboBox::from_id_salt(("join_loop", side))
                .selected_text(
                    self.selected[side]
                        .map_or("Choose a hole".into(), |i| format!("Hole {}", i + 1)),
                )
                .show_ui(ui, |ui| {
                    for (i, boundary) in self.loops[side].iter().enumerate() {
                        let label = format!(
                            "Hole {} · {} vertices · perimeter {:.3}",
                            i + 1,
                            boundary.vertices.len(),
                            boundary.perimeter
                        );
                        ui.selectable_value(&mut self.selected[side], Some(i), label);
                    }
                });
        }
    }
}
impl UiState {
    pub(crate) fn fusion_window(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.fusion.open {
            return commands;
        }
        let mut open = true;
        design::workflow_window(ctx,"Join meshes",380.)
            .open(&mut open)
            .order(egui::Order::Foreground)
            .default_pos(egui::pos2(16., 80.))
            .resizable(false)
            .show(ctx, |ui| {
                let s = &mut self.fusion;
                let old = s.key();
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 230.).max(120.))
                    .show(ui, |ui| {
                        ui.add_enabled_ui(!s.busy, |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut s.intersections, false, "Open ends");
                                ui.selectable_value(&mut s.intersections, true, "Intersections");
                            });
                            if s.intersections {
                                ui.label("Fuse overlapping closed solids with local patches.");
                                ui.weak("The join removes buried faces and fully enclosed shells.");
                            } else {
                                ui.label("Connect two selected holes across a gap.");
                                ui.weak("The connector adds local faces. Closed joins cull enclosed shells.");
                            }
                            for side in 0..2 {
                                s.source_selector(ui, document, side, old.sources == s.sources);
                            }
                            if s.intersections {
                                ui.add(egui::Slider::new(&mut s.collar, 0..=8).text("Extra collar rings"));
                            } else {
                                ui.weak("Click a highlighted rim in the viewport to choose the active opening.");
                            }
                            ui.add(egui::Slider::new(&mut s.options.segments, 1..=64).text("Connector segments"));
                            ui.add(egui::DragValue::new(&mut s.options.twist).range(-4096..=4096).prefix("Alignment offset "));
                            ui.add(egui::Slider::new(&mut s.options.curvature, 0. ..=1.).text("Curvature"));
                        });
                        if old.sources != s.sources {
                            commands.push(Command::DiscoverFusion);
                        } else if old != s.key() {
                            commands.push(Command::ClearFusion);
                        }
                        ui.separator();
                        if s.ready {
                            let label = if s.intersections { "Highlight new patch" } else { "Highlight patch and rims" };
                            crate::ui::design::checkbox(ui,&mut s.show_patch, label);
                            if s.has_removed_faces {
                                crate::ui::design::checkbox(ui,&mut s.show_removed, "Show removed source faces");
                            }
                        }
                        ui.weak("Apply creates a joined model and hides both originals, retaining their subdivision levels. New connector faces are unmapped in UVs. Escape cancels.");
                    });
                ui.separator();
                let unchanged = old == s.key();
                let can_preview = !s.busy && unchanged && (s.intersections || s.selected.iter().all(Option::is_some));
                let can_apply = !s.busy && unchanged && s.ready;
                let feedback = if s.busy {
                    design::Feedback::Working
                } else if s.notice_is_error {
                    design::Feedback::Error
                } else if can_apply {
                    design::Feedback::Ready
                } else {
                    design::Feedback::Guidance
                };
                if !s.notice.is_empty() {
                    design::workflow_feedback(ui, feedback, &s.notice);
                }
                ui.horizontal_wrapped(|ui| {
                    if design::workflow_action(ui, Glyph::Mesh, "Preview join", can_preview, !can_apply).clicked() {
                        commands.push(Command::PreviewFusion);
                    }
                    if design::workflow_action(ui, Glyph::Mesh, "Apply join", can_apply, true).clicked() {
                        commands.push(Command::ApplyFusion);
                    }
                    if ui.add(design::button(ui, Glyph::Delete, "Cancel join")).clicked() {
                        commands.push(Command::CancelFusion);
                    }
                });
            });
        if !open {
            commands.push(Command::CancelFusion);
        }
        commands
    }
}
