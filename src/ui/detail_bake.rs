//! Candidate normal maps live outside the colour-painting workflow.
use super::*;
use crate::{
    document::ProjectionSource,
    sculpt::{
        Vec3,
        detail_bake::{
            SampleStatus,
            normals::{NormalBakeOptions, NormalMap, NormalOrientation},
        },
    },
};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) enum BakeCommand {
    Open,
    Preview,
    Cancel,
    Stop,
    Export,
    ExportWithTextureSet,
    OpenFolder,
    AddToLibrary(crate::sculpt::texture::baked::Selection),
}
#[derive(Default)]
pub(crate) struct Controls {
    pub open: bool,
    pub(crate) embedded: bool,
    pub source: Option<ProjectionSource>,
    library_selection: Option<crate::sculpt::texture::baked::Selection>,
    source_identity: Option<u64>,
    selection_target: Option<(u64, usize)>,
    selection_revision: Option<u64>,
    pub cage: Option<usize>,
    pub options: NormalBakeOptions,
    pub displacement: crate::sculpt::detail_bake::displacement::Settings,
    pub busy: bool,
    pub exporting: bool,
    pub progress: f32,
    pub candidate: Option<Arc<NormalMap>>,
    pub review: Option<Arc<crate::viewport::bake_review::Scene>>,
    pub canvas: crate::viewport::bake_review::Canvas,
    pub comparison_open: bool,
    pub(crate) camera: crate::viewport::bake_review::Camera,
    pub notice: String,
    pub export_directory: String,
    pub(crate) last_export_directory: Option<std::path::PathBuf>,
    view: usize,
    light: f32,
    ambient_preview_strength: Option<f32>,
    image: Option<egui::TextureHandle>,
    #[cfg(test)]
    pub(crate) image_visible_rect: Option<egui::Rect>,
    locations: Vec<Vec3>,
    location: usize,
    pixel_notice: String,
}
impl Controls {
    pub(crate) fn preserve_source_after_library_edit(&mut self, document: &Document) {
        self.selection_revision = Some(document.display_revision());
    }

