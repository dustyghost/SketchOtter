//! Private Tube brush options and cached viewport preview.
use crate::sculpt::{
    Mesh, Symmetry,
    instances::{
        Layout, MAX_THICKNESS, MIN_THICKNESS, Set, Source, Thickness, ThicknessMode, tube,
    },
    paths::SurfacePath,
};
use crate::viewport::path_thickness::point_fraction;
use crate::{document::Document, viewport::gpu::DisplayMesh};
use eframe::egui;
use std::sync::Arc;

pub(crate) struct TubeDraft {
    pub radius: f32,
    pub profile: tube::ProfileSource,
    pub browse_silhouette: Option<u64>,
    pub browse_alpha_library: Option<u64>,
    pub change_profile: Option<(u64, tube::Profile)>,
    pub thickness: Thickness,
    pub apply: bool,
    pub place_points: bool,
    pub detail: tube::FreehandDetail,
    pub pending_freehand: Option<tube::FreehandDetail>,
    pub mirror_new: bool,
    pub resize: Option<(u64, f32)>,
    edit_radius: Option<(u64, f32)>,
    pub edit_thickness: Option<(u64, f32, f32)>,
    thickness_value: Option<(u64, usize, f32)>,
    thickness_station: Option<(SurfacePath, usize, Option<f32>)>,
    preview: Vec<Mesh>,
    rejected_mirrors: Vec<Vec<crate::sculpt::Vec3>>,
    display: Option<(u64, Arc<DisplayMesh>)>,
    pub error: Option<String>,
    key: Option<PreviewKey>,
}

#[derive(PartialEq)]
struct PreviewKey {
    path: SurfacePath,
    radius: f32,
    thickness: Thickness,
    profile: tube::ProfileSource,
    symmetry: Option<Symmetry>,
    branch_links: Vec<(u64, tube::Mirror)>,
    fit_freehand: bool,
    detail: tube::FreehandDetail,
    branch: bool,
}

impl Default for TubeDraft {
    fn default() -> Self {
        Self {
            radius: tube::DEFAULT_RADIUS,
            profile: tube::ProfileSource::default(),
            browse_silhouette: None,
            browse_alpha_library: None,
            change_profile: None,
            thickness: Thickness::default(),
            apply: false,
            place_points: false,
            detail: Default::default(),
            pending_freehand: None,
            mirror_new: true,
            resize: None,
            edit_radius: None,
            edit_thickness: None,
            thickness_value: None,
            thickness_station: None,
            preview: Vec::new(),
            rejected_mirrors: Vec::new(),
            display: None,
            error: None,
            key: None,
        }
    }
}

impl TubeDraft {
    pub(crate) fn with_detail(detail: tube::FreehandDetail) -> Self {
        Self {
            detail,
            ..Default::default()
        }
    }

    #[cfg(all(test, not(feature = "focused-retopology")))]
    pub(crate) fn has_preview(&self) -> bool {
        !self.preview.is_empty()
    }

