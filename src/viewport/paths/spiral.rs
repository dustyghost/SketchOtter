use super::{Color32, Scene, Stroke, controls};
use crate::{
    document::Document,
    sculpt::{Vec3, paths::spiral::Spiral},
};
use eframe::egui;

pub(crate) struct SpiralDraft {
    pub settings: Spiral,
    pub centre: Vec3,
    pub target: u64,
}

impl SpiralDraft {
    pub fn for_active_model(document: &Document) -> Self {
        let (centre, extent) = if let Some(first) = document.mesh().vertices.first() {
            let (min, max) = document.mesh().vertices.iter().fold(
                (*first, *first),
                |(lo, hi), &Vec3(x, y, z)| {
                    (
                        Vec3(lo.0.min(x), lo.1.min(y), lo.2.min(z)),
                        Vec3(hi.0.max(x), hi.1.max(y), hi.2.max(z)),
                    )
                },
            );
            let Vec3(x, y, z) = max - min;
            (min + (max - min) * 0.5, x.max(y).max(z))
        } else {
            (Vec3::default(), 1.)
        };
        Self {
            settings: Spiral::for_extent(extent),
            centre,
            target: document.active_model_id(),
        }
    }

    pub(super) fn paint(&self, scene: &Scene, painter: &egui::Painter) {
        let Ok(points) = self.settings.points(self.centre) else {
            return;
        };
        let colour = Color32::from_rgb(250, 187, 73);
        for pair in points.windows(2) {
            if let Some(segment) = scene.clip_segment([pair[0].position, pair[1].position]) {
                painter.line_segment(segment, Stroke::new(2_f32, colour));
            }
        }
        for (point, label) in [(points[0], "Start"), (points[points.len() - 1], "End")] {
            if scene.visible_depth(point.position) {
                let pos = scene.project(point.position);
                controls::marker(painter, pos, controls::Marker::Circle, colour, false);
                painter.text(
                    pos + egui::vec2(7., -7.),
                    egui::Align2::LEFT_BOTTOM,
                    label,
                    egui::FontId::proportional(11.),
                    colour,
                );
            }
        }
    }
}
