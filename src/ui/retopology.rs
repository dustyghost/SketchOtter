//! Session-only controls for the guided layout preview.
use super::{projection::ProjectionControls, *};
use crate::sculpt::paths::PathMode;

mod workflow;
pub(crate) use workflow::Workflow;

fn setting_label(ui: &mut egui::Ui, glyph: Glyph, label: &str) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::new((design::icon(ui.ctx(), glyph), Vec2::splat(16.)))
                .tint(ui.visuals().text_color()),
        );
        ui.label(label);
    });
}

fn preview_error(error: &str) -> &str {
    match error {
        "Retopology reached its solve limit. Try a different target." => {
            "The starting grid took too many steps to build. Try a lower Target quads value. Your guides and paint are unchanged."
        }
        "Retopology could not find a valid layout with these settings. Try a different target." => {
            "The starting grid could not fit the surface. Try a different Target quads value. Your guides and paint are unchanged."
        }
        "Guides intersect" | "Guides claim the same row" => {
            "Two closed guides compete for the same edges. Deselect one or move them farther apart."
        }
        "Expected two loop boundaries" | "Overlapping guide collars" | "Pinched band" => {
            "There isn’t enough space to fit the loop edges on this grid. Raise Target quads or use Direction for a nearby path."
        }
        "Loop budget exceeded" => {
            "The closed loops need more quads. Raise Target quads or select fewer loops."
        }
        "Loop off surface" | "Guide misses source section" => {
            "A closed guide could not follow the surface. Check its placement in Editable paths."
        }
        "Guide crosses seam" | "Loop crossed mirror" | "Guide crosses mirror seam" => {
            "The loop needs more space beside the mirror plane. Move its guide away from the plane or choose Direction for that path."
        }
        _ => error,
    }
}

impl ProjectionControls {
    fn required(&self, path: &crate::sculpt::paths::SurfacePath) -> bool {
        if self.workflow.directions.contains(&path.id) {
            return false;
        }
        self.layout.requires_loop(path)
    }

    fn guide_summary(&self, document: &Document) -> String {
        let mut loops = self.group_loops().count();
        let mut guides = 0;
        for id in &self.flow_paths {
            if let Some(path) = document.path(*id) {
                if self.required(path) {
                    loops += 1;
                } else {
                    guides += 1;
                }
            }
        }
        let mut parts = Vec::new();
        if self.layout.symmetry_axis.is_some() {
            loops += self.group_loops().count();
            loops += self
                .flow_paths
                .iter()
                .filter_map(|&id| document.path(id))
                .filter(|p| self.required(p) && !self.crosses(p))
                .count();
        }
        if loops > 0 {
            parts.push(format!(
                "{loops} required loop{}",
                if loops == 1 { "" } else { "s" }
            ));
        }
        if guides > 0 {
            let muted = if self.layout.flow == 0. {
                " (strength 0)"
            } else {
                ""
            };
            parts.push(format!(
                "{guides} guide{}{muted}",
                if guides == 1 { "" } else { "s" }
            ));
        } else if loops == 0 {
            parts.push("No guides".into());
        }
        parts.join(" · ")
    }

