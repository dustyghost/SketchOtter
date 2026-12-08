//! Read-only viewport with a bounded, sampled freehand gesture. The workspace
//! owns the editable document; the viewport returns dabs, not mutations.
use super::*;

const MAX_DABS: usize = 4096;

#[derive(Default)]
pub(crate) struct LayerCanvas {
    pending: Option<Vec<Dab>>,
    last: Option<Pos2>,
    #[cfg(test)]
    pub(crate) rect: Option<egui::Rect>,
}
impl LayerCanvas {
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
        self.last = None;
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        camera: &mut Camera,
        brush: &Brush,
        pressure: f32,
        enabled: bool,
    ) -> Option<Vec<Dab>> {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        #[cfg(test)]
        {
            self.rect = Some(rect);
        }
        let (pressed, released, position, focused, scroll, orbit, pan, invert, cancelled) = ui
            .input(|input| {
                let pointer = &input.pointer;
                (
                    pointer.button_pressed(egui::PointerButton::Primary),
                    pointer.button_released(egui::PointerButton::Primary),
                    pointer.interact_pos(),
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
                        || input
                            .events
                            .iter()
                            .any(|e| matches!(e, egui::Event::PointerGone)),
                )
            });
        if !focused || cancelled || !enabled {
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
        let scene = Scene::paint_with_renderer(
            &painter,
            rect,
            document,
            camera,
            false,
            WireMode::Visible,
            false,
            None,
        );
        if !focused || cancelled || !enabled {
            return None;
        }
        if pressed && response.contains_pointer() {
            self.pending = Some(Vec::new());
            self.last = None;
        }
        if let Some(pos) = position.filter(|p| rect.contains(*p)) {
            let (right, up, _) = camera.basis();
            if let Some((point, _)) = scene.pick(pos) {
                let radius_points = (brush.radius * camera.scale_at(rect.size(), point)).max(1.);
                painter.circle_stroke(pos, radius_points, (1_f32, Color32::LIGHT_GRAY));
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
                            dabs.push(Dab {
                                center,
                                normal,
                                right,
                                up,
                                radius: brush.radius,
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
            self.last = None;
            return completed;
        }
        None
    }
}
