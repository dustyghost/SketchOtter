//! Read-only viewport with a bounded, sampled freehand gesture. The workspace
//! owns the editable document; the viewport returns dabs, not mutations.
use super::*;
use crate::document::SculptLayerSession;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const MAX_DABS: usize = 4096;
const PREVIEW_TRIANGLES: usize = 24_000;
const PREVIEW_DABS: usize = 96;
const PREVIEW_INTERVAL: Duration = Duration::from_millis(33);

#[derive(Default)]
pub(crate) struct LayerCanvas {
    pending: Option<Vec<Dab>>,
    last: Option<Pos2>,
    trail: Vec<Pos2>,
    display: Option<(u64, Arc<gpu::DisplayMesh>)>,
    source_cache: scene::cache::Cache,
    preview_cache: scene::cache::Cache,
    preview: Option<(Instant, usize, Arc<gpu::DisplayMesh>)>,
    #[cfg(test)]
    pub(crate) preview_rendered: bool,
    #[cfg(test)]
    pub(crate) rect: Option<egui::Rect>,
}
impl LayerCanvas {
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
        self.last = None;
        self.trail.clear();
        self.preview = None;
        self.preview_cache.clear();
    }

    pub(crate) fn recording(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        session: &SculptLayerSession,
        camera: &mut Camera,
        brush: &Brush,
        pressure: f32,
        enabled: bool,
    ) -> Option<Vec<Dab>> {
        let document = session.document();
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        #[cfg(test)]
        {
            self.rect = Some(rect);
            self.preview_rendered = false;
        }
        let (pressed, released, down, position, focused, scroll, orbit, pan, invert, cancelled) =
            ui.input(|input| {
                let pointer = &input.pointer;
                let release_position = input.events.iter().rev().find_map(|event| match event {
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        ..
                    } => Some(*pos),
                    _ => None,
                });
                (
                    pointer.button_pressed(egui::PointerButton::Primary),
                    release_position.is_some(),
                    pointer.primary_down(),
                    release_position.or_else(|| pointer.interact_pos()),
                    input.focused,
                    input.smooth_scroll_delta.y,
                    pointer
                        .button_down(egui::PointerButton::Secondary)
                        .then(|| pointer.delta()),
                    pointer
                        .button_down(egui::PointerButton::Middle)
                        .then(|| pointer.delta()),
                    input.modifiers.shift,
                    input.key_pressed(egui::Key::Escape)
                        || (release_position.is_none()
                            && input
                                .events
                                .iter()
                                .any(|e| matches!(e, egui::Event::PointerGone))),
                )
            });
        if !focused || cancelled || !enabled || (!down && !pressed && !released) {
            self.cancel();
        }
        if self.pending.is_none() && response.contains_pointer() {
            camera.zoom_by(scroll);
            if let Some(delta) = orbit {
                camera.orbit(delta);
            }
            if let Some(delta) = pan {
                camera.pan += delta;
            }
        }
        let revision = document.display_revision();
        if !self
            .display
            .as_ref()
            .is_some_and(|(key, _)| *key == revision)
        {
            self.cancel();
            self.display = Some((revision, Arc::new(gpu::DisplayMesh::new(document))));
        }
        let display = &self.display.as_ref().expect("display prepared above").1;
        let triangle_count = display.mesh.triangles.len();
        let scene = self.source_cache.get(rect, camera, display.clone(), true);
        if !focused || cancelled || !enabled {
            scene.paint_layer_surface(&painter);
            return None;
        }
        if pressed && response.contains_pointer() {
            self.cancel();
            self.pending = Some(Vec::new());
            self.last = None;
        }
        let mut cursor = None;
        if let Some(pos) = position.filter(|p| rect.contains(*p)) {
            let (right, up, _) = camera.basis();
            if scene.pick(pos).is_some() {
                cursor = Some(pos);
            }
            if let Some(dabs) = &mut self.pending {
                let last = self.last.unwrap_or(pos);
                let distance = last.distance(pos);
                let samples = (distance / 5.).ceil() as usize;
                if self.last.is_none() || samples > 0 {
                    self.last = Some(pos);
                    let samples = samples.clamp(1, 64);
                    for i in 1..=samples.min(MAX_DABS.saturating_sub(dabs.len())) {
                        let sample = last.lerp(pos, i as f32 / samples as f32);
                        if let Some((center, normal)) = scene.pick(sample) {
                            self.trail.push(sample);
                            dabs.push(Dab {
                                center,
                                normal,
                                right,
                                up,
                                radius: (brush.radius / camera.scale_at(rect.size(), center))
                                    .clamp(0.00001, 1000.),
                                pressure,
                                delta: Vec3::default(),
                                invert,
                            });
                        }
                    }
                }
            }
        } else if self.pending.is_some() {
            // Do not connect across UI if the stroke leaves the canvas.
            self.last = None;
        }
        if released {
            let completed = self.pending.take();
            self.cancel();
            scene.paint_layer_surface(&painter);
            return completed;
        }

        // Same fixed-topology brush engine as the eventual commit. Keep the
        // pick surface stable and never open history or checkpoint a preview.
        let mut paint_preview = false;
        if let Some(dabs) = &self.pending {
            if !dabs.is_empty() && dabs.len() <= PREVIEW_DABS && triangle_count <= PREVIEW_TRIANGLES
            {
                let now = Instant::now();
                if self.preview.as_ref().is_none_or(|(at, count, _)| {
                    *count != dabs.len() && now.duration_since(*at) >= PREVIEW_INTERVAL
                }) && let Ok(Some(mesh)) = session.preview_stroke(brush, dabs)
                {
                    self.preview = Some((
                        now,
                        dabs.len(),
                        Arc::new(gpu::DisplayMesh::with_active_mesh(document, &mesh)),
                    ));
                }
                if let Some((at, count, geometry)) = &self.preview {
                    if *count != dabs.len() {
                        painter.ctx().request_repaint_after(
                            PREVIEW_INTERVAL.saturating_sub(now.duration_since(*at)),
                        );
                    }
                    self.preview_cache
                        .get(rect, camera, geometry.clone(), true)
                        .paint_layer_surface(&painter);
                    paint_preview = true;
                }
            } else {
                self.preview = None;
                self.preview_cache.clear();
            }
        }
        if !paint_preview {
            // Paint the mesh before its fallback overlay.
            let mut shapes = Vec::new();
            let color = Color32::from_rgb(94, 218, 207);
            for &point in self.trail.iter().rev().take(96) {
                shapes.push(egui::Shape::circle_filled(point, 2_f32, color));
            }
            scene.paint_layer_surface(&painter);
            painter.extend(shapes);
        }
        if let Some(pos) = cursor {
            painter.circle_stroke(pos, brush.radius, (1_f32, Color32::LIGHT_GRAY));
        }
        #[cfg(test)]
        {
            self.preview_rendered = paint_preview;
        }
        None
    }
}