    fn paint_status(&mut self, document: &Document) -> &'static str {
        let revision = document.display_revision();
        if self.density_status.is_none_or(|(r, _)| r != revision) {
            use crate::sculpt::GroupPurpose::{RetopologyLess, RetopologyMore};
            let mesh = document.mesh();
            let painted = mesh
                .vertex_groups
                .iter()
                .any(|g| matches!(g.purpose, RetopologyMore | RetopologyLess))
                && mesh.retopology_detail().iter().any(|&w| w != 0.);
            self.density_status = Some((revision, painted));
        }
        match self.density_status {
            Some((_, true)) if self.layout.density == 0. => "Density paint off (strength 0)",
            Some((_, true)) => "Density paint on",
            _ => "No density paint",
        }
    }

    fn preview_settings(&self, document: &Document) -> Result<(), String> {
        self.layout.require_input_budget(document.mesh())?;
        self.layout.require_method_settings()?;
        self.validate_guides(document)?;
        Ok(())
    }

    fn layout_options(&mut self, ui: &mut egui::Ui, document: &Document, camera: &Camera) {
        ui.horizontal(|ui| {
            setting_label(ui, Glyph::Mesh, "Target quads");
            let range = 4..=50_000;
            search::setting_response(
                ui.add(egui::DragValue::new(&mut self.layout.target).range(range)),
                "Target quads",
            );
        });
        self.mode_controls(ui);
        let symmetry = document.symmetry();
        if let Some(axis) = crate::sculpt::retopology::model_axis(symmetry) {
            let mut on = self.layout.symmetry_axis.is_some();
            let h = symmetry.center.dot(axis.vector());
            let label = format!("Follow model symmetry ({axis:?})");
            if design::checkbox(ui, &mut on, &label).changed() {
                self.layout.symmetry_axis = on.then_some(axis);
                self.layout.symmetry_centreline = on;
                self.layout.symmetry_center = symmetry.center;
            }
            if on && h != 0. {
                ui.weak(format!("Mirror plane {axis:?} = {h}"));
            }
        } else if symmetry.enabled {
            ui.weak("Layout mirroring is off. Enable one mirror axis without radial symmetry and reopen to mirror quads.");
        }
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
        self.group_controls(ui);
        self.guide_controls(ui, document, camera);
        if !self.is_automatic() {
            self.density_controls(ui);
        }
        self.advanced(ui, document);
    }

    fn input_limit(&mut self, ui: &mut egui::Ui) {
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
    }

    fn density_controls(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        setting_label(ui, Glyph::Edit, "Polygon density");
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
                "Erase",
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
            ui.label(format!("{} · {} source triangles", source.name, document.mesh().triangles.len()));
            ui.weak("Apply keeps the source and adds a new model.");
            ui.weak(if state.layout.rounded {
                if state.layout.preserve_sharp {"Rounded layout · Approximate bend protection"} else {"Rounded layout · Approximate quad count"}
            } else {"Standard layout"});
            let budget = state.preview_settings(document);
            let ready = !state.busy && state.report.as_ref().is_some_and(SurfaceReport::can_apply);
            if let Err(error) = &budget {
                design::workflow_feedback(ui, design::Feedback::Blocked, error);
            }
            if let Some(error) = &state.error {
                design::workflow_feedback(ui, design::Feedback::Error, preview_error(error));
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
            if state.is_automatic() {
                ui.label(if state.group_loops().next().is_some() {
                    "Automatic · Group loops on · Paint paused"
                } else {
                    "Automatic · Paths and density paint paused"
                });
            } else {
                ui.label(format!("{} · {}", state.guide_summary(document), state.paint_status(document)));
            }
            let groups = state.group_loops().next().is_some();
            if !state.is_automatic() || groups {
            ui.horizontal_wrapped(|ui| {
                if !state.flow_paths.is_empty() || groups {
                    design::checkbox(ui,&mut state.hide_flow_guide, "Hide path overlay");
                }
                if state.is_automatic(){return;}
                let painting = state.density_paint.is_some();
                let mut visible = state.show_weights || painting;
                ui.add_enabled_ui(!state.busy && !painting && !ready, |ui| {
                    if design::help(design::checkbox(ui, &mut visible, "Show weights"),
                        "Inspect source paint without brushing. Always visible while painting. Change a layout setting to leave a finished preview.").changed() {
                        state.show_weights = visible;
                    }
                });
            });
            }
            if state.show_weights || state.density_paint.is_some() {
                ui.weak("Orange adds detail · Blue reduces it · Grey is automatic");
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
            let previous = state.workflow.settings();
            let old = (state.layout, state.flow_paths.clone(), state.density_paint);
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().bottom() - ui.cursor().top() - 50.).max(50.))
                .show(ui, |ui| {
                    ui.add_enabled_ui(!state.busy, |ui| state.layout_options(ui, document, camera));
                });
            state.resolve_guides(document);
            let changed = old != (state.layout, state.flow_paths.clone(), state.density_paint);
            let changed = changed || previous != state.workflow.settings();
            if changed {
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