    pub(crate) fn clear_source(&mut self) {
        self.source = None;
        self.source_identity = None;
        self.selection_target = None;
        self.selection_revision = None;
    }
    fn check_source_identity(&mut self, document: &Document) {
        let target = (document.active_model_id(), document.active_model_index());
        let new_identity = match self.source {
            Some(ProjectionSource::Submodel(index)) => {
                document.model(index).map(|m| m.metadata.model_id)
            }
            _ => None,
        };
        let changed_target = self.selection_target.is_some_and(|last| {
            if last.0 != 0 && target.0 != 0 {
                last.0 != target.0
            } else {
                last.1 != target.1
            }
        });
        // Older and ordinary meshes can have unassigned IDs. Never reuse their
        // positional source index after a scene edit: it might name another mesh.
        let ambiguous_after_edit = (target.0 == 0 || self.source_identity == Some(0))
            && self
                .selection_revision
                .is_some_and(|r| r != document.display_revision());
        if changed_target
            || ambiguous_after_edit
            || self.source_identity.is_some() && new_identity != self.source_identity
        {
            self.clear_source();
        }
        self.selection_target = Some(target);
    }
    pub fn clear_candidate(&mut self) {
        self.candidate = None;
        self.image = None;
        self.review = None;
        self.comparison_open = false;
        self.canvas.clear();
        self.locations.clear();
        self.pixel_notice.clear();
        self.camera.marker = None;
        self.camera.focus = None;
        self.camera.pan = [0.; 2];
    }
    pub(crate) fn prepare_review(&mut self, has_ambient: bool) {
        if has_ambient {
            self.view = 5;
        } else if self.view >= 5 {
            self.view = 0;
        }
    }
    fn image(&mut self, ctx: &egui::Context) {
        let Some(map) = &self.candidate else {
            return;
        };
        let light = Vec3(self.light.cos(), self.light.sin(), 0.8).norm();
        let size = map.review_size();
        let scalar_ranges = [&map.curvature, &map.thickness].map(|map| {
            map.as_ref().map_or(1., |map| {
                map.pixels
                    .iter()
                    .zip(&map.valid)
                    .filter(|(_, valid)| **valid)
                    .fold(1e-6_f32, |m, (v, _)| m.max(v.abs()))
            })
        });
        let pixels = (0..size * size)
            .map(|r| {
                let i = map.review_index(r);
                let status = &map.status[i];
                if self.view == 7 || self.view == 8 {
                    let values = if self.view == 7 {
                        &map.curvature
                    } else {
                        &map.thickness
                    };
                    if let Some(values) = values
                        && let Some(value) = values.sample(i, map.options.capture.size as usize)
                    {
                        let range = scalar_ranges[usize::from(self.view == 8)];
                        let display = if self.view == 7 {
                            0.5 + 0.5 * value / range
                        } else {
                            value / range
                        };
                        return Color32::from_gray((display.clamp(0., 1.) * 255.) as u8);
                    }
                    return Color32::from_gray(24);
                }
                if self.view == 0 {
                    let p = map.pixels[i];
                    return Color32::from_rgb(
                        (p[0] >> 8) as u8,
                        (p[1] >> 8) as u8,
                        (p[2] >> 8) as u8,
                    );
                }
                if self.view == 5
                    && let Some(ambient) = &map.ambient
                    && (*status == SampleStatus::Valid || map.padding_mask[i])
                {
                    return Color32::from_gray(
                        (ambient.sample(i, map.options.capture.size as usize) >> 8) as u8,
                    );
                }
                if *status != SampleStatus::Valid || self.view == 1 {
                    return match status {
                        SampleStatus::Valid => Color32::from_rgb(55, 190, 90),
                        SampleStatus::Uncovered => Color32::from_gray(24),
                        SampleStatus::Missed => Color32::from_rgb(240, 60, 60),
                        SampleStatus::Opposed => Color32::from_rgb(255, 150, 30),
                        SampleStatus::Ambiguous => Color32::from_rgb(220, 70, 220),
                        SampleStatus::OverlappingUv => Color32::from_rgb(255, 220, 40),
                        SampleStatus::InvalidDirection => Color32::from_rgb(40, 180, 240),
                    };
                }
                if self.view == 4 {
                    let range = map
                        .report
                        .height_range
                        .map_or(1., |[a, b]| a.abs().max(b.abs()))
                        .max(1e-6);
                    let value = (map.heights[i] / range).clamp(-1., 1.);
                    return Color32::from_rgb(
                        (128. + 127. * value.max(0.)) as u8,
                        (128. - 70. * value.abs()) as u8,
                        (128. + 127. * (-value).max(0.)) as u8,
                    );
                }
                let n = map.review[r][usize::from(self.view == 3 || self.view == 6)];
                let indirect = if self.view == 6 {
                    let visibility = map.ambient.as_ref().map_or(1., |a| {
                        f32::from(a.sample(i, map.options.capture.size as usize)) / 65535.
                    });
                    1. - self.ambient_preview_strength.unwrap_or(1.) * (1. - visibility)
                } else {
                    1.
                };
                let fill = if self.view == 6 { 0.35 } else { 0.15 };
                let value =
                    ((fill * indirect + (1. - fill) * n.dot(light).max(0.)).sqrt() * 255.) as u8;
                Color32::from_gray(value)
            })
            .collect();
        let image = egui::ColorImage::new([size, size], pixels);
        if let Some(texture) = &mut self.image {
            texture.set(image, egui::TextureOptions::NEAREST);
        } else {
            self.image =
                Some(ctx.load_texture("normal-bake-review", image, egui::TextureOptions::NEAREST));
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BakeReadiness {
    Target(String),
    Uvs,
    Source(String),
}
impl BakeReadiness {
    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Target(msg) | Self::Source(msg) => msg,
            Self::Uvs => {
                "The receiving model needs current UVs with at least one mapped visible face."
            }
        }
    }
}

pub(crate) fn readiness(
    document: &Document,
    source: Option<ProjectionSource>,
) -> Result<(), BakeReadiness> {
    document
        .require_projection_target()
        .map_err(BakeReadiness::Target)?;
    let mesh = document.mesh();
    if !mesh.uv.current(mesh)
        || !(0..mesh.triangles.len()).any(|f| mesh.face_visible(f) && mesh.uv.mapped(f))
    {
        return Err(BakeReadiness::Uvs);
    }
    let issue = match source {
        None => Some("Choose a separate detailed model or another stored subdivision level."),
        Some(ProjectionSource::Submodel(i)) if i == document.active_model_index() => {
            Some("The detailed source must be different from the receiving model.")
        }
        Some(ProjectionSource::Submodel(i)) => match document.model(i) {
            None => Some("That detailed source is no longer in the scene. Choose another source."),
            Some(model) if model.metadata.temporary_thickness > 0. => {
                Some("Apply or remove the detailed source’s Thickness modifier first.")
            }
            Some(model) if !(0..model.mesh.triangles.len()).any(|f| model.mesh.face_visible(f)) => {
                Some("The detailed source has no visible surface faces.")
            }
            _ => None,
        },
        Some(ProjectionSource::Level(level))
            if level == document.mesh_settings().level()
                || level == 0
                || level > document.mesh_settings().levels() =>
        {
            Some("Choose a stored subdivision level different from the receiving level.")
        }
        _ => None,
    };
    if let Some(message) = issue {
        Err(BakeReadiness::Source(message.into()))
    } else {
        Ok(())
    }
}

impl UiState {
    pub(crate) fn open_bake_page(&mut self) {
        self.uv.show_page(super::uv::TexturePage::Bake);
        self.detail_bake.embedded = true;
        self.detail_bake.open = true;
    }

