//! Resolve the artist's guide choices before dispatching one layout job.
use super::*;
use crate::sculpt::{Mesh, Vec3 as Point, paths::SurfacePath};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone, Copy, PartialEq)]
enum LayoutChoice {
    #[default]
    Suggested,
    Standard,
    Rounded,
}

#[derive(Default)]
pub(crate) struct Workflow {
    paused: Option<(Vec<u64>, f32, bool)>,
    pub(super) directions: BTreeSet<u64>,
    // Negative-side path to its positive-side driver.
    partners: BTreeMap<u64, u64>,
    choice: LayoutChoice,
    spherical: bool,
    inspected: bool,
    rims: Vec<crate::sculpt::retopology::GroupRim>,
    follow_groups: bool,
}

impl Workflow {
    pub(super) fn settings(&self) -> impl PartialEq + use<> {
        (
            self.paused.is_some(),
            self.directions.clone(),
            self.choice,
            self.follow_groups,
        )
    }
}

// A conservative hint for unguided layouts, never a substitute for validation.
// Avoid coarse primitives, handles, deep overhangs and large planar patches.
fn rounded_candidate(mesh: &Mesh) -> bool {
    let count = mesh.triangles.len();
    if count < 192 || count + 4 != 2 * mesh.vertices.len() {
        return false;
    }
    let mut lo = mesh.vertices[0];
    let mut hi = lo;
    for &Point(x, y, z) in &mesh.vertices {
        lo = Point(lo.0.min(x), lo.1.min(y), lo.2.min(z));
        hi = Point(hi.0.max(x), hi.1.max(y), hi.2.max(z));
    }
    let center = (hi + lo) * 0.5;
    let mut inward = 0;
    let mut normals = BTreeMap::new();
    let mut total = 0.;
    for &[i, j, k] in &mesh.triangles {
        let [a, b, c] = [i, j, k].map(|i| mesh.vertices[i]);
        let n = (b - a).cross(c - a);
        if n.dot(a - center) <= 0. {
            inward += 1;
            if inward * 100 > count {
                return false;
            }
        }
        let area = n.len();
        total += area;
        let Point(x, y, z) = n.norm();
        let bin = [x, y, z].map(|v| (v * 100.).round() as i8);
        *normals.entry(bin).or_insert(0.) += area;
    }
    normals.values().all(|&area| area < total * 0.05)
}

impl ProjectionControls {
    pub(crate) fn is_automatic(&self) -> bool {
        self.workflow.paused.is_some()
    }

    fn resume_guides(&mut self) {
        if let Some((paths, density, mirror)) = self.workflow.paused.take() {
            self.flow_paths = paths;
            self.layout.density = density;
            self.layout.mirror_path_x = mirror;
        }
    }

    pub(crate) fn prepare_guides(&mut self, document: &Document) {
        self.resume_guides();
        self.workflow.partners.clear();
        self.workflow.choice = LayoutChoice::Suggested;
        self.workflow
            .directions
            .retain(|id| self.flow_paths.contains(id));
        self.layout.closed_loops = true;
        self.layout.mirror_path_x = false;
        self.workflow.inspected = false;
        self.workflow.spherical = false;
        self.workflow.rims.clear();
        self.workflow.follow_groups = false;
        self.find_pairs(document);
        self.resolve_guides(document);
    }

    pub(crate) fn select_guide(&mut self, document: &Document, id: u64) {
        self.resume_guides();
        let id = if self.layout.symmetry_axis.is_some() {
            self.workflow.partners.get(&id).copied().unwrap_or(id)
        } else {
            id
        };
        if !self.flow_paths.contains(&id) {
            self.flow_paths.push(id);
        }
        self.workflow.directions.remove(&id);
        self.resolve_guides(document);
    }

    fn inspect_source(&mut self, document: &Document) {
        if self.workflow.inspected || self.layout.require_input_budget(document.mesh()).is_err() {
            return;
        }
        self.workflow.inspected = true;
        self.workflow.spherical = rounded_candidate(document.mesh());
        self.workflow.rims = document.mesh().group_rims();
        self.workflow.follow_groups = !self.workflow.rims.is_empty()
            && self.workflow.rims.iter().all(|r| r.cap)
            && !document
                .paths()
                .iter()
                .any(|p| p.target == document.active_model_id() && p.mode == PathMode::Surface);
    }

