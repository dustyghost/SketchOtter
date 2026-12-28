//! Session-only controls for the guided layout preview.
use super::{projection::ProjectionControls, *};
use crate::sculpt::paths::PathMode;

fn setting_label(ui: &mut egui::Ui, glyph: Glyph, label: &str) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::new((design::icon(ui.ctx(), glyph), Vec2::splat(16.)))
                .tint(ui.visuals().text_color()),
        );
        ui.label(label);
    });
}

impl ProjectionControls {
    fn layout_options(&mut self, ui: &mut egui::Ui, document: &Document, camera: &Camera) {
        ui.horizontal(|ui| {
            setting_label(ui, Glyph::Mesh, "Target quads");
            let range = 4..=50_000;
            search::setting_response(
                ui.add(egui::DragValue::new(&mut self.layout.target).range(range)),
                "Target quads",
            );
        });
        let symmetry = document.symmetry();
        if let Some(axis) = crate::sculpt::retopology::model_axis(symmetry) {
            let mut on = self.layout.symmetry_axis.is_some();
            let h = symmetry.center.dot(axis.vector());
            if design::checkbox(ui, &mut on, "Mirror layout").changed() {
                self.layout.symmetry_axis = on.then_some(axis);
                self.layout.symmetry_centreline = on;
                self.layout.symmetry_center = symmetry.center;
            }
            if on {
                ui.weak(format!("Model plane {axis:?} = {h}. Guides reflect automatically. The positive side sets the quad layout on both sides."));
            }
        } else if symmetry.enabled {
            ui.weak("Layout mirroring is off. Enable one mirror axis without radial symmetry and reopen to mirror quads.");
        }
        ui.weak("A fresh quad layout follows the surface. Face-group borders may move.");
        ui.horizontal_wrapped(|ui| {
            search::setting_response(
                crate::ui::design::checkbox(
                    ui,
                    &mut self.layout.preserve_sharp,
                    "Protect sharp bends",
                ),
                "Protect sharp bends",
            );
            search::setting_response(
                ui.add_enabled(
                    self.layout.preserve_sharp,
                    egui::DragValue::new(&mut self.layout.sharp_angle_degrees)
                        .range(1. ..=180.)
                        .suffix("° or more"),
                ),
                "Protect sharp bends",
            );
        });
        if self.layout.preserve_sharp {
            ui.weak("Detects creases at this angle and makes quad edges follow their connected curves. Sharp corners stay fixed. Does not add subdivision support loops.");
        }
        ui.horizontal(|ui| {
            ui.label("Input triangle limit");
            design::help(
                search::setting_response(ui.add(
                    egui::DragValue::new(&mut self.layout.input_triangle_limit)
                        .range(1..=crate::sculpt::max_triangles())
                        .speed(1_000),
                ), "Input triangle limit"),
                "Defaults to 200,000. Raise for larger tests, up to the active mesh capacity. Higher limits may use more time and memory. Kept for this app session.",
            );
        });

        ui.separator();
        setting_label(ui, Glyph::Path, "Edge direction");
        let paths: Vec<_> = document
            .paths()
            .iter()
            .filter(|p| p.target == document.active_model_id() && p.mode == PathMode::Surface)
            .collect();
        if paths.is_empty() {
            ui.weak("Save surface paths on this model to use as optional guides.");
        } else {
            let all_selected = paths.iter().all(|path| self.flow_paths.contains(&path.id));
            if ui
                .add_enabled(!all_selected, egui::Button::new("Select all"))
                .clicked()
            {
                self.flow_paths = paths.iter().map(|path| path.id).collect();
            }
            let thumbnail = super::path_thumbnail::active_model(ui, document, camera);
            egui::ScrollArea::vertical()
                .id_salt("retopology_paths")
                .max_height(190.)
                .show(ui, |ui| {
                    for path in &paths {
                        ui.push_id(path.id, |ui| {
                            ui.horizontal(|ui| {
                                let mut selected = self.flow_paths.contains(&path.id);
                                let preview_clicked = thumbnail.show(ui, path).clicked();
                                let changed =
                                    crate::ui::design::checkbox(ui, &mut selected, &path.name)
                                        .changed();
                                if preview_clicked {
                                    selected = !selected;
                                }
                                if changed || preview_clicked {
                                    if selected {
                                        self.flow_paths.push(path.id);
                                    } else {
                                        self.flow_paths.retain(|&id| id != path.id);
                                    }
                                }
                            });
                        });
                    }
                });
        }
        ui.weak("Select any number of paths. Guides steer nearby edges; closed paths do not guarantee complete edge loops.");
        if !paths.is_empty() {
            ui.weak("Selected paths light up on the model. All saved surface paths follow the preview and move to the new model on Apply.");
        }
        ui.add_enabled_ui(!self.flow_paths.is_empty(), |ui| {
            search::setting_response(
                ui.add(egui::Slider::new(&mut self.layout.flow, 0. ..=1.).text("Path strength")),
                "Retopology path strength",
            );
            if self.layout.symmetry_axis.is_none() {
                design::checkbox(
                    ui,
                    &mut self.layout.mirror_path_x,
                    "Mirror paths across X = 0",
                );
            }
        });

        ui.separator();
        setting_label(ui, Glyph::Edit, "Polygon density");
        search::setting_response(
            ui.add(egui::Slider::new(&mut self.layout.adaptive, 0. ..=1.).text("Shape adaptation")),
            "Shape adaptation",
        );
        ui.weak("Zero uses uniform spacing; higher values put more quads around bends. Paint adjusts that automatic spacing and is saved separately from the sculpt mask.");
        use crate::sculpt::retopology::DensityPaint;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.density_paint, None, "Inspect");
            ui.selectable_value(
                &mut self.density_paint,
                Some(DensityPaint::More),
                "More detail",
            );
            ui.selectable_value(
                &mut self.density_paint,
                Some(DensityPaint::Less),
                "Less detail",
            );
            ui.selectable_value(
                &mut self.density_paint,
                Some(DensityPaint::Automatic),
                "Automatic / erase",
            );
        });
        if self.density_paint.is_some() {
            ui.weak("Paint on the model: orange = more, blue = less, grey = automatic. Right-drag to orbit. Painting supports Undo.");
            search::setting_response(
                ui.add(
                    egui::Slider::new(&mut self.density_radius, 5. ..=200.).text("Brush radius"),
                ),
                "Density brush radius",
            );
            search::setting_response(
                ui.add(
                    egui::Slider::new(&mut self.density_brush_strength, 0.05..=1.)
                        .text("Paint strength"),
                ),
                "Density paint strength",
            );
        }
        search::setting_response(
            ui.add(egui::Slider::new(&mut self.layout.density, 0. ..=1.).text("Density strength")),
            "Density strength",
        );
    }
}