    pub(crate) fn bake_maps_entry(
        &self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) -> bool {
        let action = Action::OpenBakeMaps;
        let blocked = self.action_unavailable(&action, document);
        let clicked = ui
            .add_enabled(
                blocked.is_none(),
                design::button(ui, Glyph::Layers, action.label()),
            )
            .on_hover_text(
                "Project detail between surfaces to make normal, displacement and AO maps.",
            )
            .on_disabled_hover_text(blocked.unwrap_or_default())
            .customize(action.clone())
            .clicked();
        if clicked {
            commands.push(Command::Action(action));
        }
        clicked
    }

    pub(crate) fn detail_bake_window(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.detail_bake.open {
            return commands;
        }
        let state = &mut self.detail_bake;
        state.check_source_identity(document);
        // Comparison is a child view, not a second way to discard the bake.
        // Handle its Escape before the review or viewport can use the key.
        if state.comparison_open
            && state.review.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if egui::Popup::is_any_open(ctx) {
                egui::Popup::close_all(ctx);
            } else {
                state.comparison_open = false;
            }
        }
        if self.detail_bake.embedded
            && (!self.uv.open || self.uv.page != super::uv::TexturePage::Bake)
        {
            self.detail_bake.comparison_open = false;
            return commands;
        }
        if !self.detail_bake.embedded {
            let mut open = true;
            design::workflow_window(ctx, "Bake details — map review", 570.)
                .open(&mut open)
                .default_height(700.)
                .resizable(true)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height((ui.available_height() - 38.).max(120.))
                        .show(ui, |ui| {
                            self.bake_map_contents(ui, document, &mut commands, true);
                        });
                    if ui.button("Discard bake and close").clicked() {
                        commands.push(Command::DetailBake(BakeCommand::Cancel));
                        self.detail_bake.open = false;
                    }
                });
            if !open || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.detail_bake.open = false;
                self.detail_bake.comparison_open = false;
            }
        }
        let state = &mut self.detail_bake;
        if state.comparison_open
            && let Some(scene) = &state.review
        {
            egui::Window::new("Detail bake — 3D comparison")
                .open(&mut state.comparison_open).default_width(1080.).default_height(580.)
                .show(ctx, |ui| {
                    ui.label("Same camera and light in all views. Drag to orbit · right/middle drag to pan · wheel to zoom.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Reset comparison view").clicked() { state.camera = Default::default(); }
                        ui.add(egui::Slider::new(&mut state.camera.light, 0. ..=std::f32::consts::TAU).text("Comparison light"));
                        crate::ui::design::checkbox(ui,&mut state.camera.coverage, "Show coverage on target");
                        crate::ui::design::checkbox(ui,&mut state.camera.bounds,"Show bounds / cage wire");
                        egui::ComboBox::from_label("Effect").selected_text(state.camera.effect.label()).show_ui(ui,|ui| {use crate::viewport::bake_review::Effect;for effect in [Effect::Normal,Effect::Bump,Effect::Displacement] {ui.selectable_value(&mut state.camera.effect,effect,effect.label());}});
                        if state.camera.effect!=crate::viewport::bake_review::Effect::Normal {ui.add(egui::Slider::new(&mut state.camera.strength,0. ..=2.).text("Preview amount"));}
                    });
                    ui.weak("Neutral review material. Normal/bump are shading only; displacement moves a refined linear-triangle reference. Use one effect to avoid double detail. Failed samples remain coloured.");
                    ui.weak(format!("Reference: {} subdivisions per triangle edge · {} · no renderer subdivision",scene.refinement,scene.settings.precision.label()));
                    if state.camera.bounds {ui.weak("Cyan: outward bounds/cage · orange: inward bounds. Wire joins ray endpoints at target vertices.");}
                    state.canvas.show(ui, scene.clone(), &mut state.camera);
                });
        }
        commands
    }
    pub(super) fn bake_map_contents(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
        inline_export: bool,
    ) {
        let mut edit_texture_outputs = false;
        search::mark_destination(ui, "bake_maps");
        let state = &mut self.detail_bake;
        state.check_source_identity(document);
        let mesh_busy = self.mesh_busy;
        let preset = &self.preferences.texture_set_preset;
        let ctx = ui.ctx().clone();
        let name = document.model(document.active_model_index()).unwrap().name;
        ui.label(format!("Target receiving the map: {name}"));
        ui.weak(format!(
            "{} triangles · level {} · current triangulated surface",
            document.mesh().triangles.len(),
            document.mesh_settings().level()
        ));
        ui.label(
            "Normal and bump change shading. Displacement moves the explicit reference surface.",
        );
        ui.weak("This produces files from geometry. It does not copy vertex paint, alter the models or change the active paint image.");
        let ready = readiness(document, state.source);
        if let Err(problem) = &ready {
            design::workflow_feedback(ui, design::Feedback::Blocked, problem.message());
            if *problem == BakeReadiness::Uvs && ui.button("Open UV layout…").clicked() {
                commands.push(Command::Action(Action::OpenUv));
                if inline_export {
                    state.open = false;
                }
            }
        }
        if mesh_busy {
            ui.weak("A mesh operation is running. Wait for it before baking.");
        }
        ui.add_enabled_ui(!mesh_busy && !state.busy && !state.exporting, |ui| {
    let previous_source = state.source;
    egui::ComboBox::from_label("Detailed source").selected_text(source_label(document, state.source)).show_ui(ui, |ui| {
        ui.selectable_value(&mut state.source, None, "No source selected");
        if document.model_count() > 1 {
            ui.strong("Separate models");
            for (i, name) in document.submodel_names().enumerate() {
                if i != document.active_model_index() { ui.selectable_value(&mut state.source, Some(ProjectionSource::Submodel(i)), name); }
            }
        }
        if document.mesh_settings().levels() > 1 {
            ui.strong("Stored subdivision levels");
            for level in 1..=document.mesh_settings().levels() {
                if level != document.mesh_settings().level() { ui.selectable_value(&mut state.source, Some(ProjectionSource::Level(level)), format!("Level {level}")); }
            }
        }
    });
    if previous_source != state.source {
        state.selection_revision = Some(document.display_revision());
        state.source_identity = match state.source {
            Some(ProjectionSource::Submodel(index)) => document.model(index).map(|m| m.metadata.model_id),
            _ => None,
        };
    }
    egui::ComboBox::from_label("Resolution").selected_text(state.options.capture.size.to_string()).show_ui(ui, |ui| {
        for size in [64, 128, 256, 512, 1024, 2048, 4096] { ui.selectable_value(&mut state.options.capture.size, size, size.to_string()); }
    });
    ui.horizontal_wrapped(|ui| {
        crate::ui::design::checkbox(ui,&mut state.options.masks.curvature, "Curvature mask");
        crate::ui::design::checkbox(ui,&mut state.options.masks.thickness, "Thickness mask (closed source)");
    });
    if state.options.masks.curvature || state.options.masks.thickness {
        egui::ComboBox::from_label("Mask resolution").selected_text(state.options.masks.resolution.to_string()).show_ui(ui, |ui| { for size in [64,128,256,512,1024] {ui.selectable_value(&mut state.options.masks.resolution,size,size.to_string());} });
    }
    let ambient = &mut state.options.ambient;
    crate::ui::design::checkbox(ui,&mut ambient.enabled, "Include ambient occlusion (AO)");
    if ambient.enabled {
        egui::ComboBox::from_label("AO resolution").selected_text(if ambient.resolution == 0 { "Match bake, up to1024".into() } else { format!("{} × {}", ambient.resolution, ambient.resolution) }).show_ui(ui, |ui| {
            ui.selectable_value(&mut ambient.resolution, 0, "Match bake, up to1024");
            for size in [64,128,256,512,1024] { ui.selectable_value(&mut ambient.resolution,size,format!("{size} × {size}")); }
        });
        ui.weak("Soft darkening from nearby geometry blocking indirect light. Exported separately; it never changes base colour.");
        ui.horizontal_wrapped(|ui| {
            ui.label("AO distance (model units)");
            ui.add(egui::DragValue::new(&mut ambient.distance).speed(0.01).range(0.000001..=1000.));
            egui::ComboBox::from_label("AO samples").selected_text(format!("{} rays", ambient.samples)).show_ui(ui, |ui| {
                for n in [8, 16, 32, 64] {
                    ui.selectable_value(&mut ambient.samples, n, format!("{n} rays"));
                }
            });
        });
        crate::ui::design::checkbox(ui,&mut ambient.include_others, "Include other visible models");
        ui.weak("Unchecked: detailed source only. The low-resolution bake target and cage never act as occluders. AO supports up to 1024².");
    }
    let blocked = readiness(document, state.source).err().map(|r| r.message().to_owned())
        .or_else(|| state.options.validate().err());
    if design::workflow_action(ui,Glyph::Layers,"Bake detail preview",blocked.is_none(),true)
        .on_disabled_hover_text(blocked.unwrap_or_default())
        .clicked() { commands.push(Command::DetailBake(BakeCommand::Preview)); }
    ui.collapsing("Advanced bake settings", |ui| {
    egui::ComboBox::from_label("Projection cage").selected_text(state.cage.map_or("Uniform distances".to_owned(),|i|source_label(document,Some(ProjectionSource::Submodel(i))))).show_ui(ui,|ui| {
        ui.selectable_value(&mut state.cage,None,"Uniform distances");
        for (i,name) in document.submodel_names().enumerate() {if i!=document.active_model_index() {ui.selectable_value(&mut state.cage,Some(i),name);}}
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Projection distance (model units)");
        ui.add(egui::DragValue::new(&mut state.options.capture.inward).prefix("Inward ").speed(0.01).range(0. ..=1000.));
        ui.add_enabled(state.cage.is_none(),egui::DragValue::new(&mut state.options.capture.outward).prefix("Outward ").speed(0.01).range(0. ..=1000.));
    });
    egui::ComboBox::from_label("Normal orientation").selected_text(state.options.orientation.label()).show_ui(ui, |ui| {
        for orientation in [NormalOrientation::OpenGl, NormalOrientation::DirectX] { ui.selectable_value(&mut state.options.orientation, orientation, orientation.label()); }
    });
    ui.add(egui::DragValue::new(&mut state.options.padding).prefix("Padding pixels ").range(0..=32));
    ui.collapsing("Quality and displacement output",|ui| {
    egui::ComboBox::from_label("Source normals").selected_text(state.options.source_normals.label()).show_ui(ui,|ui| {use crate::sculpt::detail_bake::normals::SourceNormals;for mode in [SourceNormals::Smooth,SourceNormals::Geometric] {ui.selectable_value(&mut state.options.source_normals,mode,mode.label());}});
    egui::ComboBox::from_label("Antialiasing").selected_text(if state.options.antialiasing==1 {"1 sample"} else {"4 subpixel samples"}).show_ui(ui,|ui| {ui.selectable_value(&mut state.options.antialiasing,1,"1 sample");ui.selectable_value(&mut state.options.antialiasing,2,"4 subpixel samples");});
    if state.cage.is_some() {ui.weak("Cage vertices must match the target and lie outward. The cage bounds each ray; height stores its normal component, not sideways displacement.");}

    egui::ComboBox::from_label("Height / displacement output").selected_text(state.displacement.precision.label()).show_ui(ui,|ui| {
        use crate::sculpt::detail_bake::displacement::Precision;
        for precision in [Precision::Full,Precision::Half,Precision::Integer16] {ui.selectable_value(&mut state.displacement.precision,precision,precision.label());}
    });
    if state.displacement.precision==crate::sculpt::detail_bake::displacement::Precision::Integer16 {
        ui.horizontal_wrapped(|ui| {ui.add(egui::DragValue::new(&mut state.displacement.encoding.midlevel).prefix("Neutral ").speed(0.01).range(0. ..=1.));ui.add(egui::DragValue::new(&mut state.displacement.encoding.scale).prefix("Model-unit range ").speed(0.01).range(0.000001..=2000.));});
    } else {ui.weak("Float distances use model units: zero is the reference, scale is one.");}
    egui::ComboBox::from_label("Displacement refinement per edge").selected_text(state.displacement.refinement.to_string()).show_ui(ui,|ui| {for n in [1,2,4,8,16,32] {ui.selectable_value(&mut state.displacement.refinement,n,n.to_string());}});
    });
    });
});
        if state.busy || state.exporting {
            ui.add(egui::ProgressBar::new(state.progress).show_percentage());
            if ui.button("Cancel operation").clicked() {
                commands.push(Command::DetailBake(BakeCommand::Stop));
            }
        }
        ui.label(&state.notice);
        if let Some(map) = state.candidate.clone() {
            ui.strong(format!(
                "Review: {} → {name}",
                source_label(document, state.source)
            ));
            saved_map_controls(state, &map, ui, commands);
            let r = &map.report;
            ui.label(format!("Valid {} · missed {} · opposed {} · ambiguous {} · UV overlap {} · invalid direction {} · uncovered {}", r.valid, r.missed, r.opposed, r.ambiguous, r.overlapping_uv, r.invalid_direction, r.uncovered));
            ui.weak(format!(
                "{} padded pixels · max encoded normal vector error {:.6}",
                map.padded, map.max_normal_error
            ));
            ui.label("Coverage: green valid · red missed · orange opposed · magenta ambiguous · yellow UV overlap · cyan invalid direction · dark uncovered.");
            if ui
                .add_enabled(state.review.is_some(), egui::Button::new("Compare in 3D…"))
                .clicked()
            {
                state.comparison_open = true;
            }
            if inline_export {
                edit_texture_outputs = baked_export_controls(state, ui, document, preset, commands);
            } else if ui.button("Continue to Export…").clicked() {
                edit_texture_outputs = true;
                state.comparison_open = false;
            }

            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                for (view, label) in [
                    "Normal image",
                    "Coverage",
                    "Target lighting",
                    "Baked lighting",
                    "Signed height",
                    "AO grayscale",
                    "AO shaded",
                    "Curvature",
                    "Thickness",
                ]
                .iter()
                .enumerate()
                {
                    if view < 5
                        || (view <= 6 && map.ambient.is_some())
                        || (view == 7 && map.curvature.is_some())
                        || (view == 8 && map.thickness.is_some())
                    {
                        changed |= ui.selectable_value(&mut state.view, view, *label).changed();
                    }
                }
            });
            if (2..=3).contains(&state.view) || state.view == 6 {
                changed |= ui
                    .add(
                        egui::Slider::new(&mut state.light, 0. ..=std::f32::consts::TAU)
                            .text("Light angle"),
                    )
                    .changed();
            }
            if state.view == 6 {
                changed |= ui
                    .add(
                        egui::Slider::new(
                            state.ambient_preview_strength.get_or_insert(1.),
                            0. ..=1.,
                        )
                        .text("AO strength (preview only)"),
                    )
                    .changed();
                ui.weak("Only the indirect light is darkened; strength does not affect the exported map.");
            }
            ui.weak("UV lighting inspection uses the decoded map at valid sample centres. This is not a 3D or independent-renderer comparison.");
            if changed || state.image.is_none() {
                state.image(&ctx);
            }
            if let Some(texture) = &state.image {
                let side = ui.available_width().min(440.);
                let response = ui.add(
                    egui::Image::new((texture.id(), egui::vec2(side, side)))
                        .sense(egui::Sense::click()),
                );
                #[cfg(test)]
                {
                    state.image_visible_rect = Some(response.rect.intersect(ui.clip_rect()));
                }
                if response.clicked()
                    && let Some(p) = response.interact_pointer_pos()
                {
                    let uv = [
                        ((p.x - response.rect.left()) / response.rect.width()).clamp(0., 0.999999),
                        1. - ((p.y - response.rect.top()) / response.rect.height())
                            .clamp(0., 0.999999),
                    ];
                    let size = state.candidate.as_ref().unwrap().options.capture.size as usize;
                    let x = (uv[0] * size as f32) as usize;
                    let y = (((1. - uv[1]) * size as f32) as usize).min(size - 1);
                    let status = state.candidate.as_ref().unwrap().status[y * size + x];
                    state.pixel_notice = format!("Pixel ({x}, {y}): {}", status.label());
                    state.locations = state
                        .review
                        .as_ref()
                        .map_or_else(Vec::new, |scene| scene.locate_uv(uv));
                    state.location = 0;
                    if let Some(&p) = state.locations.first() {
                        state.camera.marker = Some(p);
                        state.camera.focus = Some(p);
                        state.camera.pan = [0.; 2];
                        state.camera.zoom = state.camera.zoom.max(1.5);
                        state.comparison_open = true;
                    }
                }
                ui.weak("Click a pixel to locate its target reference point in 3D.");
                ui.label(&state.pixel_notice);
                if state.locations.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "Up to {} overlapping target locations",
                            state.locations.len()
                        ));
                        if ui.button("Next target location").clicked() {
                            state.location = (state.location + 1) % state.locations.len();
                            let p = state.locations[state.location];
                            state.camera.marker = Some(p);
                            state.camera.focus = Some(p);
                            state.comparison_open = true;
                        }
                    });
                }
            }
        }
        if inline_export {
            completed_bake_controls(state, ui, commands);
        }
        ui.weak("Inspect full-resolution validity.png before using exported maps; the on-screen preview can miss small failures.");
        ui.collapsing("Limits and saved settings", |ui| {
            ui.label("Exports support up to 4096² and targets up to 100,000 triangles. Large bakes may exceed available resources; reduce resolution or antialiasing if refused.");
            ui.label("Cancellation waits for the current bounded preparation stage. Numeric settings are saved; source and cage choices stay session-specific.");
        });
        if !inline_export
            && state.candidate.is_some()
            && !state.exporting
            && ui.button("Discard bake").clicked()
        {
            commands.push(Command::DetailBake(BakeCommand::Cancel));
        }
        if edit_texture_outputs {
            self.open_texture_set_export(document);
        }
    }
}