    pub(crate) fn group_loops(&self) -> impl Iterator<Item = &crate::sculpt::retopology::GroupRim> {
        self.workflow.rims.iter().filter(|rim| {
            self.workflow.follow_groups
                && rim.role(&self.layout) == crate::sculpt::retopology::RimRole::Loop
        })
    }

    pub(crate) fn group_overlay(&self) -> crate::sculpt::retopology::GuideCurves {
        let mut rows = Vec::new();
        for rim in self.group_loops() {
            rows.push(rim.samples.clone());
            if self.layout.symmetry_axis.is_some()
                && let Some(plane) = self.layout.guide_plane()
            {
                rows.push(
                    rim.samples
                        .iter()
                        .map(|&p| crate::sculpt::retopology::mirror_sample(p, plane))
                        .collect(),
                );
            }
        }
        rows.into()
    }

    pub(super) fn group_controls(&mut self, ui: &mut egui::Ui) {
        if self.workflow.rims.is_empty() {
            return;
        }
        ui.separator();
        design::checkbox(
            ui,
            &mut self.workflow.follow_groups,
            "Guide group boundaries",
        );
        if self.workflow.follow_groups {
            for rim in &self.workflow.rims {
                ui.weak(format!("{} · {}", rim.name, rim.role(&self.layout).label()));
            }
        }
    }

    pub(crate) fn direction_ids(&self) -> Vec<u64> {
        self.flow_paths
            .iter()
            .copied()
            .filter(|id| self.workflow.directions.contains(id))
            .collect()
    }

    fn find_pairs(&mut self, document: &Document) {
        let Some(axis) = self.layout.symmetry_axis else {
            return;
        };
        let n = axis.vector();
        let origin = self.layout.symmetry_center;
        let mut paired = BTreeSet::new();
        let mut previous: Vec<(u64, bool, Vec<Point>)> = Vec::new();
        for path in document
            .paths()
            .iter()
            .filter(|p| p.target == document.active_model_id() && p.mode == PathMode::Surface)
        {
            if !self.layout.requires_loop(path) || path.points.is_empty() {
                continue;
            }
            let side = (path.points[0].position - origin).dot(n) > 0.;
            if path.points.iter().any(|p| {
                let d = (p.position - origin).dot(n);
                d == 0. || (d > 0.) != side
            }) {
                continue;
            }
            // Compare the ordered outlines, independent of starting point and winding.
            let pts: Vec<_> = path
                .points
                .iter()
                .map(|p| {
                    let v = p.position - origin;
                    v - n * (2. * v.dot(n).min(0.))
                })
                .collect();
            let tol = pts.iter().map(|p| (*p - pts[0]).len()).fold(0., f32::max) * 0.02;
            for &(other, other_side, ref outline) in &previous {
                if paired.contains(&other) || side == other_side || pts.len() != outline.len() {
                    continue;
                }
                let offset = (0..pts.len())
                    .min_by(|&a, &b| {
                        (pts[0] - outline[a])
                            .len()
                            .total_cmp(&(pts[0] - outline[b]).len())
                    })
                    .unwrap();
                let count = pts.len();
                if [1, count - 1].iter().any(|step| {
                    pts.iter()
                        .enumerate()
                        .all(|(k, p)| (*p - outline[(offset + step * k) % count]).len() <= tol)
                }) {
                    let (negative, positive) = if side {
                        (other, path.id)
                    } else {
                        (path.id, other)
                    };
                    paired.insert(negative);
                    paired.insert(positive);
                    self.workflow.partners.insert(negative, positive);
                    break;
                }
            }
            previous.push((path.id, side, pts));
        }
    }
    pub(super) fn crosses(&self, p: &SurfacePath) -> bool {
        let Some(axis) = self.layout.symmetry_axis else {
            return false;
        };
        let mut sides = (false, false);
        for sample in &p.points {
            let d = (sample.position - self.layout.symmetry_center).dot(axis.vector());
            sides.0 |= d < 0.;
            sides.1 |= d > 0.;
        }
        sides.0 && sides.1
    }

