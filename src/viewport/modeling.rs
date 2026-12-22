//! Pen-friendly component targeting and transactional extrusion previews.
use super::*;
use crate::sculpt::{Extrusion, LoopCut, Mesh, ModelingSymmetry, Symmetry};
use std::collections::{BTreeMap, BTreeSet};
/// Input for one preview frame. Only a live snap can survive suspension.
pub(super) enum PreviewInput {
    Active,
    Suspended,
    Cancel,
}

mod edit;
pub(super) mod manual_projection;
pub(crate) use manual_projection::Projection;
mod extrude_snapping;
mod move_snapping;
pub(crate) use move_snapping::MoveSnap;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod invariant_tests;
mod selection;
mod selection_growth;
mod snapping;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod wire_tests;
pub(crate) use snapping::SnapTarget;
mod transform;
use edit::EditDrag;
use selection::SelectionDrag;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ComponentMode {
    #[default]
    Face,
    Edge,
    Vertex,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum ModelTool {
    #[default]
    Select,
    Extrude,
    LoopCut,
    Move,
    Rotate,
    Scale,
    Inset,
    Bevel,
    Fuse,
    CutCell,
    Slide,
    EdgeExtrude,
    EdgeSplit,
    EdgeCollapse,
    PointExtrude,
    PointSplit,
    EdgeChamfer,
    EdgeBevel,
    VertexChamfer,
    VertexBevel,
    FacePoint,
    FaceSplit,
    Delete,
    SurfaceSlide,
    FaceChamfer,
}
impl ModelTool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Extrude => "Extrude",
            Self::LoopCut => "Loop cut",
            Self::Move => "Move",
            Self::Rotate => "Rotate",
            Self::Scale => "Scale",
            Self::Inset => "Inset",
            Self::Bevel => "Bevel boundary",
            Self::Fuse => "Extrude and fuse",
            Self::CutCell => "Cut one cell",
            Self::Slide => "Slide loop",
            Self::EdgeExtrude => "Extrude edge",
            Self::EdgeSplit => "Split edge",
            Self::EdgeCollapse => "Collapse edge",
            Self::PointExtrude => "Extrude point",
            Self::PointSplit => "Split point",
            Self::EdgeChamfer => "Chamfer edges",
            Self::EdgeBevel => "Bevel edges",
            Self::VertexChamfer => "Chamfer vertices",
            Self::VertexBevel => "Bevel vertices",
            Self::FacePoint => "Insert center point",
            Self::FaceSplit => "Split face",
            Self::Delete => "Delete components",
            Self::SurfaceSlide => "Slide components",
            Self::FaceChamfer => "Chamfer boundary",
        }
    }
    pub fn construction_kind(self) -> Option<crate::sculpt::ComponentBuild> {
        use crate::sculpt::ComponentBuild as B;
        Some(match self {
            Self::EdgeExtrude => B::EdgeExtrude,
            Self::EdgeSplit => B::EdgeSplit,
            Self::EdgeCollapse => B::EdgeCollapse,
            Self::PointExtrude => B::PointExtrude,
            Self::PointSplit => B::PointSplit,
            Self::FacePoint => B::FacePoint,
            Self::FaceSplit => B::FaceSplit,
            _ => return None,
        })
    }
    pub fn required_mode(self) -> Option<ComponentMode> {
        match self {
            Self::Extrude
            | Self::Inset
            | Self::Bevel
            | Self::FaceChamfer
            | Self::Fuse
            | Self::FacePoint
            | Self::FaceSplit => Some(ComponentMode::Face),
            Self::LoopCut
            | Self::Slide
            | Self::EdgeExtrude
            | Self::EdgeSplit
            | Self::EdgeCollapse
            | Self::EdgeChamfer
            | Self::EdgeBevel => Some(ComponentMode::Edge),
            Self::PointExtrude | Self::PointSplit | Self::VertexChamfer | Self::VertexBevel => {
                Some(ComponentMode::Vertex)
            }
            _ => None,
        }
    }
    pub fn supports_mode(self, mode: ComponentMode) -> bool {
        self.required_mode().is_none_or(|required| required == mode)
            && !(self == Self::CutCell && mode == ComponentMode::Vertex)
    }
    pub fn is_component_bevel(self) -> bool {
        matches!(
            self,
            Self::EdgeChamfer
                | Self::EdgeBevel
                | Self::VertexChamfer
                | Self::VertexBevel
                | Self::FaceChamfer
        )
    }
    pub fn rounded_bevel(self) -> bool {
        matches!(self, Self::EdgeBevel | Self::VertexBevel)
    }
    pub fn is_transform(self) -> bool {
        matches!(self, Self::Move | Self::Rotate | Self::Scale)
    }
    pub fn instant(self) -> bool {
        matches!(
            self,
            Self::FacePoint | Self::FaceSplit | Self::CutCell | Self::Delete
        )
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SelectionChange {
    #[default]
    Replace,
    Add,
    Remove,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SelectionSpan {
    #[default]
    Single,
    Loop,
    Ring,
    Connected,
    Flat,
    Group,
    Border,
}
impl SelectionSpan {
    pub const ALL: [Self; 7] = [
        Self::Single,
        Self::Loop,
        Self::Ring,
        Self::Connected,
        Self::Flat,
        Self::Group,
        Self::Border,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Single => "Individual",
            Self::Loop => "Loop",
            Self::Ring => "Parallel edges",
            Self::Connected => "Connected",
            Self::Flat => "Flat island",
            Self::Group => "Face group",
            Self::Border => "Open boundary",
        }
    }
    pub fn available(self, mode: ComponentMode) -> bool {
        match self {
            Self::Flat | Self::Group => mode == ComponentMode::Face,
            Self::Ring | Self::Border => mode == ComponentMode::Edge,
            Self::Loop => true,
            _ => true,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ModelAxis {
    #[default]
    X,
    Y,
    Z,
    Normal,
    Uniform,
}
impl ModelAxis {
    pub const ALL: [Self; 5] = [Self::X, Self::Y, Self::Z, Self::Normal, Self::Uniform];
    pub fn vector(self) -> Vec3 {
        match self {
            Self::X => Vec3(1., 0., 0.),
            Self::Y => Vec3(0., 1., 0.),
            _ => Vec3(0., 0., 1.),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ModelInteraction {
    #[default]
    Free,
    Gizmo,
    Axis,
}
impl ModelInteraction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Gizmo => "Gizmo",
            Self::Axis => "Axis / amount",
        }
    }
}
fn bridge_segments_default() -> u32 {
    1
}
fn legacy_interaction() -> ModelInteraction {
    ModelInteraction::Axis
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ModelConstruction {
    pub width: f32,
    pub round: bool,
    pub double_ring: bool,
    pub triangulate: bool,
    pub crease: bool,
    pub other_side: bool,
}
impl Default for ModelConstruction {
    fn default() -> Self {
        Self {
            width: 0.1,
            round: false,
            double_ring: false,
            triangulate: false,
            crease: false,
            other_side: false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ModelingOptions {
    #[serde(default)]
    pub projection: Projection,
    pub mode: ComponentMode,
    pub tool: ModelTool,
    pub change: SelectionChange,
    pub span: SelectionSpan,
    #[serde(default)]
    pub flat_angle: f32,
    #[serde(default)]
    pub loop_stop_angle: Option<f32>,
    #[serde(default)]
    pub erase_radius: f32,
    pub join: bool,
    pub loop_count: u32,
    #[serde(default = "bridge_segments_default")]
    pub bridge_segments: u32,
    pub axis: ModelAxis,
    #[serde(default = "legacy_interaction")]
    pub interaction: ModelInteraction,
    #[serde(default)]
    pub transform_direction: Vec3,
    pub amount: f32,
    pub protect_mask: bool,
    pub individual: bool,
    pub snap: f32,
    #[serde(default)]
    pub snap_target: SnapTarget,
    #[serde(default = "snapping::snap_radius_default")]
    pub snap_radius: f32,
    #[serde(default = "tap_repeat_default")]
    pub extrude_snap: bool,
    #[serde(default = "tap_repeat_default")]
    pub auto_weld: bool,
    #[serde(default = "snapping::snap_radius_default")]
    pub weld_distance: f32,
    #[serde(default)]
    pub move_snap: MoveSnap,
    #[serde(default)]
    pub new_group: bool,
    #[serde(default)]
    pub delete_keep_vertices: bool,
    #[serde(default = "bevel_segments_default")]
    pub bevel_segments: u32,
    #[serde(default = "bevel_follow_edge_loop_default")]
    pub bevel_follow_edge_loop: bool,
    #[serde(default)]
    pub construction: ModelConstruction,
    #[serde(default = "tap_repeat_default")]
    pub tap_repeat: bool,
    #[serde(default)]
    pub smooth_preview: bool,
}
fn bevel_segments_default() -> u32 {
    3
}
fn bevel_follow_edge_loop_default() -> bool {
    true
}
fn tap_repeat_default() -> bool {
    true
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Component {
    Face(usize),
    Edge([usize; 2]),
    Vertex(usize),
}
#[derive(Default)]
pub(crate) struct ModelingState {
    quad_points: Vec<(Vec3, Option<usize>)>,
    brush_start: Option<(Pos2, Vec3, usize)>,
    pub path_preview: Option<(Mesh, u64, u64, crate::sculpt::manual::Settings)>,
    pub projection: Projection,
    pub selected: BTreeSet<Component>,
    selection_history: selection_growth::SelectionHistory,
    pub revision: u64,
    selection_anchor: Option<Vec3>,
    pub requested_direction: Option<Vec3>,
    symmetry: Option<(Symmetry, Result<ModelingSymmetry, String>)>,
    drag: Option<ExtrudeDrag>,
    edit_drag: Option<EditDrag>,
    fuse_amount_preview: Option<FuseAmountPreview>,
    boundary_preview: Option<BoundaryPreview>,
    snap_preview: Option<snapping::SnapPreview>,
    selection_drag: Option<SelectionDrag>,
    loop_preview: Option<LoopPreview>,
    loop_drag: Option<LoopDrag>,
    pub requested_loop_count: Option<u32>,
    pub requested_amount: Option<f32>,
    pub last_edit: Option<ModelingOptions>,
    pub notice: Option<&'static str>,
    smooth: Option<(u64, Result<Mesh, String>)>,
}
struct BoundaryPreview {
    mesh: Mesh,
    show_opening: bool,
    summary: String,
    options: crate::sculpt::CapOptions,
    selected: BTreeSet<Component>,
    symmetry: Symmetry,
    protect: bool,
    new_group: bool,
    revision: u64,
}

struct FuseAmountPreview {
    options: ModelingOptions,
    selected: BTreeSet<Component>,
    result: edit::EditOutcome,
}
struct LoopPreview {
    projection: Projection,
    edge: [usize; 2],
    count: u32,
    position: f32,
    result: Result<LoopCut, String>,
}
struct LoopDrag {
    edge: [usize; 2],
    start: Pos2,
    start_parameter: Option<f32>,
    position: f32,
    count: u32,
    revision: u64,
    moved: bool,
}
struct ExtrudeDrag {
    detached: bool,
    start: Pos2,
    moved: bool,
    scale: f32,
    faces: Vec<usize>,
    revision: u64,
    distance: f32,
    join: bool,
    individual: bool,
    protect_mask: bool,
    result: Option<Result<Extrusion, String>>,
}
impl ModelingState {
    pub(super) fn modifier_handle(
        &self,
        document: &Document,
        scene: &Scene,
        options: Option<ModelingOptions>,
        point: Pos2,
        painter: &egui::Painter,
    ) -> bool {
        options.is_some_and(|options| {
            self.paint_transform_gizmo(
                document,
                scene,
                &painter.with_clip_rect(egui::Rect::NOTHING),
                options,
                Some(point),
            )
            .is_some()
        })
    }
    pub(crate) fn symmetry_error(&self) -> Option<&str> {
        self.symmetry
            .as_ref()
            .and_then(|(_, r)| r.as_ref().err())
            .map(String::as_str)
    }
    pub(super) fn set_detached(&mut self, detached: bool) {
        if let Some(drag) = &mut self.drag
            && drag.detached != detached
        {
            drag.detached = detached;
            drag.result = None;
        }
        if let Some(drag) = &mut self.edit_drag
            && drag.preview_options.tool == ModelTool::PointExtrude
            && drag.detached != detached
        {
            drag.detached = detached;
            drag.result = None;
        }
    }
    pub fn sync(&mut self, document: &Document) {
        if self.revision != document.display_revision() {
            self.quad_points.clear();
            self.brush_start = None;
            self.path_preview = None;
            self.symmetry = None;
            self.smooth = None;
            self.selected.clear();
            self.selection_history = Default::default();
            self.selection_anchor = None;
            self.selection_drag = None;
            self.drag = None;
            self.edit_drag = None;
            self.fuse_amount_preview = None;
            self.cancel_boundary();
            self.snap_preview = None;
            self.loop_drag = None;
            self.loop_preview = None;
            self.revision = document.display_revision();
        }
    }
    /// Attribute-only edits retain component indices; refresh derived previews without losing selection.
    pub(crate) fn accept_attribute_revision(&mut self, document: &Document) {
        self.revision = document.display_revision();
        self.symmetry = None;
        self.smooth = None;
    }
    pub fn cancel(&mut self) {
        self.quad_points.clear();
        self.brush_start = None;
        self.path_preview = None;
        self.selection_drag = None;
        self.smooth = None;
        self.drag = None;
        self.edit_drag = None;
        self.fuse_amount_preview = None;
        self.cancel_boundary();
        self.snap_preview = None;
        self.loop_drag = None;
        self.loop_preview = None;
    }
    pub fn dragging(&self) -> bool {
        self.edit_drag.is_some()
            || self.drag.is_some()
            || self.loop_drag.is_some()
            || self.selection_drag.is_some()
    }
    pub fn selected_vertices(&self, mesh: &Mesh) -> Vec<usize> {
        let faces = mesh.polygons();
        self.selected
            .iter()
            .flat_map(|c| match *c {
                Component::Face(i) => faces.get(i).map(|p| p.vertices.clone()).unwrap_or_default(),
                Component::Edge(e) => e.to_vec(),
                Component::Vertex(v) => vec![v],
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn selected_faces(&self) -> Vec<usize> {
        self.selected
            .iter()
            .filter_map(|c| match c {
                Component::Face(face) => Some(*face),
                _ => None,
            })
            .collect()
    }
    pub(crate) fn fuse_contact_preview(&self) -> Option<&crate::sculpt::FusePreview> {
        self.edit_drag
            .as_ref()
            .and_then(|d| d.result.as_ref()?.as_ref().ok())
            .or_else(|| self.fuse_amount_preview.as_ref().map(|p| &p.result))
            .map(|r| &r.fuse)
    }
    pub fn preview_amount(&self) -> Option<f32> {
        self.edit_drag.as_ref().map(|drag| drag.amount)
    }
    pub fn preview(&self) -> Option<&Mesh> {
        if let Some(preview) = &self.boundary_preview {
            return (!preview.show_opening).then_some(&preview.mesh);
        }
        if let Some(preview) = &self.snap_preview {
            return preview.mesh();
        }
        if let Some(drag) = &self.edit_drag {
            return drag
                .result
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .map(|r| &r.mesh);
        }
        if let Some(preview) = &self.fuse_amount_preview {
            return Some(&preview.result.mesh);
        }
        if self.drag.is_none() {
            return self.smooth.as_ref().and_then(|(_, r)| r.as_ref().ok());
        }
        self.drag
            .as_ref()?
            .result
            .as_ref()?
            .as_ref()
            .ok()
            .map(|r| &r.mesh)
    }
    pub(super) fn update_preview(
        &mut self,
        document: &Document,
        point: Option<Pos2>,
        options: Option<ModelingOptions>,
        input: PreviewInput,
    ) {
        self.sync(document);
        let options = match (input, options) {
            (PreviewInput::Active, Some(options)) => options,
            (PreviewInput::Suspended, Some(options)) if self.snap_active() => {
                self.sync_snap(document, options);
                return;
            }
            _ => {
                self.cancel();
                return;
            }
        };
        if self
            .symmetry
            .as_ref()
            .is_none_or(|(settings, _)| settings != document.symmetry())
        {
            // A newly built boundary preview already validated the current symmetry.
            let boundary_preview = self.boundary_preview.take();
            let path = self.path_preview.take();
            self.cancel();
            self.path_preview = path;
            self.boundary_preview = boundary_preview;
            self.symmetry = Some((
                document.symmetry().clone(),
                ModelingSymmetry::new(document.mesh(), document.symmetry()),
            ));
            if let Some((_, Ok(symmetry))) = &self.symmetry {
                self.selected = self
                    .selected
                    .iter()
                    .flat_map(|c| match *c {
                        Component::Face(f) => symmetry
                            .face_copies(f)
                            .into_iter()
                            .map(Component::Face)
                            .collect::<Vec<_>>(),
                        Component::Vertex(v) => symmetry
                            .vertex_copies(v)
                            .into_iter()
                            .map(Component::Vertex)
                            .collect(),
                        Component::Edge(e) => symmetry
                            .edge_copies(e)
                            .into_iter()
                            .map(|[a, b]| Component::Edge([a.min(b), a.max(b)]))
                            .collect(),
                    })
                    .collect();
            }
        }
        self.sync_snap(document, options);
        if !self.boundary_preview_ready(document, options.protect_mask, options.new_group)
            || options.tool != ModelTool::Select
        {
            self.cancel_boundary();
        }
        if self
            .fuse_amount_preview
            .as_ref()
            .is_some_and(|preview| preview.options != options || preview.selected != self.selected)
        {
            self.fuse_amount_preview = None;
        }
        if options.smooth_preview {
            if self
                .smooth
                .as_ref()
                .is_none_or(|(revision, _)| *revision != document.display_revision())
            {
                let mesh = document.mesh();
                let result = if mesh.triangles.len() > 20_000 {
                    Err("Smooth preview supports cages up to 20,000 triangles".into())
                } else if mesh.hidden_face_count() > 0 {
                    Err("Show all faces for smooth preview".into())
                } else {
                    mesh.smooth_subdivide(1., &|| false)
                };
                self.smooth = Some((document.display_revision(), result));
            }
        } else {
            self.smooth = None;
        }

        if options.tool != ModelTool::Select {
            self.selection_drag = None;
        }
        if options.tool != ModelTool::LoopCut {
            self.loop_drag = None;
            self.loop_preview = None;
        }
        self.update_edit_preview(document, point, options);
        if options.tool != ModelTool::Extrude {
            self.drag = None;
            return;
        }
        if let Some(drag) = &mut self.drag
            && let Some(point) = point
        {
            drag.moved |= point.distance(drag.start) > 3.;
            if !drag.moved {
                return;
            }
            let distance = (drag.start.y - point.y) / drag.scale;
            if distance != drag.distance
                || drag.join != options.join
                || drag.individual != options.individual
                || drag.protect_mask != options.protect_mask
                || drag.result.is_none()
            {
                drag.distance = distance;
                drag.join = options.join;
                drag.individual = options.individual;
                drag.protect_mask = options.protect_mask;
                drag.result = Some(
                    self.symmetry
                        .as_ref()
                        .unwrap()
                        .1
                        .as_ref()
                        .map_err(Clone::clone)
                        .and_then(|symmetry| {
                            (if drag.detached {
                                document.mesh().duplicate_extruded_faces(
                                    &drag.faces,
                                    distance,
                                    options.individual,
                                    options.protect_mask,
                                    symmetry,
                                )
                            } else {
                                document.mesh().extrude_model(
                                    &drag.faces,
                                    distance,
                                    options.join,
                                    options.individual,
                                    symmetry,
                                )
                            })
                            .and_then(|r| {
                                document
                                    .mesh()
                                    .check_model_protection(&r.mesh, options.protect_mask)?;
                                Ok(r)
                            })
                        }),
                );
            }
        }
    }
}
impl Viewport {
    pub(crate) fn set_model_edges(&mut self, edges: Vec<[usize; 2]>, document: &Document) {
        self.modeling.clear_selection_history();
        self.modeling.selected = edges.iter().copied().map(Component::Edge).collect();
        self.modeling.revision = document.display_revision();
        self.set_edge_selection(edges, document);
    }
    fn component_at(
        point: Pos2,
        mode: ComponentMode,
        document: &Document,
        scene: &Scene,
    ) -> Option<Component> {
        let mesh = document.mesh();
        match mode {
            ComponentMode::Edge => Self::edge_at(point, document, scene).map(Component::Edge),
            ComponentMode::Face => {
                let triangle = mesh.triangles[scene.pick_face(point)?];
                mesh.polygons()
                    .iter()
                    .position(|p| p.visible && triangle.iter().all(|v| p.vertices.contains(v)))
                    .map(Component::Face)
            }
            ComponentMode::Vertex => {
                let wires: BTreeSet<_> = mesh
                    .visible_loose_edges()
                    .into_iter()
                    .flatten()
                    .chain(mesh.loose_vertices.iter().copied())
                    .collect();
                let visible: BTreeSet<_> = mesh
                    .triangles
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mesh.face_visible(*i))
                    .flat_map(|(_, t)| t.iter().copied())
                    .chain(wires.iter().copied())
                    .collect();
                visible
                    .into_iter()
                    .filter_map(|v| {
                        let p = scene.project(mesh.vertices[v]);
                        let distance = p.distance(point);
                        if distance > 12. {
                            return None;
                        }
                        if wires.contains(&v) {
                            return scene
                                .point_unoccluded(mesh.vertices[v])
                                .then_some((distance, v));
                        }
                        // Sample just inside the incident surface at silhouettes.
                        let hit = scene.pick(p).or_else(|| scene.pick(p.lerp(point, 0.1)))?;
                        ((hit.0 - mesh.vertices[v]).len() < 2. / scene.scale_at(mesh.vertices[v]))
                            .then_some((distance, v))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, v)| Component::Vertex(v))
            }
        }
    }
    fn paint_components(
        components: impl IntoIterator<Item = Component>,
        mesh: &Mesh,
        scene: &Scene,
        painter: &egui::Painter,
        color: Color32,
    ) {
        let front_visible = |point| {
            scene.visible_depth(point)
                && scene
                    .component_surface(scene.project(point))
                    .is_none_or(|(hit, normal)| {
                        (point - hit).dot(scene.view) >= -1. / scene.scale_at(point).max(1.)
                            && normal.dot(scene.view) > 0.
                    })
        };
        let mut edge_visibility = BTreeMap::new();
        let mut paint_edge = |[a, b]: [usize; 2]| {
            let key = [a.min(b), a.max(b)];
            let visible = *edge_visibility
                .entry(key)
                .or_insert_with(|| front_visible((mesh.vertices[a] + mesh.vertices[b]) * 0.5));
            if let Some(points) = scene.clip_segment([mesh.vertices[a], mesh.vertices[b]]) {
                let (color, width) = if visible {
                    (color, 3_f32)
                } else {
                    (Color32::from_rgba_unmultiplied(100, 126, 138, 105), 1.5_f32)
                };
                painter.line_segment(points, egui::Stroke::new(width, color));
            }
        };
        let components: Vec<_> = components.into_iter().collect();
        let polygons = components
            .iter()
            .any(|c| matches!(c, Component::Face(_)))
            .then(|| mesh.polygons());
        for component in components {
            match component {
                Component::Vertex(v) => {
                    if let Some(&p) = mesh.vertices.get(v) {
                        let (color, radius) = if front_visible(p) {
                            (color, 5.)
                        } else {
                            (Color32::from_rgba_unmultiplied(100, 126, 138, 105), 3.)
                        };
                        painter.circle_filled(scene.project(p), radius, color);
                    }
                }
                Component::Edge([a, b]) => {
                    paint_edge([a, b]);
                }
                Component::Face(i) => {
                    if let Some(p) = polygons.as_ref().and_then(|p| p.get(i)) {
                        for (a, b) in p.edges() {
                            paint_edge([a, b]);
                        }
                    }
                }
            }
        }
    }
    fn paint_fuse_contact(
        fuse: &crate::sculpt::FusePreview,
        scene: &Scene,
        painter: &egui::Painter,
    ) {
        let gold = Color32::from_rgb(255, 205, 95);
        let coral = Color32::from_rgb(255, 105, 90);
        for (faces, color, width) in [(&fuse.walls, coral, 1.5), (&fuse.targets, gold, 3.)] {
            for face in faces {
                if face.iter().all(|&p| scene.visible_depth(p)) {
                    painter.add(egui::Shape::convex_polygon(
                        face.iter().map(|&p| scene.project(p)).collect(),
                        color.gamma_multiply(0.22),
                        egui::Stroke::NONE,
                    ));
                }
                for (&a, &b) in face.iter().zip(face.iter().cycle().skip(1)) {
                    if let Some(line) = scene.clip_segment([a, b]) {
                        painter.line_segment(line, (width, color));
                    }
                }
            }
        }
        for &edge in &fuse.loop_edges {
            if let Some(line) = scene.clip_segment(edge) {
                painter.line_segment(line, (3., gold));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_modeling(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        scene: &Scene,
        document: &mut Document,
        options: ViewportOptions,
        gizmo: egui::Rect,
    ) -> bool {
        let Some(model) = options.modeling else {
            return false;
        };
        self.modeling.sync(document);
        if let Some((preview, ..)) = &self.modeling.path_preview {
            manual_projection::overlay(
                preview,
                scene,
                painter,
                document,
                Projection {
                    xray: true,
                    ..Default::default()
                },
            );
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.modeling.path_preview = None;
            }
            return response
                .hover_pos()
                .is_some_and(|p| scene.pick_model(p).is_some());
        }
        if model.projection.inspect {
            manual_projection::overlay(
                self.modeling.preview().unwrap_or(document.mesh()),
                scene,
                painter,
                document,
                model.projection,
            );
        }
        if options.wire
            && options.wire_mode == WireMode::Visible
            && !model.projection.inspect
            && scene.picks_through_references()
        {
            let mesh = self.modeling.preview().unwrap_or(document.mesh());
            manual_projection::reference_edges(mesh, scene, painter, options.wire_triangles);
        }
        if model.mode == ComponentMode::Edge {
            let edges = self
                .modeling
                .selected
                .iter()
                .filter_map(|c| {
                    if let Component::Edge(e) = c {
                        Some(*e)
                    } else {
                        None
                    }
                })
                .collect();
            self.set_edge_selection(edges, document);
        }
        let point = response
            .hover_pos()
            .or_else(|| response.interact_pointer_pos());
        let eligible =
            point.filter(|p| !navigation::contains(response.rect, *p) && !gizmo.contains(*p));
        if self.modeling.snap_active() {
            if !options.enabled {
                return eligible.is_some_and(|p| scene.pick_model(p).is_some());
            }
            return self.update_snap(ui, response, painter, scene, document, eligible);
        }
        self.modeling
            .advance_direct_transform(document, scene, point, model);
        self.modeling.advance_extrude_snap(
            document,
            scene,
            point,
            model,
            ui.input(|i| i.modifiers.shift),
        );
        if let Some(drag) = &mut self.modeling.edit_drag
            && drag.detached
            && let Some(Ok(result)) = &mut drag.result
        {
            match document.mesh().detach_extruded_points(&mut result.mesh) {
                Ok(()) => result.notice = "Detached vertex copy",
                Err(error) => drag.result = Some(Err(error)),
            }
        }
        self.modeling
            .advance_move_snap(document, scene, model, ui.input(|i| i.modifiers.shift));
        if model.tool == ModelTool::Select
            && model.erase_radius > 0.
            && let Some(p) = eligible
        {
            painter.circle_stroke(p, model.erase_radius, (1.5, Color32::LIGHT_RED));
        }
        let hover = eligible.and_then(|p| Self::component_at(p, model.mode, document, scene));
        if model.smooth_preview && options.wire && !self.modeling.dragging() {
            for [a, b] in document.mesh().model_edges() {
                if let Some(points) =
                    scene.clip_segment([document.mesh().vertices[a], document.mesh().vertices[b]])
                {
                    painter.line_segment(
                        points,
                        egui::Stroke::new(
                            1_f32,
                            Color32::from_rgba_unmultiplied(170, 195, 210, 120),
                        ),
                    );
                }
            }
        }
        let selected = Color32::from_rgb(70, 225, 240);
        let highlighted = Color32::from_rgb(255, 205, 95);
        if let Some(drag) = &self.modeling.edit_drag {
            if let Some(Ok(result)) = &drag.result {
                let components = if result.snap_target.is_some()
                    || matches!(
                        model.tool,
                        ModelTool::Move
                            | ModelTool::Rotate
                            | ModelTool::Scale
                            | ModelTool::Slide
                            | ModelTool::SurfaceSlide
                            | ModelTool::CutCell
                            | ModelTool::PointExtrude
                    ) {
                    result.moved_selection(&drag.components)
                } else if result.retain_caps {
                    ModelingState::cap_selection(document.mesh(), &result.mesh, &drag.components)
                } else {
                    BTreeSet::new()
                };
                Self::paint_components(components, &result.mesh, scene, painter, highlighted);
                for &position in &result.welded_vertices {
                    let p = scene.project(position);
                    painter.circle_filled(p, 4., Color32::from_rgb(80, 240, 124));
                    painter.circle_stroke(
                        p,
                        9.,
                        egui::Stroke::new(2_f32, Color32::from_rgb(80, 240, 124)),
                    );
                }
                if let Some(target) = result.snap_target {
                    let (position, label) = match target {
                        Component::Vertex(v) => (
                            document.mesh().vertices[v],
                            if model.tool == ModelTool::Move {
                                "Weld vertex"
                            } else {
                                "Join vertex"
                            },
                        ),
                        Component::Edge([a, b]) => (
                            (document.mesh().vertices[a] + document.mesh().vertices[b]) * 0.5,
                            if model.tool == ModelTool::Move {
                                "Weld edge"
                            } else {
                                "Join edge"
                            },
                        ),
                        Component::Face(_) => unreachable!(),
                    };
                    let at = scene.project(position);
                    painter.circle_stroke(at, 8., (2., highlighted));
                    painter.text(
                        at + Vec2::new(12., -12.),
                        egui::Align2::LEFT_BOTTOM,
                        label,
                        egui::FontId::proportional(13.),
                        highlighted,
                    );
                }
                if model.tool.construction_kind().is_some() {
                    let key = |mesh: &Mesh, [a, b]: [usize; 2]| {
                        let p = |v: usize| {
                            let p = mesh.vertices[v];
                            [p.0.to_bits(), p.1.to_bits(), p.2.to_bits()]
                        };
                        let mut points = [p(a), p(b)];
                        points.sort_unstable();
                        points
                    };
                    let old: BTreeSet<_> = document
                        .mesh()
                        .model_edges()
                        .into_iter()
                        .map(|e| key(document.mesh(), e))
                        .collect();
                    for edge in result.mesh.model_edges() {
                        if !old.contains(&key(&result.mesh, edge))
                            && let Some(points) =
                                scene.clip_segment(edge.map(|v| result.mesh.vertices[v]))
                        {
                            painter.line_segment(points, egui::Stroke::new(2_f32, highlighted));
                        }
                    }
                }
            }
        } else if let Some(drag) = &self.modeling.drag {
            if let Some(Ok(result)) = &drag.result {
                for &edge in &result.rim {
                    if let Some(points) = scene.clip_segment(edge) {
                        painter.line_segment(points, egui::Stroke::new(3_f32, highlighted));
                    }
                }
            }
        } else {
            Self::paint_components(
                self.modeling.selection().iter().copied(),
                document.mesh(),
                scene,
                painter,
                selected,
            );
            if let Some(component) = self
                .modeling
                .loop_drag
                .as_ref()
                .map(|d| Component::Edge(d.edge))
                .or(hover)
            {
                let targets = if model.tool == ModelTool::CutCell {
                    vec![component]
                } else if model.tool != ModelTool::Select
                    && model.tool != ModelTool::LoopCut
                    && self.modeling.selected.contains(&component)
                {
                    self.modeling.selected.iter().copied().collect()
                } else if model.tool != ModelTool::LoopCut {
                    Self::selection_target(
                        component,
                        point.unwrap(),
                        model.span,
                        model.target_angle(),
                        document.mesh(),
                        scene,
                        self.modeling
                            .symmetry
                            .as_ref()
                            .and_then(|(_, r)| r.as_ref().ok()),
                    )
                    .unwrap_or_else(|_| vec![component])
                } else {
                    vec![component]
                };
                Self::paint_components(targets, document.mesh(), scene, painter, highlighted);
            }
        }
        if matches!(
            model.tool,
            ModelTool::EdgeExtrude | ModelTool::EdgeSplit | ModelTool::EdgeCollapse
        ) {
            let anchor = self
                .modeling
                .edit_drag
                .as_ref()
                .map(|d| d.anchor)
                .or_else(|| point.and_then(|p| scene.pick(p)).map(|h| h.0));
            let target = self
                .modeling
                .edit_drag
                .as_ref()
                .and_then(|d| {
                    d.components
                        .iter()
                        .filter_map(|c| {
                            if let Component::Edge(e) = c {
                                Some(*e)
                            } else {
                                None
                            }
                        })
                        .min_by(|a, b| {
                            let distance = |e: [usize; 2]| {
                                ((document.mesh().vertices[e[0]] + document.mesh().vertices[e[1]])
                                    * 0.5
                                    - d.anchor)
                                    .len()
                            };
                            distance(*a).total_cmp(&distance(*b))
                        })
                })
                .or({
                    if let Some(Component::Edge(e)) = hover {
                        Some(e)
                    } else {
                        None
                    }
                });
            if let (Some(e), Some(anchor)) = (target, anchor) {
                if model.tool == ModelTool::EdgeExtrude {
                    if let Some(f) = document.mesh().edge_construction_side(
                        e,
                        anchor,
                        model.construction.other_side,
                    ) {
                        Self::paint_components(
                            [Component::Face(f)],
                            document.mesh(),
                            scene,
                            painter,
                            highlighted,
                        );
                    }
                } else {
                    let a = if (document.mesh().vertices[e[0]] - anchor).len()
                        <= (document.mesh().vertices[e[1]] - anchor).len()
                    {
                        e[0]
                    } else {
                        e[1]
                    };
                    painter.circle_stroke(
                        scene.project(document.mesh().vertices[a]),
                        7.,
                        egui::Stroke::new(2_f32, highlighted),
                    );
                }
            }
        }
        if model.tool == ModelTool::Fuse
            && let Some(contact) = self.modeling.fuse_contact_preview()
        {
            Self::paint_fuse_contact(contact, scene, painter);
        }
        let transform_handle = self
            .modeling
            .paint_transform_gizmo(document, scene, painter, model, eligible);
        let symmetry_error = self
            .modeling
            .symmetry
            .as_ref()
            .and_then(|(_, r)| r.as_ref().err())
            .cloned();
        let hint = if let Some(drag) = &self.modeling.edit_drag {
            match &drag.result {
                Some(Err(e)) => format!("{e} · Esc cancels"),
                Some(Ok(_)) if model.tool == ModelTool::CutCell => {
                    "Cut one cell · release to cut · Esc cancels".into()
                }
                Some(Ok(r)) => format!(
                    "{} {:.3} · {} · release to apply · Esc cancels",
                    model.tool.label(),
                    r.amount,
                    r.notice
                ),
                None => format!("{} · drag to preview", model.tool.label()),
            }
        } else if let Some(preview) = &self.modeling.boundary_preview {
            if preview.show_opening {
                "Original opening · Show cap to see preview · Esc cancels".into()
            } else {
                "Boundary fill preview · Apply to commit · Esc cancels".into()
            }
        } else if let Some(preview) = &self.modeling.fuse_amount_preview {
            let r = &preview.result;
            format!(
                "{} · distance {:.3} · Apply amount to commit · Esc cancels",
                r.notice, r.amount
            )
        } else if let Some((_, Err(error))) = &self.modeling.smooth {
            error.clone()
        } else if let Some(error) = &symmetry_error {
            error.clone()
        } else if let Some(drag) = &self.modeling.drag {
            match &drag.result {
                Some(Ok(result)) => format!(
                    "Extrude {:.3}{} · release to apply · Esc cancels",
                    result.distance,
                    if drag.detached {
                        " · Detached face copy"
                    } else if result.joined {
                        " · Tunnel snapped"
                    } else {
                        ""
                    }
                ),
                Some(Err(error)) => format!("{error} · Esc cancels"),
                None => "Drag up to extrude out, down to push in".into(),
            }
        } else if let Some(drag) = &self.modeling.loop_drag {
            if let Some(LoopPreview {
                result: Err(error), ..
            }) = &self.modeling.loop_preview
            {
                format!("{error} · Esc cancels")
            } else {
                format!(
                    "Loop cut · {} loops · {:.0}% · release to apply · wheel: count · Esc cancels",
                    drag.count,
                    drag.position * 100.
                )
            }
        } else if self.modeling.selection_drag.is_some() {
            format!(
                "Selecting · {} selected · release to keep · Esc cancels",
                self.modeling.selection().len()
            )
        } else {
            format!(
                "Modeling · {:?} · {} · {} selected · Esc exits",
                model.mode,
                model.tool.label(),
                self.modeling.selected.len()
            )
        };
        painter.text(
            navigation::inner(response.rect).left_bottom() + Vec2::new(8., -44.),
            egui::Align2::LEFT_BOTTOM,
            hint,
            egui::FontId::proportional(13.),
            Color32::WHITE,
        );
        if symmetry_error.is_some() && model.tool != ModelTool::Select {
            self.modeling.cancel();
            if self.session.gesture == Some(Gesture::Modeling) {
                self.session.gesture = None;
                self.wait_for_release();
            }
            return eligible.is_some_and(|p| scene.pick_model(p).is_some());
        }
        if !options.enabled {
            self.modeling.cancel();
            if self.session.gesture == Some(Gesture::Modeling) {
                self.session.gesture = None;
            }
            return true;
        }
        let lost_pointer = self.session.gesture == Some(Gesture::Modeling)
            && ui.input(|i| {
                !i.pointer.button_released(egui::PointerButton::Primary)
                    && (!i.pointer.primary_down()
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::PointerGone)))
            });
        if lost_pointer || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.modeling.cancel();
            self.session.gesture = None;
            self.wait_for_release();
            return true;
        }
        if self.session.gesture.is_some_and(|g| g != Gesture::Modeling) {
            return false;
        }
        let pressed = response.is_pointer_button_down_on()
            && ui.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::PointerButton {
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            ..
                        }
                    )
                })
            });
        let clicked = response.clicked_by(egui::PointerButton::Primary);
        if model.projection.enabled
            && model.tool == ModelTool::Select
            && model.projection.brush != crate::sculpt::manual::Brush::Off
        {
            let fit = model.projection;
            if fit.brush == crate::sculpt::manual::Brush::Quad {
                let color = Color32::GOLD;
                let points = &mut self.modeling.quad_points;
                for &(v, _) in points.iter() {
                    painter.circle_filled(scene.project(v), 4., color);
                }
                for pair in points.windows(2) {
                    painter.line_segment(
                        [scene.project(pair[0].0), scene.project(pair[1].0)],
                        egui::Stroke::new(2_f32, color),
                    );
                }
                if let Some(p) = eligible {
                    let vertex = Self::component_at(p, ComponentMode::Vertex, document, scene);
                    if ui.input(|i| i.modifiers.alt) {
                        if let Some(c) = vertex
                            .or_else(|| Self::component_at(p, ComponentMode::Edge, document, scene))
                        {
                            Self::paint_components(
                                [c],
                                document.mesh(),
                                scene,
                                painter,
                                Color32::RED,
                            );
                            if clicked {
                                points.clear();
                                let mut delete = model;
                                delete.tool = ModelTool::Delete;
                                let revision = document.display_revision();
                                let result = ModelingState::edit_result(
                                    document,
                                    &[c].into(),
                                    Vec3::default(),
                                    delete,
                                    0.,
                                )
                                .and_then(|r| {
                                    document.commit_modeling(
                                        r.mesh,
                                        "Erase topology",
                                        revision,
                                        false,
                                    )
                                });
                                if let Err(e) = result {
                                    self.status = Some(e)
                                }
                            }
                        }
                    } else if let Some((hit, normal)) =
                        scene.pick_reference(p, document, fit.target)
                    {
                        let corner = if let Some(Component::Vertex(i)) = vertex {
                            (document.mesh().vertices[i], Some(i))
                        } else {
                            (hit + normal * fit.offset, None)
                        };
                        let q = scene.project(corner.0);
                        painter.circle_filled(
                            q,
                            5.,
                            if corner.1.is_some() {
                                Color32::GREEN
                            } else {
                                color
                            },
                        );
                        if let Some(last) = points.last() {
                            painter.line_segment(
                                [scene.project(last.0), q],
                                egui::Stroke::new(2_f32, color),
                            );
                        }
                        if points.len() == 3 {
                            painter.line_segment(
                                [scene.project(points[0].0), q],
                                egui::Stroke::new(2_f32, color),
                            );
                        }
                        if clicked {
                            if document.symmetry().enabled {
                                self.status = Some("Turn symmetry off for Quad Draw".into());
                                return true;
                            }
                            points.push(corner);
                            if points.len() == 4 {
                                let revision = document.display_revision();
                                let result = document
                                    .mesh()
                                    .draw_quad(points, normal, model.protect_mask)
                                    .and_then(|mesh| {
                                        document.commit_modeling(
                                            mesh,
                                            "Quad Draw",
                                            revision,
                                            model.new_group,
                                        )
                                    });
                                if let Err(e) = result {
                                    self.status = Some(e);
                                    points.pop();
                                } else {
                                    points.clear();
                                }
                            }
                        }
                    }
                }
                return eligible.is_some();
            }
            self.modeling.quad_points.clear();
            let radius = fit.radius.max(5) as f32;
            if let Some(p) = eligible {
                painter.circle_stroke(p, radius, egui::Stroke::new(1.5_f32, Color32::WHITE));
                if (pressed || clicked)
                    && let Some((center, face)) = scene.pick_topology(p, fit.xray)
                {
                    self.modeling.brush_start = Some((p, center, face));
                    self.session.gesture = Some(Gesture::Modeling);
                }
            }
            if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
                self.session.gesture = None;
                if let (Some((start, center, face)), Some(p)) =
                    (self.modeling.brush_start.take(), eligible)
                {
                    let d = p - start;
                    let scale = scene.scale_at(center).max(1.);
                    let delta = (scene.right * d.x - scene.up * d.y) * (1. / scale);
                    let revision = document.display_revision();
                    let result = fit
                        .dab(
                            document,
                            face,
                            center,
                            delta,
                            radius / scale,
                            ui.input(|i| i.modifiers.shift),
                        )
                        .and_then(|mesh| {
                            document.commit_modeling(mesh, "Surface brush", revision, false)
                        });
                    if let Err(e) = result {
                        self.status = Some(e)
                    }
                }
            }
            return eligible.is_some();
        }
        self.modeling.brush_start = None;
        self.modeling.quad_points.clear();
        if let (true, Some(handle), Some(point)) = (pressed || clicked, transform_handle, eligible)
            && self.session.gesture.is_none()
        {
            match self
                .modeling
                .begin_gizmo(document, scene, model, point, handle)
            {
                Ok(()) => self.session.gesture = Some(Gesture::Modeling),
                Err(e) => self.status = Some(e),
            }
        }
        if model.tool.is_edit() {
            self.update_edit_gesture(document, scene, model, hover, point, pressed || clicked);
            if (pressed || clicked)
                && model.tool == ModelTool::PointExtrude
                && ui.input(|i| i.modifiers.ctrl)
                && let Some(drag) = &mut self.modeling.edit_drag
            {
                drag.detached = true;
            }
        }
        if model.tool == ModelTool::Select {
            self.update_selection_stroke(
                ui,
                response,
                scene,
                document,
                model,
                gizmo,
                pressed || clicked,
            );
        }
        if self.session.gesture.is_none()
            && (pressed || clicked)
            && eligible.is_some()
            && hover.is_some()
        {
            self.session.gesture = Some(Gesture::Modeling);
            if model.tool == ModelTool::Extrude
                && let Some(Component::Face(face)) = hover
            {
                let faces = if self.modeling.selected.contains(&Component::Face(face)) {
                    self.modeling
                        .selected
                        .iter()
                        .filter_map(|c| {
                            if let Component::Face(i) = c {
                                Some(*i)
                            } else {
                                None
                            }
                        })
                        .collect()
                } else {
                    match Self::selection_target(
                        Component::Face(face),
                        point.unwrap(),
                        model.span,
                        model.target_angle(),
                        document.mesh(),
                        scene,
                        None,
                    ) {
                        Ok(targets) => targets
                            .into_iter()
                            .filter_map(|c| {
                                if let Component::Face(f) = c {
                                    Some(f)
                                } else {
                                    None
                                }
                            })
                            .collect(),
                        Err(error) => {
                            self.status = Some(error);
                            return true;
                        }
                    }
                };
                self.modeling.drag = Some(ExtrudeDrag {
                    detached: ui.input(|i| i.modifiers.ctrl),
                    start: point.unwrap(),
                    moved: false,
                    scale: scene.scale_at(scene.pick(point.unwrap()).unwrap().0),
                    faces,
                    revision: document.display_revision(),
                    distance: 0.,
                    join: model.join,
                    individual: model.individual,
                    protect_mask: model.protect_mask,
                    result: None,
                });
            }
        }
        if model.tool == ModelTool::LoopCut {
            let parameter = |edge: [usize; 2], point| {
                let a = document.mesh().vertices[edge[0]];
                let axis = document.mesh().vertices[edge[1]] - a;
                scene
                    .axis_parameter(point, a, axis.norm())
                    .map(|d| d / axis.len().max(1e-8))
            };
            if self.modeling.loop_drag.is_none()
                && self.session.gesture == Some(Gesture::Modeling)
                && (pressed || clicked)
                && let Some(Component::Edge(edge)) = hover
            {
                self.modeling.loop_drag = Some(LoopDrag {
                    edge,
                    start: point.unwrap(),
                    start_parameter: parameter(edge, point.unwrap()),
                    position: 0.5,
                    count: model.loop_count.clamp(1, LoopCut::MAX_COUNT),
                    revision: document.display_revision(),
                    moved: false,
                });
            }
            if let Some(drag) = &mut self.modeling.loop_drag {
                drag.count = model.loop_count.clamp(1, LoopCut::MAX_COUNT);
                let scroll = ui.input(|i| i.raw_scroll_delta.y);
                if scroll != 0. {
                    drag.count = (drag.count as i32 + if scroll > 0. { 1 } else { -1 })
                        .clamp(1, LoopCut::MAX_COUNT as i32)
                        as u32;
                    self.modeling.requested_loop_count = Some(drag.count);
                }
                if let Some(p) = point {
                    drag.moved |= p.distance(drag.start) > 3.;
                    if drag.moved
                        && let (Some(start), Some(current)) =
                            (drag.start_parameter, parameter(drag.edge, p))
                    {
                        drag.position = 0.5 + current - start;
                    }
                }
                drag.position = LoopCut::center(drag.count, drag.position);
            }
            let target = self
                .modeling
                .loop_drag
                .as_ref()
                .map(|d| (d.edge, d.count, d.position))
                .or({
                    if let Some(Component::Edge(e)) = hover {
                        Some((e, model.loop_count.clamp(1, LoopCut::MAX_COUNT), 0.5))
                    } else {
                        None
                    }
                });
            if let Some((edge, count, position)) = target {
                if self.modeling.loop_preview.as_ref().is_none_or(|p| {
                    p.projection != model.projection
                        || p.edge != edge
                        || p.count != count
                        || p.position != position
                }) {
                    self.modeling.loop_preview = Some(LoopPreview {
                        projection: model.projection,
                        edge,
                        count,
                        position,
                        result: self
                            .modeling
                            .symmetry
                            .as_ref()
                            .unwrap()
                            .1
                            .as_ref()
                            .map_err(Clone::clone)
                            .and_then(|symmetry| {
                                document
                                    .mesh()
                                    .insert_protected_edge_loops(
                                        edge,
                                        count,
                                        position,
                                        model.protect_mask,
                                        symmetry,
                                    )
                                    .and_then(|mut r| {
                                        if model.projection.enabled {
                                            let old = r.mesh.vertices.clone();
                                            model.projection.fit(document, &mut r.mesh)?;
                                            for p in r.cuts.iter_mut().flatten() {
                                                if let Some(i) = old.iter().position(|v| v == p) {
                                                    *p = r.mesh.vertices[i];
                                                }
                                            }
                                        }
                                        document
                                            .mesh()
                                            .check_model_protection(&r.mesh, model.protect_mask)?;
                                        Ok(r)
                                    })
                            }),
                    });
                }
                if let Some(LoopPreview {
                    result: Ok(cut), ..
                }) = &self.modeling.loop_preview
                {
                    for &edge in &cut.cuts {
                        if let Some(points) = scene.clip_segment(edge) {
                            painter.line_segment(points, egui::Stroke::new(3_f32, highlighted));
                        }
                    }
                }
            } else {
                self.modeling.loop_preview = None;
            }
        }
        if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && self.session.gesture == Some(Gesture::Modeling)
        {
            self.session.gesture = None;
            if self.modeling.edit_drag.is_some() {
                if let Err(e) = self.modeling.commit_edit(document, model) {
                    self.status = Some(e);
                }
            } else if let Some(drag) = self.modeling.drag.take() {
                if drag.detached && !drag.moved {
                    return true;
                }
                if !drag.moved {
                    self.modeling.edit_drag = Some(EditDrag {
                        detached: false,
                        start: drag.start,
                        direct: None,
                        rail: None,
                        initial_amount: model.amount,
                        preview_options: model,
                        moved: false,
                        scale: drag.scale,
                        components: drag.faces.into_iter().map(Component::Face).collect(),
                        anchor: Vec3::default(),
                        revision: drag.revision,
                        amount: 0.,
                        result: None,
                    });
                    if let Err(e) = self.modeling.commit_edit(document, model) {
                        self.status = Some(e);
                    }
                    return true;
                }
                if let Some(result) = drag.result {
                    match result {
                        Ok(r) if r.mesh == *document.mesh() => {}
                        Ok(r) => {
                            let selected =
                                drag.faces.iter().copied().map(Component::Face).collect();
                            let caps = if drag.detached {
                                r.mesh
                                    .polygons()
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, p)| {
                                        p.vertices
                                            .iter()
                                            .all(|v| *v >= document.mesh().vertices.len())
                                    })
                                    .map(|(i, _)| Component::Face(i))
                                    .collect()
                            } else if !r.joined && !r.collapsed {
                                ModelingState::cap_selection(document.mesh(), &r.mesh, &selected)
                            } else {
                                BTreeSet::new()
                            };
                            let amount = r.distance;
                            match document.commit_modeling(
                                r.mesh,
                                if drag.detached {
                                    "Duplicate faces"
                                } else if r.joined {
                                    "Extrude tunnel"
                                } else {
                                    "Extrude faces"
                                },
                                drag.revision,
                                model.new_group,
                            ) {
                                Ok(()) => {
                                    self.modeling.sync(document);
                                    self.modeling.selected = caps;
                                    let mut last = model;
                                    last.amount = amount;
                                    self.modeling.last_edit = (!drag.detached).then_some(last);
                                    self.modeling.requested_amount = Some(amount);
                                }
                                Err(e) => self.status = Some(e),
                            }
                        }
                        Err(e) => self.status = Some(e),
                    }
                }
            } else if let Some(drag) = self.modeling.loop_drag.take() {
                if let Some(preview) = self.modeling.loop_preview.take() {
                    if let Err(e) = preview.result.and_then(|cut| {
                        document
                            .mesh()
                            .check_model_protection(&cut.mesh, model.protect_mask)?;
                        document.commit_modeling(
                            cut.mesh,
                            "Insert edge loops",
                            drag.revision,
                            model.new_group,
                        )
                    }) {
                        self.status = Some(e);
                    } else {
                        let mut last = model;
                        last.amount = drag.position;
                        last.loop_count = drag.count;
                        self.modeling.last_edit = Some(last);
                    }
                    self.modeling.sync(document);
                }
            } else if let Some(drag) = self.modeling.selection_drag.take() {
                self.modeling.clear_selection_history();
                self.modeling.selected = drag.current;
                if model.mode == ComponentMode::Edge {
                    let edges = self
                        .modeling
                        .selected
                        .iter()
                        .filter_map(|c| {
                            if let Component::Edge(e) = c {
                                Some(*e)
                            } else {
                                None
                            }
                        })
                        .collect();
                    self.set_edge_selection(edges, document);
                }
            }
            return true;
        }
        // Preserve empty-space, navigation-frame and gizmo navigation; consume model
        // presses even if the chosen component has no hit (e.g. a face in vertex mode).
        self.session.gesture == Some(Gesture::Modeling)
            || transform_handle.is_some()
            || eligible.is_some_and(|p| scene.pick_model(p).is_some())
    }
}

impl ModelingOptions {
    fn target_angle(&self) -> Option<f32> {
        match self.span {
            SelectionSpan::Flat => Some(self.flat_angle),
            SelectionSpan::Loop => self.loop_stop_angle,
            _ => None,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(-1.0..=1.0).contains(&self.projection.offset)
            || ![
                self.transform_direction.0,
                self.transform_direction.1,
                self.transform_direction.2,
            ]
            .iter()
            .all(|v| v.is_finite())
            || self.transform_direction.len() > 1.001
            || !self.erase_radius.is_finite()
            || !(0. ..=160.).contains(&self.erase_radius)
            || self
                .loop_stop_angle
                .is_some_and(|a| !(1. ..=180.).contains(&a))
            || !self.flat_angle.is_finite()
            || !(0. ..=180.).contains(&self.flat_angle)
            || !self.construction.width.is_finite()
            || self.construction.width <= 0.
            || self.construction.width > 1_000_000.
            || !self.amount.is_finite()
            || self.amount.abs() > 1_000_000.
            || !(1. ..=40.).contains(&self.weld_distance)
            || !self.snap_radius.is_finite()
            || !(4. ..=40.).contains(&self.snap_radius)
            || !self.snap.is_finite()
            || !(0.0..=0.25).contains(&self.snap)
            || !(1..=LoopCut::MAX_COUNT).contains(&self.loop_count)
            || !(1..=16).contains(&self.bridge_segments)
            || !(2..=8).contains(&self.bevel_segments)
            || !self.span.available(self.mode)
        {
            return Err("Invalid modeling preset settings".into());
        }
        if !self.tool.supports_mode(self.mode) {
            return Err("Preset action does not match its component mode".into());
        }
        Ok(())
    }
}