pub(crate) fn saved_map_controls(
    state: &mut Controls,
    map: &NormalMap,
    ui: &mut egui::Ui,
    commands: &mut Vec<Command>,
) {
    use crate::sculpt::texture::baked::Selection;
    let selection = state.library_selection.get_or_insert(Selection {
        normal: true,
        displacement: true,
        ambient_occlusion: true,
        curvature: true,
        thickness: true,
    });
    ui.strong("Keep baked images in this project");
    ui.add_enabled_ui(!state.busy && !state.exporting, |ui| {
        ui.horizontal_wrapped(|ui| {
            design::checkbox(ui, &mut selection.normal, "Normal");
            design::checkbox(ui, &mut selection.displacement, "Displacement");
            let mut curvature_selected = selection.curvature && map.curvature.is_some();
            if ui
                .add_enabled(
                    map.curvature.is_some(),
                    egui::Checkbox::new(&mut curvature_selected, "Curvature"),
                )
                .changed()
            {
                selection.curvature = curvature_selected;
            }
            let mut thickness_selected = selection.thickness && map.thickness.is_some();
            if ui
                .add_enabled(
                    map.thickness.is_some(),
                    egui::Checkbox::new(&mut thickness_selected, "Thickness"),
                )
                .changed()
            {
                selection.thickness = thickness_selected;
            }
            let mut ambient_selected = selection.ambient_occlusion && map.ambient.is_some();
            if ui
                .add_enabled(
                    map.ambient.is_some(),
                    egui::Checkbox::new(&mut ambient_selected, "Ambient occlusion"),
                )
                .changed()
            {
                selection.ambient_occlusion = ambient_selected;
            }
        });
        let available = Selection {
            ambient_occlusion: selection.ambient_occlusion && map.ambient.is_some(),
            curvature: selection.curvature && map.curvature.is_some(),
            thickness: selection.thickness && map.thickness.is_some(),
            ..*selection
        };
        if ui
            .add_enabled(
                available.normal
                    || available.displacement
                    || available.ambient_occlusion
                    || available.curvature
                    || available.thickness,
                egui::Button::new("Add baked maps to library"),
            )
            .on_disabled_hover_text("Choose at least one available map.")
            .clicked()
        {
            commands.push(Command::DetailBake(BakeCommand::AddToLibrary(available)));
        }
    });
    ui.weak("Save full-resolution images with this project, then inspect or export them individually. Model assignments and paint targets stay unchanged.");
}