    fn crossing_loop<'a>(&self, document: &'a Document) -> Option<&'a SurfacePath> {
        self.flow_paths
            .iter()
            .filter_map(|&id| document.path(id))
            .find(|p| self.required(p) && self.crosses(p))
    }

    fn direction<'a>(&self, document: &'a Document) -> Option<&'a SurfacePath> {
        self.flow_paths
            .iter()
            .filter_map(|&id| document.path(id))
            .find(|p| !self.required(p))
    }

    pub(super) fn resolve_guides(&mut self, document: &Document) {
        self.inspect_source(document);
        if self.layout.symmetry_axis.is_some() {
            for (&partner, &driver) in &self.workflow.partners {
                if self.flow_paths.contains(&partner) {
                    self.flow_paths.retain(|&id| id != partner);
                    if !self.flow_paths.contains(&driver) {
                        self.flow_paths.push(driver);
                        if self.workflow.directions.contains(&partner) {
                            self.workflow.directions.insert(driver);
                        } else {
                            self.workflow.directions.remove(&driver);
                        }
                    }
                }
            }
        }
        self.layout.rounded = match self.workflow.choice {
            LayoutChoice::Standard => false,
            LayoutChoice::Rounded => true,
            LayoutChoice::Suggested => {
                self.crossing_loop(document).is_some()
                    || (self.is_automatic()
                        && self.group_loops().next().is_none()
                        && self.workflow.spherical
                        && self.layout.target >= 96)
            }
        };
    }

    pub(super) fn validate_guides(&self, document: &Document) -> Result<(), String> {
        if self.group_loops().next().is_some() {
            if self.layout.rounded {
                return Err("Group loops need Standard. Choose Standard in Advanced or turn off Guide group boundaries.".into());
            }
            if self.layout.symmetry_axis.is_none() && self.layout.mirror_path_x {
                return Err(
                    "Turn off Mirror paths across X = 0 in Advanced to guide group boundaries."
                        .into(),
                );
            }
        }
        if self.layout.rounded {
            if self.layout.flow > 0.
                && let Some(path) = self.direction(document)
            {
                if let Some(crossing) = self.crossing_loop(document) {
                    let fix = if path.closed {
                        format!("Choose Loop for ‘{}’ or deselect it.", path.name)
                    } else {
                        format!("Deselect ‘{}’ to keep that loop.", path.name)
                    };
                    return Err(format!(
                        "‘{}’ crosses the mirror plane and needs Rounded, which cannot use direction guides. {fix}",
                        crossing.name
                    ));
                }
                return Err(format!(
                    "‘{}’ needs Standard for Direction. Choose Standard in Advanced or deselect this path.",
                    path.name
                ));
            }
            if self.layout.target < 96 {
                return Err("Raise Target quads to at least 96 for Rounded.".into());
            }
            if document.mesh().triangles.len() + 4 != 2 * document.mesh().vertices.len() {
                return Err("Rounded needs one closed shape without through-holes. Choose Standard in Advanced and use Direction for paths crossing the mirror plane.".into());
            }
        }
        let mut loops = self.group_loops().count();
        for &id in &self.flow_paths {
            if let Some(path) = document.path(id)
                && self.required(path)
            {
                loops += 1;
                self.layout
                    .check_loop_plane(&path.name, path.points.iter().map(|p| p.position))?;
            }
        }
        if loops > 32 {
            return Err("Select at most 32 closed loops.".into());
        }
        Ok(())
    }

    pub(super) fn mode_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.is_automatic(), "Guided")
                .clicked()
            {
                self.resume_guides();
            }
            if ui
                .selectable_label(self.is_automatic(), "Automatic")
                .clicked()
                && !self.is_automatic()
            {
                self.workflow.paused = Some((
                    std::mem::take(&mut self.flow_paths),
                    self.layout.density,
                    std::mem::take(&mut self.layout.mirror_path_x),
                ));
                self.layout.density = 0.;
                self.density_paint = None;
                self.show_weights = false;
            }
        });
    }

    pub(super) fn guide_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        camera: &Camera,
    ) {
        if self.is_automatic() {
            return;
        }
        let axis = self.layout.symmetry_axis;
        let paths: Vec<_> = document
            .paths()
            .iter()
            .filter(|p| {
                p.target == document.active_model_id()
                    && p.mode == PathMode::Surface
                    && (axis.is_none() || !self.workflow.partners.contains_key(&p.id))
            })
            .collect();
        ui.separator();
        ui.horizontal(|ui| {
            setting_label(ui, Glyph::Path, "Guide paths");
            if !paths.is_empty()
                && ui
                    .add_enabled(
                        paths.iter().any(|p| !self.flow_paths.contains(&p.id)),
                        egui::Button::new("Select all"),
                    )
                    .clicked()
            {
                self.flow_paths = paths.iter().map(|p| p.id).collect();
            }
        });
        if document
            .paths()
            .iter()
            .any(|p| p.target == document.active_model_id() && p.mode == PathMode::Free)
        {
            ui.weak("Free paths need a surface. Select one in Editable paths and choose Attach saved path to surface.");
        }
        if paths.is_empty() {
            ui.weak("In Path Brush, draw on Surface and choose Save & guide. Close loop alone keeps a draft.");
            return;
        }
        let thumbnail = super::super::path_thumbnail::active_model(ui, document, camera);
        for path in paths {
            ui.push_id(path.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut selected = self.flow_paths.contains(&path.id);
                    let preview = thumbnail.show(ui, path).clicked();
                    let changed = design::checkbox(ui, &mut selected, &path.name).changed();
                    if preview {
                        selected = !selected;
                    }
                    if changed || preview {
                        if selected {
                            self.flow_paths.push(path.id);
                        } else {
                            self.flow_paths.retain(|&id| id != path.id);
                        }
                    }
                    if path.closed {
                        ui.add_enabled_ui(selected, |ui| {
                            let required = self.required(path);
                            if ui
                                .selectable_label(required, "Loop")
                                .on_hover_text("Require a complete edge loop along this path.")
                                .clicked()
                            {
                                self.workflow.directions.remove(&path.id);
                            }
                            if ui
                                .selectable_label(!required, "Direction")
                                .on_hover_text("Steer nearby edges without requiring a loop.")
                                .clicked()
                            {
                                self.workflow.directions.insert(path.id);
                            }
                        });
                    } else {
                        ui.weak("Direction");
                    }
                });
                if let Some(axis) = axis
                    && path.closed
                {
                    if let Some((&id, _)) = self
                        .workflow
                        .partners
                        .iter()
                        .find(|&(_, driver)| *driver == path.id)
                        && let Some(other) = document.path(id)
                    {
                        ui.weak(format!("Mirrored across {axis:?} to {}.", other.name));
                    } else if self.required(path) && self.crosses(path) {
                        ui.weak(format!(
                            "One loop across the centre. +{axis:?} drives both sides."
                        ));
                    }
                }
            });
        }
    }

    pub(super) fn advanced(&mut self, ui: &mut egui::Ui, document: &Document) {
        ui.separator();
        ui.collapsing("Advanced", |ui| {
            if !self.is_automatic() && self.layout.symmetry_axis.is_none() {
                design::checkbox(ui, &mut self.layout.mirror_path_x, "Mirror paths across X = 0");
                ui.weak("Only direction guides reflect. The layout stays independent.");
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Layout");
                ui.selectable_value(&mut self.workflow.choice, LayoutChoice::Suggested, "Suggested");
                ui.selectable_value(&mut self.workflow.choice, LayoutChoice::Standard, "Standard");
                ui.selectable_value(&mut self.workflow.choice, LayoutChoice::Rounded, "Rounded");
            });
            ui.weak("Standard suits hard edges, limbs and holes. Rounded suits soft, closed shapes. Its quad count is approximate.");
            search::setting_response(
                ui.add(egui::Slider::new(&mut self.layout.adaptive, 0. ..=1.).text("Shape adaptation")),
                "Shape adaptation",
            );
            if !self.is_automatic() {
                let directional = self.direction(document).is_some();
                search::setting_response(
                    ui.add_enabled(directional, egui::Slider::new(&mut self.layout.flow, 0. ..=1.).text("Path strength")),
                    "Retopology path strength",
                );
            }
            self.input_limit(ui);
        });
    }
}
