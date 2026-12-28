//! Explicit source → target controls for a private projection draft.
use super::*;
use crate::{
    document::ProjectionSource,
    sculpt::{ProjectionOptions, ProjectionReport, RelaxationOptions, RelaxationReport},
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceMode {
    #[default]
    Projection,
    Relaxation,
    Retopology,
    Panels,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceAdjustment {
    Smooth,
    #[default]
    Relax,
    Inflate,
    Deflate,
}

impl SurfaceAdjustment {
    pub fn label(self) -> &'static str {
        match self {
            Self::Smooth => "Smooth",
            Self::Relax => "Relax",
            Self::Inflate => "Inflate",
            Self::Deflate => "Deflate",
        }
    }

    pub fn is_offset(self) -> bool {
        matches!(self, Self::Inflate | Self::Deflate)
    }
}

pub(crate) enum SurfaceReport {
    PanelCut {
        groups: usize,
        vertices: usize,
    },
    Panels {
        count: usize,
        triangles: usize,
    },
    PanelSelection {
        count: usize,
    },
    Retopology {
        quads: usize,
        polygons: usize,
        changed: bool,
        guides: crate::sculpt::retopology::GuideCurves,
    },
    Projection(ProjectionReport),
    Relaxation(RelaxationReport),
    Adjustment {
        moved: usize,
    },
}
impl SurfaceReport {
    pub fn can_apply(&self) -> bool {
        match self {
            Self::Retopology { changed, .. } => *changed,
            Self::PanelCut { vertices, .. } => *vertices > 0,
            Self::Panels { count, .. } => *count > 0,
            Self::PanelSelection { .. } => false,
            Self::Projection(r) => r.moved > 0,
            Self::Relaxation(r) => r.moved > 0,
            Self::Adjustment { moved } => *moved > 0,
        }
    }
    pub fn summary(&self) -> String {
        match self {
            Self::PanelCut { groups, vertices } => {
                format!("{groups} cut groups · {vertices} added vertices · active surface")
            }
            Self::PanelSelection { count } => {
                format!("{count} selected regions · Preview to build the geometry")
            }
            Self::Panels { count, triangles } => {
                format!("{count} closed panels · {triangles} triangles · source retained")
            }
            Self::Retopology {
                quads, polygons, ..
            } => format!(
                "{polygons} polygons · {quads} quads · {} triangles",
                polygons - quads
            ),
            Self::Projection(r) => r.summary(),
            Self::Relaxation(r) => r.summary(),
            Self::Adjustment { moved } => format!("{moved} vertices moved"),
        }
    }
}
#[derive(Default)]
pub(crate) struct ProjectionControls {
    pub open: bool,
    pub mode: SurfaceMode,
    pub panels: super::panels::PanelControls,
    pub layout: crate::sculpt::retopology::Options,
    pub workflow: super::retopology::Workflow,
    pub flow_paths: Vec<u64>,
    pub density_paint: Option<crate::sculpt::retopology::DensityPaint>,
    pub show_weights: bool,
    pub density_status: Option<(u64, bool)>,
    pub density_radius: f32,
    pub density_brush_strength: f32,
    pub progress: String,
    pub error: Option<String>,
    pub hide_flow_guide: bool,
    pub adjustment: SurfaceAdjustment,
    pub adjustment_distance: Option<f32>,
    pub show_adjustment_original: bool,
    pub relaxation_options: RelaxationOptions,
    pub source: Option<ProjectionSource>,
    pub options: ProjectionOptions,
    pub report: Option<SurfaceReport>,
    pub busy: bool,
}
impl UiState {
    pub(super) fn projection_buttons(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        if search::requested_section(ui.ctx(), "retopology_options").is_some() {
            ui.label("Open Guided retopology below to inspect layout, path and density controls. Opening a preview does not replace the sculpt; Apply is a separate step.");
        }
        let panel_availability = document.require_panel_target();
        if ui
            .add_enabled(
                !self.mesh_busy && panel_availability.is_ok(),
                design::button(ui, Glyph::Mesh, "Generate panels…"),
            )
            .on_hover_text(Action::GeneratePanels.help().unwrap())
            .on_disabled_hover_text(panel_availability.err().unwrap_or_default())
            .customize(Action::GeneratePanels)
            .clicked()
        {
            commands.push(Command::OpenPanels);
        }
        let enabled = !self.mesh_busy && document.require_projection_target().is_ok();
        self.bake_maps_entry(ui, document, commands);
        if design::help(
            ui.add_enabled(
                enabled,
                design::button(ui, Glyph::Mesh, "Surface adjustments…"),
            ),
            "Preview whole-model Smooth, Relax, Inflate, and Deflate.",
        )
        .customize(Action::RelaxMesh)
        .clicked()
        {
            commands.push(Command::OpenRelaxation);
        }
        let availability = document.require_retopology_target();
        if design::help(
            ui.add_enabled(
                !self.mesh_busy && availability.is_ok(),
                design::button(ui, Glyph::Mesh, "Guided retopology…"),
            ),
            availability
                .as_ref()
                .err()
                .map(String::as_str)
                .unwrap_or(Action::GuidedRetopology.help().unwrap()),
        )
        .customize(Action::GuidedRetopology)
        .clicked()
        {
            commands.push(Command::OpenRetopology);
        }
        ui.collapsing("Detail projection", |ui| {
            ui.weak("Keep a reference before remeshing or adaptive sculpting.");
            let enabled = !self.mesh_busy && document.require_projection_target().is_ok();
            if design::help(ui.add_enabled(enabled, design::button(ui, Glyph::Plus, "Keep reference copy")), "Save an unchanged, hidden submodel below the active model. Remesh or sculpt the active model, then project its detail from this reference.").customize(Action::KeepProjectionReference).clicked() {
                commands.push(Command::KeepProjectionReference);
            }
            if design::help(ui.add_enabled(enabled, design::button(ui, Glyph::Mesh, "Project details…")), Action::ProjectDetails.help().unwrap()).customize(Action::ProjectDetails).clicked() {
                commands.push(Command::OpenProjection);
            }
        });
    }
    pub(crate) fn projection_window(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        camera: &Camera,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.projection.open {
            return commands;
        }
        if self.projection.mode == SurfaceMode::Panels {
            return self.panels_window(ctx, document);
        }
        if self.projection.mode == SurfaceMode::Retopology {
            return self.retopology_window(ctx, document, camera);
        }
        if self.projection.mode == SurfaceMode::Relaxation {
            return self.relaxation_window(ctx, document);
        }
        let mut open = true;
        design::workflow_window(ctx,"Project details",410.).open(&mut open).resizable(false).vscroll(true).show(ctx, |ui| {
            let state = &mut self.projection;
            let old = (state.source, state.options);
            let name = |source: Option<ProjectionSource>| match source {
                Some(ProjectionSource::Submodel(i)) => document.model(i).map_or("Missing reference".into(), |m| format!("{} (submodel {})", m.name, i+1)),
                Some(ProjectionSource::Level(i)) => format!("Target's subdivision level {i}"),
                None => "Choose a reference".into(),
            };
            ui.label(format!("Target: {}", document.model(document.active_model_index()).unwrap().name));
            ui.weak("Only the target moves. The reference stays unchanged.");
            ui.add_enabled_ui(!state.busy, |ui| {
                egui::ComboBox::from_id_salt("projection_source").selected_text(name(state.source)).width(ui.available_width().min(370.)).show_ui(ui, |ui| {
                    for i in 0..document.model_count() {
                        if i != document.active_model_index() {
                            let source = Some(ProjectionSource::Submodel(i));
                            ui.selectable_value(&mut state.source, source, name(source));
                        }
                    }
                    for i in 1..=document.mesh_settings().levels() {
                        if i != document.mesh_settings().level() {
                            let source = Some(ProjectionSource::Level(i));
                            ui.selectable_value(&mut state.source, source, name(source));
                        }
                    }
                });
                if ui.add_enabled(document.merge_down_target().is_some(), design::button(ui, Glyph::Mesh, "Use model below")).clicked() {
                    state.source = document.merge_down_target().map(ProjectionSource::Submodel);
                }
                ui.label(format!("Project from {} onto the active target", name(state.source)));
                design::help(ui.add(egui::Slider::new(&mut state.options.strength, 0. ..=1.).text("Strength")), "Blend toward the reference. Masks reduce movement; fully masked and hidden boundary vertices stay fixed.");
                ui.horizontal(|ui| {
                    ui.label("Maximum distance");
                    design::help(ui.add(egui::DragValue::new(&mut state.options.max_distance).speed(0.001).range(0.000001..=1000.)), "Maximum world-space distance to the reference. Use a small distance near thin walls or disconnected parts.");
                });
            });
            if old != (state.source, state.options) { commands.push(Command::ClearProjectionPreview); }
            ui.weak("Hidden reference submodels are usable; individually hidden reference faces are excluded. Source uses its stored active surface, not its coarse display mesh.");
            ui.weak("Nearest opposing sheets and ambiguous separate parts are skipped. Triangle safety may reduce movement. Inspect thin or overlapping surfaces before Apply.");
            ui.label(format!("Target topology, masks and groups stay intact. {} subdivision level(s) retained.", document.mesh_settings().levels()));
            if state.busy { design::workflow_feedback(ui,design::Feedback::Working,"Computing preview…"); }
            else if let Some(error)=&state.error {design::workflow_feedback(ui,design::Feedback::Error,error);}
            if let Some(report) = &state.report {
                ui.separator();
                ui.label(report.summary());
                ui.weak("Drag the viewport to orbit; scroll to zoom. No geometry is edited until Apply.");
            } else if !state.busy && state.error.is_none() { design::workflow_feedback(ui,design::Feedback::Guidance,if state.source.is_none(){"Choose another model or a stored subdivision level as the reference."}else{"Preview required before Apply."}); }
            ui.horizontal_wrapped(|ui| {
                if design::workflow_action(ui,Glyph::Mesh,"Preview projection",!state.busy && state.source.is_some(),state.report.is_none()).clicked() { commands.push(Command::PreviewProjection); }
                if design::workflow_action(ui,Glyph::Mesh,"Apply projection",!state.busy && old == (state.source, state.options) && state.report.as_ref().is_some_and(SurfaceReport::can_apply),true).clicked() { commands.push(Command::ApplyProjection); }
                if ui.add(design::button(ui, Glyph::Delete, "Cancel")).clicked() { commands.push(Command::CancelProjection); }
            });
        });
        if !open {
            commands.push(Command::CancelProjection);
        }
        commands
    }
    fn relaxation_window(&mut self, ctx: &egui::Context, document: &Document) -> Vec<Command> {
        let mut commands = Vec::new();
        let mut open = true;
        design::workflow_window(ctx,"Surface adjustments",410.).open(&mut open).vscroll(true).show(ctx, |ui| {
            let state=&mut self.projection;
            let old = (state.adjustment, state.relaxation_options, state.adjustment_distance);
            ui.label(format!("Target: {}",document.model(document.active_model_index()).unwrap().name));
            ui.add_enabled_ui(!state.busy, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for operation in [SurfaceAdjustment::Smooth, SurfaceAdjustment::Relax, SurfaceAdjustment::Inflate, SurfaceAdjustment::Deflate] {
                        ui.selectable_value(&mut state.adjustment, operation, operation.label());
                    }
                });
                ui.weak(match state.adjustment {
                    SurfaceAdjustment::Smooth => "Soften bumps and round unmarked corners. Smoothing can shrink the surface.",
                    SurfaceAdjustment::Relax => "Redistribute vertices along a fixed reference surface.",
                    SurfaceAdjustment::Inflate => "Move the surface outward along its normals.",
                    SurfaceAdjustment::Deflate => "Move the surface inward along its normals.",
                });
                if state.adjustment.is_offset() {
                    ui.horizontal(|ui| {
                        ui.label("Distance (model units)");
                        ui.add(egui::DragValue::new(state.adjustment_distance.get_or_insert(0.02)).range(0. ..=1000.).speed(0.001).max_decimals(6));
                    });
                } else {
                    ui.add(egui::Slider::new(&mut state.relaxation_options.strength,0. ..=1.).text("Strength"));
                    ui.add(egui::Slider::new(&mut state.relaxation_options.iterations,1..=30).text("Iterations"));
                }
                if state.adjustment == SurfaceAdjustment::Relax {
                    ui.horizontal(|ui| {
                        ui.label("Surface tolerance");
                        design::help(ui.add(egui::DragValue::new(&mut state.relaxation_options.max_deviation).range(0.000001..=1.).speed(0.0001).max_decimals(6)), "Maximum sampled distance in model units. Smaller values protect fine detail but may limit redistribution.");
                    });
                }
                if ui.button("Reset settings").clicked() {
                    state.relaxation_options = RelaxationOptions::default();
                    state.adjustment_distance = Some(0.02);
                    commands.push(Command::ClearProjectionPreview);
                }
            });
            let changed = old != (state.adjustment, state.relaxation_options, state.adjustment_distance);
            if changed { commands.push(Command::ClearProjectionPreview); }
            if state.report.is_some() && !changed {
                crate::ui::design::checkbox(ui,&mut state.show_adjustment_original, "Show original");
            }
            ui.collapsing("Protected geometry", |ui| {
                ui.weak("Open borders, marked creases, hidden faces and fully masked vertices stay fixed. Soft masks reduce movement.");
                ui.weak("Adjustments edit the active subdivision level. Relax also protects sharp corners and reuses its reference until another edit or Undo.");
            });
            if state.busy { design::workflow_feedback(ui,design::Feedback::Working,"Computing preview…"); }
            else if let Some(error)=&state.error {design::workflow_feedback(ui,design::Feedback::Error,error);}
            if let Some(report)=&state.report { ui.label(report.summary()); }
            ui.weak("Orbit and zoom to inspect · Escape cancels");
            let relax = state.adjustment == SurfaceAdjustment::Relax;
            ui.horizontal_wrapped(|ui| {
                if design::workflow_action(ui,Glyph::Mesh,if relax {"Preview relaxation"} else {"Preview"},!state.busy,state.report.is_none()).clicked() {commands.push(Command::PreviewProjection);}
                if design::workflow_action(ui,Glyph::Mesh,if relax {"Apply relaxation"} else {"Apply"},!state.busy && !changed && state.report.as_ref().is_some_and(SurfaceReport::can_apply),true).clicked() {commands.push(Command::ApplyProjection);}
                if ui.add(design::button(ui,Glyph::Delete,"Cancel")).clicked() {commands.push(Command::CancelProjection);}
            });
        });
        if !open {
            commands.push(Command::CancelProjection);
        }
        commands
    }
}
