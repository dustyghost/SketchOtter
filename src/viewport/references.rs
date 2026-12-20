mod plane;

use crate::{
    camera::Camera,
    document::Document,
    reference::{Placement, PlanePlacement, ReferenceImage},
};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct ReferenceOverlay {
    textures: Vec<(Arc<[u8]>, egui::TextureHandle)>,
    drag: Option<Drag>,
    plane_drag: Option<PlaneDrag>,
    pub selected: Option<usize>,
}
struct Drag {
    index: usize,
    start: Pos2,
    rect: Rect,
    viewport: Rect,
    before: Placement,
    preview: Placement,
    resize: bool,
}
struct PlaneDrag {
    index: usize,
    before: Placement,
    preview: Placement,
    viewport: Rect,
    camera: Camera,
    start: Vec2,
    mode: PlaneDragMode,
}
enum PlaneDragMode {
    Move,
    Resize,
    Rotate,
}
pub(super) fn image_rect(image: &ReferenceImage, placement: Placement, viewport: Rect) -> Rect {
    let aspect = image.pixels.size[1] as f32 / image.pixels.size[0] as f32;
    let width = (placement.width * viewport.width()).min(viewport.height() * 0.85 / aspect);
    let size = Vec2::new(width, width * aspect);
    let center = viewport.min
        + Vec2::new(
            placement.center[0] * viewport.width(),
            placement.center[1] * viewport.height(),
        );
    let center = Pos2::new(
        center.x.clamp(
            viewport.left() + size.x / 2.,
            viewport.right() - size.x / 2.,
        ),
        center.y.clamp(
            viewport.top() + size.y / 2.,
            viewport.bottom() - size.y / 2.,
        ),
    );
    Rect::from_center_size(center, size)
}
impl ReferenceOverlay {
    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.plane_drag.is_some()
    }
    pub fn cancel_drag(&mut self) {
        self.drag = None;
        self.plane_drag = None;
        self.selected = None;
    }
    fn texture(&mut self, ctx: &egui::Context, image: &ReferenceImage) -> egui::TextureId {
        if let Some((_, texture)) = self
            .textures
            .iter()
            .find(|(pixels, _)| Arc::ptr_eq(pixels, &image.pixels.rgba))
        {
            return texture.id();
        }
        let texture = ctx.load_texture(
            "reference image",
            egui::ColorImage::from_rgba_unmultiplied(image.pixels.size, &image.pixels.rgba),
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        self.textures.push((image.pixels.rgba.clone(), texture));
        id
    }

    pub(super) fn paint_background(
        &mut self,
        painter: &egui::Painter,
        viewport: Rect,
        camera: Camera,
        document: &Document,
        visible: bool,
    ) -> bool {
        self.textures.retain(|(pixels, _)| {
            document
                .references()
                .iter()
                .any(|image| Arc::ptr_eq(pixels, &image.pixels.rgba))
        });
        if !visible {
            self.plane_drag = None;
            return false;
        }
        let projection = plane::Projection::new(camera, viewport);
        let mut meshes = Vec::new();
        for (index, image) in document.references().iter().enumerate() {
            let placement = self
                .plane_drag
                .as_ref()
                .filter(|d| {
                    d.index == index
                        && d.before == image.placement
                        && d.viewport == viewport
                        && d.camera == camera
                })
                .map_or(image.placement, |d| d.preview);
            if placement.visible
                && let Some(plane) = placement.plane
            {
                let fade = projection.opacity(plane);
                if fade > 0.
                    && let Some(mesh) = projection.mesh(
                        plane,
                        plane.size(image.pixels.size).into(),
                        self.texture(painter.ctx(), image),
                        Color32::WHITE.gamma_multiply(placement.opacity * fade),
                    )
                {
                    meshes.push(mesh);
                }
            }
        }
        if meshes.is_empty() {
            return false;
        }
        painter.rect_filled(
            viewport,
            0.,
            crate::preferences::viewport_background(painter.ctx()),
        );
        for mesh in meshes {
            painter.add(mesh);
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn plane_controls(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        document: &mut Document,
        options: super::ViewportOptions,
        camera: Camera,
    ) {
        if !options.arrange_references
            || !options.enabled
            || self.drag.is_some()
            || ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape))
        {
            self.plane_drag = None;
            return;
        }
        let viewport = response.rect;
        let projection = plane::Projection::new(camera, viewport);
        if self.plane_drag.as_ref().is_some_and(|d| {
            d.viewport != viewport
                || d.camera != camera
                || document
                    .references()
                    .get(d.index)
                    .is_none_or(|i| i.placement != d.before)
        }) {
            self.plane_drag = None;
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        for (index, image) in document.references().iter().enumerate().rev() {
            let placement = self
                .plane_drag
                .as_ref()
                .filter(|d| d.index == index)
                .map_or(image.placement, |d| d.preview);
            let Some(layout) = placement
                .plane
                .filter(|plane| placement.visible && projection.opacity(*plane) > 0.1)
            else {
                continue;
            };
            let size = Vec2::from(layout.size(image.pixels.size));
            let Some([tl, tr, br, bl]) = projection.corners(layout, size) else {
                continue;
            };
            let color = if placement.locked {
                Color32::GRAY
            } else {
                Color32::from_rgb(80, 205, 210)
            };
            for segment in [[tl, tr], [tr, br], [br, bl], [bl, tl]] {
                painter.line_segment(segment, egui::Stroke::new(1_f32, color));
            }
            if let Some(origin) = projection.alignment_origin(layout) {
                let stroke = egui::Stroke::new(1_f32, color);
                painter.line_segment([origin - Vec2::X * 6., origin + Vec2::X * 6.], stroke);
                painter.line_segment([origin - Vec2::Y * 6., origin + Vec2::Y * 6.], stroke);
            }
            if placement.locked {
                continue;
            }
            painter.circle_filled(br, 5., color);
            painter.circle_stroke(tr, 5., egui::Stroke::new(2_f32, color));
            if let Some(pos) = pointer
                && self.plane_drag.is_none()
                && response.hovered()
                && !super::navigation::contains(viewport, pos)
                && let Some(hit) = projection.hit(pos, layout)
            {
                let local = plane::rotate(hit - Vec2::from(layout.offset), -layout.degrees);
                let mode = if pos.distance(br) <= 12. {
                    Some((PlaneDragMode::Resize, egui::CursorIcon::ResizeNwSe))
                } else if pos.distance(tr) <= 12. {
                    Some((PlaneDragMode::Rotate, egui::CursorIcon::Crosshair))
                } else if local.x.abs() <= size.x * 0.5 && local.y.abs() <= size.y * 0.5 {
                    Some((PlaneDragMode::Move, egui::CursorIcon::Grab))
                } else {
                    None
                };
                if let Some((mode, cursor)) = mode {
                    ui.ctx().set_cursor_icon(cursor);
                    if ui.input(|i| i.pointer.primary_pressed()) {
                        self.selected = Some(index);
                        self.plane_drag = Some(PlaneDrag {
                            index,
                            before: placement,
                            preview: placement,
                            viewport,
                            camera,
                            start: hit,
                            mode,
                        });
                    }
                }
            }
        }
        if let Some(drag) = &mut self.plane_drag {
            let before = drag.before.plane.expect("dragging a plane");
            if let Some(hit) = pointer.and_then(|pos| projection.hit(pos, before)) {
                let delta = hit - drag.start;
                let center = Vec2::from(before.offset);
                let mut preview: PlanePlacement = before;
                match drag.mode {
                    PlaneDragMode::Move => {
                        preview.offset = (center + delta)
                            .clamp(Vec2::splat(-1e8), Vec2::splat(1e8))
                            .into()
                    }
                    PlaneDragMode::Resize => {
                        let local = plane::rotate(delta, -before.degrees);
                        let size = before.size(document.references()[drag.index].pixels.size);
                        if preview.lock_aspect {
                            let diagonal = Vec2::new(size[0], -size[1]);
                            let scale = 1. + 2. * local.dot(diagonal) / diagonal.length_sq();
                            preview.size[0] = (size[0] * scale).clamp(0.000001, 1e8);
                        } else {
                            preview.size = [
                                (size[0] + 2. * local.x).clamp(0.000001, 1e8),
                                (size[1] - 2. * local.y).clamp(0.000001, 1e8),
                            ];
                        }
                    }
                    PlaneDragMode::Rotate => {
                        let a = drag.start - center;
                        let b = hit - center;
                        if a.length_sq() > 1e-12 && b.length_sq() > 1e-12 {
                            preview.degrees =
                                (before.degrees + (b.angle() - a.angle()).to_degrees() + 180.)
                                    .rem_euclid(360.)
                                    - 180.;
                        }
                    }
                }
                drag.preview.plane = Some(preview);
                ui.ctx().request_repaint();
            }
            if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
                let _ = document.place_reference(drag.index, drag.preview);
                self.plane_drag = None;
            } else if !ui.input(|i| i.pointer.primary_down()) {
                self.plane_drag = None;
            }
        }
    }

    pub fn show(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        document: &mut Document,
        options: super::ViewportOptions,
        camera: Camera,
    ) {
        let (enabled, arranging, visible) = (
            options.enabled,
            options.arrange_references,
            options.references_visible,
        );
        let viewport = response.rect;
        self.textures.retain(|(pixels, _)| {
            document
                .references()
                .iter()
                .any(|image| Arc::ptr_eq(pixels, &image.pixels.rgba))
        });
        if viewport.width() <= 1. || viewport.height() <= 1. {
            self.cancel_drag();
            return;
        }
        if !visible || !arranging || !enabled || !ui.input(|i| i.focused) {
            self.cancel_drag();
        }
        if !visible {
            return;
        }
        if self.drag.as_ref().is_some_and(|d| {
            d.viewport != viewport
                || document
                    .references()
                    .get(d.index)
                    .is_none_or(|image| image.placement != d.before)
        }) {
            self.drag = None;
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if arranging
            && enabled
            && response.hovered()
            && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
            && let Some(pos) = pointer
            && !super::navigation::contains(viewport, pos)
            && self.plane_drag.is_none()
            && let Some((index, image, rect)) = document
                .references()
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, image)| {
                    image.placement.plane.is_none()
                        && image.placement.visible
                        && !image.placement.locked
                })
                .map(|(i, image)| (i, image, image_rect(image, image.placement, viewport)))
                .find(|(_, _, rect)| rect.expand(8.).contains(pos))
        {
            self.selected = Some(index);
            self.drag = Some(Drag {
                index,
                start: pos,
                rect,
                viewport,
                before: image.placement,
                preview: image.placement,
                resize: pos.distance(rect.right_bottom()) <= 16.,
            });
        }
        if let Some(drag) = &mut self.drag
            && let Some(pos) = pointer
        {
            let image = &document.references()[drag.index];
            if drag.resize {
                let delta = pos - drag.start;
                let aspect = drag.rect.height() / drag.rect.width();
                let width = (drag.rect.width()
                    + (delta.x + delta.y * aspect) / (1. + aspect * aspect))
                    .max(viewport.width() * 0.05)
                    .min(viewport.width() * 0.9)
                    .min(viewport.height() * 0.85 / aspect);
                drag.preview.width = (width / viewport.width()).clamp(0.05, 0.9);
                let center = drag.rect.min + Vec2::new(width, width * aspect) * 0.5;
                drag.preview.center = [
                    (center.x - viewport.left()) / viewport.width(),
                    (center.y - viewport.top()) / viewport.height(),
                ]
                .map(|n| n.clamp(0., 1.));
            } else {
                let center = drag.rect.center() + (pos - drag.start);
                drag.preview.center = [
                    (center.x - viewport.left()) / viewport.width(),
                    (center.y - viewport.top()) / viewport.height(),
                ]
                .map(|n| n.clamp(0., 1.));
            }
            let clamped = image_rect(image, drag.preview, viewport);
            drag.preview.center = [
                (clamped.center().x - viewport.left()) / viewport.width(),
                (clamped.center().y - viewport.top()) / viewport.height(),
            ];
            if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
                let _ = document.place_reference(drag.index, drag.preview);
                self.drag = None;
            } else if !ui.input(|i| i.pointer.primary_down()) {
                self.drag = None;
            }
        }
        self.plane_controls(ui, response, painter, document, options, camera);
        for (index, image) in document.references().iter().enumerate() {
            if image.placement.plane.is_some() || !image.placement.visible {
                continue;
            }
            let placement = self
                .drag
                .as_ref()
                .filter(|d| d.index == index)
                .map_or(image.placement, |d| d.preview);
            let rect = image_rect(image, placement, viewport);
            let texture = self.texture(ui.ctx(), image);
            painter.image(
                texture,
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::WHITE.gamma_multiply(placement.opacity),
            );
            if arranging {
                let color = if placement.locked {
                    Color32::GRAY
                } else {
                    Color32::from_rgb(80, 205, 210)
                };
                painter.rect_stroke(
                    rect,
                    0.,
                    egui::Stroke::new(1_f32, color),
                    egui::StrokeKind::Inside,
                );
                if !placement.locked {
                    painter.rect_filled(
                        Rect::from_center_size(
                            rect.right_bottom() - Vec2::splat(5.),
                            Vec2::splat(10.),
                        ),
                        2.,
                        color,
                    );
                }
                if enabled
                    && response.hovered()
                    && pointer.is_some_and(|p| rect.contains(p))
                    && !placement.locked
                {
                    ui.ctx().set_cursor_icon(
                        if pointer.unwrap().distance(rect.right_bottom()) <= 16. {
                            egui::CursorIcon::ResizeNwSe
                        } else {
                            egui::CursorIcon::Grab
                        },
                    );
                }
            }
        }
    }
}
