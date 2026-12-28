//! Camera projection, rendering and surface picking. No document edits or input handling.
use super::gpu::{DisplayMesh, Renderer};
use crate::{camera::Camera, document::Document, sculpt::Vec3};
use eframe::egui::{self, Color32, Pos2};
use std::sync::{Arc, Mutex, OnceLock};
pub(in crate::viewport) mod cache;
mod footprint;
mod picking;
mod picking_world;
#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
pub(in crate::viewport) use picking_world::profile_refit;
#[cfg(test)]
pub(in crate::viewport) mod profile;
type PickMemo = Option<(Pos2, Option<(Vec3, Vec3, usize)>)>;
#[derive(Clone, Copy, Debug, PartialEq)]
struct FaceGeometry {
    normal: Vec3,
    origin: Vec3,
}

#[derive(Clone)]
pub(super) struct Scene {
    pub scale: f32,
    pub(super) eye_distance: f32,
    pub(super) rect: egui::Rect,
    pub(super) active_bounds: egui::Rect,
    positions: Arc<Vec<Pos2>>,
    instance_bounds: Arc<OnceLock<Vec<OnceLock<egui::Rect>>>>,
    pub(super) geometry: Arc<DisplayMesh>,
    // None borrows all_faces when every displayed vertex belongs to the active model.
    active_faces: Option<Arc<Vec<(usize, f32)>>>,
    pub(super) view: Vec3,
    all_faces: Arc<Vec<(usize, f32)>>,
    picking: Arc<OnceLock<picking::Index>>,
    world_groups: Option<Arc<OnceLock<picking_world::WorldGroups>>>,
    last_pick: Arc<Mutex<PickMemo>>,
    // Only used for component queries. Model picking and reference fitting
    // always see the complete scene. Documents contain at most 64 submodels.
    pick_through: u64,
    active: usize,
    pub(super) center: Pos2,
    pub(super) right: Vec3,
    pub(super) up: Vec3,
}
impl Scene {
    #[cfg(test)]
    pub fn paint(
        painter: &egui::Painter,
        rect: egui::Rect,
        document: &Document,
        camera: &Camera,
        wire: bool,
        mode: super::WireMode,
        show_triangles: bool,
    ) -> Self {
        Self::paint_with_renderer(
            painter,
            rect,
            document,
            camera,
            wire,
            mode,
            show_triangles,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_with_renderer(
        painter: &egui::Painter,
        rect: egui::Rect,
        document: &Document,
        camera: &Camera,
        wire: bool,
        mode: super::WireMode,
        show_triangles: bool,
        mut renderer: Option<&mut Renderer>,
    ) -> Self {
        let geometry = if let Some(renderer) = renderer.as_mut() {
            renderer.clear_scene_preview();
            renderer.geometry(document)
        } else {
            Arc::new(DisplayMesh::new(document))
        };
        let scene = Self::prepared(rect, camera, geometry, renderer.as_deref_mut(), false);
        scene.paint_geometry(
            painter,
            renderer.as_deref(),
            wire,
            mode,
            show_triangles,
            None,
        );
        scene
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_with_stroke(
        painter: &egui::Painter,
        rect: egui::Rect,
        document: &Document,
        camera: &Camera,
        wire: bool,
        mode: super::WireMode,
        show_triangles: bool,
        mut renderer: Option<&mut Renderer>,
        stroke: Option<&super::stroke::PendingStroke>,
        model_preview: Option<&crate::sculpt::Mesh>,
        scene_preview: Option<Arc<DisplayMesh>>,
        tube_preview: Option<Arc<DisplayMesh>>,
    ) -> Self {
        if let Some(display) = scene_preview {
            let preview =
                Self::prepared(rect, camera, display.clone(), renderer.as_deref_mut(), true);
            preview.paint_geometry(
                painter,
                renderer.as_deref(),
                wire,
                mode,
                show_triangles,
                Some(display),
            );
            return preview;
        }
        let display = model_preview
            .map(|mesh| Arc::new(DisplayMesh::with_active_mesh(document, mesh)))
            .or(tube_preview);
        if let Some(display) = display {
            let geometry = if let Some(renderer) = renderer.as_mut() {
                renderer.geometry(document)
            } else {
                Arc::new(DisplayMesh::new(document))
            };
            let scene = Self::prepared(rect, camera, geometry, renderer.as_deref_mut(), false);
            let preview =
                Self::prepared(rect, camera, display.clone(), renderer.as_deref_mut(), true);
            preview.paint_geometry(
                painter,
                renderer.as_deref(),
                wire,
                mode,
                show_triangles,
                Some(display),
            );
            return scene;
        }
        let Some(stroke) = stroke.filter(|s| s.is_stamp()) else {
            return Self::paint_with_renderer(
                painter,
                rect,
                document,
                camera,
                wire,
                mode,
                show_triangles,
                renderer,
            );
        };
        let geometry = if let Some(renderer) = renderer.as_mut() {
            renderer.geometry(document)
        } else {
            Arc::new(DisplayMesh::new(document))
        };
        // Pick against the original surface so moving/resizing never builds up a stamp.
        let scene = Self::prepared(rect, camera, geometry, renderer.as_deref_mut(), false);
        let display = stroke
            .preview
            .display(stroke, document, &scene, painter.ctx());
        let preview = Self::prepared(rect, camera, display.clone(), renderer.as_deref_mut(), true);
        preview.paint_geometry(
            painter,
            renderer.as_deref(),
            wire,
            mode,
            show_triangles,
            Some(display),
        );
        scene
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_cached_preview(
        painter: &egui::Painter,
        rect: egui::Rect,
        camera: &Camera,
        mut renderer: Option<&mut Renderer>,
        display: Arc<DisplayMesh>,
        wire: bool,
        mode: super::WireMode,
        triangles: bool,
    ) -> Self {
        let scene = Self::prepared(rect, camera, display.clone(), renderer.as_deref_mut(), true);
        scene.paint_geometry(
            painter,
            renderer.as_deref(),
            wire,
            mode,
            triangles,
            Some(display),
        );
        scene
    }
    fn prepared(
        rect: egui::Rect,
        camera: &Camera,
        geometry: Arc<DisplayMesh>,
        renderer: Option<&mut Renderer>,
        preview: bool,
    ) -> Self {
        if let Some(renderer) = renderer {
            renderer.prepare_scene(rect, camera, geometry, preview)
        } else {
            Self::from_geometry(rect, camera, geometry, true)
        }
    }
    #[cfg(test)]
    pub(super) fn shares_preparation(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.positions, &other.positions)
            && Arc::ptr_eq(&self.all_faces, &other.all_faces)
            && Arc::ptr_eq(&self.picking, &other.picking)
    }
    pub(super) fn from_geometry(
        rect: egui::Rect,
        camera: &Camera,
        geometry: Arc<DisplayMesh>,
        sort_faces: bool,
    ) -> Self {
        Self::from_geometry_with_faces(rect, camera, geometry, sort_faces, None)
    }
    fn from_geometry_with_faces(
        rect: egui::Rect,
        camera: &Camera,
        geometry: Arc<DisplayMesh>,
        sort_faces: bool,
        mut cached_faces: Option<&mut Vec<FaceGeometry>>,
    ) -> Self {
        let mesh = &geometry.mesh;
        let reuse_faces = cached_faces
            .as_ref()
            .is_some_and(|n| n.len() == mesh.triangles.len());
        if !reuse_faces && let Some(faces) = cached_faces.as_mut() {
            faces.clear();
            faces.reserve(mesh.triangles.len());
        }
        let active = geometry.active;
        let active_vertices = geometry.active_vertices;
        let owners = &geometry.owners;
        let center = rect.center() + camera.pan;
        let scale = rect.width().min(rect.height()) * 0.35 * camera.zoom;
        let (right, up, view) = camera.basis();
        let eye_distance = camera.eye_distance();
        let project = |v: Vec3| {
            let scale = if eye_distance == 0. {
                scale
            } else {
                scale * eye_distance / (eye_distance - v.dot(view)).max(eye_distance * 0.001)
            };
            Pos2::new(
                center.x + v.dot(right) * scale,
                center.y - v.dot(up) * scale,
            )
        };
        let positions: Vec<_> = mesh.vertices.iter().copied().map(project).collect();
        #[cfg(test)]
        profile::mark("project_vertices");
        // Facing can retain at most one entry per displayed triangle. Reserve
        // once so allocator history cannot trigger repeated large-list copies.
        let mut faces = Vec::with_capacity(mesh.triangles.len());
        if reuse_faces {
            // Iterate contiguous face data without triangle or vertex lookups.
            for (i, face) in cached_faces.as_ref().unwrap().iter().enumerate() {
                let direction = if eye_distance == 0. {
                    view
                } else {
                    view * eye_distance - face.origin
                };
                if face.normal.dot(direction) > 0. {
                    faces.push((i, 0.));
                }
            }
        } else {
            for (i, t) in mesh.triangles.iter().enumerate() {
                let [a, b, c] = t.map(|v| mesh.vertices[v]);
                let face = FaceGeometry {
                    normal: (b - a).cross(c - a),
                    origin: a,
                };
                if let Some(cached) = cached_faces.as_mut() {
                    cached.push(face);
                }
                let direction = if eye_distance == 0. {
                    view
                } else {
                    view * eye_distance - a
                };
                if face.normal.dot(direction) > 0. {
                    faces.push((i, 0.));
                }
            }
        }
        if sort_faces {
            for (i, depth) in &mut faces {
                let [a, b, c] = mesh.triangles[*i].map(|v| mesh.vertices[v]);
                *depth = (a + b + c).dot(view);
            }
            faces.sort_by(|a, b| a.1.total_cmp(&b.1));
        }
        #[cfg(test)]
        profile::mark("facing_and_sort");
        let active_bounds = positions
            .iter()
            .take(active_vertices)
            .fold(egui::Rect::NOTHING, |bounds, &p| {
                bounds.union(egui::Rect::from_min_max(p, p))
            });
        #[cfg(test)]
        profile::mark("active_bounds");
        // Display construction appends inactive vertices after the active
        // prefix. With no inactive vertices, both face views are identical.
        let active_faces = (active_vertices != mesh.vertices.len()).then(|| {
            Arc::new(
                faces
                    .iter()
                    .copied()
                    .filter(|(i, _)| owners[*i] == active)
                    .collect(),
            )
        });
        #[cfg(test)]
        profile::mark("active_faces");
        Self {
            rect,
            active_bounds,
            scale,
            eye_distance,
            positions: Arc::new(positions),
            instance_bounds: Arc::default(),
            geometry: geometry.clone(),
            active_faces,
            all_faces: Arc::new(faces),
            picking: Arc::new(OnceLock::new()),
            world_groups: None,
            last_pick: Arc::new(Mutex::new(None)),
            pick_through: 0,
            active,
            view,
            center,
            right,
            up,
        }
    }
    // Instance owners follow all submodels and are appended in placement order.
    pub(super) fn instance_faces(&self, owner: usize) -> &[[usize; 3]] {
        let owners = &self.geometry.owners;
        let first = owners.partition_point(|&n| n < owner);
        let end = owners.partition_point(|&n| n <= owner);
        &self.geometry.mesh.triangles[first..end]
    }
    /// Cache only requested frames. Selecting one copy of a dense array visits just its visible faces.
    pub(super) fn instance_bounds(&self, owner: usize) -> egui::Rect {
        let entries = self.instance_bounds.get_or_init(|| {
            let count = self.geometry.owners.last().map_or(0, |&n| n + 1);
            (0..count).map(|_| OnceLock::new()).collect()
        });
        let Some(entry) = entries.get(owner) else {
            return egui::Rect::NOTHING;
        };
        *entry.get_or_init(|| {
            let mut rect = egui::Rect::NOTHING;
            let vertices = &self.geometry.mesh.vertices;
            for tri in self.instance_faces(owner) {
                if self.eye_distance == 0. || tri.iter().all(|&i| self.visible_depth(vertices[i])) {
                    for &i in tri {
                        rect.extend_with(self.positions[i]);
                    }
                } else {
                    let points = tri.map(|i| vertices[i]);
                    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                        if let Some([a, b]) = self.clip_segment([points[a], points[b]]) {
                            rect.extend_with(a);
                            rect.extend_with(b);
                        }
                    }
                }
            }
            rect
        })
    }
    pub(super) fn active_faces(&self) -> &[(usize, f32)] {
        self.active_faces
            .as_deref()
            .map(Vec::as_slice)
            .unwrap_or(&self.all_faces)
    }
    fn paint_geometry(
        &self,
        painter: &egui::Painter,
        renderer: Option<&Renderer>,
        wire: bool,
        mode: super::WireMode,
        show_triangles: bool,
        render_geometry: Option<Arc<DisplayMesh>>,
    ) {
        let rect = self.rect;
        let scale = self.scale;
        let right = self.right;
        let up = self.up;
        let view = self.view;
        let geometry = &self.geometry;
        let mesh = &geometry.mesh;
        let outlines = &geometry.outlines;
        let active_vertices = geometry.active_vertices;
        let positions = &self.positions;
        painter.rect_filled(
            rect,
            0.,
            crate::preferences::viewport_background(painter.ctx()),
        );
        if renderer.is_none() {
            // GPU clipping happens in the render pipeline. Only the CPU
            // painter needs a filtered copy of the visible face list.
            let faces: Vec<_> = self
                .all_faces
                .iter()
                .copied()
                .filter(|(i, _)| {
                    mesh.triangles[*i]
                        .iter()
                        .all(|&v| self.visible_depth(mesh.vertices[v]))
                })
                .collect();
            let faces = &faces;
            let lighting = crate::lighting::Lighting::current(painter.ctx());
            let mut rendered = egui::Mesh::default();
            let lit_color = |i: usize, normal: Vec3| {
                let v = mesh.vertices[i];
                let mask = if i < active_vertices {
                    1. - mesh.mask[i] * 0.75
                } else {
                    1.
                };
                let base = geometry
                    .material(i)
                    .lit_color_many(
                        normal,
                        (view
                            - v * (if self.eye_distance > 0. {
                                1. / self.eye_distance
                            } else {
                                0.
                            }))
                        .norm(),
                        lighting.samples(v, right, up, view),
                        lighting.fill,
                    )
                    .map(|c| c * 255.);
                Color32::from_rgb(
                    (base[0] * mask) as u8,
                    (base[1] * mask) as u8,
                    (base[2] * mask) as u8,
                )
            };
            use super::WireMode;
            let edge_key = |a: usize, b: usize| if a < b { (a, b) } else { (b, a) };
            let mut hidden = std::collections::HashSet::new();
            if !show_triangles {
                for &[a, b, c, d] in mesh.quads.iter() {
                    hidden.insert(edge_key(a, c));
                    hidden.insert(edge_key(b, d));
                }
            }
            // A viewport-sized depth buffer also handles intersecting submodels and
            // partial edge occlusion, independently of the surface painter order.
            let width = rect.width().ceil().max(1.) as usize;
            let height = rect.height().ceil().max(1.) as usize;
            let mut depth = Vec::new();
            if wire && mode == WireMode::Visible {
                depth.resize(width * height, f32::NEG_INFINITY);
                for &(i, _) in faces {
                    let t = mesh.triangles[i];
                    let p = t.map(|v| positions[v] - rect.min);
                    let z = t.map(|v| self.screen_depth(mesh.vertices[v]));
                    let det = (p[1].x - p[0].x) * (p[2].y - p[0].y)
                        - (p[1].y - p[0].y) * (p[2].x - p[0].x);
                    if det.abs() < 1e-7 {
                        continue;
                    }
                    let min_x = p
                        .iter()
                        .map(|p| p.x)
                        .fold(f32::INFINITY, f32::min)
                        .floor()
                        .max(0.) as usize;
                    let max_x = (p
                        .iter()
                        .map(|p| p.x)
                        .fold(f32::NEG_INFINITY, f32::max)
                        .ceil()
                        .max(0.) as usize)
                        .min(width - 1);
                    let min_y = p
                        .iter()
                        .map(|p| p.y)
                        .fold(f32::INFINITY, f32::min)
                        .floor()
                        .max(0.) as usize;
                    let max_y = (p
                        .iter()
                        .map(|p| p.y)
                        .fold(f32::NEG_INFINITY, f32::max)
                        .ceil()
                        .max(0.) as usize)
                        .min(height - 1);
                    for y in min_y..=max_y {
                        for x in min_x..=max_x {
                            let dx = x as f32 + 0.5 - p[0].x;
                            let dy = y as f32 + 0.5 - p[0].y;
                            let u = (dx * (p[2].y - p[0].y) - dy * (p[2].x - p[0].x)) / det;
                            let v = ((p[1].x - p[0].x) * dy - (p[1].y - p[0].y) * dx) / det;
                            if u >= 0. && v >= 0. && u + v <= 1. {
                                let d = z[0] * (1. - u - v) + z[1] * u + z[2] * v;
                                depth[y * width + x] = depth[y * width + x].max(d);
                            }
                        }
                    }
                }
            }
            let active_only = super::wire_active_only(painter.ctx());
            let mut seen_edges = std::collections::HashSet::new();
            let mut draw_edges = |i: usize| {
                if active_only && geometry.owners[i] != geometry.active {
                    return;
                }
                let t = mesh.triangles[i];
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    if !hidden.contains(&edge_key(a, b)) && seen_edges.insert(edge_key(a, b)) {
                        let stroke = egui::Stroke::new(
                            0.7_f32,
                            if let Some(&color) = geometry.edge_colors.get(&edge_key(a, b)) {
                                color
                            } else if mode == WireMode::Transparent {
                                Color32::from_rgb(170, 185, 200)
                            } else {
                                Color32::from_black_alpha(110)
                            },
                        );
                        if depth.is_empty() {
                            painter.line_segment([positions[a], positions[b]], stroke);
                        } else {
                            let pa = positions[a];
                            let pb = positions[b];
                            let za = self.screen_depth(mesh.vertices[a]);
                            let zb = self.screen_depth(mesh.vertices[b]);
                            let steps = (pb - pa).length().ceil().max(1.) as usize;
                            let mut start = None;
                            for step in 0..=steps {
                                let t = step as f32 / steps as f32;
                                let p = pa + (pb - pa) * t;
                                let x = (p.x - rect.min.x).floor() as isize;
                                let y = (p.y - rect.min.y).floor() as isize;
                                let visible = x >= 0
                                    && y >= 0
                                    && (x as usize) < width
                                    && (y as usize) < height
                                    && za * (1. - t)
                                        + zb * t
                                        + 2. / scale / self.eye_distance.max(1.).powi(2)
                                        >= depth[y as usize * width + x as usize];
                                if visible {
                                    if start.is_none() {
                                        start = Some(p);
                                    }
                                } else if let Some(from) = start.take() {
                                    painter.line_segment([from, p], stroke);
                                }
                                if step == steps
                                    && let Some(from) = start.take()
                                {
                                    painter.line_segment([from, p], stroke);
                                }
                            }
                        }
                    }
                }
            };
            let transparent = wire && mode == WireMode::Transparent;
            if !transparent || active_only {
                let filled = faces
                    .iter()
                    .filter(|&&(i, _)| !transparent || geometry.owners[i] != geometry.active);
                if super::flat_shading(painter.ctx()) {
                    for &(i, _) in filled {
                        let triangle = mesh.triangles[i];
                        let [a, b, c] = triangle.map(|v| mesh.vertices[v]);
                        // The visible face list already excludes degenerate triangles.
                        let cross = (b - a).cross(c - a);
                        let normal = cross * (1. / cross.len());
                        for v in triangle {
                            rendered.indices.push(rendered.vertices.len() as u32);
                            rendered.colored_vertex(positions[v], lit_color(v, normal));
                        }
                    }
                } else {
                    for &(v, normal) in geometry.shading.vertices.iter() {
                        rendered.colored_vertex(positions[v], lit_color(v, normal));
                    }
                    for &(i, _) in filled {
                        rendered
                            .indices
                            .extend(geometry.shading.triangles[i].map(|v| v as u32));
                    }
                }
                painter.add(egui::Shape::mesh(rendered));
            }
            if wire {
                if mode == WireMode::Transparent {
                    for i in 0..mesh.triangles.len() {
                        draw_edges(i);
                    }
                } else {
                    for &(i, _) in faces {
                        draw_edges(i);
                    }
                }
            }
        }
        if let Some(renderer) = renderer {
            renderer.paint(
                painter,
                rect,
                self,
                wire,
                mode,
                show_triangles,
                render_geometry,
            );
        }
        for edge in outlines.iter() {
            if let Some(line) = self.clip_segment(edge.map(|i| mesh.vertices[i])) {
                painter.line_segment(
                    line,
                    egui::Stroke::new(2_f32, Color32::from_rgb(190, 155, 125)),
                );
            }
        }
        for &v in mesh.loose_vertices.iter() {
            if self.point_unoccluded(mesh.vertices[v]) {
                painter.circle_filled(
                    self.project(mesh.vertices[v]),
                    3.5,
                    Color32::from_rgb(170, 195, 210),
                );
            }
        }
        for &[a, b] in mesh.loose_edges.iter() {
            let start = mesh.vertices[a];
            let delta = mesh.vertices[b] - start;
            let Some(line) = self.clip_segment([start, start + delta]) else {
                continue;
            };
            let steps = (line[0].distance(line[1]) / 4.).ceil().clamp(1., 1024.) as usize;
            for i in 0..steps {
                let a = start + delta * (i as f32 / steps as f32);
                let b = start + delta * ((i + 1) as f32 / steps as f32);
                if self.point_unoccluded((a + b) * 0.5)
                    && let Some(line) = self.clip_segment([a, b])
                {
                    painter.line_segment(line, (1.5, Color32::from_rgb(170, 195, 210)));
                }
            }
        }
    }
    pub(super) fn brush_cursor(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        radius: f32,
        brush: &crate::sculpt::Brush,
        color: Color32,
    ) -> bool {
        self.brush_cursor_with_footprint(painter, pos, radius, brush, color, true)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn brush_cursor_with_footprint(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        radius: f32,
        brush: &crate::sculpt::Brush,
        color: Color32,
        footprint: bool,
    ) -> bool {
        self.paint_brush_cursor(
            painter,
            pos,
            radius,
            brush,
            color,
            footprint,
            footprint::Footprint::new,
        )
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn reference_brush_cursor(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        radius: f32,
        brush: &crate::sculpt::Brush,
        color: Color32,
    ) -> bool {
        self.paint_brush_cursor(
            painter,
            pos,
            radius,
            brush,
            color,
            true,
            footprint::Footprint::reference,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_brush_cursor(
        &self,
        painter: &egui::Painter,
        pos: Pos2,
        radius: f32,
        brush: &crate::sculpt::Brush,
        color: Color32,
        footprint: bool,
        make_samples: impl FnOnce(&Scene, Pos2, f32) -> footprint::Footprint,
    ) -> bool {
        let Some((center, normal)) = self.pick_brush(pos) else {
            return false;
        };
        let world_radius = radius / self.scale_at(center);
        // Sample visible surface points, using the same camera-plane alpha and
        // depth/normal limits as sculpting. Missing samples break the overlay.
        if footprint {
            const N: usize = footprint::SIDE;
            let grid = make_samples(self, pos, radius);
            let mut samples = vec![None; N * N];
            for (index, &point) in grid.points.iter().enumerate() {
                if let Some((p, n, face)) = grid.pick(self, index)
                    && self.geometry.owners[face] == self.active
                    && (p - center).len() <= world_radius * 1.5
                    && n.dot(normal) >= 0.1
                {
                    let offset = p - center;
                    samples[index] = Some((
                        point,
                        brush.weight(
                            offset.dot(self.right) / world_radius,
                            offset.dot(self.up) / world_radius,
                        ),
                    ));
                }
            }
            let mut overlay = egui::Mesh::default();
            for y in 0..N - 1 {
                for x in 0..N - 1 {
                    for ids in [
                        [y * N + x, y * N + x + 1, (y + 1) * N + x],
                        [y * N + x + 1, (y + 1) * N + x + 1, (y + 1) * N + x],
                    ] {
                        if let [Some(a), Some(b), Some(c)] = ids.map(|i| samples[i]) {
                            let start = overlay.vertices.len() as u32;
                            for (point, weight) in [a, b, c] {
                                let opacity =
                                    if matches!(brush.alpha, crate::sculpt::Alpha::Image { .. }) {
                                        weight.clamp(0., 1.).sqrt() * 0.75
                                    } else {
                                        weight * (90. / 255.)
                                    };
                                overlay.colored_vertex(
                                    point,
                                    Color32::from_rgba_unmultiplied(
                                        color.r(),
                                        color.g(),
                                        color.b(),
                                        (opacity * 255.) as u8,
                                    ),
                                );
                            }
                            overlay.add_triangle(start, start + 1, start + 2);
                        }
                    }
                }
            }
            painter.add(egui::Shape::mesh(overlay));
        }
        // A tangent ring and normal make surface inclination legible.
        let tangent = (self.right - normal * self.right.dot(normal)).norm();
        let tangent = if tangent.len() < 0.01 {
            self.up.cross(normal).norm()
        } else {
            tangent
        };
        let bitangent = normal.cross(tangent).norm();
        for fraction in [1., brush.inner_radius] {
            if fraction <= 0. {
                continue;
            }
            let points = (0..=64)
                .map(|i| {
                    let a = i as f32 / 64. * std::f32::consts::TAU;
                    self.project(
                        center
                            + (tangent * a.cos() + bitangent * a.sin()) * (world_radius * fraction),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(points, egui::Stroke::new(1.2_f32, color)));
        }
        let end = self.project(center + normal * (world_radius * 0.6));
        painter.line_segment([pos, end], egui::Stroke::new(2_f32, color));
        painter.circle_filled(end, 3., color);
        true
    }
    fn pick_surface(&self, point: Pos2) -> Option<(Vec3, Vec3, usize)> {
        if !point.is_finite() {
            return pick_surface(self, &self.all_faces, point);
        }
        let mut previous = self.last_pick.lock().unwrap();
        if let Some((last, hit)) = *previous
            && [last.x.to_bits(), last.y.to_bits()] == [point.x.to_bits(), point.y.to_bits()]
        {
            return hit;
        }
        // A one-off query should not pay for building the group lookup. Reuse
        // identical queries; build bounds when a later point needs another scan.
        let hit =
            if previous.is_none() && self.picking.get().is_none() && self.world_groups.is_none() {
                pick_surface(self, &self.all_faces, point)
            } else {
                pick_faces(
                    self,
                    self.face_candidates(egui::Rect::from_min_max(point, point))
                        .map(|f| f.0),
                    point,
                )
            };
        *previous = Some((point, hit));
        hit
    }
    fn face_candidates(&self, bounds: egui::Rect) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.picking
            .get_or_init(|| picking::Index::new(self))
            .candidates(self, bounds)
    }
    // Inactive X-ray parts are references during a stroke. Explicit model
    // selection and other tools still use the unfiltered frontmost surface.
    fn brush_candidate(&self, face: usize) -> bool {
        self.geometry.owners[face] == self.active || !self.geometry.xray_face(face)
    }

    pub(super) fn brush_owner(&self, point: Pos2) -> Option<(usize, Vec3, Vec3)> {
        let mut hit = self.pick_surface(point)?;
        if !self.brush_candidate(hit.2) {
            hit = pick_faces(
                self,
                self.face_candidates(egui::Rect::from_min_max(point, point))
                    .map(|f| f.0)
                    .filter(|&face| self.brush_candidate(face)),
                point,
            )?;
        }
        Some((self.geometry.owners[hit.2], hit.0, hit.1))
    }

    pub(super) fn pick_brush(&self, point: Pos2) -> Option<(Vec3, Vec3)> {
        let (owner, position, normal) = self.brush_owner(point)?;
        (owner == self.active).then_some((position, normal))
    }

    pub(super) fn component_scene(&self, doc: &Document, fit: super::Projection) -> Option<Self> {
        if !fit.enabled || fit.references_block_selection {
            return None;
        }
        let mut mask = 0u64;
        for i in 0..doc.model_count() {
            if i != self.active
                && doc.model(i).is_some_and(|m| {
                    m.metadata.visible && fit.target.is_none_or(|id| m.metadata.model_id == id)
                })
            {
                mask |= 1u64 << i;
            }
        }
        (mask != 0).then(|| Self {
            pick_through: mask,
            ..self.clone()
        })
    }

    pub(super) fn picks_through_references(&self) -> bool {
        self.pick_through != 0
    }

    pub(super) fn is_projection_reference(&self, owner: usize) -> bool {
        owner < 64 && self.pick_through & (1u64 << owner) != 0
    }

    fn component_hit(&self, point: Pos2) -> Option<(Vec3, Vec3, usize)> {
        if self.pick_through == 0 {
            return self.pick_surface(point);
        }
        // Bypass the full-scene hit memo but reuse the spatial index. Instance
        // owners follow the model slots and must still obstruct the pointer.
        pick_faces(
            self,
            self.face_candidates(egui::Rect::from_min_max(point, point))
                .map(|f| f.0)
                .filter(|&face| {
                    let owner = self.geometry.owners[face];
                    !self.is_projection_reference(owner)
                }),
            point,
        )
    }

    pub(super) fn component_surface(&self, point: Pos2) -> Option<(Vec3, Vec3)> {
        self.component_hit(point).map(|(p, n, _)| (p, n))
    }

    pub fn pick_model(&self, point: Pos2) -> Option<(usize, Vec3, Vec3)> {
        let (p, normal, face) = self.pick_surface(point)?;
        Some((self.geometry.owners[face], p, normal))
    }
    /// Placement targets the active surface through its preview copies, while
    /// retaining hidden-face filtering and conservative mask protection.
    pub(super) fn pick_object_target(
        &self,
        point: Pos2,
        document: &Document,
    ) -> Option<(Vec3, Vec3)> {
        self.pick_object_hit(point, document)
            .map(|(p, n, _)| (p, n))
    }
    pub(super) fn pick_object_hit(
        &self,
        point: Pos2,
        document: &Document,
    ) -> Option<(Vec3, Vec3, usize)> {
        let (p, n, face) = pick_faces(
            self,
            self.face_candidates(egui::Rect::from_min_max(point, point))
                .map(|f| f.0)
                .filter(|&f| self.geometry.owners[f] < document.model_count()),
            point,
        )?;
        if self.geometry.owners[face] != self.active {
            return None;
        }
        let source_face = self.geometry.source_faces[face];
        let tri = document.mesh().triangles.get(source_face)?;
        if tri.iter().any(|&i| document.mesh().mask[i] > 0.001) {
            return None;
        }
        Some((p, n, source_face))
    }
    /// Sample the underlying surface colour, independent of lighting and group overlays.
    #[cfg(test)]
    pub(super) fn pick_colour(&self, point: Pos2) -> Option<[f32; 3]> {
        Some(self.sample_material(point)?.base_color)
    }
    /// Sample stored colour and scalar maps, before lights, exposure or overlays.
    pub(super) fn sample_material(&self, point: Pos2) -> Option<crate::sculpt::Material> {
        let (p, _, face) = self.pick_surface(point)?;
        let mesh = &self.geometry.mesh;
        let ids = mesh.triangles[face];
        let [a, b, c] = ids.map(|i| mesh.vertices[i]);
        let (u, v, w) = (b - a, c - a, p - a);
        let (uu, uv, vv, wu, wv) = (u.dot(u), u.dot(v), v.dot(v), w.dot(u), w.dot(v));
        let denominator = uu * vv - uv * uv;
        if denominator <= 1e-20 {
            return Some(mesh.material(ids[0]));
        }
        let y = ((vv * wu - uv * wv) / denominator).clamp(0., 1.);
        let z = ((uu * wv - uv * wu) / denominator).clamp(0., 1.);
        let x = (1. - y - z).max(0.);
        let total = x + y + z;
        let weights = [x / total, y / total, z / total];
        let mut material = crate::sculpt::Material::blend(
            ids.into_iter()
                .zip(weights)
                .map(|(i, weight)| (mesh.material(i), weight)),
        );
        let corners = self.geometry.uv_corners[face];
        if corners[0][2] > 0.5 {
            let uv =
                std::array::from_fn(|c| corners.iter().zip(weights).map(|(p, w)| p[c] * w).sum());
            let maps = corners.map(|corner| self.geometry.sample_texture(corner[3] as usize, uv));
            for c in 0..3 {
                material.base_color[c] =
                    material.base_color[c] * (1. - maps[0][3]) + maps[0][c] * maps[0][3];
            }
            material.roughness =
                (material.roughness * (1. - maps[1][3]) + maps[1][0] * maps[1][3]).clamp(0., 1.);
            material.metallic =
                (material.metallic * (1. - maps[2][3]) + maps[2][0] * maps[2][3]).clamp(0., 1.);
            let emission = self.geometry.sample_texture(corners[1][2] as usize, uv);
            for c in 0..3 {
                material.emission[c] =
                    material.emission[c] * material.emission_strength * (1. - emission[3])
                        + emission[c] * emission[3];
            }
            material.emission_strength = 1.;
            let opacity = self.geometry.sample_texture(corners[2][2] as usize, uv);
            material.opacity = material.opacity * (1. - opacity[3]) + opacity[0] * opacity[3];
        }
        Some(material)
    }
    pub(super) fn pick_face(&self, point: Pos2) -> Option<usize> {
        let (_, _, face) = self.component_hit(point)?;
        (self.geometry.owners[face] == self.active).then_some(self.geometry.source_faces[face])
    }
    pub fn pick_polygroup(&self, point: Pos2, document: &Document) -> Option<usize> {
        let (_, _, face) = self.pick_surface(point)?;
        if self.geometry.owners[face] != self.active {
            return None;
        }
        Some(
            document
                .mesh()
                .polygroups
                .get(self.geometry.source_faces[face])
                .copied()
                .unwrap_or(0),
        )
    }
    pub fn pick(&self, point: Pos2) -> Option<(Vec3, Vec3)> {
        let (p, n, face) = self.component_hit(point)?;
        (self.geometry.owners[face] == self.active).then_some((p, n))
    }
}
fn pick_surface(scene: &Scene, faces: &[(usize, f32)], point: Pos2) -> Option<(Vec3, Vec3, usize)> {
    pick_faces(scene, faces.iter().map(|f| f.0), point)
}
fn pick_faces(
    scene: &Scene,
    faces: impl Iterator<Item = usize>,
    point: Pos2,
) -> Option<(Vec3, Vec3, usize)> {
    let geometry = &scene.geometry;
    let positions = &scene.positions;
    let view = scene.view;
    let ray = scene.ray(point);
    let vertices = &geometry.mesh.vertices;
    let triangles = &geometry.mesh.triangles;
    let mut hit = None;
    let mut depth = f32::NEG_INFINITY;
    for fi in faces {
        let t = triangles[fi];
        if scene.eye_distance > 0. {
            let [a, b, c] = t.map(|i| vertices[i]);
            let e1 = b - a;
            let e2 = c - a;
            let h = ray.1.cross(e2);
            let det = e1.dot(h);
            if det <= 1e-10 {
                continue;
            }
            let offset = ray.0 - a;
            let u = offset.dot(h) / det;
            let q = offset.cross(e1);
            let v = ray.1.dot(q) / det;
            if u < 0. || v < 0. || u + v > 1. {
                continue;
            }
            let p = a * (1. - u - v) + b * u + c * v;
            if !scene.visible_depth(p) {
                continue;
            }
            let z = p.dot(view);
            if z > depth {
                depth = z;
                let normals =
                    geometry.shading.triangles[fi].map(|i| geometry.shading.vertices[i].1);
                hit = Some((
                    p,
                    (normals[0] * (1. - u - v) + normals[1] * u + normals[2] * v).norm(),
                    fi,
                ));
            }
            continue;
        }
        let a = positions[t[0]];
        let b = positions[t[1]];
        let c = positions[t[2]];
        if point.x < a.x.min(b.x).min(c.x)
            || point.x > a.x.max(b.x).max(c.x)
            || point.y < a.y.min(b.y).min(c.y)
            || point.y > a.y.max(b.y).max(c.y)
        {
            continue;
        }
        let v0 = positions[t[1]] - a;
        let v1 = positions[t[2]] - a;
        let v2 = point - a;
        let det = v0.x * v1.y - v0.y * v1.x;
        if det.abs() < 1e-7 {
            continue;
        }
        let u = (v2.x * v1.y - v2.y * v1.x) / det;
        let v = (v0.x * v2.y - v0.y * v2.x) / det;
        if u >= 0. && v >= 0. && u + v <= 1. {
            let p = vertices[t[0]] * (1. - u - v) + vertices[t[1]] * u + vertices[t[2]] * v;
            let z = p.dot(view);
            if z > depth {
                depth = z;
                let normals =
                    geometry.shading.triangles[fi].map(|i| geometry.shading.vertices[i].1);
                hit = Some((
                    p,
                    (normals[0] * (1. - u - v) + normals[1] * u + normals[2] * v).norm(),
                    fi,
                ));
            }
        }
    }
    hit
}

impl Scene {
    pub(super) fn pick_topology(&self, p: Pos2, xray: bool) -> Option<(Vec3, usize)> {
        let (hit, _, face) = pick_faces(
            self,
            self.face_candidates(egui::Rect::from_min_max(p, p))
                .map(|f| f.0)
                .filter(|&f| self.geometry.owners[f] == self.active),
            p,
        )?;
        if !xray
            && self
                .component_surface(p)
                .is_some_and(|(front, _)| (front - hit).len() * self.scale_at(hit) > 12.)
        {
            return None;
        }
        Some((hit, self.geometry.source_faces[face]))
    }
    pub(super) fn pick_reference(
        &self,
        point: Pos2,
        doc: &Document,
        target: Option<u64>,
    ) -> Option<(Vec3, Vec3)> {
        let (p, n, _) = pick_faces(
            self,
            self.face_candidates(egui::Rect::from_min_max(point, point))
                .map(|f| f.0)
                .filter(|&f| {
                    let owner = self.geometry.owners[f];
                    owner != self.active
                        && doc.model(owner).is_some_and(|m| {
                            m.metadata.visible && target.is_none_or(|id| m.metadata.model_id == id)
                        })
                }),
            point,
        )?;
        Some((p, n))
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{Transform, Vec3};
    #[test]
    fn reusable_object_picking_ignores_copies_but_respects_occlusion_masks_and_visibility() {
        use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Submodel, instances::*};
        let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
        plane.divisions = [1; 3];
        let mut doc = Document::default();
        doc.replace_geometry(Geometry::new(plane.mesh().unwrap()))
            .unwrap();
        let piece = doc.instance_piece(0).unwrap();
        let mut array = Array::new(piece);
        array.count = 1;
        array.center.2 = 4.;
        doc.preview_instance_set(Set {
            id: 1,
            name: "Foreground copy".into(),
            visible: true,
            layout: Layout::Array(array),
            adjustments: Vec::new(),
        })
        .unwrap();
        doc.apply_instance_preview().unwrap();
        let view = scene(&doc);
        let point = view.project(Vec3::default());
        assert_eq!(view.pick_model(point).unwrap().0, 1);
        assert!(view.pick_object_target(point, &doc).unwrap().0.2.abs() < 1e-5);
        let mut g = doc.geometry_snapshot();
        let mut blocker = g.mesh.clone();
        for p in &mut blocker.vertices {
            p.2 += 2.;
        }
        g.submodels.push(Submodel {
            name: "Occluder".into(),
            metadata: Default::default(),
            mesh: blocker,
            mesh_settings: Default::default(),
        });
        doc.replace_geometry(g.clone()).unwrap();
        assert!(scene(&doc).pick_object_target(point, &doc).is_none());
        g.submodels[0].metadata.visible = false;
        doc.replace_geometry(g.clone()).unwrap();
        assert!(scene(&doc).pick_object_target(point, &doc).is_some());
        g.mesh.mask.fill(1.);
        doc.replace_geometry(g.clone()).unwrap();
        assert!(scene(&doc).pick_object_target(point, &doc).is_none());
        g.mesh.mask.fill(0.);
        g.mesh.hidden_faces = vec![true; g.mesh.triangles.len()];
        doc.replace_geometry(g).unwrap();
        assert!(scene(&doc).pick_object_target(point, &doc).is_none());
    }
    #[test]
    fn reusable_path_bent_joined_display_and_picking_use_generated_surface() {
        use crate::sculpt::{
            Geometry, Primitive, PrimitiveKind,
            instances::*,
            paths::{PathMode, PathPoint},
        };
        let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
        cube.divisions = [8, 1, 1];
        let mut mesh = cube.mesh().unwrap();
        for p in &mut mesh.vertices {
            *p = *p * 0.05;
        }
        let mut geometry = Geometry::new(mesh);
        geometry.scene.active_metadata.visible = false;
        let mut doc = Document::default();
        doc.replace_geometry(geometry).unwrap();
        let path = doc
            .create_path(
                "Arc".into(),
                PathMode::Free,
                vec![Vec3(-1., 0., 0.), Vec3(0., 0.6, 0.), Vec3(1., 0., 0.)]
                    .into_iter()
                    .map(|position| PathPoint {
                        position,
                        normal: axis(2),
                    })
                    .collect(),
                false,
                1.,
            )
            .unwrap();
        let piece = doc.instance_piece(0).unwrap();
        doc.preview_instance_set(Set {
            id: 1,
            name: "Joined arc".into(),
            visible: true,
            adjustments: Vec::new(),
            layout: Layout::Path(PathAssembly {
                regions: None,
                path,
                start: None,
                middle: piece,
                end: None,
                count: 5,
                spacing: 1.,
                fit_count: true,
                twist: 0.,
                twist_profile: Default::default(),
                reflected_section: false,
                tube_mirror: None,
                tube_ends: Default::default(),
                scale: 1.,
                bend: true,
                fit_sections: true,
                join: JoinMode::Weld,
                join_distance: 0.05,
                thickness: Default::default(),
            }),
        })
        .unwrap();
        doc.apply_instance_preview().unwrap();
        let resolved = doc.instance_placements().unwrap();
        let generated = &resolved.meshes[&(1, 0)];
        let view = scene(&doc);
        assert_eq!(*view.geometry.mesh.vertices, generated.vertices);
        let face = generated
            .triangles
            .iter()
            .find(|t| t.iter().all(|&i| generated.vertices[i].2 > 0.04))
            .unwrap();
        let p = face
            .iter()
            .map(|&i| generated.vertices[i])
            .fold(Vec3::default(), |a, b| a + b)
            * (1. / 3.);
        let (owner, hit, _) = view.pick_model(view.project(p)).unwrap();
        assert_eq!(owner, 1);
        assert!((hit - p).len() < 1e-4);
        assert!(doc.select_instance_owner(owner));
        assert_eq!(doc.selected_instance, Some((1, 0)));
    }
    #[test]
    fn reusable_instances_render_pick_and_share_saved_source() {
        use crate::sculpt::{Geometry, Primitive, PrimitiveKind, instances::*};
        let mut doc = Document::default();
        let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
        cube.divisions = [3; 3];
        let mut mesh = cube.mesh().unwrap();
        for v in &mut mesh.vertices {
            *v = *v * 0.03;
        }
        let source_faces = mesh.triangles.len();
        doc.replace_geometry(Geometry::new(mesh)).unwrap();
        let piece = doc.instance_piece(0).unwrap();
        let mut array = Array::new(piece);
        array.kind = ArrayKind::Grid;
        array.count = 128;
        array.columns = 16;
        array.spacing = Vec3(0.12, 0.12, 0.);
        array.center = Vec3(-0.9, -0.42, 0.);
        doc.preview_instance_set(Set {
            id: 1,
            name: "Grid".into(),
            visible: true,
            layout: Layout::Array(array),
            adjustments: Vec::new(),
        })
        .unwrap();
        doc.apply_instance_preview().unwrap();
        let bytes = serde_json::to_vec(&doc.project()).unwrap().len();
        let start = std::time::Instant::now();
        let view = scene(&doc);
        let prepared = start.elapsed();
        assert_eq!(view.geometry.mesh.triangles.len(), source_faces * 129);
        let placement = doc.instance_placements().unwrap().last().unwrap().2;
        let point = view.project(placement.transform.origin);
        let start = std::time::Instant::now();
        let hit = view.pick_model(point).unwrap();
        let cold = start.elapsed();
        assert_eq!(hit.0, 128);
        assert!(doc.select_instance_owner(hit.0));
        assert_eq!(doc.selected_instance, Some((1, 127)));
        assert!(view.instance_bounds(hit.0).contains(point));
        assert!(!view.instance_bounds(hit.0 - 1).contains(point));
        assert!(doc.project().submodels.is_empty());
        eprintln!(
            "128 instances: {source_faces} source triangles, {} display triangles, {bytes} saved bytes, prepare {prepared:?}, cold pick {cold:?}",
            view.geometry.mesh.triangles.len()
        );
        let mut edited = doc.geometry_snapshot();
        for v in &mut edited.mesh.vertices {
            v.2 += 0.02;
        }
        doc.replace_geometry(edited).unwrap();
        let updated = scene(&doc);
        let hit_after = updated.pick_model(point).unwrap();
        assert!((hit_after.1.2 - hit.1.2 - 0.02).abs() < 1e-4);
    }
    #[test]
    fn layered_array_picking_matches_the_baked_surface_after_nested_xyz_scale() {
        use crate::sculpt::{Geometry, Primitive, PrimitiveKind, instances::*};
        let mut doc = Document::default();
        let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
        cube.divisions = [1; 3];
        let mut mesh = cube.mesh().unwrap();
        for v in &mut mesh.vertices {
            *v = *v * 0.12;
        }
        let mut g = Geometry::new(mesh);
        g.scene.active_metadata.visible = false;
        doc.replace_geometry(g).unwrap();
        let mut a = Array::new(doc.instance_piece(0).unwrap());
        a.count = 2;
        a.spacing = Vec3(0.52, 0., 0.);
        a.rotation = Vec3(20., 16., 10.);
        a.size = Vec3(0.6, 1.4, 1.);
        a.center = Vec3(-0.3, -0.28, 0.);
        let mut l = ArrayLayer::repeat();
        l.spacing = Vec3(0., 0.55, 0.);
        l.step_scale = Vec3(1.2, 0.8, 1.5);
        l.step_rotation = Vec3(-12., 15., 28.);
        a.layers.push(l);
        doc.preview_instance_set(Set {
            id: 1,
            name: "Nested".into(),
            visible: true,
            layout: Layout::Array(a),
            adjustments: Vec::new(),
        })
        .unwrap();
        doc.apply_instance_preview().unwrap();
        let last = doc.instance_placements().unwrap()[3].2;
        let baked = last.mesh(doc.mesh()).unwrap();
        let view = scene(&doc);
        assert!(view.geometry.mesh.vertices.ends_with(&baked.vertices));
        let front = baked
            .triangles
            .iter()
            .map(|t| {
                t.iter()
                    .fold(Vec3::default(), |acc, &v| acc + baked.vertices[v])
                    * (1. / 3.)
            })
            .max_by(|a, b| a.dot(view.view).total_cmp(&b.dot(view.view)))
            .unwrap();
        let (owner, hit, _) = view.pick_model(view.project(front)).unwrap();
        assert!((hit - front).len() < 1e-4, "{hit:?} != {front:?}");
        assert!(doc.select_instance_owner(owner));
        assert_eq!(doc.selected_instance, Some((1, 3)));
    }
    fn wire_shapes(
        document: &Document,
        mode: super::super::WireMode,
        triangles: bool,
    ) -> Vec<egui::epaint::ClippedShape> {
        scoped_wire_shapes(document, mode, triangles, false)
    }
    fn scoped_wire_shapes(
        document: &Document,
        mode: super::super::WireMode,
        triangles: bool,
        active_only: bool,
    ) -> Vec<egui::epaint::ClippedShape> {
        let context = egui::Context::default();
        super::super::set_wire_active_only(&context, active_only);
        context
            .run(egui::RawInput::default(), |ctx| {
                Scene::paint(
                    &ctx.layer_painter(egui::LayerId::background()),
                    egui::Rect::from_min_size(Pos2::ZERO, egui::Vec2::splat(800.)),
                    document,
                    &Camera::default(),
                    true,
                    mode,
                    triangles,
                );
            })
            .shapes
    }
    fn line_count(shapes: &[egui::epaint::ClippedShape]) -> usize {
        shapes
            .iter()
            .filter(|s| matches!(s.shape, egui::Shape::LineSegment { .. }))
            .count()
    }
    #[test]
    fn wire_scope_modes_hide_occluded_edges_and_transparency_removes_surfaces() {
        use super::super::WireMode;
        use crate::sculpt::{Geometry, Primitive, PrimitiveKind};
        let mut p = Primitive::for_kind(PrimitiveKind::Plane);
        p.divisions = [1; 3];
        let mut document = Document::default();
        document
            .replace_geometry(Geometry::new(p.mesh().unwrap()))
            .unwrap();
        assert_eq!(
            line_count(&wire_shapes(&document, WireMode::Front, false)),
            4
        );
        assert_eq!(
            line_count(&wire_shapes(&document, WireMode::Front, true)),
            5
        );
        document.duplicate_model(false).unwrap();
        document
            .apply_transform(
                Transform {
                    translation: Vec3(0., 0., 2.),
                    scale: Vec3(1.2, 1.2, 1.2),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        document.end_stroke();
        let front = wire_shapes(&document, WireMode::Front, false);
        let visible = wire_shapes(&document, WireMode::Visible, false);
        for mode in [WireMode::Visible, WireMode::Front, WireMode::Transparent] {
            let scoped = scoped_wire_shapes(&document, mode, false, true);
            assert_eq!(line_count(&scoped), 4);
            let filled = scoped
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Mesh(m) => Some(m.indices.len()),
                    _ => None,
                })
                .sum::<usize>();
            assert_eq!(filled, if mode == WireMode::Transparent { 6 } else { 12 });
        }
        assert_eq!(line_count(&front), 8);
        assert_eq!(line_count(&visible), 4);
        let transparent = wire_shapes(&document, WireMode::Transparent, false);
        assert_eq!(line_count(&transparent), 8);
        assert!(
            !transparent
                .iter()
                .any(|s| matches!(s.shape, egui::Shape::Mesh(_)))
        );
        let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
        cube.divisions = [1; 3];
        document
            .replace_geometry(Geometry::new(cube.mesh().unwrap()))
            .unwrap();
        assert!(
            line_count(&wire_shapes(&document, WireMode::Transparent, false))
                > line_count(&wire_shapes(&document, WireMode::Front, false))
        );
    }
    #[test]
    fn hiding_a_polygroup_removes_picking_and_wire_edges_without_changing_mesh() {
        let mut d = Document::default();
        let original = d.mesh().clone();
        assert!(scene(&d).pick(egui::pos2(400., 400.)).is_some());
        d.set_vertex_group_visible(0, false).unwrap();
        let hidden = scene(&d);
        assert!(hidden.geometry.mesh.triangles.is_empty());
        assert!(hidden.pick(egui::pos2(400., 400.)).is_none());
        assert!(hidden.pick_model(egui::pos2(400., 400.)).is_none());
        assert_eq!(
            line_count(&wire_shapes(&d, super::super::WireMode::Transparent, true)),
            0
        );
        assert_eq!(d.mesh().vertices, original.vertices);
        assert_eq!(d.mesh().triangles, original.triangles);
        d.set_vertex_group_visible(0, true).unwrap();
        assert!(scene(&d).pick(egui::pos2(400., 400.)).is_some());
    }
    #[test]
    fn rectangle_visibility_filters_faces_picking_and_quad_wire_edges() {
        let mut plane = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Plane);
        plane.divisions = [2, 1, 1];
        let mut d = Document::default();
        d.replace_geometry(crate::sculpt::Geometry::new(plane.mesh().unwrap()))
            .unwrap();
        d.select_face_region(|p| p.0 > 0., true).unwrap();
        let view = scene(&d);
        assert_eq!(view.geometry.mesh.triangles.len(), 2);
        assert_eq!(view.geometry.mesh.quads.len(), 1);
        let left = view.project(Vec3(-0.25, 0., 0.));
        let right = view.project(Vec3(0.25, 0., 0.));
        assert!(view.pick(left).is_some());
        assert!(view.pick(right).is_none());
        assert_eq!(view.pick_polygroup(left, &d), Some(0));
        assert_eq!(
            line_count(&wire_shapes(&d, super::super::WireMode::Transparent, false)),
            4
        );
        d.show_all_faces().unwrap();
        assert!(scene(&d).pick(right).is_some());
    }
    fn scene(document: &Document) -> Scene {
        let context = egui::Context::default();
        let mut scene = None;
        let _ = context.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            scene = Some(Scene::paint(
                &painter,
                egui::Rect::from_min_size(Pos2::ZERO, egui::Vec2::splat(800.)),
                document,
                &Camera::default(),
                false,
                super::super::WireMode::Visible,
                false,
            ));
        });
        scene.unwrap()
    }
    #[test]
    fn material_sampler_interpolates_surface_colours_without_display_shading() {
        use crate::sculpt::{Geometry, Material, Primitive, PrimitiveKind};
        let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
        plane.divisions = [2, 2, 1];
        let mut mesh = plane.mesh().unwrap();
        mesh.materials = mesh
            .vertices
            .iter()
            .map(|p| Material {
                base_color: [(p.0 + 1.) * 0.5, 0.2, 0.4],
                ..Default::default()
            })
            .collect();
        mesh.mask.fill(1.);
        let mut d = Document::default();
        d.replace_geometry(Geometry::new(mesh)).unwrap();
        let view = scene(&d);
        let p = Vec3(0.25, 0., 0.);
        let sampled = view.pick_colour(view.project(p)).unwrap();
        for (a, b) in sampled.into_iter().zip([0.625, 0.2, 0.4]) {
            assert!((a - b).abs() < 1e-5);
        }
        d.select_face_region(|_| true, true).unwrap();
        assert!(scene(&d).pick_colour(view.project(p)).is_none());
    }
    #[test]
    fn sampler_filters_hdr_colour_by_coverage_and_reads_scalar_maps() {
        use crate::sculpt::{
            Geometry, Material, Primitive, PrimitiveKind,
            texture::{Channel, Precision, Texture},
        };
        let material = Material {
            base_color: [0.2, 0.3, 0.4],
            roughness: 0.8,
            metallic: 0.1,
            ..Default::default()
        };
        let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
        mesh.materials = vec![material.clone(); mesh.vertices.len()];
        mesh.mask.fill(1.);
        mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
        mesh.uv.corners.fill([[0.5, 0.5]; 3]);
        for channel in Channel::ALL {
            let mut texture =
                Texture::new_with_precision(channel, 16, &material, Precision::Float32).unwrap();
            for i in 0..256 {
                let value = match channel {
                    Channel::Color if i % 16 < 8 => [2., 0., 0., 1.],
                    Channel::Color => [0., 0., 10., 0.],
                    Channel::Roughness => [0.25, 0.25, 0.25, 0.5],
                    Channel::Metallic => [0.75, 0.75, 0.75, 1.],
                    Channel::Emission => [1., 0., 0., 1.],
                    Channel::Opacity => [0., 0., 0., 1.],
                };
                texture.pixels.set_pixel(i, value);
            }
            mesh.uv.textures.push(texture);
        }
        let mut document = Document::default();
        document.replace_geometry(Geometry::new(mesh)).unwrap();
        let view = scene(&document);
        let sample = view
            .sample_material(view.project(Vec3(0.1, 0.1, 0.)))
            .unwrap();
        for (actual, expected) in sample.base_color.into_iter().zip([1.1, 0.15, 0.2]) {
            assert!((actual - expected).abs() < 1e-5, "{actual} != {expected}");
        }
        assert!((sample.roughness - 0.525).abs() < 1e-5);
        assert!((sample.metallic - 0.75).abs() < 1e-5);
    }
    #[test]
    fn surface_cursor_renders_on_clay_and_falls_back_off_surface() {
        let document = Document::default();
        let view = scene(&document);
        let context = egui::Context::default();
        let mut brush = crate::sculpt::Brush::new(crate::sculpt::Kind::Standard);
        brush.inner_radius = 0.5;
        let output = context.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            assert!(view.brush_cursor(&painter, view.center, 60., &brush, Color32::WHITE));
            assert!(!view.brush_cursor(
                &painter,
                Pos2::new(-1000., -1000.),
                60.,
                &brush,
                Color32::WHITE
            ));
        });
        assert!(
            output
                .shapes
                .iter()
                .any(|s| matches!(s.shape, egui::Shape::Mesh(_)))
        );
        assert!(
            output
                .shapes
                .iter()
                .any(|s| matches!(s.shape, egui::Shape::Path(_)))
        );
    }
    #[test]
    fn xray_brush_skips_only_inactive_references() {
        let mut doc = Document::default();
        for z in [1., 2.] {
            doc.duplicate_model(false).unwrap();
            doc.apply_transform(
                Transform {
                    translation: Vec3(0., 0., z),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
            doc.end_stroke();
        }
        doc.select_submodel(2).unwrap();
        doc.toggle_xray(Some(0));
        let blocked = scene(&doc);
        assert_eq!(blocked.brush_owner(blocked.center).unwrap().0, 1);
        assert!(blocked.pick_brush(blocked.center).is_none());
        doc.toggle_xray(Some(1));
        let view = scene(&doc);
        assert_eq!(view.pick_model(view.center).unwrap().0, 0);
        assert_eq!(view.brush_owner(view.center).unwrap().0, 2);
        let grid = footprint::Footprint::new(&view, view.center, 20.);
        let hit = grid.pick(&view, grid.points.len() / 2).unwrap();
        assert_eq!(view.geometry.owners[hit.2], 2);
    }

    #[test]
    fn inactive_foreground_occludes_active_picks_and_hidden_models_disappear() {
        let mut document = Document::default();
        document.duplicate_model(false).unwrap();
        document
            .apply_transform(
                Transform {
                    translation: Vec3(0., 0., 2.),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        document.end_stroke();
        document.select_submodel(1).unwrap();
        let view = scene(&document);
        assert_eq!(view.pick_model(view.center).unwrap().0, 0);
        assert!(view.pick(view.center).is_none());
        let model = document.model(0).unwrap();
        let name = model.name.to_string();
        let mut metadata = model.metadata.clone();
        metadata.visible = false;
        document.set_model_metadata(0, name, metadata).unwrap();
        let view = scene(&document);
        assert_eq!(view.geometry.owners.len(), document.mesh().triangles.len());
        assert!(view.pick(view.center).is_some());
    }
    #[test]
    fn inactive_display_uses_lowest_level_without_changing_stored_detail() {
        let mut document = Document::default();
        let coarse_count = document.mesh().triangles.len();
        let mut geometry = document.geometry_snapshot();
        geometry.subdivide().unwrap();
        document.replace_geometry(geometry).unwrap();
        document.duplicate_model(false).unwrap();
        let original = document.geometry_snapshot();
        let view = scene(&document);
        assert_eq!(view.geometry.owners.len(), coarse_count * 5);
        assert_eq!(
            view.active_faces().len(),
            view.all_faces
                .iter()
                .filter(|(i, _)| view.geometry.owners[*i] == 0)
                .count()
        );
        assert_eq!(document.geometry_snapshot(), original);
    }
    #[test]
    fn active_face_view_preserves_order_across_visibility_and_model_changes() {
        fn check(document: &Document, shared: bool) {
            let display = Arc::new(DisplayMesh::new(document));
            for perspective in [false, true] {
                for sort in [false, true] {
                    let scene = Scene::from_geometry(
                        egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 600.)),
                        &Camera {
                            yaw: 0.4,
                            pitch: -0.2,
                            perspective,
                            ..Default::default()
                        },
                        display.clone(),
                        sort,
                    );
                    let expected: Vec<_> = scene
                        .all_faces
                        .iter()
                        .copied()
                        .filter(|(i, _)| scene.geometry.owners[*i] == document.active_model_index())
                        .collect();
                    assert_eq!(scene.active_faces(), expected.as_slice());
                    assert_eq!(scene.active_faces.is_none(), shared);
                    if shared {
                        assert!(std::ptr::eq(
                            scene.active_faces(),
                            scene.all_faces.as_slice()
                        ));
                    }
                }
            }
        }
        fn visible(document: &mut Document, index: usize, visible: bool) {
            let model = document.model(index).unwrap();
            let name = model.name.to_string();
            let mut metadata = model.metadata.clone();
            metadata.visible = visible;
            document.set_model_metadata(index, name, metadata).unwrap();
        }
        let mut document = Document::default();
        check(&document, true);
        let mut geometry = document.geometry_snapshot();
        geometry.mesh.hidden_faces = geometry
            .mesh
            .triangles
            .iter()
            .map(|t| t.iter().all(|&i| geometry.mesh.vertices[i].0 > 0.1))
            .collect();
        assert!(geometry.mesh.has_hidden_faces());
        document.replace_geometry(geometry).unwrap();
        check(&document, true);
        let retained = scene(&document);
        let retained_faces = retained.active_faces().to_vec();
        document.duplicate_model(false).unwrap();
        check(&document, false);
        document.select_submodel(1).unwrap();
        check(&document, false);
        visible(&mut document, 0, false);
        check(&document, true); // Active model need not be model zero.
        visible(&mut document, 1, false);
        check(&document, true); // Empty visible scene.
        visible(&mut document, 0, true);
        check(&document, false); // Hidden active model has no active faces.
        assert_eq!(retained.active_faces(), retained_faces);
    }
}