fn baked_export_controls(
    state: &mut Controls,
    ui: &mut egui::Ui,
    document: &Document,
    preset: &crate::persistence::texture_set::Preset,
    commands: &mut Vec<Command>,
) -> bool {
    let Some(map) = &state.candidate else {
        return false;
    };
    let mut edit_texture_outputs = false;
    ui.separator();
    let destination_ready = super::export_destination::controls(
        ui,
        &mut state.export_directory,
        state.busy || state.exporting,
        true,
        commands,
    );
    ui.strong("Bake maps");
    ui.label("Normal, displacement, validity and reference geometry");
    if map.ambient.is_some() {
        ui.label("Ambient occlusion · separate 16-bit grayscale map");
    }
    if ui
        .add_enabled(
            !state.busy && !state.exporting && destination_ready,
            egui::Button::new("Export bake maps only"),
        )
        .on_disabled_hover_text(
            "Wait for the current operation and choose a new destination folder.",
        )
        .clicked()
    {
        commands.push(Command::DetailBake(BakeCommand::Export));
    }
    let model = document.model(document.active_model_index()).unwrap();
    let recipe = preset.plan(model.name, &model.mesh.uv.textures);
    ui.strong(format!("Add assigned textures for {}", model.name));
    match &recipe {
        Ok(files) => {
            for file in files {
                ui.label(format!(
                    "{} · {} × {}",
                    file.file, file.dimensions[0], file.dimensions[1]
                ));
            }
        }
        Err(error) => {
            ui.label(error);
        }
    }
    if ui
        .add_enabled(
            !state.busy && !state.exporting,
            egui::Button::new("Edit texture outputs…"),
        )
        .clicked()
    {
        edit_texture_outputs = true;
    }
    if ui
        .add_enabled(
            !state.busy && !state.exporting && destination_ready && recipe.is_ok(),
            egui::Button::new("Export bake maps + textures"),
        )
        .on_disabled_hover_text(recipe.err().unwrap_or_else(|| {
            "Wait for the current operation and choose a new destination folder".into()
        }))
        .clicked()
    {
        commands.push(Command::DetailBake(BakeCommand::ExportWithTextureSet));
    }
    ui.weak("Bake maps keep the reviewed normal orientation, displacement units and resolution. Textures use the outputs shown above.");

    edit_texture_outputs
}

