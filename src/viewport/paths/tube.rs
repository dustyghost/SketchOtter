//! Private Tube brush options and cached viewport preview.
use crate::sculpt::{
    Mesh,
    instances::{Layout, Set, Source, Thickness, ThicknessMode, tube},
    paths::SurfacePath,
};
use crate::{document::Document, viewport::gpu::DisplayMesh};
use eframe::egui;
use std::sync::Arc;

pub(crate) struct TubeDraft {
    pub radius: f32,
    pub thickness: Thickness,
    pub apply: bool,
    preview: Option<Mesh>,
    display: Option<(u64, Arc<DisplayMesh>)>,
    pub error: Option<String>,
    key: Option<(SurfacePath, f32, Thickness)>,
}

impl Default for TubeDraft {
    fn default() -> Self {
        Self {
            radius: tube::DEFAULT_RADIUS,
            thickness: Thickness::default(),
            apply: false,
            preview: None,
            display: None,
            error: None,
            key: None,
        }
    }
}

impl TubeDraft {
    #[cfg(all(test, not(feature = "focused-retopology")))]
    pub(crate) fn has_preview(&self) -> bool {
        self.preview.is_some()
    }

    pub(in crate::viewport) fn preview_changed(&self, path: Option<&SurfacePath>) -> bool {
        let shape = path.filter(|p| p.points.len() >= if p.closed { 3 } else { 2 });
        match (&self.key, shape) {
            (None, None) => false,
            (Some((previous, radius, thickness)), Some(path)) => {
                previous != path || *radius != self.radius || thickness != &self.thickness
            }
            _ => true,
        }
    }

    pub fn refresh(&mut self, path: Option<&SurfacePath>) {
        let Some(path) = path.filter(|p| p.points.len() >= if p.closed { 3 } else { 2 }) else {
            self.preview = None;
            self.display = None;
            self.error = None;
            self.key = None;
            return;
        };
        if self
            .key
            .as_ref()
            .is_some_and(|(p, r, t)| p == path && *r == self.radius && t == &self.thickness)
        {
            return;
        }
        self.key = Some((path.clone(), self.radius, self.thickness.clone()));
        match self.build_preview(path) {
            Ok(mesh) => {
                self.preview = Some(mesh);
                self.display = None;
                self.error = None;
            }
            Err(error) => {
                self.error = Some(error);
                // Keep the last valid tube visible while fixing the draft.
            }
        }
    }

    pub(in crate::viewport) fn display(&mut self, document: &Document) -> Option<Arc<DisplayMesh>> {
        let preview = self.preview.as_ref()?;
        let revision = document.display_revision();
        if let Some((key, display)) = &self.display
            && *key == revision
        {
            return Some(display.clone());
        }
        let display = Arc::new(DisplayMesh::with_tube_preview(document, preview));
        self.display = Some((revision, display.clone()));
        Some(display)
    }

    fn build_preview(&self, path: &SurfacePath) -> Result<Mesh, String> {
        let mut path = path.clone();
        // Draft free paths don't yet have a project identity or target.
        path.id = path.id.max(1);
        path.target = path.target.max(1);
        let recipe = tube::recipe(path.id, 1, self.radius, self.thickness.clone());
        tube::check_bends(&path, &recipe)?;
        let source = tube::source_unassigned()?;
        let set = Set {
            id: 1,
            name: "Tube preview".into(),
            visible: true,
            adjustments: Vec::new(),
            layout: Layout::Path(recipe),
        };
        set.generated(
            &[path],
            |s| (s == Source::Asset(1)).then_some(source.mesh.as_ref()),
            &|| false,
        )?
        .and_then(|mut copies| copies.pop())
        .map(|copy| copy.mesh)
        .ok_or("Tube produced no preview".into())
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, saved_path: bool) {
        ui.horizontal_wrapped(|ui| {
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
            if saved_path && ui.button("Tube from this path").clicked() {
                self.apply = true;
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        }
    }
}