    pub(in crate::viewport) fn preview_path<'a>(
        path: Option<&'a SurfacePath>,
        document: &Document,
    ) -> Option<&'a SurfacePath> {
        path.filter(|path| document.tube_radius(path.id).is_none())
    }

    fn preview_symmetry<'a>(
        &self,
        path: &SurfacePath,
        document: &'a Document,
        is_branch: bool,
    ) -> Option<&'a Symmetry> {
        let symmetry = document.symmetry();
        (self.mirror_new && !is_branch && tube::mirror_eligible(path, &self.profile, symmetry))
            .then_some(symmetry)
    }

    pub(in crate::viewport) fn preview_changed(
        &self,
        path: Option<&SurfacePath>,
        document: &Document,
        trunk: Option<u64>,
        fit_freehand: bool,
    ) -> bool {
        let shape = Self::preview_path(path, document)
            .filter(|p| p.points.len() >= if p.closed { 3 } else { 2 });
        match (&self.key, shape) {
            (None, None) => false,
            (Some(key), Some(path)) => {
                &key.path != path
                    || key.branch_links
                        != trunk
                            .map(|id| document.tube_partners(id))
                            .unwrap_or_default()
                    || key.radius != self.radius
                    || key.thickness != self.thickness
                    || key.profile != self.profile
                    || key.fit_freehand != fit_freehand
                    || key.detail != self.detail
                    || key.branch != trunk.is_some()
                    || key.symmetry.as_ref()
                        != self.preview_symmetry(path, document, trunk.is_some())
            }
            _ => true,
        }
    }

    pub(in crate::viewport) fn refresh(
        &mut self,
        path: Option<&SurfacePath>,
        document: &Document,
        trunk: Option<u64>,
        fit_freehand: bool,
    ) {
        if !self.preview_changed(path, document, trunk, fit_freehand) {
            return;
        }
        let key = path
            .filter(|p| p.points.len() >= if p.closed { 3 } else { 2 })
            .map(|path| PreviewKey {
                path: path.clone(),
                radius: self.radius,
                thickness: self.thickness.clone(),
                profile: self.profile.clone(),
                branch_links: trunk
                    .map(|id| document.tube_partners(id))
                    .unwrap_or_default(),
                symmetry: self
                    .preview_symmetry(path, document, trunk.is_some())
                    .cloned(),
                fit_freehand,
                detail: self.detail,
                branch: trunk.is_some(),
            });
        self.preview.clear();
        self.rejected_mirrors.clear();
        self.display = None;
        self.error = None;
        if let Some(key) = &key {
            match self.build_preview(key) {
                Ok(meshes) => self.preview = meshes,
                Err(error) => {
                    self.error = Some(error);
                    if let Some(symmetry) = &key.symmetry {
                        self.rejected_mirrors =
                            tube::mirrored_drafts(key.path.clone(), symmetry, &key.thickness)
                                .into_iter()
                                .skip(1)
                                .map(|path| {
                                    path.dense_curve()
                                        .into_iter()
                                        .map(|point| point.position)
                                        .collect()
                                })
                                .collect();
                    }
                }
            }
        }
        self.key = key;
    }

    pub(super) fn paint_rejected_mirrors(&self, scene: &super::Scene, painter: &egui::Painter) {
        for mirror in &self.rejected_mirrors {
            for pair in mirror.windows(2) {
                if let Some(segment) = scene.clip_segment([pair[0], pair[1]]) {
                    painter.line_segment(
                        segment,
                        egui::Stroke::new(
                            1.5_f32,
                            egui::Color32::from_rgb(245, 150, 90).gamma_multiply(0.6),
                        ),
                    );
                }
            }
        }
    }

    #[cfg(all(test, not(feature = "focused-retopology")))]
    pub(crate) fn preview_meshes(&self) -> &[Mesh] {
        &self.preview
    }

    pub(in crate::viewport) fn display(&mut self, document: &Document) -> Option<Arc<DisplayMesh>> {
        if self.preview.is_empty() {
            return None;
        }
        let revision = document.display_revision();
        if let Some((key, display)) = &self.display
            && *key == revision
        {
            return Some(display.clone());
        }
        let display = Arc::new(DisplayMesh::with_tube_preview(document, &self.preview));
        self.display = Some((revision, display.clone()));
        Some(display)
    }

    fn build_preview(&self, key: &PreviewKey) -> Result<Vec<Mesh>, String> {
        let path = if key.fit_freehand {
            tube::prepare_freehand(
                &key.path,
                key.radius,
                &key.thickness,
                key.detail,
                key.branch,
                key.symmetry.as_ref(),
            )
            .unwrap_or_else(|| key.path.clone())
        } else {
            key.path.clone()
        };
        let mut paths = if let Some(symmetry) = &key.symmetry {
            tube::mirror_members(path, symmetry, &key.thickness)
        } else {
            std::iter::once((path.clone(), 0))
                .chain(
                    key.branch_links
                        .iter()
                        .map(|(_, link)| (link.reflected(&path), link.mask)),
                )
                .collect()
        };
        let source = key.profile.asset()?;
        paths
            .iter_mut()
            .map(|(path, mask)| {
                // Draft free paths don't yet have a project identity or target.
                path.id = path.id.max(1);
                path.target = path.target.max(1);
                let mut recipe = tube::recipe(path.id, 1, key.radius, key.thickness.clone());
                recipe.reflected_section = mask.count_ones() % 2 == 1;
                tube::check_bends(path, &recipe)?;
                let set = Set {
                    id: 1,
                    name: "Tube preview".into(),
                    visible: true,
                    adjustments: Vec::new(),
                    layout: Layout::Path(recipe),
                };
                set.generated(
                    std::slice::from_ref(path),
                    |s| (s == Source::Asset(1)).then_some(source.mesh.as_ref()),
                    &|| false,
                )?
                .and_then(|mut copies| copies.pop())
                .map(|copy| copy.mesh)
                .ok_or("Tube produced no preview".into())
            })
            .collect()
    }

    pub(super) fn saved_controls(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        radius: f32,
        document: &Document,
        selected_point: Option<usize>,
        show_size: bool,
    ) {
        if let Some(label) = document.tube_profile_label(id)
            && let Some(choice) = profile_controls(ui, id, label, document.tube_profile(id))
        {
            self.choose_profile(id, choice);
        }
        if !show_size {
            return;
        }
        let value = self.edit_radius.filter(|(path, _)| *path == id);
        let mut displayed = value.map_or(radius, |(_, value)| value);
        let response = ui
            .push_id(id, |ui| {
                ui.add(
                    egui::DragValue::new(&mut displayed)
                        .prefix("Overall radius ")
                        .speed(0.002)
                        .range(tube::MIN_RADIUS..=tube::MAX_RADIUS),
                )
            })
            .inner;
        if super::hud::edit_finished(&response) {
            self.edit_radius = None;
            if displayed != radius {
                self.resize = Some((id, displayed));
            }
        } else if response.changed() {
            self.edit_radius = Some((id, displayed));
        }
        if let Some(index) = selected_point {
            self.point_thickness_control(ui, document, id, index);
        } else {
            self.thickness_value = None;
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        }
    }

    fn point_thickness_control(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        id: u64,
        index: usize,
    ) {
        let Some(path) = document.path(id) else {
            return;
        };
        if self
            .thickness_station
            .as_ref()
            .is_none_or(|(cached, i, _)| cached != path || *i != index)
        {
            self.thickness_station = Some((path.clone(), index, point_fraction(path, index)));
            self.thickness_value = None;
        }
        let Some((_, _, Some(fraction))) = self.thickness_station.as_ref() else {
            return;
        };
        let fraction = *fraction;
        let Some(factor) = document.tube_thickness_at(id, fraction) else {
            return;
        };
        let mut displayed = self
            .thickness_value
            .filter(|(target, point, _)| (*target, *point) == (id, index))
            .map_or(factor, |(_, _, value)| value);
        let response = ui
            .push_id(("tube_point_thickness", id, index), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        egui::Color32::from_rgb(250, 168, 82),
                        format!("Point {} thickness", index + 1),
                    );
                    ui.add(
                        egui::DragValue::new(&mut displayed)
                            .suffix("×")
                            .speed(0.01)
                            .range(MIN_THICKNESS..=MAX_THICKNESS),
                    )
                    .on_hover_text("Scale the radius here without moving the curve point.")
                })
                .inner
            })
            .inner;
        if super::hud::edit_finished(&response) {
            self.thickness_value = None;
            if (displayed - factor).abs() > 1e-6 {
                self.edit_thickness = Some((id, fraction, displayed));
            }
        } else if response.changed() {
            self.thickness_value = Some((id, index, displayed));
        }
    }

    pub(crate) fn drawing_controls(&mut self, ui: &mut egui::Ui, path: Option<&SurfacePath>) {
        ui.horizontal_wrapped(|ui| {
            let preset = match self.profile {
                tube::ProfileSource::Preset(profile) => Some(profile),
                tube::ProfileSource::Alpha(_) => None,
            };
            if let Some(choice) = profile_controls(ui, 0, self.profile.label(), preset) {
                self.choose_profile(0, choice);
            }
            ui.add(
                egui::DragValue::new(&mut self.radius)
                    .prefix("Radius ")
                    .speed(0.002)
                    .range(tube::MIN_RADIUS..=tube::MAX_RADIUS),
            );
            let mut taper = self.thickness.mode == ThicknessMode::Taper;
            if ui.checkbox(&mut taper, "Taper").changed() {
                self.thickness.mode = if taper {
                    ThicknessMode::Taper
                } else {
                    ThicknessMode::Uniform
                };
            }
            if taper {
                for (caption, value) in [
                    ("Start ×", &mut self.thickness.start),
                    ("End ×", &mut self.thickness.end),
                ] {
                    ui.add(
                        egui::DragValue::new(value)
                            .prefix(caption)
                            .speed(0.01)
                            .range(0.01..=10.),
                    );
                }
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
            if let Some(path) = path
                && error.starts_with("This bend is too tight")
                && ui.button("Fit radius to bends")
                    .on_hover_text("Reduce the radius just enough to fit. The curve and taper stay as drawn. Review the preview before applying.")
                    .clicked()
            {
                let recipe = tube::recipe(path.id, 1, self.radius, self.thickness.clone());
                match tube::radius_fitted_to_bends(path, recipe) {
                    Ok(Some(radius)) => self.radius = radius,
                    Ok(None) => {}
                    Err(_) => self.error = Some("This bend cannot fit even at the minimum radius. Move a curve point to open up the bend.".into()),
                }
            }
        }
    }
    fn choose_profile(&mut self, id: u64, choice: ProfileChoice) {
        match choice {
            ProfileChoice::Preset(profile) if id == 0 => self.profile = profile.into(),
            ProfileChoice::Preset(profile) => self.change_profile = Some((id, profile)),
            ProfileChoice::File => self.browse_silhouette = Some(id),
            ProfileChoice::Library => self.browse_alpha_library = Some(id),
        }
    }
}

enum ProfileChoice {
    Preset(tube::Profile),
    File,
    Library,
}

fn profile_controls(
    ui: &mut egui::Ui,
    id: u64,
    label: &str,
    preset: Option<tube::Profile>,
) -> Option<ProfileChoice> {
    let mut choice = None;
    egui::ComboBox::from_id_salt(("tube_profile", id))
        .selected_text(format!("Profile: {label}"))
        .truncate()
        .show_ui(ui, |ui| {
            for profile in tube::Profile::ALL {
                if ui
                    .selectable_label(preset == Some(profile), profile.label())
                    .clicked()
                {
                    choice = Some(ProfileChoice::Preset(profile));
                }
            }
            ui.separator();
            if ui.button("Choose from Alpha Library…").clicked() {
                choice = Some(ProfileChoice::Library);
                ui.close();
            }
            if ui.button("Import silhouette…").clicked() {
                choice = Some(ProfileChoice::File);
                ui.close();
            }
        })
        .response
        .on_hover_text(
            "Set a preset cross-section or use an image alpha. The curve stays the same.",
        );
    choice
}