impl UiState {
    pub(super) fn retopology_window(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        camera: &Camera,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        let mut open = true;
        let state = &mut self.projection;
        let window = design::workflow_window(ctx, "Guided retopology", 380.)
            .open(&mut open)
            .default_height((ctx.content_rect().height() - 64.).max(80.))
            .resizable(false);
        window.show(ctx, |ui| {
            let source = document.model(document.active_model_index()).unwrap();
            ui.label(format!("Source · {}", source.name));
            ui.label(format!("{} source triangles", document.mesh().triangles.len()));
            ui.weak("Experimental quad reconstruction for closed surfaces. Apply adds an editable model and keeps the source below it for detail projection.");
            let budget = state.layout.require_input_budget(document.mesh()).and_then(|()| state.layout.require_method_settings());
            let ready = !state.busy && state.report.as_ref().is_some_and(SurfaceReport::can_apply);
            if let Err(error) = &budget {
                design::workflow_feedback(ui, design::Feedback::Blocked, error);
            }
            if let Some(error) = &state.error {
                design::workflow_feedback(ui, design::Feedback::Error, error);
                if error.contains("inverted grid cells within its repair budget") {
                    ui.weak("Try a different Target quads value or lower Density strength to reduce the influence of your paint. Then choose Preview layout again.");
                }
            }
            if state.busy {
                design::workflow_feedback(ui, design::Feedback::Working, &state.progress);
            }
            if let Some(report) = &state.report {
                let feedback = if ready { design::Feedback::Ready } else { design::Feedback::Guidance };
                design::workflow_feedback(ui, feedback, report.summary());
            }
            if !state.flow_paths.is_empty() {
                crate::ui::design::checkbox(ui,&mut state.hide_flow_guide, "Hide path overlay");
            }
            let mut requested = None;
            ui.horizontal_wrapped(|ui| {
                let preview = design::workflow_action(ui, Glyph::Mesh, "Preview layout", !state.busy && budget.is_ok(), !ready);
                if design::help(
                    preview,
                    budget.as_ref().err().map(String::as_str).unwrap_or("Compute a private layout preview"),
                ).clicked() {
                    requested = Some(Command::PreviewProjection);
                }
                if design::workflow_action(ui, Glyph::Plus, "Apply as new model", ready, true).clicked() {
                    requested = Some(Command::ApplyProjection);
                }
                if ui.add(design::button(ui, Glyph::Delete, "Cancel")).clicked() {
                    requested = Some(Command::CancelProjection);
                }
            });
            ui.separator();
            let old = (state.layout, state.flow_paths.clone(), state.density_paint);
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 300.).max(50.))
                .show(ui, |ui| {
                    ui.add_enabled_ui(!state.busy, |ui| state.layout_options(ui, document, camera));
                });
            if old != (state.layout, state.flow_paths.clone(), state.density_paint) {
                commands.push(Command::ClearProjectionPreview);
                if matches!(requested, Some(Command::ApplyProjection)) {
                    requested = None;
                }
            }
            commands.extend(requested);
        });
        if !open {
            commands.push(Command::CancelProjection);
        }
        commands
    }
}
