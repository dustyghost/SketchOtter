//! Converts viewport gestures into camera movement and document sculpt dabs.
pub(crate) mod bake_review;
mod boolean;
mod brush_preview;
mod cage;
mod controls;
#[cfg(test)]
pub(crate) mod frame_trace;

mod edges;
mod interaction;
mod modeling;
mod modifier_click;
mod vertex_group;
pub(crate) use modifier_click::Tap as ModifierTap;
pub(crate) use vertex_group::VertexGroupTool;
pub(crate) mod objects;
mod retopology_density;
pub(crate) use modeling::{
    Component, ComponentMode, ModelAxis, ModelConstruction, ModelInteraction, ModelTool,
    ModelingOptions, MoveSnap, Projection, SelectionChange, SelectionSpan, SnapTarget,
};
mod gizmo;
mod gpu;
pub(crate) use gpu::InspectionMode;
pub(crate) use gpu::render::RenderWindow;
pub(crate) mod paths;
mod projection;
#[cfg(all(test, target_os = "linux"))]
pub(crate) use gpu::ui_capture::UiCapture;
mod arrays;
mod guided;
mod guides;
pub(crate) mod instances;
mod navigation;
mod path_follow;
pub(crate) mod path_thickness;
mod primitive;
pub(crate) use primitive::names_id as primitive_names_id;
mod references;
mod region_selection;
mod scene;
mod slice;
mod stabilizer;
mod stencil;
mod stroke;
mod transform;
mod visibility;
pub(crate) use region_selection::{RegionOperation, RegionShape, RegionTool};
mod visibility_path;
use crate::{
    camera::Camera,
    document::Document,
    preferences::Hold,
    sculpt::{Brush, Dab, Kind, StrokeMode, Vec3},
};
use eframe::egui::{self, Color32, Pos2, Sense, Vec2};
use gizmo::draw_gizmo;
pub(crate) use visibility::SelectionTool;
pub(crate) const AXIS_COLORS: [Color32; 3] = controls::AXES;
use scene::Scene;
pub(crate) struct JoinRim {
    pub label: Option<String>,
    pub side: usize,
    pub index: usize,
    pub selected: bool,
    pub pickable: bool,
    pub points: Vec<Vec3>,
}
#[derive(Clone)]
pub(crate) struct JoinDisplay(std::sync::Arc<gpu::DisplayMesh>);
impl JoinDisplay {
    pub(crate) fn with_active_mesh(document: &Document, mesh: &crate::sculpt::Mesh) -> Self {
        Self(std::sync::Arc::new(gpu::DisplayMesh::with_active_mesh(
            document, mesh,
        )))
    }
    pub(crate) fn new(document: &Document) -> Self {
        Self(std::sync::Arc::new(gpu::DisplayMesh::new(document)))
    }
}
pub(crate) use transform::{TransformMode, TransformOperation, TransformSpace};
// Keep frame appearance separate from the geometry and picking cache keys.
pub(crate) fn set_wire_active_only(ctx: &egui::Context, active_only: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("viewport_wire_active_only"), active_only));
}
fn wire_active_only(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new("viewport_wire_active_only")))
        .unwrap_or_default()
}
pub(crate) fn set_flat_shading(ctx: &egui::Context, flat: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("viewport_flat_shading"), flat));
}
fn flat_shading(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new("viewport_flat_shading")))
        .unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Gesture {
    Sculpt,
    Orbit,
    Gizmo,
    Transform,
    Primitive,
    Slice,
    Select,
    Edges,
    Modeling,
}
#[derive(Default)]
pub(crate) struct Viewport {
    pub(crate) navigation_rect: Option<egui::Rect>,
    pub(crate) object_brush: Option<objects::ObjectBrush>,
    pub(crate) capture_axes: Option<(Vec3, usize, usize)>,
    pub(crate) size_preview: Option<Brush>,
    cage: cage::Editor,
    last_brush_position: Option<Pos2>,
    pub(crate) sample_colour: bool,
    pub(crate) sampled_colour: Option<[f32; 3]>,
    pub(crate) sampled_material: Option<crate::sculpt::Material>,
    pub(crate) session: interaction::InteractionSession,
    pub(crate) paths: paths::PathEditor,
    pub(crate) copy_move: instances::CopyMove,
    surface_outline: instances::SurfaceOutline,
    pub(crate) array_layer: Option<usize>,
    pub(crate) array_command: Option<crate::command::InstanceCommand>,
    pub(crate) gizmo_edit_requested: Option<bool>,
    pub(crate) array_selected: bool,
    pub(crate) frame_array: bool,
    array_controls: arrays::Editor,
    pub(crate) path_thickness: path_thickness::Editor,
    pub(crate) modeling: modeling::ModelingState,
    edge_selection: Vec<[usize; 2]>,
    edge_revision: u64,
    references: references::ReferenceOverlay,
    renderer: Option<gpu::Renderer>,
    pub(crate) boolean_display: Option<std::sync::Arc<gpu::DisplayMesh>>,
    pub(crate) boolean_notice: String,
    pub(crate) boolean_current: bool,
    blocked_until_release: bool,
    pub(crate) status: Option<String>,
    pub(crate) completed_slice: Option<crate::mesh_job::Operation>,
}
#[derive(Clone, Copy)]
pub(crate) struct ViewportOptions {
    pub instance_editor: Option<u64>,
    pub edge_select: bool,
    pub modeling: Option<ModelingOptions>,
    pub region_projection: Option<Projection>,
    pub arrange_references: bool,
    pub references_visible: bool,
    pub slice: Option<crate::sculpt::SliceOptions>,
    pub select: Option<SelectionTool>,
    pub slice_path_mode: bool,
    pub transform_mode: TransformMode,
    pub transform_operation: TransformOperation,
    pub transform_space: TransformSpace,
    pub edit_gizmo: bool,
    pub invert_context: Option<ModifierTap>,
    pub clear_context: Option<ModifierTap>,
    pub boolean_enabled: bool,
    pub open_modifiers: Option<crate::sculpt::cage::Preview>,
    pub cage_rotation: crate::sculpt::Vec3,
    pub cage_axis: crate::sculpt::Axis,
    pub respect_mask: bool,
    pub selected: Option<usize>,
    pub temporary_mask: bool,
    pub mask_erase: bool,
    pub pressure: f32,
    pub wire: bool,
    pub wire_mode: WireMode,
    pub wire_triangles: bool,
    pub show_polygroups: bool,
    pub backface_opacity: f32,
    pub show_guides: bool,
    pub guide_opacity: f32,
    pub enabled: bool,
    // Inline widgets keep rendering while their popup blocks mesh gestures.
    pub inline_controls_enabled: bool,
    pub reverse: Hold,
    pub zoom_hold: Hold,
    pub pan_hold: Hold,
}
impl Viewport {
    pub(crate) fn refresh_modifier_display(&mut self, document: &Document, previous: u64) {
        self.cage.refresh_display(document, previous);
    }
    pub(crate) fn editing_modifiers(&self) -> bool {
        self.cage.editing()
    }
    pub(crate) fn modifier_counts(&self) -> Option<(usize, usize)> {
        self.cage.counts()
    }
    pub(crate) fn modifier_history(&mut self, redo: bool) -> bool {
        self.cage.history(redo)
    }
    #[cfg(test)]
    pub(crate) fn cage_previewing(&self) -> bool {
        self.cage.preview.is_some()
    }
    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn level_cache_hits(&self) -> usize {
        self.renderer.as_ref().map_or(0, |r| r.level_cache_hits())
    }
    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn stamp_preview_pending(&self) -> bool {
        self.session
            .sculpt
            .pending_stroke
            .as_ref()
            .is_some_and(|stroke| stroke.preview.refining())
    }
    fn record_cleanup(&mut self, document: &Document, before: (usize, usize)) {
        if let Some((vertices, faces)) = self.session.sculpt.decimate_removed.as_mut() {
            *vertices += before.0.saturating_sub(document.mesh().vertices.len());
            *faces += before.1.saturating_sub(document.mesh().triangles.len());
        }
    }
    pub(crate) fn reference_selection(&mut self) -> Option<usize> {
        self.references.selected.take()
    }
    pub(crate) fn cancel_reference_drag(&mut self) {
        if self.references.dragging() {
            self.wait_for_release();
        }
        self.references.cancel_drag();
    }
    pub(crate) fn initialize_renderer(
        &mut self,
        state: &eframe::egui_wgpu::RenderState,
    ) -> Result<(), String> {
        self.renderer = Some(gpu::Renderer::new(state)?);

        Ok(())
    }
    pub(crate) fn set_join_preview(&mut self, preview: Option<JoinDisplay>) {
        self.session.scene_preview = preview.map(|p| p.0);
    }
    pub(crate) fn set_tube_weld_preview(&mut self, preview: Option<JoinDisplay>) {
        self.session.tube_weld_preview = preview.map(|p| p.0);
    }
    pub(crate) fn destroy_renderer(&self) {
        if let Some(renderer) = &self.renderer {
            renderer.destroy();
        }
    }
    pub(crate) fn cancel(&mut self, document: &mut Document) {
        self.session.transform.end_duplicate_drag(document, false);
        self.cage = Default::default();
        self.array_controls.cancel(document);
        self.copy_move = Default::default();
        self.surface_outline = Default::default();
        self.path_thickness.reset();
        if let Some(brush) = &mut self.object_brush {
            brush.cancel(document);
        }
        self.blocked_until_release |= self.session.guided.dragging()
            || self.session.density_last.is_some()
            || self.references.dragging()
            || self.session.stencil_overlay.controls.capturing();
        self.modeling.cancel();
        self.references.cancel_drag();
        self.session = Default::default();
        self.completed_slice = None;
        self.status = None;
        document.cancel_native_layer_stroke();
        document.cancel_relax_stroke();
        document.cancel_paint_stroke();
        document.end_stroke();
    }
    pub(crate) fn cancel_duplicate_drag(&mut self, document: &mut Document) {
        if self.session.transform.duplicating() {
            self.finish_transform_drag(document);
        }
    }
    pub(crate) fn finish_transform_drag(&mut self, document: &mut Document) {
        let mut transform = std::mem::take(&mut self.session.transform);
        transform.end_duplicate_drag(document, false);
        transform.finish_drag();
        let dragging = self.session.gesture.is_some();
        self.cancel(document);
        self.session.transform = transform;
        if dragging {
            self.wait_for_release();
        }
    }
    pub(crate) fn reset_transform_axes(&mut self) {
        self.session.transform.reset_axes();
    }
    pub(crate) fn reset_transform_pivot(&mut self, document: &Document, mode: TransformMode) {
        self.session.transform.reset_pivot(document, mode);
    }
    pub(crate) fn start_pen_contact(&mut self, document: &mut Document) {
        // A new pen down follows a synthetic release of the old finger pointer.
        // The frame ends with the pen down, so the ordinary release guard cannot
        // see that transition. End the old interaction and allow this fresh one.
        self.cancel_preserving_draft(document);
        self.blocked_until_release = false;
    }
    pub(crate) fn cancel_preserving_draft(&mut self, document: &mut Document) {
        let draft =
            (self.cage.editing() && !self.cage.dragging()).then(|| std::mem::take(&mut self.cage));
        self.cancel(document);
        if let Some(draft) = draft {
            self.cage = draft;
        }
    }
    pub(crate) fn wait_for_release(&mut self) {
        self.blocked_until_release = true;
    }
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        camera: &mut Camera,
        options: ViewportOptions,
    ) {
        self.completed_slice = None;
        #[cfg(test)]
        frame_trace::frame(ui, document.display_revision());
        if document.native_layer_stroke_active()
            && ui.input(|input| {
                !input.focused
                    || input.key_pressed(egui::Key::Escape)
                    || (input
                        .events
                        .iter()
                        .any(|e| matches!(e, egui::Event::PointerGone))
                        && !input.pointer.button_released(egui::PointerButton::Primary))
            })
        {
            self.cancel(document);
            self.wait_for_release();
        }
        document.begin_sculpt_frame();
        if (!options.enabled || !ui.input(|i| i.focused)) && ui.input(|i| i.pointer.primary_down())
        {
            self.blocked_until_release = true;
        }
        let blocked_this_frame = self.blocked_until_release;
        if !ui.input(|i| i.pointer.primary_down()) {
            self.blocked_until_release = false;
        }
        let mut options = ViewportOptions {
            enabled: options.enabled && !blocked_this_frame && ui.input(|i| i.focused),
            ..options
        };
        if document.native_layers().is_some() {
            // Workspace mode loaded from an older project or temporary tools
            // must not bypass the normal command gate and mutate a layer.
            options.edge_select = false;
            options.modeling = None;
            options.slice = None;
            options.slice_path_mode = false;
            options.select = None;
            options.instance_editor = None;
            options.transform_mode = TransformMode::Sculpt;
            options.clear_context = None;
            options.invert_context = None;
        }
        if !options.enabled && self.session.gesture == Some(Gesture::Edges) {
            self.session.gesture = None;
        }
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        if self.session.transform.duplicating()
            && (!options.enabled
                || options.transform_mode == TransformMode::Sculpt
                || options.transform_operation == TransformOperation::Cage
                || ui.input(|i| {
                    let contact_ended = i.events.iter().find(|event| {
                        matches!(
                            event,
                            egui::Event::PointerGone
                                | egui::Event::PointerButton {
                                    button: egui::PointerButton::Primary,
                                    pressed: false,
                                    ..
                                }
                        )
                    });
                    i.key_pressed(egui::Key::Escape)
                        || matches!(contact_ended, Some(egui::Event::PointerGone))
                        || (!i.pointer.primary_down()
                            && !i.pointer.button_released(egui::PointerButton::Primary))
                }))
        {
            self.finish_transform_drag(document);
            options.enabled = false;
        }
        self.session.transform.sync_model(document);
        self.session.transform.set_space(options.transform_space);
        self.session.transform.edit_gizmo =
            options.edit_gizmo && options.transform_mode == TransformMode::World;
        if std::mem::take(&mut self.frame_array)
            && let Some(set) = document.attached_array(document.active_model_index())
            && let Some([min, max]) = document.array_bounds(set.id)
        {
            let (right, up, _) = camera.basis();
            let mut x = [f32::INFINITY, f32::NEG_INFINITY];
            let mut y = x;
            for a in [min.0, max.0] {
                for b in [min.1, max.1] {
                    for c in [min.2, max.2] {
                        let p = Vec3(a, b, c);
                        let u = p.dot(right);
                        let v = p.dot(up);
                        x = [x[0].min(u), x[1].max(u)];
                        y = [y[0].min(v), y[1].max(v)];
                    }
                }
            }
            let base = rect.width().min(rect.height()) * 0.35;
            if base > 0. {
                camera.zoom = (((rect.width() - 100.).max(80.) / (x[1] - x[0]).max(0.001))
                    .min((rect.height() - 210.).max(80.) / (y[1] - y[0]).max(0.001))
                    / base)
                    .clamp(Camera::MIN_ZOOM, 20.);
                camera.pan = Vec2::new(
                    -(x[0] + x[1]) * 0.5 * base * camera.zoom,
                    (y[0] + y[1]) * 0.5 * base * camera.zoom + 40.,
                );
            }
        }
        let navigation_rect = self.navigation_rect.unwrap_or(rect);
        let gizmo_rect = egui::Rect::from_min_size(
            Pos2::new(navigation_rect.right() - 146., navigation_rect.top() + 12.),
            Vec2::splat(134.),
        );
        #[cfg(test)]
        frame_trace::record(frame_trace::Stage::Scene {
            revision: document.display_revision(),
        });
        if let Some(renderer) = &self.renderer {
            renderer.clear_preview();
        }
        if options.boolean_enabled {
            self.show_boolean(
                ui, &response, &painter, document, camera, options, gizmo_rect,
            );
            return;
        }
        let modifiers = ui.input(|i| i.modifiers);
        let mut brush = options.selected.map_or_else(
            || {
                Brush::new(if options.temporary_mask {
                    Kind::Mask
                } else {
                    Kind::Smooth
                })
            },
            |i| document.brushes()[i].clone(),
        );
        if options.temporary_mask {
            brush.kind = Kind::Mask;
            brush.subtract = options.mask_erase;
        }
        let brush_id = brush.identity();
        if self
            .session
            .sculpt
            .stroke_brush
            .as_ref()
            .is_some_and(|id| *id != brush_id)
            && ui.input(|i| i.pointer.primary_down())
        {
            // A temporary preset starts at the pointer with its own stroke mode
            // and stabilizer. Keep already applied dabs in the same undo step.
            self.session.sculpt.pending_stroke = None;
            self.session.sculpt.stabilizer = None;
            self.session.sculpt.last = None;
            self.session.sculpt.snake = None;
            self.session.sculpt.sampler = Default::default();
            self.session.sculpt.stroke = false;
        }
        if (!options.enabled
            || !self.session.guided.enabled
            || ui.input(|i| i.key_pressed(egui::Key::Escape)))
            && self.session.guided.dragging()
        {
            self.session.guided.cancel();
        }
        let previewing = options.enabled
            && !self.session.projection_mode
            && ui.input(|i| i.pointer.primary_down() && !i.key_pressed(egui::Key::Escape));
        if previewing && let Some(pending) = self.session.sculpt.pending_stroke.as_mut() {
            if let Some(end) = response.interact_pointer_pos() {
                pending.end = end;
            }
            pending.pressure = options.pressure;
            pending.invert = options.reverse.active(modifiers);
        }
        self.modeling.set_detached(ui.input(|i| i.modifiers.ctrl));
        self.modeling.update_preview(
            document,
            ui.input(|i| i.pointer.interact_pos()),
            options.modeling,
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                modeling::PreviewInput::Cancel
            } else if !options.enabled || self.session.projection_mode {
                modeling::PreviewInput::Suspended
            } else {
                modeling::PreviewInput::Active
            },
        );
        let cage_mode = options.transform_mode == TransformMode::World
            && options.transform_operation == TransformOperation::Cage;
        if (self.cage.dragging() && !self.cage.editing() && !options.enabled)
            || ((self.cage.dragging() || self.cage.editing())
                && ui.input(|i| i.key_pressed(egui::Key::Escape)))
        {
            self.cage = Default::default();
            self.wait_for_release();
        }
        self.cage.sync(document, cage_mode);
        if cage_mode {
            self.cage.orient(options.cage_rotation);
        }
        if let Some(tool) = options.open_modifiers
            && cage_mode
        {
            self.cage
                .open(document, options.cage_axis, options.respect_mask, tool);
            ui.ctx().request_repaint();
        }
        let fit_freehand = self.paths.drawing_new_tube_freehand();
        let tube_preview = self.paths.tube.as_mut().and_then(|tube| {
            if self.paths.spiral.is_some() {
                return None;
            }
            tube.refresh(
                paths::TubeDraft::preview_path(self.paths.draft.as_ref(), document),
                document,
                self.paths.branch_origin.map(|(id, _)| id),
                fit_freehand,
            );
            tube.display(document)
        });
        let scene = if let Some(display) = &self.cage.preview {
            Scene::paint_cached_preview(
                &painter,
                rect,
                camera,
                self.renderer.as_mut(),
                display.clone(),
                options.wire,
                options.wire_mode,
                options.wire_triangles,
            )
        } else {
            Scene::paint_with_stroke(
                &painter,
                rect,
                document,
                camera,
                options.wire
                    && !options
                        .modeling
                        .is_some_and(|m| m.smooth_preview && !self.modeling.dragging()),
                options.wire_mode,
                options.wire_triangles,
                self.renderer.as_mut(),
                self.session
                    .sculpt
                    .pending_stroke
                    .as_ref()
                    .filter(|_| previewing),
                self.session
                    .projection_preview
                    .as_deref()
                    .or_else(|| self.modeling.preview())
                    .or_else(|| self.session.guided.preview())
                    .or_else(|| self.object_brush.as_ref().and_then(|b| b.preview())),
                self.session
                    .tube_weld_preview
                    .clone()
                    .or_else(|| self.session.scene_preview.clone()),
                tube_preview,
            )
        };
        let mut over_gizmo_toggle = false;
        if options.transform_mode == TransformMode::World {
            let (requested, hovered) = self.session.transform.inline_mode_toggle(
                ui,
                document,
                &scene,
                options.transform_operation,
                options.inline_controls_enabled && self.session.gesture.is_none(),
            );
            self.gizmo_edit_requested = requested;
            over_gizmo_toggle = hovered;
        }
        let options = ViewportOptions {
            enabled: options.enabled && !over_gizmo_toggle,
            ..options
        };
        if let Some(renderer) = &self.renderer {
            renderer.set_backfaces(options.backface_opacity);
            renderer.set_polygroups(options.show_polygroups);
        }
        self.surface_outline
            .paint(&scene, &painter, document, options.instance_editor);
        instances::paint(&scene, &painter, document, options.instance_editor);
        if let Some(brush) = &self.size_preview {
            let position = self
                .last_brush_position
                .filter(|p| rect.contains(*p))
                .unwrap_or(scene.center);
            self.paint_brush_outline(
                &scene,
                &painter,
                position,
                brush.radius,
                brush,
                Color32::from_rgb(125, 210, 245),
            );
        }
        if self.sample_colour {
            if ui.input(|i| i.key_pressed(egui::Key::Escape) || !i.focused) {
                self.sample_colour = false;
                self.wait_for_release();
            } else if options.enabled
                && response.clicked_by(egui::PointerButton::Primary)
                && let Some(pos) = response.interact_pointer_pos()
                && let Some(material) = scene.sample_material(pos)
            {
                self.sampled_colour = Some(material.base_color);
                self.sampled_material = Some(material);
                self.sample_colour = false;
                self.wait_for_release();
            }
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                camera.zoom_by(ui.input(|i| i.smooth_scroll_delta.y));
            }
            painter.text(
                rect.center_top() + Vec2::new(0., 24.),
                egui::Align2::CENTER_TOP,
                "Click a surface to sample its colour · Esc cancels",
                egui::FontId::proportional(14.),
                controls::NEUTRAL,
            );
            return;
        }
        if self.session.projection_mode {
            let density_drawing =
                self.paint_retopology_density(ui, &response, &painter, &scene, document, options);
            if let Some((paths, mirror)) = &self.session.retopology_selection {
                self.session
                    .guided
                    .paint_selected(document, &scene, &painter, paths, *mirror);
            }
            if let Some(guides) = &self.session.retopology_guides {
                for samples in guides.iter() {
                    for pair in samples.windows(2) {
                        if guided::front(&scene, &pair[0])
                            && let Some(segment) =
                                scene.clip_segment([pair[0].position, pair[1].position])
                        {
                            painter.line_segment(
                                segment,
                                egui::Stroke::new(2_f32, Color32::from_rgb(255, 187, 80)),
                            );
                        }
                    }
                }
            }
            for (show, lines, color) in [
                (
                    self.session.show_join_patch,
                    &self.session.join_patch,
                    Color32::from_rgb(190, 140, 245),
                ),
                (
                    self.session.show_join_removed,
                    &self.session.join_removed,
                    Color32::from_rgb(245, 110, 90),
                ),
            ] {
                if !show {
                    continue;
                }
                for &line in lines {
                    if let Some(points) = scene.clip_segment(line) {
                        painter.line_segment(points, egui::Stroke::new(1_f32, color));
                    }
                }
            }
            let mut nearest: Option<(f32, usize, usize)> = None;
            for rim in &self.session.join_rims {
                if !rim.pickable && !rim.selected {
                    continue;
                }
                let color = if rim.selected {
                    Color32::from_rgb(255, 205, 85)
                } else {
                    Color32::from_rgb(70, 205, 200)
                };
                for i in 0..rim.points.len() {
                    if let Some([a, b]) =
                        scene.clip_segment([rim.points[i], rim.points[(i + 1) % rim.points.len()]])
                    {
                        painter.line_segment(
                            [a, b],
                            egui::Stroke::new(if rim.selected { 3_f32 } else { 1.5_f32 }, color),
                        );
                        if rim.pickable
                            && let Some(p) = response.hover_pos()
                        {
                            let d = b - a;
                            let t = ((p - a).dot(d) / d.length_sq().max(1e-6)).clamp(0., 1.);
                            let distance = p.distance(a + d * t);
                            if distance < 12. && nearest.is_none_or(|n| distance < n.0) {
                                nearest = Some((distance, rim.side, rim.index));
                            }
                        }
                    }
                }
                if let Some(&point) = rim.points.first()
                    && scene.visible_depth(point)
                {
                    painter.text(
                        scene.project(point),
                        egui::Align2::LEFT_BOTTOM,
                        rim.label.clone().unwrap_or_else(|| {
                            format!("{} · hole {}", rim.side + 1, rim.index + 1)
                        }),
                        egui::FontId::proportional(13.),
                        color,
                    );
                }
            }
            if options.enabled
                && response.clicked()
                && let Some((_, side, index)) = nearest
            {
                self.session.join_pick = Some((side, index));
            }
            if options.enabled && response.hovered() {
                camera.zoom_by(ui.input(|i| i.smooth_scroll_delta.y));
            }
            if options.enabled && !density_drawing && response.dragged() {
                let delta = ui.input(|i| i.pointer.delta());
                if options.zoom_hold.active(modifiers) {
                    camera.zoom_drag(delta);
                } else if options.pan_hold.active(modifiers)
                    || response.dragged_by(egui::PointerButton::Middle)
                {
                    camera.pan += delta;
                } else {
                    camera.orbit(delta);
                }
            }
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        if self.paths.active {
            // Tube uses the same model-surface guide as normal sculpting.
            // The early return below must not skip it.
            if self.paths.tube.is_some() && options.show_guides && document.active_visible() {
                let symmetry = document.symmetry();
                if let Some(renderer) = &self.renderer {
                    renderer.set_guides(symmetry, options.guide_opacity);
                } else {
                    guides::paint(
                        &scene,
                        &painter,
                        document.mesh(),
                        symmetry,
                        options.guide_opacity,
                    );
                }
            }
            self.paths.navigation_rect = Some(navigation_rect);
            self.paths
                .show(ui, &response, &painter, &scene, camera, document, options);
            if self.paths.tube.as_ref().is_some_and(|tube| {
                self.paths.spiral.is_none()
                    && tube.preview_changed(
                        self.paths.draft.as_ref(),
                        document,
                        self.paths.branch_origin.map(|(id, _)| id),
                        self.paths.drawing_new_tube_freehand(),
                    )
            }) {
                ui.ctx().request_repaint();
            }
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        self.session.guided.paint(document, &scene, &painter);
        if let Some((pivot, forward, up)) = self.capture_axes {
            objects::paint_capture_axes(&painter, &scene, pivot, forward, up);
        }
        if self.session.attach_stencil {
            self.session
                .stencil_overlay
                .paint(document.stencil(), &scene, &painter);
            if !options.enabled || ui.input(|i| i.key_pressed(egui::Key::Escape) || !i.focused) {
                self.session.attach_stencil = false;
                self.wait_for_release();
            } else if response.clicked_by(egui::PointerButton::Primary)
                && let Some(pos) = response.interact_pointer_pos()
            {
                match stencil::attach(document, &scene, pos) {
                    Ok(()) => {
                        self.session.attach_stencil = false;
                    }
                    Err(error) => self.status = Some(error),
                }
            }
            painter.text(
                rect.center_top() + Vec2::new(0., 24.),
                egui::Align2::CENTER_TOP,
                "Click the model to anchor the stencil · Esc cancels",
                egui::FontId::proportional(14.),
                controls::NEUTRAL,
            );
            return;
        }
        let displayed_stencil = self
            .session
            .stencil_overlay
            .controls
            .preview()
            .cloned()
            .or_else(|| document.stencil().cloned());
        self.session
            .stencil_overlay
            .paint(displayed_stencil.as_ref(), &scene, &painter);
        let stencil_controls = self.session.stencil_overlay.controls.show(
            ui,
            document,
            &scene,
            options.enabled
                && !self.session.sculpt.stroke
                && self.session.sculpt.pending_stroke.is_none()
                && !self.session.guided.dragging()
                && self.session.gesture.is_none(),
        );
        if stencil_controls {
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            draw_mesh_counts(document, &painter, rect);
            return;
        }
        let stencil = document
            .stencil()
            .filter(|s| s.enabled)
            .map(|s| stencil::project(s, &scene));
        self.paint_edges(document, &scene, &painter);
        self.references
            .show(ui, &response, &painter, document, options);
        if options.show_guides && document.active_visible() {
            if let Some(renderer) = &self.renderer {
                renderer.set_guides(document.symmetry(), options.guide_opacity);
            } else {
                guides::paint(
                    &scene,
                    &painter,
                    document.mesh(),
                    document.symmetry(),
                    options.guide_opacity,
                );
            }
        }
        let frame_hovered = response
            .hover_pos()
            .is_some_and(|p| navigation::contains(rect, p));
        navigation::paint(&painter, rect, frame_hovered);
        if frame_hovered {
            response.clone().on_hover_text(format!(
                "Navigation frame · drag to orbit · {:?} + drag to zoom · {:?} + drag to pan",
                options.zoom_hold, options.pan_hold,
            ));
        }
        // Reserve border presses before selection, transforms, and model picking.
        // Latch navigation even when press and release arrive in one frame.
        let frame_start = ui.input(|i| {
            i.events.iter().find_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => Some(*pos),
                _ => None,
            })
        });
        let frame_press = options.enabled
            && self.session.gesture.is_none()
            && frame_start.is_some_and(|p| {
                navigation::contains(rect, p)
                    && !gizmo_rect.contains(p)
                    && ui.ctx().layer_id_at(p) == Some(response.layer_id)
            });
        if frame_press {
            self.session.gesture = Some(Gesture::Orbit);
        }
        if cage_mode {
            match self.cage.show(
                ui,
                &response,
                &painter,
                &scene,
                document,
                options.cage_axis,
                options.respect_mask,
                options.enabled
                    && !self.blocked_until_release
                    && self.session.gesture.is_none()
                    && !options.zoom_hold.active(modifiers)
                    && !options.pan_hold.active(modifiers),
                gizmo_rect,
            ) {
                Ok(false) => {}
                result => {
                    if let Err(e) = result {
                        self.cage = Default::default();
                        self.status = Some(e);
                    }
                    draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
                    return;
                }
            }
        }
        if self.update_objects(
            ui,
            &response,
            &painter,
            &scene,
            document,
            options,
            gizmo_rect,
            frame_start,
        ) {
            self.session
                .primitive
                .paint(document, &scene, &painter, response.hover_pos());
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        if self.path_thickness.show(
            ui, &response, &painter, &scene, document, options, gizmo_rect,
        ) {
            if let Some(notice) = self.path_thickness.notice.take() {
                self.status = Some(notice);
            }
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        let attached = document
            .attached_array(document.active_model_index())
            .is_some_and(|s| s.visible)
            && !document.editing_array_source();
        let edit_instances = (document.instance_preview_active() && self.object_brush.is_none())
            || (attached && options.transform_mode == TransformMode::Sculpt);
        let mut array_controls = std::mem::take(&mut self.array_controls);
        let array_consumed = array_controls.show(
            ui,
            &response,
            &painter,
            &scene,
            document,
            options,
            self.array_layer,
            &mut self.array_command,
        );
        self.array_controls = array_controls;
        if array_consumed {
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        if self.copy_move.show(
            &scene,
            &painter,
            &response,
            document,
            options,
            frame_start,
            gizmo_rect,
        ) {
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        if self.modifier_click(ui, &response, &scene, document, options, gizmo_rect) {
            self.session.transform.paint(
                document,
                &scene,
                &painter,
                options.transform_mode,
                options.transform_operation,
            );
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        let resumed_drag = self.session.resumed_drag.take();
        // Away from an edit handle the preview owns the surface as well as empty space for navigation.
        if edit_instances
            && options.enabled
            && self.session.gesture.is_none()
            && frame_start.is_some_and(|p| {
                rect.contains(p)
                    && !gizmo_rect.contains(p)
                    && ui.ctx().layer_id_at(p) == Some(response.layer_id)
                    && scene.pick_model(p).is_none_or(|(owner, _, _)| {
                        document
                            .display_owner_model(owner)
                            .is_none_or(|i| i == document.active_model_index())
                    })
            })
        {
            self.session.gesture = Some(Gesture::Orbit);
        }
        let component_scene = options
            .modeling
            .map(|m| m.projection)
            .or(options.region_projection)
            .and_then(|fit| scene.component_scene(document, fit));
        let edit_scene = component_scene.as_ref().unwrap_or(&scene);
        let region_scene = if matches!(
            options.select,
            Some(SelectionTool::Region(RegionTool {
                operation: RegionOperation::Components { .. },
                ..
            }))
        ) {
            if options.wire
                && options.wire_mode == WireMode::Visible
                && edit_scene.picks_through_references()
            {
                modeling::manual_projection::reference_edges(
                    document.mesh(),
                    edit_scene,
                    &painter,
                    options.wire_triangles,
                );
            }
            edit_scene
        } else {
            &scene
        };
        if self.update_visibility(
            ui,
            &response,
            &painter,
            region_scene,
            document,
            gizmo_rect,
            options.enabled
                && !options.edge_select
                && (options.modeling.is_none()
                    || matches!(options.select, Some(SelectionTool::Region(_))))
                && !options.arrange_references
                && options.slice.is_none()
                && options.transform_mode == TransformMode::Sculpt,
            options.select,
            matches!(options.select, Some(SelectionTool::MaskLine { .. }))
                && !modifiers.alt
                && (options.zoom_hold.active(modifiers) || options.pan_hold.active(modifiers)),
        ) {
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        let (right, up, _) = camera.basis();
        let pointer = response
            .hover_pos()
            .or_else(|| response.interact_pointer_pos());
        if options.enabled
            && options.select.is_some()
            && response.hovered()
            && pointer.is_some_and(|pos| !gizmo_rect.contains(pos))
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if options.enabled
            && !options.arrange_references
            && options.select.is_none()
            && response.hovered()
            && let Some(pos) = pointer
            && !gizmo_rect.contains(pos)
            && !navigation::contains(rect, pos)
            && scene.pick_model(pos).is_some()
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            let target = ui
                .ctx()
                .layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::new("model_target_cursor"),
                ))
                .with_clip_rect(rect);
            // A dark outline keeps the small red target readable on light groups.
            for (color, width) in [
                (Color32::from_black_alpha(210), 3.),
                (Color32::from_rgb(235, 65, 65), 1.3_f32),
            ] {
                let stroke = egui::Stroke::new(width, color);
                target.circle_stroke(pos, 5., stroke);
                for axis in [Vec2::X, Vec2::Y] {
                    for sign in [-1., 1.] {
                        target.line_segment(
                            [pos + axis * (3. * sign), pos + axis * (8. * sign)],
                            stroke,
                        );
                    }
                }
            }
            target.circle_filled(pos, 1.2, Color32::from_rgb(235, 65, 65));
        }
        if frame_hovered && options.enabled {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let zoom_held = options.zoom_hold.active(modifiers);
        let pan_held = options.pan_hold.active(modifiers);
        if options.enabled
            && self.session.gesture != Some(Gesture::Transform)
            && self.session.sculpt.pending_stroke.is_none()
            && !self.session.guided.dragging()
            && !self.modeling.dragging()
            && self.session.slice.is_none()
            && self.session.slice_path.is_none()
            && response.hovered()
        {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            camera.zoom_by(scroll);
        }
        if options.enabled
            && self.session.gesture != Some(Gesture::Transform)
            && self.session.sculpt.pending_stroke.is_none()
            && !self.session.guided.dragging()
            && !self.modeling.dragging()
            && self.session.slice.is_none()
            && self.session.slice_path.is_none()
            && response.dragged_by(egui::PointerButton::Secondary)
        {
            let d = ui.input(|i| i.pointer.delta());
            if zoom_held {
                camera.zoom_drag(d);
            } else if pan_held {
                camera.pan += d;
            } else {
                camera.orbit(d);
            }
        }
        if options.enabled
            && self.session.gesture != Some(Gesture::Transform)
            && self.session.sculpt.pending_stroke.is_none()
            && !self.session.guided.dragging()
            && !self.modeling.dragging()
            && self.session.slice.is_none()
            && self.session.slice_path.is_none()
            && response.dragged_by(egui::PointerButton::Middle)
        {
            camera.pan += ui.input(|i| i.pointer.delta());
        }
        if options.arrange_references && self.session.gesture != Some(Gesture::Orbit) {
            draw_gizmo(camera, &painter, gizmo_rect, response.hover_pos());
            return;
        }
        let primary = resumed_drag.is_some()
            || (response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()));
        if self.update_modeling(
            ui, &response, &painter, edit_scene, document, options, gizmo_rect,
        ) {
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            return;
        }
        if options.edge_select
            && options.enabled
            && (primary
                || response.clicked_by(egui::PointerButton::Primary)
                || self.session.gesture == Some(Gesture::Edges))
            && (self.session.gesture == Some(Gesture::Edges)
                || (self.session.gesture.is_none()
                    && pointer.is_some_and(|p| {
                        !gizmo_rect.contains(p)
                            && !navigation::contains(rect, p)
                            // Empty-space presses use the normal navigation path.
                            // Include the edge hit tolerance just outside silhouettes.
                            && (scene.pick_model(p).is_some()
                                || Self::edge_at(p, document, &scene).is_some())
                    })))
        {
            if primary {
                self.session.gesture = Some(Gesture::Edges);
            }
            if ui.input(|i| i.pointer.any_released()) {
                if response.clicked_by(egui::PointerButton::Primary)
                    && let Some(point) = pointer
                {
                    self.pick_edge(point, ui.input(|i| i.modifiers), document, &scene);
                }
                self.session.gesture = None;
            }
            return;
        }
        if (!edit_instances || attached)
            && resumed_drag.is_none()
            && (primary || response.clicked_by(egui::PointerButton::Primary))
            && self.session.gesture.is_none()
            && options.enabled
            && !zoom_held
            && options.transform_mode == TransformMode::Sculpt
            && options.slice.is_none()
            && options.select.is_none()
            && let Some(point) =
                pointer.filter(|p| !gizmo_rect.contains(*p) && !navigation::contains(rect, *p))
            && let Some((owner, _, _)) = scene.brush_owner(point)
            && !options.temporary_mask
            && document.display_owner_model(owner) != Some(document.active_model_index())
        {
            if let Some(index) = document.display_owner_model(owner) {
                let _ = document.select_submodel(index);
                self.array_selected = document.attached_array(index).is_some();
                self.wait_for_release();
                return;
            }
            if document.select_instance_owner(owner) {
                let joined = document.selected_instance.is_some_and(|(id, _)| {
                    document
                        .instances()
                        .sets
                        .iter()
                        .any(|s| s.id == id && s.joined())
                });
                self.status = Some(if joined {
                    "Open Submodels → Instances → Edit selected assembly… to change this assembly."
                } else {
                    "Open Submodels → Instances → Edit selected copy… to move this copy. Choose Make independent to sculpt it."
                }.into());
                self.wait_for_release();
                return;
            }
            let _ = document.select_submodel(owner);
            self.wait_for_release();
            return;
        }
        let duplicate_press = self
            .session
            .transform
            .duplicate_press(
                ui,
                document,
                &scene,
                options.transform_mode,
                options.transform_operation,
            )
            .filter(|&pos| {
                rect.contains(pos) && !gizmo_rect.contains(pos) && !navigation::contains(rect, pos)
            });
        if primary
            && self.session.gesture.is_none()
            && options.enabled
            && let Some(pos) = duplicate_press.or(pointer)
            && (options.select.is_none()
                || matches!(options.select, Some(SelectionTool::VertexGroup(_)))
                || gizmo_rect.contains(pos)
                || (matches!(options.select, Some(SelectionTool::MaskLine { .. }))
                    && (zoom_held || pan_held)))
        {
            self.session.gesture = Some(if gizmo_rect.contains(pos) {
                Gesture::Gizmo
            } else if navigation::contains(rect, pos)
                || matches!(options.select, Some(SelectionTool::VertexGroup(_)))
                || (duplicate_press.is_none()
                    && (zoom_held
                        || (pan_held
                            && (scene.pick_model(pos).is_none()
                                || matches!(
                                    options.select,
                                    Some(SelectionTool::MaskLine { .. })
                                )))))
            {
                Gesture::Orbit
            } else if options.slice.is_some() && document.primitive().is_none() {
                Gesture::Slice
            } else if options.transform_mode != TransformMode::Sculpt
                && self.session.transform.can_drag(
                    document,
                    &scene,
                    options.transform_mode,
                    options.transform_operation,
                    pos,
                )
            {
                Gesture::Transform
            } else if options.transform_mode == TransformMode::Sculpt
                && self.session.primitive.can_drag(document, &scene, pos)
            {
                Gesture::Primitive
            } else if options.transform_mode == TransformMode::Sculpt
                && document.primitive().is_none()
                && scene.pick_brush(pos).is_some()
            {
                Gesture::Sculpt
            } else {
                Gesture::Orbit
            });
            if self.session.gesture == Some(Gesture::Transform) && duplicate_press.is_some() {
                self.session.transform.latch_duplicate_drag();
            }
            self.session.gizmo_dragged = zoom_held || pan_held;
            if self.session.gesture == Some(Gesture::Gizmo) {
                self.session.gizmo_start = Some(pos);
                self.session.gizmo_snap = gizmo::snap_target(camera, gizmo_rect.center(), pos);
            }
        }
        if primary
            && matches!(self.session.gesture, Some(Gesture::Orbit | Gesture::Gizmo))
            && options.enabled
        {
            let mut delta = resumed_drag.zip(pointer).map_or_else(
                || ui.input(|i| i.pointer.delta()),
                |(start, end)| end - start,
            );
            // The press frame's pointer movement is not part of the drag.
            if resumed_drag.is_some()
                || !ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
            {
                if self.session.gesture == Some(Gesture::Gizmo) && !self.session.gizmo_dragged {
                    let travel = self
                        .session
                        .gizmo_start
                        .zip(pointer)
                        .map_or(Vec2::ZERO, |(start, pos)| pos - start);
                    if zoom_held || pan_held || travel.length() > gizmo::DRAG_THRESHOLD {
                        self.session.gizmo_dragged = true;
                        // Apply accumulated movement once the tap becomes a deliberate drag.
                        if !zoom_held && !pan_held {
                            delta = travel;
                        }
                    } else {
                        delta = Vec2::ZERO;
                    }
                }
                if zoom_held {
                    camera.zoom_drag(delta);
                } else if pan_held {
                    camera.pan += delta;
                } else {
                    camera.orbit(delta);
                }
                self.session.gizmo_dragged |= delta.length_sq() > 0. || zoom_held || pan_held;
            }
        }
        let previous_gesture = self.session.gesture;
        if !ui.input(|i| i.pointer.primary_down()) {
            // A fast tap can contain both press and release in the same frame.
            if self.session.gesture.is_none()
                && options.enabled
                && !zoom_held
                && !pan_held
                && response.clicked_by(egui::PointerButton::Primary)
                && let Some(start) = ui.input(|i| {
                    i.events.iter().rev().find_map(|event| match event {
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            ..
                        } => Some(*pos),
                        _ => None,
                    })
                })
                && gizmo_rect.contains(start)
            {
                self.session.gesture = Some(Gesture::Gizmo);
                self.session.gizmo_start = Some(start);
                self.session.gizmo_snap = gizmo::snap_target(camera, gizmo_rect.center(), start);
                self.session.gizmo_dragged = false;
            }
            if self.session.gesture == Some(Gesture::Gizmo)
                && options.enabled
                && !self.session.gizmo_dragged
                && self
                    .session
                    .gizmo_start
                    .zip(ui.input(|i| i.pointer.interact_pos()))
                    .is_some_and(|(start, end)| start.distance(end) <= gizmo::DRAG_THRESHOLD)
                && let Some((yaw, pitch)) = self.session.gizmo_snap
            {
                camera.yaw = yaw;
                camera.pitch = pitch;
                camera.roll = 0.;
            }
            self.session.gesture = None;
            self.session.gizmo_start = None;
            self.session.gizmo_snap = None;
        }
        if edit_instances || previous_gesture == Some(Gesture::Orbit) {
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            return;
        }
        if let Some(slice_options) = options.slice {
            self.update_slice(
                ui,
                &scene,
                &painter,
                document,
                pointer,
                options.enabled,
                slice_options,
                options.slice_path_mode,
                response.clicked_by(egui::PointerButton::Primary),
            );
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            return;
        }
        if options.transform_mode != TransformMode::Sculpt {
            if self.session.transform.edit_gizmo
                && self.session.gesture == Some(Gesture::Transform)
                && ui.input(|i| i.key_pressed(egui::Key::Escape))
            {
                self.session.transform.cancel_gizmo_drag();
                self.finish_transform_drag(document);
                self.wait_for_release();
                return;
            }
            let dragging =
                primary && self.session.gesture == Some(Gesture::Transform) && options.enabled;
            // A complete tap may arrive in one frame. Placement and release
            // coordinates follow the same update path as ordinary drags.
            let fast_press = (options.enabled
                && response.clicked_by(egui::PointerButton::Primary)
                && previous_gesture.is_none()
                && (duplicate_press.is_some() || (!zoom_held && !pan_held)))
                .then(|| {
                    ui.input(|i| {
                        i.events.iter().find_map(|event| match event {
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed: true,
                                ..
                            } => Some(*pos),
                            _ => None,
                        })
                    })
                })
                .flatten()
                .filter(|p| {
                    !gizmo_rect.contains(*p)
                        && self.session.transform.can_drag(
                            document,
                            &scene,
                            options.transform_mode,
                            options.transform_operation,
                            *p,
                        )
                });
            let result = (|| {
                if fast_press.is_some() && duplicate_press.is_some() {
                    self.session.transform.latch_duplicate_drag();
                }
                if let Some(start) = fast_press.or(duplicate_press.filter(|_| dragging)) {
                    self.session.transform.update(
                        document,
                        &scene,
                        options.transform_mode,
                        options.transform_operation,
                        Some(start),
                        true,
                        options.respect_mask,
                    )?;
                }
                let releasing = options.enabled
                    && previous_gesture == Some(Gesture::Transform)
                    && ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary));
                if dragging || releasing || fast_press.is_some() {
                    self.session.transform.update(
                        document,
                        &scene,
                        options.transform_mode,
                        options.transform_operation,
                        pointer,
                        true,
                        options.respect_mask,
                    )?;
                }
                Ok::<_, String>(())
            })();
            if let Err(error) = result {
                self.finish_transform_drag(document);
                self.status = Some(error);
            } else if !dragging {
                self.session.transform.end_duplicate_drag(document, true);
                self.session.transform.finish_drag();
                document.end_stroke();
            }
            self.session.transform.paint(
                document,
                &scene,
                &painter,
                options.transform_mode,
                options.transform_operation,
            );
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            return;
        }
        if document.primitive().is_some() {
            let dragging =
                primary && self.session.gesture == Some(Gesture::Primitive) && options.enabled;
            // A short tap can press and release within the same frame.
            if options.enabled
                && options.transform_mode == TransformMode::Sculpt
                && options.select.is_none()
                && !zoom_held
                && !pan_held
                && matches!(previous_gesture, None | Some(Gesture::Primitive))
                && response.clicked_by(egui::PointerButton::Primary)
                && let Some(pos) = response.interact_pointer_pos()
                && !gizmo_rect.contains(pos)
                && !navigation::contains(rect, pos)
                && let Err(reason) = self.session.primitive.click_cap(document, &scene, pos)
            {
                self.status = Some(reason);
            }
            self.session
                .primitive
                .update(document, &scene, pointer, dragging);
            if let Some(message) = self.session.primitive.error.take() {
                self.status = Some(message);
            }
            self.session
                .primitive
                .paint(document, &scene, &painter, pointer);
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            return;
        }
        if brush.kind == Kind::RestoreShape
            && let Err(reason) = document.restore_shape_readiness()
        {
            if primary {
                self.status = Some(reason.into());
            }
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            return;
        }
        if document.native_layers().is_some() && !Document::native_layer_brush_supported(&brush) {
            if primary {
                self.status = Some(
                    "Choose a fixed-topology freehand brush for this layered submodel.".into(),
                );
            }
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            return;
        }
        if stencil.is_some() && matches!(brush.kind, Kind::Grab | Kind::Snake | Kind::Detail) {
            if self.session.guided.dragging() {
                self.session.guided.cancel();
                self.status = Some(
                    "Guided stroke cancelled; disable the stencil before using this brush".into(),
                );
            }
            painter.text(
                rect.center_bottom() - Vec2::new(0., 24.),
                egui::Align2::CENTER_BOTTOM,
                "Disable the stencil to use Grab, Snake or Detail",
                egui::FontId::proportional(14.),
                controls::NEUTRAL,
            );
            document.end_stroke();
            return;
        }
        if (matches!(brush.kind, Kind::Relax | Kind::Paint)
            || document.relax_stroke_active()
            || document.paint_stroke_active())
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.cancel(document);
            self.wait_for_release();
            return;
        }
        let drawing = primary && self.session.gesture == Some(Gesture::Sculpt) && options.enabled;
        let guide_start = (options.enabled
            && !self.session.sculpt.stroke
            && !zoom_held
            && !pan_held
            && options.select.is_none()
            && !matches!(previous_gesture, Some(Gesture::Orbit | Gesture::Gizmo)))
        .then_some(frame_start)
        .flatten()
        .filter(|p| {
            !gizmo_rect.contains(*p)
                && !navigation::contains(rect, *p)
                && ui.ctx().layer_id_at(*p) == Some(response.layer_id)
        });
        if let Some(result) = self.session.guided.update(
            document,
            &scene,
            &brush,
            pointer,
            guide_start,
            primary,
            ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)),
            options.pressure,
            options.reverse.active(modifiers),
            stencil.clone(),
        ) {
            if let Err(error) = result {
                self.status = Some(error);
            }
            ui.ctx().request_repaint();
            draw_gizmo(camera, &painter, gizmo_rect, pointer);
            draw_mesh_counts(document, &painter, rect);
            return;
        }
        let patterned_click = options.enabled
            && options.select.is_none()
            && !zoom_held
            && !matches!(previous_gesture, Some(Gesture::Orbit | Gesture::Gizmo))
            && response.clicked_by(egui::PointerButton::Primary)
            && brush.effective_stroke_mode() != StrokeMode::Freehand
            && pointer.is_some_and(|pos| {
                !gizmo_rect.contains(pos)
                    && !navigation::contains(rect, pos)
                    && scene.pick_brush(pos).is_some()
            });
        if (drawing || patterned_click) && !self.session.sculpt.stroke {
            if brush.kind == Kind::Decimate && document.mesh_settings().adaptive.enabled {
                self.session.sculpt.decimate_removed.get_or_insert((0, 0));
            }
            let brush = brush.clone();
            if brush.effective_stroke_mode() == StrokeMode::Freehand {
                document.begin_freehand_stroke(brush.kind);
                self.session.sculpt.stabilizer = pointer
                    .filter(|_| brush.stabilize && brush.supports_stabilization())
                    .map(|start| stabilizer::Stabilizer::new(start, brush.stabilizer_distance));
            } else if let Some(start) = pointer
                && let Some(anchor) = scene.pick_brush(start)
            {
                self.session.sculpt.pending_stroke = Some(stroke::PendingStroke {
                    preview: Default::default(),
                    start,
                    end: start,
                    brush,
                    stencil: stencil.clone(),
                    pressure: options.pressure,
                    invert: options.reverse.active(modifiers),
                    anchor,
                });
            }
            self.session.sculpt.stroke = true;
            self.session.sculpt.stroke_brush = Some(brush_id);
            self.session.sculpt.last = None;
            self.session.sculpt.snake = None;
        }
        if self.session.sculpt.pending_stroke.is_some() {
            if !options.enabled || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.cancel(document);
                self.wait_for_release();
                draw_gizmo(camera, &painter, gizmo_rect, pointer);
                return;
            }
            if drawing {
                let pending = self.session.sculpt.pending_stroke.as_mut().unwrap();
                if let Some(end) = pointer {
                    pending.end = end;
                }
                pending.pressure = options.pressure;
                pending.invert = options.reverse.active(modifiers);
                pending.paint(&painter, &scene, self.renderer.as_ref());
                draw_gizmo(camera, &painter, gizmo_rect, pointer);
                return;
            }
            if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
                let mut pending = self.session.sculpt.pending_stroke.take().unwrap();
                if let Some(end) = ui.input(|i| i.pointer.interact_pos()) {
                    pending.end = end;
                }
                let before = (
                    document.mesh().vertices.len(),
                    document.mesh().triangles.len(),
                );
                let decimating = pending.brush.kind == Kind::Decimate;
                pending.commit(document, &scene);
                if decimating {
                    self.record_cleanup(document, before);
                }
            } else {
                self.session.sculpt.pending_stroke = None;
            }
        }
        if !drawing {
            if self.session.sculpt.stroke
                && brush.continuous_paint()
                && ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
                && let Some(pos) = self.session.sculpt.last
            {
                let now = ui.input(|i| i.time);
                let samples = self.session.sculpt.sampler.sample(
                    pos,
                    options.pressure,
                    now,
                    brush.radius * brush.spacing,
                    true,
                    true,
                );
                for sample in samples {
                    if let Some((center, normal)) = scene.pick_brush(sample.point) {
                        let mut timed = brush.clone();
                        timed.paint_effect.seconds = sample.seconds;
                        let radius = brush.radius
                            * if brush.pressure_radius {
                                sample.pressure.powf(brush.pressure_curve).max(0.05)
                            } else {
                                1.
                            };
                        document.apply_dab_stenciled(
                            &timed,
                            Dab {
                                center,
                                normal,
                                right,
                                up,
                                radius: radius / scene.scale_at(center),
                                pressure: sample.pressure,
                                delta: Vec3::default(),
                                invert: options.reverse.active(modifiers),
                            },
                            stencil.as_ref(),
                        );
                    }
                }
            }
            self.session.sculpt.sampler = Default::default();
            if let Some((vertices, faces)) = self.session.sculpt.decimate_removed.take() {
                self.status = Some(if vertices > 0 {
                    format!("Decimate: removed {vertices} vertices and {faces} faces")
                } else {
                    "Decimate: no removable edges at this size. Increase Edge size for more reduction; protected features stay intact.".into()
                });
            }
            document.end_stroke();
            self.session.sculpt.stroke = false;
            self.session.sculpt.stroke_brush = None;
            self.session.sculpt.last = None;
            self.session.sculpt.snake = None;
            // Never pull the trailing brush to the pointer on release.
            self.session.sculpt.stabilizer = None;
        }
        if pointer.is_some_and(|p| navigation::contains(rect, p)) {
            self.session.sculpt.sampler = Default::default();
            self.session.sculpt.last = None;
            self.session.sculpt.stabilizer = None;
        }
        if let Some(pos) = pointer.filter(|p| {
            self.size_preview.is_none()
                && options.select.is_none()
                && (!navigation::contains(rect, *p) || self.session.sculpt.pending_stroke.is_some())
                && !gizmo_rect.contains(*p)
                && self.session.gesture != Some(Gesture::Orbit)
                && self.session.gesture != Some(Gesture::Gizmo)
        }) {
            self.last_brush_position = Some(pos);
            let b = brush;
            if drawing
                && self.session.sculpt.last.is_none()
                && self.session.sculpt.stabilizer.is_none()
                && b.stabilize
                && b.supports_stabilization()
            {
                self.session.sculpt.stabilizer =
                    Some(stabilizer::Stabilizer::new(pos, b.stabilizer_distance));
            }
            let radius = b.radius
                * if b.pressure_radius {
                    options.pressure.powf(b.pressure_curve).max(0.05)
                } else {
                    1.
                };
            let color = if b.subtract ^ options.reverse.active(modifiers) {
                controls::REVERSED
            } else {
                Color32::from_rgb(125, 210, 245)
            };
            let pos = if let Some(stabilizer) = self.session.sculpt.stabilizer.as_mut() {
                let trailing = stabilizer.follow(pos);
                stabilizer.paint(&painter, pos, color);
                trailing
            } else {
                pos
            };
            self.paint_brush_outline(&scene, &painter, pos, radius, &b, color);
            if drawing {
                let previous = self.session.sculpt.last.unwrap_or(pos);
                let now = ui.input(|i| i.time);
                let continuous = b.continuous_paint();
                if continuous {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(50));
                }
                let distance = pos.distance(previous);
                let spacing = (if b.kind == Kind::Paint {
                    b.radius
                } else {
                    radius
                } * if b.kind == Kind::Snake {
                    // Drag displacement must remain small compared with the
                    // support, even when a preset requests widely spaced dabs.
                    b.spacing.min(0.1)
                } else {
                    b.spacing
                })
                .max(1.);
                let samples = if b.kind == Kind::Detail {
                    self.session
                        .sculpt
                        .sampler
                        .detail(pos, options.pressure, spacing)
                } else if b.kind == Kind::Paint {
                    self.session.sculpt.sampler.sample(
                        pos,
                        options.pressure,
                        now,
                        spacing,
                        continuous,
                        false,
                    )
                } else if self.session.sculpt.last.is_none()
                    || distance >= spacing
                    || matches!(b.kind, Kind::Grab | Kind::Snake)
                {
                    let steps = if b.kind == Kind::Grab {
                        1
                    } else {
                        (distance / spacing).ceil().clamp(1., 128.) as usize
                    };
                    (1..=steps)
                        .map(|step| interaction::StrokeSample {
                            point: previous + (pos - previous) * (step as f32 / steps as f32),
                            pressure: options.pressure,
                            seconds: 0.,
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                if !samples.is_empty() || matches!(b.kind, Kind::Paint | Kind::Detail) {
                    let steps = samples.len().max(1);
                    for sample in samples {
                        let point = sample.point;
                        let mut brush = b.clone();
                        brush.paint_effect.seconds = sample.seconds;
                        let hit = if brush.kind == Kind::Snake {
                            if self.session.sculpt.snake.is_none()
                                && let Some((center, normal)) = scene.pick_brush(point)
                            {
                                let seed = document
                                    .mesh()
                                    .vertices
                                    .iter()
                                    .enumerate()
                                    .filter(|(i, _)| document.mesh().mask[*i] < 0.999)
                                    .min_by(|(_, a), (_, b)| {
                                        (**a - center).len().total_cmp(&(**b - center).len())
                                    });
                                if let Some((index, &tip)) = seed.filter(|(_, v)| {
                                    (**v - center).len() < radius / scene.scale_at(center)
                                }) {
                                    self.session.sculpt.snake = Some(interaction::SnakeStroke {
                                        center: tip,
                                        normal,
                                        mobility: 1. - document.mesh().mask[index],
                                    });
                                }
                            }
                            self.session
                                .sculpt
                                .snake
                                .as_ref()
                                .map(|snake| (snake.center, snake.normal))
                        } else {
                            scene.pick_brush(point)
                        };
                        if let Some((p, n)) = hit {
                            let scale = scene.scale_at(p);
                            let d = (right * ((pos.x - previous.x) / scale)
                                + up * ((previous.y - pos.y) / scale))
                                * (1. / steps as f32);
                            let dab = Dab {
                                center: p,
                                normal: n,
                                right,
                                up,
                                radius: brush.radius
                                    * if brush.pressure_radius {
                                        sample.pressure.powf(brush.pressure_curve).max(0.05)
                                    } else {
                                        1.
                                    }
                                    / scale,
                                pressure: sample.pressure,
                                delta: d,
                                invert: options.reverse.active(modifiers),
                            };
                            let before = (
                                document.mesh().vertices.len(),
                                document.mesh().triangles.len(),
                            );
                            #[cfg(test)]
                            let before_revision = document.display_revision();
                            let deformed =
                                document.apply_dab_stenciled(&brush, dab, stencil.as_ref());
                            #[cfg(test)]
                            frame_trace::record(frame_trace::Stage::Dab {
                                point: [point.x, point.y],
                                before: before_revision,
                                after: document.display_revision(),
                            });
                            if let Some(status) = document.relax_status.take() {
                                self.status = Some(status);
                            }
                            if brush.kind == Kind::Decimate {
                                self.record_cleanup(document, before);
                            }
                            if brush.kind == Kind::Snake
                                && deformed
                                && let Some(snake) = &mut self.session.sculpt.snake
                            {
                                // Keep a continuous handle; snapping to a globally nearest
                                // vertex jumps between the shaft and tip as topology changes.
                                snake.center =
                                    snake.center + brush.snake_motion(dab) * snake.mobility;
                            }
                        }
                    }
                    self.session.sculpt.last = Some(pos);
                }
            }
        }
        draw_gizmo(camera, &painter, gizmo_rect, pointer);
        draw_mesh_counts(document, &painter, rect);
    }
}

fn draw_mesh_counts(document: &Document, painter: &egui::Painter, rect: egui::Rect) {
    painter.text(
        navigation::inner(rect).left_top() + Vec2::splat(8.),
        egui::Align2::LEFT_TOP,
        format!(
            "{} vertices • {} faces • {} hidden triangles",
            document.mesh().vertices.len(),
            document.mesh().triangles.len() - document.mesh().quads.len(),
            document.hidden_face_count()
        ),
        egui::FontId::monospace(12.),
        Color32::GRAY,
    );
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum WireMode {
    #[default]
    Visible,
    Front,
    Transparent,
}

impl Viewport {
    pub(crate) fn set_texture_exposure(&self, stops: f32) {
        if let Some(renderer) = &self.renderer {
            renderer.set_texture_exposure(stops);
        }
    }
    pub(crate) fn set_inspection_mode(&self, mode: InspectionMode) {
        if let Some(renderer) = &self.renderer {
            renderer.set_inspection_mode(mode);
        }
    }
    pub(crate) fn set_uv_checker(&self, enabled: bool) {
        if let Some(renderer) = &self.renderer {
            renderer.set_uv_checker(enabled);
        }
    }
}