fn completed_bake_controls(state: &mut Controls, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
    if let Some(directory) = &state.last_export_directory {
        ui.separator();
        ui.label("Last completed export (this session)");
        ui.add(egui::Label::new(directory.display().to_string()).selectable(true));
        if ui.button("Open folder").clicked() {
            commands.push(Command::DetailBake(BakeCommand::OpenFolder));
        }
    }
}
pub(crate) fn source_label(document: &Document, source: Option<ProjectionSource>) -> String {
    match source {
        Some(ProjectionSource::Submodel(i)) => document
            .model(i)
            .map(|m| m.name.to_owned())
            .unwrap_or("Missing source".into()),
        Some(ProjectionSource::Level(level)) => format!("Stored subdivision level {level}"),
        None => "Choose a detailed source".into(),
    }
}

#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    #[ignore = "manual GPU capture and export fixture; excluded from routine CI"]
    fn detail_bake_manual_review() {
        let directory = std::path::PathBuf::from(
            std::env::var("SKETCHOTTER_BAKE_REVIEW_DIR")
                .expect("set a disk-backed review directory"),
        );
        std::fs::create_dir_all(&directory).unwrap();
        let mut document = Document::default();
        let target = crate::sculpt::detail_bake::tests::plane(0.);
        let mut source = target.clone();
        for p in &mut source.vertices {
            p.2 = 0.1 * p.0 + 0.2 * p.1;
        }
        document
            .replace_geometry(crate::sculpt::Geometry::new(target.clone()))
            .unwrap();
        document.preserve_projection_reference().unwrap();
        let mut geometry = document.geometry_snapshot();
        geometry.submodels[0].mesh = source.clone();
        document.replace_geometry(geometry).unwrap();
        let mut state = UiState::default();
        state.detail_bake.source = Some(ProjectionSource::Submodel(1));
        state.detail_bake.export_directory = directory.join("artist-export").display().to_string();
        state.detail_bake.open = true;
        state.detail_bake.options.capture.size = 64;
        state.detail_bake.options.capture.inward = 0.5;
        state.detail_bake.options.capture.outward = 0.5;
        let map = target
            .bake_normal_map(&source, state.detail_bake.options, &|| false, &|_| {})
            .unwrap();
        let export = directory.join("analytic-slope");
        crate::persistence::detail_bake::export_normal_candidate(
            &export,
            &target,
            &map,
            "z = 0.1x + 0.2y",
            &|| false,
        )
        .unwrap();
        for mirrored in [false, true] {
            for orientation in [NormalOrientation::OpenGl, NormalOrientation::DirectX] {
                let mut target = target.clone();
                if mirrored {
                    for uv in target.uv.corners.iter_mut().flatten() {
                        uv[0] = 1. - uv[0];
                    }
                }
                let options = NormalBakeOptions {
                    orientation,
                    ..state.detail_bake.options
                };
                let variant = target
                    .bake_normal_map(&source, options, &|| false, &|_| {})
                    .unwrap();
                let name = format!(
                    "slope-{}-{}",
                    if mirrored { "mirrored" } else { "plain" },
                    if orientation == NormalOrientation::OpenGl {
                        "opengl"
                    } else {
                        "directx"
                    }
                );
                crate::persistence::detail_bake::export_normal_candidate(
                    &directory.join(name),
                    &target,
                    &variant,
                    "z = 0.1x + 0.2y",
                    &|| false,
                )
                .unwrap();
            }
        }
        let map = Arc::new(map);
        state.detail_bake.review = Some(Arc::new(
            crate::viewport::bake_review::Scene::new(&target, &source, map.clone(), &|| false)
                .unwrap(),
        ));
        state.detail_bake.candidate = Some(map);
        state.detail_bake.notice =
            "Analytic slope candidate — inspect coverage and lighting".into();
        let ctx = egui::Context::default();
        let mut capture = crate::viewport::UiCapture::new([1100, 1000]);
        state
            .detail_bake
            .canvas
            .initialize(capture.state.target_format);
        ctx.style_mut(|style| style.animation_time = 0.);
        let commands = std::cell::RefCell::new(Vec::new());
        let frame = |state: &mut UiState, events: Vec<egui::Event>| {
            commands.borrow_mut().clear();
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1100., 1000.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    *commands.borrow_mut() = state.detail_bake_window(ctx, &document);
                },
            )
        };
        for _ in 0..3 {
            let out = frame(&mut state, vec![]);
            capture.render(&ctx, out);
        }
        let out = frame(&mut state, vec![]);
        let pixels = capture.render(&ctx, out);
        capture.save(directory.join("normal-review.png"), &pixels);
        let out = frame(&mut state, vec![]);
        let point = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Coverage" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("coverage tab visible");
        capture.render(&ctx, out);
        for pressed in [true, false] {
            let out = frame(
                &mut state,
                vec![
                    egui::Event::PointerMoved(point),
                    egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
            capture.render(&ctx, out);
        }
        assert_eq!(state.detail_bake.view, 1, "coverage tab is clickable");
        let out = frame(&mut state, vec![]);
        let pixels = capture.render(&ctx, out);
        capture.save(directory.join("coverage-review.png"), &pixels);
        let out = frame(&mut state, vec![]);
        let point = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t)
                    if t.galley.text() == "Export bake maps only"
                        && s.clip_rect.contains(t.pos + t.galley.size() * 0.5) =>
                {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("export control visible without scrolling");
        capture.render(&ctx, out);
        for pressed in [true, false] {
            let out = frame(
                &mut state,
                vec![
                    egui::Event::PointerMoved(point),
                    egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
            capture.render(&ctx, out);
        }
        assert!(
            commands
                .borrow()
                .iter()
                .any(|command| matches!(command, Command::DetailBake(BakeCommand::Export))),
            "export control is clickable"
        );
        let out = frame(&mut state, vec![]);
        let point = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t)
                    if t.galley.text() == "Compare in 3D…"
                        && s.clip_rect.contains(t.pos + t.galley.size() * 0.5) =>
                {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("3D comparison button visible");
        capture.render(&ctx, out);
        for pressed in [true, false] {
            let out = frame(
                &mut state,
                vec![
                    egui::Event::PointerMoved(point),
                    egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
            capture.render(&ctx, out);
        }
        assert!(state.detail_bake.comparison_open);
        for _ in 0..3 {
            let out = frame(&mut state, vec![]);
            capture.render(&ctx, out);
        }
        let out = frame(&mut state, vec![]);
        let pixels = capture.render(&ctx, out);
        capture.save(directory.join("three-dimensional-comparison.png"), &pixels);
        let canvas = egui::Pos2::new(500., 450.);
        let before = state.detail_bake.camera.yaw;
        for events in [
            vec![
                egui::Event::PointerMoved(canvas),
                egui::Event::PointerButton {
                    pos: canvas,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
            vec![egui::Event::PointerMoved(canvas + egui::vec2(40., 20.))],
            vec![egui::Event::PointerButton {
                pos: canvas + egui::vec2(40., 20.),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        ] {
            let out = frame(&mut state, events);
            capture.render(&ctx, out);
        }
        assert_ne!(
            state.detail_bake.camera.yaw, before,
            "comparison orbits from pointer input"
        );
        state.detail_bake.clear_candidate();
        assert!(!state.detail_bake.comparison_open && state.detail_bake.review.is_none());
    }
}
