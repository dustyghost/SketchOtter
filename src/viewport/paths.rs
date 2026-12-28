//! Session-only path drafts. Navigation never edits the draft or document.
use super::{ViewportOptions, controls, navigation, scene::Scene};
pub(crate) use crate::sculpt::paths::RingOrientation as RingAxis;
use crate::{
    camera::Camera,
    document::Document,
    sculpt::{
        Vec3,
        paths::{PathMode, PathPoint, SurfacePath},
    },
};
use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};
use std::collections::BTreeSet;
mod branches;
mod hud;
mod spiral;
pub(crate) mod topology;
pub(crate) use spiral::SpiralDraft;
mod tube;
pub(crate) use tube::TubeDraft;
pub(crate) mod transform;

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum PathTool {
    #[default]
    Add,
    Move,
    Insert,
    Ring,
    Whole,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PathBrush {
    Surface,
    Free,
    Ring,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PathNavigation {
    Orbit,
    Pan,
    Zoom,
}
#[derive(Clone, Copy, PartialEq)]
struct RingPlane {
    hit: PathPoint,
    normal: Vec3,
    orientation: RingAxis,
}

#[derive(Clone, Copy)]
enum RingDragKind {
    Place,
    Tilt { start: Pos2, right: Vec3, up: Vec3 },
}

struct RingDrag {
    before: SurfacePath,
    plane: Option<RingPlane>,
    kind: RingDragKind,
}

struct GuideCache {
    draft: SurfacePath,
    revision: u64,
    points: Vec<PathPoint>,
    warning: Option<String>,
}

struct CellPreview {
    revision: u64,
    target: u64,
    draft: Option<SurfacePath>,
    tolerance: f32,
    result: Result<crate::sculpt::Mesh, String>,
}
struct GhostPaths {
    revision: u64,
    target: u64,
    routes: Vec<(u64, PathMode, bool, Vec<PathPoint>)>,
}

#[derive(Clone, Copy)]
struct CornerHandle {
    index: usize,
    position: Pos2,
    axis: Vec2,
    pixels_per_amount: f32,
    diamond: bool,
}
struct PointDrag {
    index: usize,
    before: SurfacePath,
    start: Pos2,
    axis: Option<Vec3>,
}
struct CornerDrag {
    handle: CornerHandle,
    before: SurfacePath,
    start: Pos2,
    amount: f32,
}

struct Smoothing {
    amount: f32,
    preview: Result<SurfacePath, String>,
}

#[derive(Default)]
pub(crate) struct PathEditor {
    pub topology: Option<topology::Draft>,
    show_cells: bool,
    join_distance: f32,
    cells: Option<CellPreview>,
    pub navigation_rect: Option<egui::Rect>,
    pub active: bool,
    pub panel: bool,
    pub exit_brush: bool,
    pub use_as_guide: bool,
    smoothing: Option<Smoothing>,
    circle: bool,
    circle_start: Option<Pos2>,
    pub tube_edit_error: Option<String>,
    insert_on_path: bool,
    extend_on_path: bool,
    pub(crate) placing_more: bool,
    suspended: Option<SurfacePath>,
    ring_move: bool,
    camera_drag: Option<PathNavigation>,
    pub frozen: bool,
    pub draft: Option<SurfacePath>,
    pub selected: Option<usize>,
    pub tool: PathTool,
    pub ring_axis: RingAxis,
    pub brush: Option<PathBrush>,
    pub tube: Option<TubeDraft>,
    pub spiral: Option<SpiralDraft>,
    pub(crate) branch_pick: bool,
    pub(crate) branch_origin: Option<(u64, crate::sculpt::paths::PathBranchAnchor)>,
    pub commit_gesture: bool,
    pub confirm_delete: Option<u64>,
    pub notice: Option<String>,
    pub hidden_ghosts: BTreeSet<u64>,
    ghosts: Option<GhostPaths>,
    pub transform: transform::State,
    drag: Option<PointDrag>,
    draw_before: Option<SurfacePath>,
    corner_drag: Option<CornerDrag>,
    ring_drag: Option<RingDrag>,
    ring_plane: Option<RingPlane>,
    ring_last: Option<Pos2>,
    drawing: bool,
    navigation_last: Option<Pos2>,
    last_draw: Option<Pos2>,
    guide: Option<GuideCache>,
}
impl PathEditor {
    pub(crate) fn select(&mut self, path: SurfacePath) {
        self.reset_selection();
        self.ring_plane = path.ring_orientation.and_then(|orientation| {
            if !path.closed || path.mode != PathMode::Surface {
                return None;
            }
            let hit = *path.points.get(path.seam)?;
            let normal = path
                .points
                .iter()
                .zip(path.points.iter().cycle().skip(1))
                .fold(Vec3::default(), |normal, (a, b)| {
                    normal + (a.position - hit.position).cross(b.position - hit.position)
                })
                .norm();
            (normal.len() > 0.5).then_some(RingPlane {
                hit,
                normal,
                orientation,
            })
        });
        self.draft = Some(path);
    }

    pub(crate) fn clear_selection(&mut self) {
        self.reset_selection();
        self.draft = None;
        self.ring_plane = None;
    }

    pub(crate) fn start_circle(&mut self) {
        self.clear_selection();
        self.brush = Some(PathBrush::Surface);
        self.tool = PathTool::Move;
        self.circle = true;
    }

    pub(crate) fn clear_section(&mut self) {
        self.ring_plane = None;
        self.ring_move = false;
        if self.tool == PathTool::Ring {
            self.tool = PathTool::Move;
        }
    }

    fn reset_selection(&mut self) {
        self.smoothing = None;
        self.circle = false;
        self.circle_start = None;
        self.tube_edit_error = None;
        self.placing_more = false;
        self.branch_pick = false;
        self.branch_origin = None;
        self.transform.reset();
        self.selected = None;
        self.confirm_delete = None;
        self.ring_move = false;
        self.insert_on_path = false;
        self.extend_on_path = false;
        self.drag = None;
        self.draw_before = None;
        self.corner_drag = None;
        self.ring_drag = None;
        self.ring_last = None;
        self.drawing = false;
        self.camera_drag = None;
        self.navigation_last = None;
    }
    pub(crate) fn accept_saved(&mut self, path: SurfacePath) {
        let selected = self.selected;
        let placing = self.placing_more && !path.closed;
        self.select(path);
        self.placing_more = placing;
        self.selected = selected;
    }

    pub(crate) fn gesture_active(&self) -> bool {
        self.topology.as_ref().is_some_and(|t| t.dragging())
            || self.circle_start.is_some()
            || self.transform.dragging()
            || self.drawing
            || self.drag.is_some()
            || self.corner_drag.is_some()
            || self.ring_drag.is_some()
    }

    pub(crate) fn new_draft(document: &Document, mode: PathMode) -> SurfacePath {
        SurfacePath {
            id: 0,
            target: document.active_model_id(),
            name: format!("Path {}", document.paths().len() + 1),
            mode,
            points: Vec::new(),
            smoothing: 0.,
            closed: false,
            seam: 0,
            surface_signature: 0,
            offset: 0.,
            ring_orientation: None,
            attached_route: None,
            corner_rounding: Vec::new(),
        }
    }

    pub(crate) fn select_for_edit(
        &mut self,
        path: SurfacePath,
        document: &Document,
    ) -> Result<(), String> {
        if self.dirty(document) {
            if self.brush.is_some() && self.draft.as_ref().is_some_and(|p| p.id == 0) {
                self.suspended = self.draft.take();
            } else {
                return Err("Apply or discard the current path edits first".into());
            }
        }
        self.select(path);
        self.tool = if self.ring_plane.is_some() {
            PathTool::Ring
        } else {
            PathTool::Move
        };
        Ok(())
    }

    fn resume_draft(&mut self) {
        if let Some(draft) = self.suspended.take() {
            self.brush = Some(if draft.mode == PathMode::Free {
                PathBrush::Free
            } else {
                PathBrush::Surface
            });
            self.select(draft);
            self.tool = PathTool::Add;
        }
    }

    pub(crate) fn remove_selected_curve_point(&mut self) {
        let Some(path) = &mut self.draft else { return };
        let minimum = if path.closed { 3 } else { 2 };
        let Some(index) = self.selected else {
            self.notice = Some("Select a curve point to remove".into());
            return;
        };
        if path.points.len() <= minimum {
            self.notice = Some(format!("Keep at least {minimum} points on the tube"));
            return;
        }
        match path.remove_point(index) {
            Ok(()) => {
                self.selected = None;
                self.insert_on_path = false;
                self.extend_on_path = false;
                self.commit_gesture |= path.id != 0;
            }
            Err(error) => self.notice = Some(error),
        }
    }

    pub(crate) fn point_tool_selected(&self, tool: PathTool) -> bool {
        if self.tube.is_some() && self.brush.is_some() {
            return match tool {
                PathTool::Add => self.extend_on_path || (self.tool == tool && !self.insert_on_path),
                PathTool::Insert => self.insert_on_path,
                PathTool::Move => self.tool == tool && !self.extend_on_path && !self.insert_on_path,
                _ => self.tool == tool,
            };
        }
        self.brush.is_none() && self.tool == tool
    }

    pub(crate) fn choose_point_tool(&mut self, tool: PathTool) {
        self.placing_more = false;
        self.insert_on_path = false;
        self.extend_on_path = false;
        if self.tube.is_some() && self.brush.is_some() {
            match tool {
                PathTool::Insert => {
                    self.tool = PathTool::Move;
                    self.insert_on_path = true;
                }
                PathTool::Add if self.draft.as_ref().is_some_and(|path| path.id != 0) => {
                    self.tool = PathTool::Move;
                    self.extend_on_path = self.draft.as_ref().is_some_and(|path| !path.closed);
                }
                _ => self.tool = tool,
            }
        } else {
            self.brush = None;
            self.tool = tool;
        }
    }

    pub(crate) fn has_suspended_draft(&self) -> bool {
        self.suspended.is_some()
    }

    pub(crate) fn has_unfinished(&self, document: &Document) -> bool {
        self.suspended.is_some()
            || self.dirty(document)
            || self.topology.as_ref().is_some_and(|t| t.changed())
    }

    pub(crate) fn tube_history_busy(&self) -> bool {
        self.tube.is_some() && (self.gesture_active() || self.transform.dragging())
    }

    pub(super) fn drawing_new_tube_freehand(&self) -> bool {
        self.drawing
            && self
                .draw_before
                .as_ref()
                .is_some_and(|path| path.points.len() <= 1)
            && self.tube_draws_on_lift()
    }

    pub(crate) fn tube_draft_undo_ready(&self, document: &Document) -> bool {
        self.tube.is_some() && !self.tube_history_busy() && self.has_unfinished(document)
    }

    pub(crate) fn discard_suspended_draft(&mut self) {
        self.suspended = None;
    }

    fn editable_draft(&self) -> bool {
        self.brush.is_some()
            && self.draft.as_ref().is_some_and(|path| {
                path.id == 0 && !path.points.is_empty() && path.ring_orientation.is_none()
            })
    }

    fn brush_press(
        &mut self,
        document: &Document,
        scene: &Scene,
        pos: Pos2,
        brush: PathBrush,
    ) -> bool {
        if self.dirty(document) && self.draft.as_ref().is_some_and(|p| p.id != 0) {
            self.notice = Some(
                "Save or discard the current path settings before drawing another path".into(),
            );
            return true;
        }
        let active = self.draft.as_ref().map(|path| path.id);
        let partners = active
            .map(|id| document.tube_partners(id))
            .unwrap_or_default();
        let mut hit = None;
        for path in self.draft.iter().chain(document.paths().iter().filter(|p| {
            p.target == document.active_model_id()
                && Some(p.id) != active
                && !self.hidden_ghosts.contains(&p.id)
        })) {
            for (index, point) in path.points.iter().enumerate().filter(|(i, _)| {
                *i == path.seam
                    || (self.tool == PathTool::Move
                        && partners.iter().any(|(id, _)| *id == path.id))
                    || (!path.closed && *i + 1 == path.points.len())
                    || (active == Some(path.id)
                        && (self.tool == PathTool::Move || self.selected == Some(*i)))
            }) {
                let position = path.display_position(*point);
                if !scene.visible_depth(position)
                    || (path.mode == PathMode::Surface && !faces_camera(scene, point))
                {
                    continue;
                }
                let distance = scene.project(position).distance(pos);
                if distance <= controls::HIT_RADIUS
                    && (path.mode == PathMode::Free || scene.point_unoccluded(point.position))
                    && hit.is_none_or(|(_, _, previous)| distance < previous)
                {
                    hit = Some((path, index, distance));
                }
            }
        }
        if let Some((path, index, _)) = hit {
            if Some(path.id) != active
                && let Err(error) = self.select_for_edit(path.clone(), document)
            {
                self.notice = Some(error);
                return true;
            }
            self.selected = Some(index);
            if let Some(plane) = self.ring_plane {
                self.tool = PathTool::Ring;
                self.ring_drag = self.draft.clone().map(|before| RingDrag {
                    before,
                    plane: Some(plane),
                    kind: RingDragKind::Place,
                });
                self.ring_last = Some(pos);
            } else {
                self.tool = PathTool::Move;
                self.start_point_drag(index, pos, None);
            }
            return true;
        }

        if self.tube.is_some()
            && let Some((owner, _, _)) = scene.pick_model(pos)
            && let Some(path) = document.tube_path_for_display_owner(owner)
            && path.target == document.active_model_id()
        {
            // A click on the rendered tube is a selection, not the start
            // of a new guide. Give explicit curve-point hits priority above.
            if active != Some(path.id)
                && let Err(error) = self.select_for_edit(path.clone(), document)
            {
                self.notice = Some(error);
            }
            return true;
        }

        if let Some(path) = self.ghost_at(document, scene, pos) {
            if let Err(error) = self.select_for_edit(path.clone(), document) {
                self.notice = Some(error);
            }
            return true;
        }
        let brush = self.suspended.as_ref().map_or(brush, |draft| {
            if draft.mode == PathMode::Free {
                PathBrush::Free
            } else {
                PathBrush::Surface
            }
        });
        let mode = if brush == PathBrush::Free {
            PathMode::Free
        } else {
            PathMode::Surface
        };
        if mode == PathMode::Surface && scene.pick(pos).is_none() {
            self.camera_drag = Some(PathNavigation::Orbit);
            return true;
        }
        if self.tube.is_some() && self.tool == PathTool::Move && self.editable_draft() {
            return true;
        }
        self.resume_draft();
        if self.editable_draft() && self.draft.as_ref().is_some_and(|p| p.closed) {
            return true;
        }
        let unfinished = self.draft.as_ref().is_some_and(|p| {
            p.id == 0
                && p.mode == mode
                && p.target == document.active_model_id()
                && (p.points.is_empty() || (brush != PathBrush::Ring && !p.closed))
        });
        if !unfinished {
            self.select(Self::new_draft(document, mode));
        }
        if (brush == PathBrush::Free || self.tube.is_some())
            && self.draft.as_ref().is_some_and(|p| p.points.is_empty())
        {
            self.draft.as_mut().unwrap().smoothing = 1.;
        }
        self.tool = if brush == PathBrush::Ring {
            PathTool::Ring
        } else {
            PathTool::Add
        };
        false
    }

    pub(crate) fn dirty(&self, document: &Document) -> bool {
        self.draft.as_ref().is_some_and(|p| {
            if p.id == 0 {
                !p.points.is_empty()
            } else {
                document.path(p.id) != Some(p)
            }
        }) || self.transform.pending_section_scale != 1.
    }
    fn ghost_at<'a>(
        &self,
        document: &'a Document,
        scene: &Scene,
        pos: Pos2,
    ) -> Option<&'a SurfacePath> {
        let active = self.draft.as_ref().map(|p| p.id);
        self.ghosts
            .as_ref()
            .filter(|cache| {
                cache.revision == document.display_revision()
                    && cache.target == document.active_model_id()
            })?
            .routes
            .iter()
            .filter(|(id, _, _, _)| Some(*id) != active && !self.hidden_ghosts.contains(id))
            .filter_map(|(id, mode, _, route)| {
                let distance = route
                    .windows(2)
                    .filter(|pair| *mode == PathMode::Free || faces_camera(scene, &pair[0]))
                    .filter_map(|pair| {
                        let [a, b] = scene.clip_segment([pair[0].position, pair[1].position])?;
                        let edge = b - a;
                        let t = ((pos - a).dot(edge) / edge.length_sq().max(1e-6)).clamp(0., 1.);
                        let distance = (a + edge * t).distance(pos);
                        (distance <= 7.
                            && (*mode == PathMode::Free
                                || scene.point_unoccluded(
                                    pair[0].position * (1. - t) + pair[1].position * t,
                                )))
                        .then_some(distance)
                    })
                    .min_by(f32::total_cmp)?;
                (distance <= 7.).then_some((*id, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .and_then(|(id, _)| document.path(id))
    }

    fn paint_cells(&mut self, document: &Document, scene: &Scene, painter: &egui::Painter) {
        if !self.show_cells || self.brush != Some(PathBrush::Surface) || self.tube.is_some() {
            self.cells = None;
            return;
        }
        let revision = document.display_revision();
        let target = document.active_model_id();
        let tolerance = self.join_distance.max(0.00001);
        if !self.gesture_active()
            && self.cells.as_ref().is_none_or(|c| {
                c.revision != revision
                    || c.target != target
                    || c.draft != self.draft
                    || c.tolerance != tolerance
            })
        {
            let draft = self.draft.clone();
            let mut edited = draft.clone().filter(|p| p.points.len() >= 2);
            if let Some(p) = &mut edited
                && p.id == 0
            {
                p.surface_signature = crate::sculpt::paths::mesh_signature(document.mesh());
            }
            let paths: Vec<_> = document
                .paths()
                .iter()
                .filter(|p| {
                    p.target == target
                        && p.mode == PathMode::Surface
                        && edited.as_ref().is_none_or(|d| d.id != p.id)
                })
                .chain(edited.iter())
                .collect();
            let result = crate::sculpt::manual::build(
                document.mesh(),
                &paths,
                crate::sculpt::manual::Layout::Network,
                4,
                tolerance,
                0.,
            );
            self.cells = Some(CellPreview {
                revision,
                target,
                draft,
                tolerance,
                result,
            });
        }
        if let Some(c) = &self.cells
            && c.revision == revision
            && c.target == target
            && let Ok(mesh) = &c.result
        {
            super::modeling::manual_projection::overlay(
                mesh,
                scene,
                painter,
                document,
                super::Projection {
                    xray: true,
                    ..Default::default()
                },
            );
        }
    }
    fn paint_ghosts(&mut self, document: &Document, scene: &Scene, painter: &egui::Painter) {
        let revision = document.display_revision();
        let target = document.active_model_id();
        if self
            .ghosts
            .as_ref()
            .is_none_or(|g| g.revision != revision || g.target != target)
        {
            self.ghosts = Some(GhostPaths {
                revision,
                target,
                routes: document
                    .paths()
                    .iter()
                    .filter(|p| p.target == target)
                    .map(|p| (p.id, p.mode, p.closed, p.dense_curve()))
                    .collect(),
            });
        }
        let ghosts = self.ghosts.as_ref().unwrap();
        let active = self.draft.as_ref().map(|p| p.id);
        let partners = active
            .map(|id| document.tube_partners(id))
            .unwrap_or_default();
        for (id, mode, closed, points) in &ghosts.routes {
            if active == Some(*id) || self.hidden_ghosts.contains(id) || points.len() < 2 {
                continue;
            }
            if let Some((_, reflection)) = partners.iter().find(|(other, _)| other == id)
                && let Some(guide) = &self.guide
                && let Some(draft) = &self.draft
            {
                let project = |mut p| {
                    reflection.reflect(&mut p);
                    draft.display_position(p)
                };
                for pair in guide.points.windows(2) {
                    if let Some(segment) = scene.clip_segment([project(pair[0]), project(pair[1])])
                    {
                        painter.line_segment(
                            segment,
                            Stroke::new(2_f32, controls::SHAPE.gamma_multiply(0.8)),
                        );
                    }
                }
                for (i, point) in draft.points.iter().enumerate() {
                    let position = project(*point);
                    if scene.visible_depth(position) {
                        controls::marker(
                            painter,
                            scene.project(position),
                            controls::Marker::Circle,
                            controls::SHAPE.gamma_multiply(0.75),
                            self.selected == Some(i),
                        );
                    }
                }
                continue;
            }
            if self.brush.is_some()
                && let Some(path) = document.path(*id)
            {
                for point in [
                    path.points.get(path.seam),
                    (!path.closed).then(|| path.points.last()).flatten(),
                ]
                .into_iter()
                .flatten()
                {
                    let position = path.display_position(*point);
                    if scene.visible_depth(position)
                        && (*mode == PathMode::Free || faces_camera(scene, point))
                    {
                        controls::marker(
                            painter,
                            scene.project(position),
                            controls::Marker::Circle,
                            controls::SHAPE.gamma_multiply(0.45),
                            false,
                        );
                    }
                }
            }
            let count = points.len() - usize::from(!*closed);
            for i in 0..count {
                let p = &points[i];
                let front = *mode == PathMode::Free || faces_camera(scene, p);
                if !front && i % 4 >= 2 {
                    continue;
                }
                let q = &points[(i + 1) % points.len()];
                if let Some(segment) = scene.clip_segment([p.position, q.position]) {
                    let opacity = if front { 0.45 } else { 0.2 };
                    painter.line_segment(
                        segment,
                        Stroke::new(1.5_f32, controls::SHAPE.gamma_multiply(opacity)),
                    );
                }
            }
        }
    }

    /// Geometry and draft edits invalidate the guide; camera navigation does not.
    fn refresh_guide(&mut self, document: &Document) {
        let Some(path) = &self.draft else {
            self.guide = None;
            return;
        };
        let revision = document.display_revision();
        if self.guide.as_mut().is_some_and(|cache| {
            cache.draft.offset = path.offset;
            cache.revision == revision && cache.draft == *path
        }) {
            self.transform.route_start = self
                .guide
                .as_ref()
                .and_then(|g| g.points.first())
                .map(|p| p.position);
            return;
        }
        let mut points = path.surface_curve();
        let mut warning = None;
        if path.mode == PathMode::Surface && path.points.len() >= 2 {
            if path.id != 0 && path.target != document.active_model_id() {
                warning = Some(
                    "Select the path's original target model to preview its surface route".into(),
                );
            } else if path.id != 0 && path.is_stale(document.mesh()) {
                warning=Some("Surface changed. Reproject the saved path; the orange guide shows its old world-space route".into());
            } else if path.has_attached_route() && self.transform.dragging() {
                // A successful surface transform already projected the dense route.
                // The release frame reuses exactly the same route and revision.
            } else {
                let mut draft = path.clone();
                // New drafts are not persistent objects yet. Supply only the
                // identities needed by validation, without changing the draft.
                if draft.id == 0 {
                    draft.id = 1;
                    draft.target = document.active_model_id().max(1);
                    draft.surface_signature = crate::sculpt::paths::mesh_signature(document.mesh());
                }
                if draft.name.trim().is_empty() {
                    draft.name = "Draft".into();
                }
                let length: f32 = points
                    .windows(2)
                    .map(|p| (p[1].position - p[0].position).len())
                    .sum();
                let spacing = (length / 512.).max(1e-4);
                match draft.samples_on_mesh(document.mesh(), spacing) {
                    Ok(samples) => {
                        points = samples
                            .into_iter()
                            .map(|p| PathPoint {
                                position: p.position,
                                normal: p.normal,
                            })
                            .collect();
                    }
                    Err(error) => {
                        warning = Some(format!(
                            "Surface guide unavailable: {error}. The orange guide is unprojected; adjust its points or reproject before saving."
                        ))
                    }
                }
            }
        }
        if warning.is_some()
            && self.guide.as_ref().and_then(|cache| cache.warning.as_ref()) != warning.as_ref()
        {
            self.notice = warning.clone();
        }
        self.transform.route_start = points.first().map(|p| p.position);
        self.guide = Some(GuideCache {
            draft: path.clone(),
            revision,
            points,
            warning,
        });
    }
    fn point(&self, scene: &Scene, pos: Pos2) -> Option<PathPoint> {
        let draft = self.draft.as_ref()?;
        if draft.mode == PathMode::Surface {
            scene
                .pick(pos)
                .map(|(position, normal)| PathPoint { position, normal })
        } else {
            let anchor = self
                .selected
                .and_then(|i| draft.points.get(i))
                .or_else(|| draft.points.last())
                .map_or(Vec3::default(), |p| p.position);
            Some(PathPoint {
                position: scene.at_depth(pos, anchor),
                normal: draft
                    .points
                    .first()
                    .map_or(scene.view, |point| point.normal),
            })
        }
    }
    fn start_point_drag(&mut self, index: usize, start: Pos2, axis: Option<Vec3>) {
        self.drag = self.draft.clone().map(|before| PointDrag {
            index,
            before,
            start,
            axis,
        });
    }

    fn free_axes(&self, scene: &Scene) -> impl Iterator<Item = (usize, Vec3, Pos2, Pos2)> + use<> {
        let pivot = self
            .draft
            .as_ref()
            .filter(|p| {
                p.mode == PathMode::Free && self.brush.is_some() && self.tool != PathTool::Whole
            })
            .and_then(|p| p.points.get(self.selected?))
            .filter(|p| scene.visible_depth(p.position))
            .map(|p| p.position);
        let mut handles = [None; 3];
        if let Some(pivot) = pivot {
            let center = scene.project(pivot);
            for (i, handle) in handles.iter_mut().enumerate() {
                let axis = crate::sculpt::instances::axis(i);
                let direction = scene.axis_direction(pivot, axis);
                if direction.length() > 0.1 {
                    *handle = Some((i, axis, center, center + direction.normalized() * 48.));
                }
            }
        }
        handles.into_iter().flatten()
    }

    fn nearest_point(&self, scene: &Scene, pos: Pos2) -> Option<usize> {
        let path = self.draft.as_ref()?;
        let surface = path.mode == PathMode::Surface;
        path.points
            .iter()
            .enumerate()
            .filter(|(_, p)| scene.visible_depth(path.display_position(**p)))
            .filter(|(_, p)| !surface || faces_camera(scene, p))
            .map(|(i, p)| (i, scene.project(path.display_position(*p)).distance(pos)))
            .filter(|(i, d)| {
                *d <= 12. && (!surface || scene.point_unoccluded(path.points[*i].position))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    fn insert_index(&self, scene: &Scene, pos: Pos2) -> Option<usize> {
        self.insertion_station(scene, pos).map(|(index, _)| index)
    }

    fn insertion_station(&self, scene: &Scene, pos: Pos2) -> Option<(usize, f32)> {
        let path = self.draft.as_ref()?;
        let n = path.points.len();
        if n < 2 {
            return None;
        }
        (0..if path.closed { n } else { n - 1 })
            .map(|i| {
                let a = scene.project(path.display_position(path.points[i]));
                let b = scene.project(path.display_position(path.points[(i + 1) % n]));
                let edge = b - a;
                let t = ((pos - a).dot(edge) / edge.length_sq().max(1e-6)).clamp(0., 1.);
                (i + 1, t, (a + edge * t).distance(pos))
            })
            .filter(|(_, _, d)| *d < 24.)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(index, t, _)| (index, t))
    }

    fn tube_insertion(&self, scene: &Scene, pos: Pos2) -> Option<(usize, PathPoint)> {
        self.insertion_on(self.draft.as_ref()?, scene, pos)
    }

    fn linked_insertion(
        &self,
        document: &Document,
        scene: &Scene,
        pos: Pos2,
    ) -> Option<(u64, usize, PathPoint)> {
        let draft = self.draft.as_ref()?;
        std::iter::once(draft)
            .chain(
                document
                    .tube_partners(draft.id)
                    .into_iter()
                    .filter(|(id, _)| !self.hidden_ghosts.contains(id))
                    .filter_map(|(id, _)| document.path(id)),
            )
            .filter_map(|path| {
                let (index, point) = self.insertion_on(path, scene, pos)?;
                let distance = scene.project(path.display_position(point)).distance_sq(pos);
                Some((path.id, index, point, distance))
            })
            .min_by(|a, b| a.3.total_cmp(&b.3))
            .map(|(id, index, point, _)| (id, index, point))
    }

    fn insertion_on(
        &self,
        path: &SurfacePath,
        scene: &Scene,
        pos: Pos2,
    ) -> Option<(usize, PathPoint)> {
        let n = path.points.len();
        let edge_count = if path.closed { n } else { n.checked_sub(1)? };
        if edge_count == 0 {
            return None;
        }

        // Plain splines emit the same number of samples per control edge.
        // Use the visible bend, not its chord, to place the new point.
        let station = if !path.has_attached_route() && path.corner_rounding.iter().all(|&v| v == 0.)
        {
            let curve = path.surface_curve();
            let intervals = curve.len().saturating_sub(1);
            let per_edge = intervals / edge_count;
            if per_edge == 0 || !intervals.is_multiple_of(edge_count) {
                return None;
            }
            let seam = if path.closed { path.seam.min(n - 1) } else { 0 };
            curve
                .windows(2)
                .enumerate()
                .map(|(i, pair)| {
                    let a = scene.project(path.display_position(pair[0]));
                    let b = scene.project(path.display_position(pair[1]));
                    let edge = b - a;
                    let t = ((pos - a).dot(edge) / edge.length_sq().max(1e-6)).clamp(0., 1.);
                    let distance = (a + edge * t).distance(pos);
                    let edge_fraction = ((i % per_edge) as f32 + t) / per_edge as f32;
                    (
                        (seam + i / per_edge) % n + 1,
                        edge_fraction,
                        distance,
                        pair[0],
                        pair[1],
                        t,
                    )
                })
                .filter(|(_, _, distance, ..)| *distance < 24.)
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(index, fraction, _, a, b, t)| (index, fraction, a, b, t))
        } else if !path.has_attached_route() {
            // Between adjacent fillets, the visible segment runs from
            // the first corner's exit to the next corner's entry.
            let corners: Vec<_> = (0..n).map(|i| path.corner_curve(i)).collect();
            (0..edge_count)
                .filter_map(|i| {
                    let a = *corners[i].last()?;
                    let b = *corners[(i + 1) % n].first()?;
                    let screen_a = scene.project(path.display_position(a));
                    let edge = scene.project(path.display_position(b)) - screen_a;
                    let t = ((pos - screen_a).dot(edge) / edge.length_sq().max(1e-6)).clamp(0., 1.);
                    let distance = (screen_a + edge * t).distance(pos);
                    (distance < 24.).then_some((i + 1, t, distance, a, b, t))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(index, fraction, _, a, b, t)| (index, fraction, a, b, t))
        } else {
            self.insertion_station(scene, pos)
                .map(|(index, t)| (index, t, path.points[index - 1], path.points[index % n], t))
        };
        let (index, fraction, a, b, t) = station?;
        // At an existing knot we would create a degenerate edge.
        if !(0.025..=0.975).contains(&fraction) {
            return None;
        }
        let position = a.position * (1. - t) + b.position * t;
        let point = if path.mode == PathMode::Surface {
            self.point(scene, scene.project(position))?
        } else {
            PathPoint {
                position,
                normal: (a.normal * (1. - t) + b.normal * t).norm(),
            }
        };
        Some((index, point))
    }

    fn append_anchor(&self, scene: &Scene, pos: Pos2) -> Option<PathPoint> {
        let path = self.draft.as_ref()?;
        let last = *path.points.last()?;
        let point = if path.mode == PathMode::Surface {
            self.point(scene, pos)?
        } else {
            PathPoint {
                position: scene.at_depth(pos, last.position),
                normal: last.normal,
            }
        };
        (!path.closed && (point.position - last.position).len() > 1e-5).then_some(point)
    }

    fn add(&mut self, point: PathPoint, index: Option<usize>) -> bool {
        let Some(path) = self.draft.as_mut() else {
            return false;
        };
        if path.points.len() >= crate::sculpt::paths::MAX_POINTS {
            self.notice = Some("A path supports up to 2048 control points".into());
            return false;
        }
        let i = index.unwrap_or(path.points.len());
        match path.insert_point(i, point) {
            Ok(()) => {
                self.selected = Some(i);
                true
            }
            Err(error) => {
                self.notice = Some(error);
                false
            }
        }
    }
    fn corner_handles(&self, scene: &Scene) -> Vec<CornerHandle> {
        let mut handles = Vec::new();
        if self.tool != PathTool::Move {
            return handles;
        }
        let Some(path) = &self.draft else {
            return handles;
        };
        let Some(index) = self.selected.filter(|&i| path.corner_limit(i) > 1e-6) else {
            return handles;
        };
        let point = path.points[index];
        if !scene.visible_depth(point.position)
            || (path.mode == PathMode::Surface && !faces_camera(scene, &point))
        {
            return handles;
        }
        let n = path.points.len();
        let incoming = (path.points[(index + n - 1) % n].position - point.position).norm();
        let outgoing = (path.points[(index + 1) % n].position - point.position).norm();
        let bisector = (incoming + outgoing).norm();
        let amount = path.corner_rounding(index);
        let center = scene.project(point.position);
        let step = (path.corner_limit(index) * 0.01).clamp(1e-4, 0.01);
        for (axis, diamond) in [(bisector, true), (incoming, false), (outgoing, false)] {
            let projected = (scene.project(point.position + axis * step) - center) / step;
            let scale = projected.length();
            if scale < 1e-3 {
                continue;
            }
            let screen_axis = projected / scale;
            let position = if diamond {
                center + screen_axis * (22. + amount * scale * 0.5)
            } else {
                scene.project(point.position + axis * amount)
            };
            if !diamond && position.distance(center) < 18. {
                continue;
            }
            handles.push(CornerHandle {
                index,
                position,
                axis: screen_axis,
                pixels_per_amount: scale * if diamond { 0.5 } else { 1. },
                diamond,
            });
        }
        handles
    }
    fn corner_at(&self, scene: &Scene, pos: Pos2) -> Option<CornerHandle> {
        self.corner_handles(scene)
            .into_iter()
            .filter(|h| h.position.distance(pos) <= controls::HIT_RADIUS)
            .min_by(|a, b| {
                a.position
                    .distance(pos)
                    .total_cmp(&b.position.distance(pos))
            })
    }
    fn ring_tilt_handle(&self, scene: &Scene) -> Option<(Pos2, Pos2)> {
        let plane = self.ring_plane?;
        if self.tool == PathTool::Whole
            || self
                .draft
                .as_ref()
                .is_none_or(|p| !p.closed || p.mode != PathMode::Surface)
        {
            return None;
        }
        let position = self.draft.as_ref()?.display_position(plane.hit);
        if !scene.visible_depth(position) {
            return None;
        }
        let anchor = scene.project(position);
        Some((anchor, anchor + Vec2::new(36., -28.)))
    }

    fn update_ring(
        &mut self,
        document: &Document,
        hit: PathPoint,
        orientation: RingAxis,
        manual_normal: Option<Vec3>,
    ) {
        let Some(path) = &self.draft else {
            return;
        };
        if path.mode != PathMode::Surface {
            self.notice = Some("Start a new surface path before drawing a ring".into());
            return;
        }
        if path.id != 0
            && (path.target != document.active_model_id() || path.is_stale(document.mesh()))
        {
            self.notice = Some("Select and reproject this path's target before replacing its ring, or create a new ring".into());
            return;
        }
        use crate::sculpt::paths::ring::{auto_section_ring, section_ring};
        let result = if let Some(axis) = manual_normal.or_else(|| orientation.vector()) {
            section_ring(document.mesh(), hit, axis).map(|points| (axis, points))
        } else {
            auto_section_ring(document.mesh(), hit)
        };
        match result {
            Ok((normal, points)) => {
                let path = self.draft.as_mut().unwrap();
                path.points = points;
                path.corner_rounding.clear();
                path.attached_route = None;
                path.closed = true;
                path.seam = 0;
                path.smoothing = 0.;
                path.ring_orientation = Some(orientation);
                self.selected = None;
                self.ring_plane = Some(RingPlane {
                    hit,
                    normal,
                    orientation,
                });
                if self.brush.is_none() {
                    self.notice = Some("Drag Tilt to angle the ring, or save the path.".into());
                }
            }
            Err(error) => self.notice = Some(format!("Ring unchanged: {error}")),
        }
    }

    pub(crate) fn ring_orientation(&self) -> RingAxis {
        self.ring_plane
            .map_or(self.ring_axis, |plane| plane.orientation)
    }

    /// The panel edits a private draft; saving it remains an explicit command.
    pub(crate) fn set_ring_axis(&mut self, document: &Document, axis: RingAxis) {
        if let Some(plane) = self.ring_plane {
            self.update_ring(document, plane.hit, axis, None);
            if self.ring_orientation() == axis {
                self.ring_axis = axis;
            }
        } else {
            self.ring_axis = axis;
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        scene: &Scene,
        camera: &mut Camera,
        document: &Document,
        options: ViewportOptions,
    ) {
        let pos = ui.input(|i| i.pointer.interact_pos());
        let primary = ui.input(|i| i.pointer.primary_down());
        let navigation_rect = self.navigation_rect.unwrap_or(response.rect);
        let gizmo_rect = egui::Rect::from_min_size(
            Pos2::new(navigation_rect.right() - 146., navigation_rect.top() + 12.),
            egui::Vec2::splat(134.),
        );
        let camera_controls = hud::camera_targets(gizmo_rect);
        if self.brush.is_some() {
            if self.spiral.is_none() {
                self.brush_hud(ui.ctx(), response.rect, document);
            }
            hud::paint_camera_targets(painter, &camera_controls, self.camera_drag, pos);
            if response.hovered() {
                let over_camera = pos
                    .is_some_and(|pos| camera_controls.iter().any(|(_, rect)| rect.contains(pos)));
                ui.ctx().set_cursor_icon(if over_camera {
                    egui::CursorIcon::Grab
                } else {
                    egui::CursorIcon::Crosshair
                });
            }
        }
        let modifiers = ui.input(|i| i.modifiers);
        let escape =
            ui.input(|i| i.key_pressed(egui::Key::Escape)) && !ui.ctx().wants_keyboard_input();
        if escape && !self.gesture_active() && self.cancel_branch(document) {
            self.notice = Some("Branch cancelled. The saved path is unchanged.".into());
        }
        if (escape || !options.enabled) && self.spiral.is_none() {
            let cancelling_drag = self.gesture_active() || self.smoothing.is_some();
            if escape {
                self.smoothing = None;
            }
            self.circle_start = None;
            self.circle = false;
            if let Some(path) = &mut self.draft {
                self.transform.cancel(path);
            }
            if let Some(drag) = self.corner_drag.take() {
                self.draft = Some(drag.before);
            }
            if let Some(drag) = self.drag.take() {
                self.draft = Some(drag.before);
            }
            if let Some(before) = self.draw_before.take() {
                self.draft = Some(before);
                self.selected = None;
            } else if escape && !cancelling_drag && self.editable_draft() {
                self.clear_selection();
            }
            if escape {
                self.placing_more = false;
                self.ring_move = false;
                self.insert_on_path = false;
                self.extend_on_path = false;
            }
            if let Some(drag) = self.ring_drag.take() {
                self.draft = Some(drag.before);
                self.ring_plane = drag.plane;
            }
            self.ring_last = None;
            self.drawing = false;
            self.camera_drag = None;
            self.navigation_last = None;
        }
        let frame_hovered = response
            .hover_pos()
            .is_some_and(|p| navigation::contains(response.rect, p));
        navigation::paint(painter, response.rect, frame_hovered);
        if options.enabled && response.hovered() {
            camera.zoom_by(ui.input(|i| i.smooth_scroll_delta.y));
        }
        // A pen can report its first position and its down event in the same
        // frame. Use the press position, since hover can still refer to the
        // path palette or the previous contact in that frame.
        let press = ui.input(|i| {
            i.events.iter().find_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers,
                } => Some((*pos, *modifiers)),
                _ => None,
            })
        });
        if escape || press.is_some() {
            self.tube_edit_error = None;
        }
        if let Some(error) = &self.tube_edit_error {
            let text = painter.layout(
                error.clone(),
                egui::FontId::proportional(14.),
                Color32::WHITE,
                (response.rect.width() - 40.).clamp(100., 440.),
            );
            let rect = egui::Align2::CENTER_TOP.anchor_size(
                response.rect.center_top() + egui::vec2(0., 18.),
                text.size(),
            );
            painter.rect_filled(rect.expand(7.), 5., Color32::from_rgb(113, 52, 23));
            painter.galley(rect.min, text, Color32::WHITE);
        }
        if options.enabled
            && !escape
            && let Some((pos, press_modifiers)) = press
            && response.rect.contains(pos)
            && ui.ctx().layer_id_at(pos) == Some(response.layer_id)
        {
            self.navigation_last = Some(pos);
            self.camera_drag = camera_controls
                .iter()
                .find(|(_, rect)| self.brush.is_some() && rect.contains(pos))
                .map(|(mode, _)| *mode)
                .or_else(|| match self.tool {
                    _ if self.topology.is_some()
                        && (press_modifiers.alt || press_modifiers.shift)
                        && !navigation::contains(response.rect, pos)
                        && !gizmo_rect.contains(pos) =>
                    {
                        None
                    }
                    _ if options.zoom_hold.active(press_modifiers) => Some(PathNavigation::Zoom),
                    _ if options.pan_hold.active(press_modifiers) => Some(PathNavigation::Pan),
                    _ if navigation::contains(response.rect, pos)
                        || gizmo_rect.contains(pos)
                        || ui.input(|i| i.pointer.secondary_down() || i.pointer.middle_down()) =>
                    {
                        Some(PathNavigation::Orbit)
                    }
                    _ => None,
                });
            if self.camera_drag.is_none()
                && !self.frozen
                && self.confirm_delete.is_none()
                && self.smoothing.is_none()
            {
                if let Some(t) = &mut self.topology {
                    if !t.press(scene, pos, press_modifiers) {
                        self.camera_drag = Some(PathNavigation::Orbit);
                    }
                } else if self.circle {
                    self.circle_start = Some(pos);
                } else if self.branch_pick {
                    self.pick_branch(document, scene, pos);
                } else if self.branch_origin.is_some() && self.tool == PathTool::Add {
                    self.start_branch_stroke(scene, pos);
                } else if self.tool == PathTool::Whole {
                    if let Some(path) = &self.draft
                        && !self.transform.press(path, scene, pos)
                    {
                        self.camera_drag = Some(PathNavigation::Orbit);
                    }
                } else if self.extend_on_path || self.placing_more {
                    if let Some(point) = self.append_anchor(scene, pos) {
                        if self.add(point, None) {
                            self.extend_on_path = false;
                            self.commit_gesture =
                                self.draft.as_ref().is_some_and(|path| path.id != 0);
                        }
                    } else {
                        self.notice = Some("Pick a new position beyond the last point".into());
                    }
                } else if self.insert_on_path && self.tube.is_some() {
                    if let Some((id, index, point)) = self.linked_insertion(document, scene, pos) {
                        if self.draft.as_ref().is_some_and(|p| p.id != id)
                            && let Some(partner) = document.path(id)
                        {
                            self.select(partner.clone());
                        }
                        if self.add(point, Some(index)) {
                            self.insert_on_path = false;
                            self.commit_gesture =
                                self.draft.as_ref().is_some_and(|path| path.id != 0);
                        }
                    } else {
                        self.notice = Some("Tap the guide between two curve points".into());
                    }
                } else if let Some((_, axis, _, _)) = self
                    .free_axes(scene)
                    .filter(|(_, _, _, handle)| handle.distance(pos) <= controls::HIT_RADIUS)
                    .min_by(|a, b| a.3.distance_sq(pos).total_cmp(&b.3.distance_sq(pos)))
                    && let Some(index) = self.selected
                {
                    self.start_point_drag(index, pos, Some(axis));
                } else if self.insert_on_path {
                    if let Some(index) = self.insert_index(scene, pos)
                        && let Some(point) = self.point(scene, pos)
                    {
                        self.add(point, Some(index));
                        self.insert_on_path = false;
                        self.commit_gesture = self.tube.is_none()
                            || self.draft.as_ref().is_some_and(|path| path.id != 0);
                    }
                } else if self.ring_move {
                    if let Some(plane) = self.ring_plane
                        && let Some((position, normal)) = scene.pick(pos)
                    {
                        let previous = self.ring_plane;
                        self.update_ring(
                            document,
                            PathPoint { position, normal },
                            plane.orientation,
                            (plane.orientation == RingAxis::Manual).then_some(plane.normal),
                        );
                        if self.ring_plane != previous {
                            self.ring_move = false;
                            self.commit_gesture = true;
                        }
                    }
                } else if let Some(handle) = self.corner_at(scene, pos) {
                    if let Some(before) = self.draft.clone() {
                        let amount = before.corner_rounding(handle.index);
                        self.corner_drag = Some(CornerDrag {
                            handle,
                            before,
                            start: pos,
                            amount,
                        });
                    }
                } else if let Some((_, handle)) = self.ring_tilt_handle(scene)
                    && handle.distance(pos) <= controls::HIT_RADIUS + 4.
                    && let Some(before) = self.draft.clone()
                {
                    let (right, up, _) = camera.basis();
                    self.ring_drag = Some(RingDrag {
                        before,
                        plane: self.ring_plane,
                        kind: RingDragKind::Tilt {
                            start: pos,
                            right,
                            up,
                        },
                    });
                    self.ring_last = Some(pos);
                } else if !(self
                    .brush
                    .is_some_and(|brush| self.brush_press(document, scene, pos, brush)))
                {
                    if self.tool == PathTool::Ring {
                        let before = self.draft.clone();
                        let plane = self.ring_plane;
                        if let Some(before) = before {
                            if let Some((position, normal)) = scene.pick(pos) {
                                self.ring_drag = Some(RingDrag {
                                    before,
                                    plane: self.ring_plane,
                                    kind: RingDragKind::Place,
                                });
                                self.ring_last = Some(pos);
                                self.update_ring(
                                    document,
                                    PathPoint { position, normal },
                                    plane.map_or(self.ring_axis, |p| p.orientation),
                                    plane
                                        .filter(|p| p.orientation == RingAxis::Manual)
                                        .map(|p| p.normal),
                                );
                            } else {
                                self.notice = Some(
                                    "Press on the model's side to create a complete ring".into(),
                                );
                            }
                        }
                    } else if let Some(index) = self.nearest_point(scene, pos) {
                        self.selected = Some(index);
                        if self.tool == PathTool::Move {
                            self.start_point_drag(index, pos, None);
                        }
                    } else if let Some(point) = self.point(scene, pos) {
                        if self.tool == PathTool::Insert {
                            if let Some(index) = self.insert_index(scene, pos) {
                                self.add(point, Some(index));
                            } else {
                                self.notice = Some(
                                    "Click within 24 pixels of a path segment to insert a point"
                                        .into(),
                                );
                            }
                        } else if self.tool == PathTool::Add {
                            if self.brush.is_some() {
                                self.draw_before = self.draft.clone();
                            }
                            self.add(point, None);
                            self.drawing = true;
                            self.last_draw = Some(pos);
                        } else {
                            self.camera_drag = Some(PathNavigation::Orbit);
                        }
                    } else {
                        self.camera_drag = Some(PathNavigation::Orbit);
                    }
                }
            }
        }
        if options.enabled && !escape {
            if response.clicked_by(egui::PointerButton::Primary)
                && let Some(pos) = pos.filter(|p| gizmo_rect.contains(*p))
                && let Some((yaw, pitch)) =
                    super::gizmo::snap_target(camera, gizmo_rect.center(), pos)
            {
                camera.yaw = yaw;
                camera.pitch = pitch;
                camera.roll = 0.;
            }
            let secondary = response.dragged_by(egui::PointerButton::Secondary);
            let middle = response.dragged_by(egui::PointerButton::Middle);
            if secondary || middle || (primary && self.camera_drag.is_some()) {
                let delta = if primary && self.camera_drag.is_some() && !secondary && !middle {
                    pos.map_or(Vec2::ZERO, |p| {
                        self.navigation_last
                            .replace(p)
                            .map_or(Vec2::ZERO, |last| p - last)
                    })
                } else {
                    ui.input(|i| i.pointer.delta())
                };
                let mode = if secondary || middle {
                    if options.zoom_hold.active(modifiers) {
                        PathNavigation::Zoom
                    } else if middle || options.pan_hold.active(modifiers) {
                        PathNavigation::Pan
                    } else {
                        PathNavigation::Orbit
                    }
                } else {
                    self.camera_drag.unwrap_or(PathNavigation::Orbit)
                };
                hud::paint_camera_status(ui.ctx(), painter, response.rect, mode);
                match mode {
                    PathNavigation::Zoom => camera.zoom_drag(delta),
                    PathNavigation::Pan => camera.pan += delta,
                    PathNavigation::Orbit => camera.orbit(delta),
                }
            } else if !self.frozen
                && let Some(pos) = pos
            {
                if self.topology.is_some() {
                    // Topology handles release and cancellation below.
                } else if self.tool == PathTool::Whole {
                    if let Some(path) = &mut self.draft
                        && let Err(error) = self.transform.update(path, document.mesh(), scene, pos)
                    {
                        self.notice = Some(error);
                    }
                } else if let Some(drag) = &self.corner_drag {
                    let delta = (pos - drag.start).dot(drag.handle.axis);
                    let remaining = drag.amount * drag.handle.pixels_per_amount + delta;
                    let amount = (remaining / drag.handle.pixels_per_amount).max(0.);
                    if let Some(path) = self.draft.as_mut() {
                        // Give the pen a screen-space stop before it has to hit
                        // mathematical zero. Do not change the curve on a click.
                        let edit = if self.tube.is_some() {
                            if delta.abs() <= 1. {
                                if *path != drag.before {
                                    *path = drag.before.clone();
                                }
                                Ok(())
                            } else if delta < 0. && remaining <= 6. {
                                path.set_sharp_corner(drag.handle.index)
                            } else {
                                path.smoothing = drag.before.smoothing;
                                path.set_corner_rounding(drag.handle.index, amount)
                            }
                        } else {
                            path.set_corner_rounding(drag.handle.index, amount)
                        };
                        if let Err(error) = edit {
                            self.notice = Some(error);
                        }
                    }
                } else if let Some(drag) = &self.ring_drag {
                    if response.rect.contains(pos)
                        && self.ring_last.is_none_or(|last| {
                            last.distance(pos) >= 2. || (!primary && last != pos)
                        })
                    {
                        self.ring_last = Some(pos);
                        match drag.kind {
                            RingDragKind::Place => {
                                let pick = if let Some(plane) = drag.plane {
                                    pos + (scene.project(plane.hit.position)
                                        - scene.project(drag.before.display_position(plane.hit)))
                                } else {
                                    pos
                                };
                                if let Some((position, normal)) = scene.pick(pick) {
                                    let plane = self.ring_plane;
                                    let orientation =
                                        plane.map_or(self.ring_axis, |p| p.orientation);
                                    self.update_ring(
                                        document,
                                        PathPoint { position, normal },
                                        orientation,
                                        plane
                                            .filter(|p| p.orientation == RingAxis::Manual)
                                            .map(|p| p.normal),
                                    );
                                } else {
                                    self.notice = Some("Keep the pen on the model to move the ring; the last valid ring is kept".into());
                                }
                            }
                            RingDragKind::Tilt { start, right, up } => {
                                if let Some(plane) = drag.plane {
                                    let delta = pos - start;
                                    let normal = plane
                                        .normal
                                        .rotated(up, delta.x * 0.01)
                                        .rotated(right, delta.y * 0.01)
                                        .norm();
                                    self.update_ring(
                                        document,
                                        plane.hit,
                                        RingAxis::Manual,
                                        Some(normal),
                                    );
                                }
                            }
                        }
                    }
                } else if let Some(drag) = &self.drag {
                    let original = drag.before.points[drag.index];
                    let point = if let Some(axis) = drag.axis {
                        scene
                            .axis_parameter(pos, original.position, axis)
                            .zip(scene.axis_parameter(drag.start, original.position, axis))
                            .map(|(end, start)| PathPoint {
                                position: original.position + axis * (end - start),
                                ..original
                            })
                    } else {
                        let pick =
                            if drag.before.mode == PathMode::Surface && drag.before.offset != 0. {
                                scene.project(original.position) + (pos - drag.start)
                            } else {
                                pos
                            };
                        self.point(scene, pick)
                    };
                    if pos != drag.start
                        && let Some(point) = point
                        && let Some(path) = self.draft.as_mut()
                    {
                        path.points[drag.index] = point;
                    }
                } else if self.drawing
                    && !self.tube.as_ref().is_some_and(|t| t.place_points)
                    && response.rect.contains(pos)
                    && ui.ctx().layer_id_at(pos) == Some(response.layer_id)
                    && self.last_draw.is_none_or(|last| last.distance(pos) >= 12.)
                    && let Some(point) = self.point(scene, pos)
                {
                    self.add(point, None);
                    self.last_draw = Some(pos);
                }
            }
        }
        if let Some(t) = &mut self.topology {
            t.frame(ui, scene, painter, escape || !options.enabled);
            if !primary {
                self.camera_drag = None;
                self.navigation_last = None;
            }
            return;
        }
        if let Some(center) = self.circle_start
            && let Some(end) = pos
        {
            let radius = center.distance(end);
            painter.circle_stroke(center, radius, Stroke::new(2.0_f32, Color32::GOLD));
            if !primary {
                self.circle_start = None;
                match circle_path(document, scene, center, radius) {
                    Ok(path) => {
                        self.select(path);
                        self.tool = PathTool::Move;
                        self.notice = None;
                    }
                    Err(reason) => self.notice = Some(reason),
                }
            }
        }
        if !primary {
            self.circle_start = None;
            if self.transform.dragging()
                && self
                    .draft
                    .as_ref()
                    .is_some_and(|p| p.ring_orientation.is_none())
            {
                self.ring_plane = None;
            }
            let fit_freehand = self.drawing_new_tube_freehand();
            // The second tap forms a real tube. Later taps extend it as
            // independent undoable edits, with no confirmation step.
            if self.drawing
                && self.editable_draft()
                && self
                    .draft
                    .as_ref()
                    .is_some_and(|p| p.points.len() >= 2 && !p.closed)
                && let Some(tube) = &mut self.tube
            {
                // Keep the raw draft available if the document rejects the stroke.
                tube.pending_freehand = fit_freehand.then_some(tube.detail);
                tube.apply = true;
            }
            self.commit_gesture |= self.brush.is_some()
                && !self.editable_draft()
                && self.gesture_active()
                && self
                    .draft
                    .as_ref()
                    .is_some_and(|p| p.points.len() >= if p.closed { 3 } else { 2 });
            self.transform.finish();
            self.corner_drag = None;
            self.ring_drag = None;
            self.ring_last = None;
            self.drag = None;
            self.draw_before = None;
            self.drawing = false;
            self.camera_drag = None;
            self.navigation_last = None;
        }
        if let Some(spiral) = &self.spiral {
            spiral.paint(scene, painter);
            return;
        }
        if let Some(Smoothing {
            preview: Ok(preview),
            ..
        }) = &self.smoothing
        {
            for pair in preview.dense_curve().windows(2) {
                if let Some(edge) = scene.clip_segment([pair[0].position, pair[1].position]) {
                    painter.line_segment(edge, Stroke::new(2_f32, Color32::GOLD));
                }
            }
            return;
        }
        self.refresh_guide(document);
        self.paint_cells(document, scene, painter);
        self.paint_ghosts(document, scene, painter);
        if let Some(tube) = &self.tube {
            tube.paint_rejected_mirrors(scene, painter);
        }
        let hovered = pos
            .filter(|_| response.contains_pointer() && self.tool == PathTool::Add)
            .and_then(|pos| self.nearest_point(scene, pos));
        if let Some(path) = self.draft.as_ref() {
            let cache = self.guide.as_ref().expect("draft guide refreshed");
            let color = if cache.warning.is_some()
                || self.tube.as_ref().is_some_and(|tube| tube.error.is_some())
            {
                Color32::from_rgb(245, 150, 90)
            } else {
                controls::SHAPE
            };
            let color = if self.camera_drag.is_some() {
                color.gamma_multiply(0.5)
            } else {
                color
            };
            let points = &cache.points;
            if cache.warning.is_some() {
                painter.text(
                    response.rect.center_bottom() - egui::vec2(0., 45.),
                    egui::Align2::CENTER_BOTTOM,
                    "Orange guide: stale or unprojected · adjust points or reproject",
                    egui::FontId::proportional(12.),
                    color,
                );
            }
            for (index, pair) in points.windows(2).enumerate() {
                let front = path.mode == PathMode::Free || faces_camera(scene, &pair[0]);
                if !front && index % 4 >= 2 {
                    continue;
                }
                if let Some(segment) = scene.clip_segment([
                    path.display_position(pair[0]),
                    path.display_position(pair[1]),
                ]) {
                    painter.line_segment(
                        segment,
                        Stroke::new(
                            2_f32,
                            if front {
                                color
                            } else {
                                color.gamma_multiply(0.3)
                            },
                        ),
                    );
                }
            }
            if path.closed
                && points.len() > 2
                && let Some(segment) = scene.clip_segment([
                    path.display_position(*points.last().unwrap()),
                    path.display_position(points[0]),
                ])
            {
                painter.line_segment(segment, Stroke::new(2_f32, color));
            }
            for (i, point) in path.points.iter().enumerate() {
                // Dense generated rings remain readable while drawing. Point-editing
                // tools expose every handle; drawing keeps only useful landmarks.
                if !matches!(self.tool, PathTool::Move | PathTool::Insert)
                    && i != path.seam
                    && self.selected != Some(i)
                    && hovered != Some(i)
                    && (path.closed || i + 1 != path.points.len())
                {
                    continue;
                }
                let position = path.display_position(*point);
                if !scene.visible_depth(position) {
                    continue;
                }
                let center = scene.project(position);
                let selected = self.selected == Some(i);
                let front = path.mode == PathMode::Free || faces_camera(scene, point);
                controls::marker(
                    painter,
                    center,
                    controls::Marker::Circle,
                    if front {
                        color
                    } else {
                        color.gamma_multiply(0.3)
                    },
                    selected,
                );
                if document.junction_at(path.id, i).is_some() {
                    painter.circle_stroke(center, 9., Stroke::new(1.5_f32, controls::ACTION));
                }
                if i == path.seam && !(path.closed && path.corner_rounding(path.seam) > 0.) {
                    painter.text(
                        center + egui::vec2(8., -8.),
                        egui::Align2::LEFT_BOTTOM,
                        "Start",
                        egui::FontId::proportional(12.),
                        color,
                    );
                }
            }
            // The editable corner stays at its original control point. A rounded
            // closed seam starts at the fillet midpoint on the sampled route.
            if path.closed
                && path.corner_rounding(path.seam) > 0.
                && let Some(start) = points.first()
                && scene.visible_depth(path.display_position(*start))
            {
                let center = scene.project(path.display_position(*start));
                let front = path.mode == PathMode::Free || faces_camera(scene, start);
                let seam_color = if front {
                    controls::ACTION
                } else {
                    controls::ACTION.gamma_multiply(0.3)
                };
                controls::marker(painter, center, controls::Marker::Square, seam_color, false);
                painter.text(
                    center + egui::vec2(8., -8.),
                    egui::Align2::LEFT_BOTTOM,
                    "Start",
                    egui::FontId::proportional(12.),
                    seam_color,
                );
            }
        }
        if options.enabled
            && !self.frozen
            && let Some(pos) = pos.filter(|&pos| {
                response.rect.contains(pos) && ui.ctx().layer_id_at(pos) == Some(response.layer_id)
            })
            && let Some(path) = &self.draft
        {
            let anchor =
                if self.branch_pick {
                    self.branch_anchor(scene, pos)
                } else if self.insert_on_path && self.tube.is_some() {
                    self.linked_insertion(document, scene, pos)
                        .map(|(_, insert_at, point)| {
                            crate::sculpt::paths::PathBranchAnchor::Segment { insert_at, point }
                        })
                } else {
                    None
                };
            let marker = match anchor {
                Some(crate::sculpt::paths::PathBranchAnchor::Point(index)) => {
                    path.points.get(index).copied()
                }
                Some(crate::sculpt::paths::PathBranchAnchor::Segment { point, .. }) => Some(point),
                None => self
                    .branch_origin
                    .and_then(|_| path.points.first().copied()),
            };
            if let Some(point) = marker {
                let position = path.display_position(point);
                if scene.visible_depth(position) {
                    controls::marker(
                        painter,
                        scene.project(position),
                        if self.insert_on_path {
                            controls::Marker::Circle
                        } else {
                            controls::Marker::Diamond
                        },
                        controls::ACTION,
                        true,
                    );
                }
            }
        }
        for (i, _, start, handle) in self.free_axes(scene) {
            let color = controls::AXES[i];
            painter.line_segment([start, handle], Stroke::new(2_f32, color));
            controls::marker(
                painter,
                handle,
                controls::Marker::Square,
                color,
                pos.is_some_and(|p| p.distance(handle) <= controls::HIT_RADIUS),
            );
            painter.text(
                handle + Vec2::new(8., -8.),
                egui::Align2::LEFT_BOTTOM,
                ["X", "Y", "Z"][i],
                egui::FontId::proportional(12.),
                color,
            );
        }
        if let Some((anchor, handle)) = self.ring_tilt_handle(scene) {
            let color = controls::ACTION;
            painter.line_segment([anchor, handle], Stroke::new(1_f32, color));
            controls::marker(
                painter,
                handle,
                controls::Marker::Diamond,
                color,
                pos.is_some_and(|p| p.distance(handle) <= controls::HIT_RADIUS + 4.),
            );
            painter.text(
                handle + Vec2::new(9., -7.),
                egui::Align2::LEFT_BOTTOM,
                "Tilt",
                egui::FontId::proportional(12.),
                color,
            );
        }
        for handle in self.corner_handles(scene) {
            let center = scene.project(self.draft.as_ref().unwrap().points[handle.index].position);
            painter.line_segment(
                [center, handle.position],
                Stroke::new(1_f32, controls::TOPOLOGY.gamma_multiply(0.6)),
            );
            controls::marker(
                painter,
                handle.position,
                if handle.diamond {
                    controls::Marker::Diamond
                } else {
                    controls::Marker::Circle
                },
                controls::TOPOLOGY,
                self.corner_drag
                    .as_ref()
                    .is_some_and(|d| d.handle.diamond == handle.diamond)
                    || pos.is_some_and(|p| p.distance(handle.position) <= controls::HIT_RADIUS),
            );
        }
        if self.tool == PathTool::Whole
            && let Some(path) = &self.draft
        {
            self.transform.paint(path, scene, painter, pos);
        }
        if self.brush.is_none() {
            painter.text(
                response.rect.center_bottom() - egui::vec2(0., 26.),
                egui::Align2::CENTER_BOTTOM,
                "Path editing · right-drag to orbit · middle-drag to pan · wheel to zoom",
                egui::FontId::proportional(13.),
                controls::NEUTRAL,
            );
        }
    }
}

fn circle_path(
    document: &Document,
    scene: &Scene,
    center: Pos2,
    radius: f32,
) -> Result<SurfacePath, String> {
    if radius < 6. {
        return Err("Drag from the centre of the opening out to its rim".into());
    }
    let mut path = PathEditor::new_draft(document, PathMode::Surface);
    // Only the outline has to hit the model. The centre can be an actual hole.
    for index in 0..16 {
        let pixel = center + Vec2::angled(index as f32 * std::f32::consts::TAU / 16.) * radius;
        let (position, normal) = scene
            .pick(pixel)
            .ok_or("Keep the entire circle on visible surface")?;
        path.points.push(PathPoint { position, normal });
    }
    path.smoothing = 1.;
    path.set_closed(true)?;
    path.reshape(document.mesh(), path.points.clone(), 1.)
}

fn faces_camera(scene: &Scene, point: &PathPoint) -> bool {
    let view = if scene.eye_distance == 0. {
        scene.view
    } else {
        scene.view * scene.eye_distance - point.position
    };
    point.normal.dot(view) > 0.
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod guide_tests {
    use super::*;
    use crate::sculpt::Geometry;
    fn plane_document() -> Document {
        let mesh = crate::sculpt::Mesh {
            vertices: vec![
                Vec3(-1., -1., 0.),
                Vec3(1., -1., 0.),
                Vec3(1., 1., 0.),
                Vec3(-1., 1., 0.),
            ],
            mask: vec![0.; 4],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            ..Default::default()
        };
        let mut document = Document::default();
        document.replace_geometry(Geometry::new(mesh)).unwrap();
        document
    }
    fn draft() -> SurfacePath {
        SurfacePath {
            id: 0,
            name: "Draft".into(),
            target: 0,
            mode: PathMode::Surface,
            points: vec![
                PathPoint {
                    position: Vec3(-0.5, 0., 0.),
                    normal: Vec3(0., 0., 1.),
                },
                PathPoint {
                    position: Vec3(0.5, 0., 0.),
                    normal: Vec3(0., 0., 1.),
                },
            ],
            smoothing: 0.,
            closed: false,
            seam: 0,
            surface_signature: 0,
            offset: 0.,
            ring_orientation: None,
            attached_route: None,
            corner_rounding: Vec::new(),
        }
    }
    #[test]
    fn surface_guide_cache_tracks_draft_and_revision_without_mutating_document() {
        let mut document = plane_document();
        let before = document.project();
        let mut editor = PathEditor::default();
        editor.select(draft());
        editor.refresh_guide(&document);
        assert!(editor.guide.as_ref().unwrap().warning.is_none());
        assert!(editor.guide.as_ref().unwrap().points.len() > 400);
        let pointer = editor.guide.as_ref().unwrap().points.as_ptr();
        editor.refresh_guide(&document);
        assert_eq!(pointer, editor.guide.as_ref().unwrap().points.as_ptr());
        assert!(document.project() == before);
        assert_eq!(editor.draft.as_ref().unwrap().id, 0);
        editor.draft.as_mut().unwrap().points[1].position.0 = 0.25;
        editor.refresh_guide(&document);
        assert_eq!(
            editor
                .guide
                .as_ref()
                .unwrap()
                .points
                .last()
                .unwrap()
                .position
                .0,
            0.25
        );
        let mut geometry = document.geometry_snapshot();
        for p in &mut geometry.mesh.vertices {
            p.2 = 0.1;
        }
        document.replace_geometry(geometry).unwrap();
        editor.refresh_guide(&document);
        assert!(
            editor
                .guide
                .as_ref()
                .unwrap()
                .points
                .iter()
                .all(|p| (p.position.2 - 0.1).abs() < 1e-5)
        );
        assert!(
            editor
                .draft
                .as_ref()
                .unwrap()
                .points
                .iter()
                .all(|p| p.position.2 == 0.)
        );
    }
    #[test]
    fn invalid_guide_reports_once_and_stale_paths_keep_original_route() {
        let mut document = plane_document();
        let p = draft();
        let id = document
            .create_path(p.name, p.mode, p.points, p.closed, p.smoothing)
            .unwrap();
        let mut editor = PathEditor::default();
        editor.select(document.path(id).unwrap().clone());
        let mut geometry = document.geometry_snapshot();
        for p in &mut geometry.mesh.vertices {
            p.2 = 0.1;
        }
        document.replace_geometry(geometry).unwrap();
        editor.refresh_guide(&document);
        assert!(editor.notice.take().unwrap().contains("Reproject"));
        assert!(editor.guide.as_ref().unwrap().warning.is_some());
        assert!(
            editor
                .guide
                .as_ref()
                .unwrap()
                .points
                .iter()
                .all(|p| p.position.2 == 0.)
        );
        editor.refresh_guide(&document);
        assert!(editor.notice.is_none());
    }
}
