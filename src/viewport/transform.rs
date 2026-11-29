//! Shared World-axis and Action Line transforms, including session-only pivots.
pub(super) mod rotation;
use super::{controls, scene::Scene};
use crate::{
    document::Document,
    sculpt::{Transform, Vec3},
};
use eframe::egui::{self, Color32, Pos2, Vec2};
use rotation::{Ring, RotationDrag};
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum TransformMode {
    #[default]
    Sculpt,
    World,
    ActionLine,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum TransformSpace {
    #[default]
    World,
    Screen,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum TransformOperation {
    #[default]
    Move,
    Universal,
    Scale,
    PlaceLine,
    Rotate,
    PlacePivot,
    Cage,
}
impl TransformOperation {
    pub const ALL: [Self; 7] = [
        Self::Universal,
        Self::PlaceLine,
        Self::Move,
        Self::Scale,
        Self::Rotate,
        Self::PlacePivot,
        Self::Cage,
    ];
    pub fn available(self, mode: TransformMode) -> bool {
        mode != TransformMode::Sculpt
            && match self {
                Self::PlaceLine => mode == TransformMode::ActionLine,
                Self::Cage | Self::PlacePivot | Self::Universal => mode == TransformMode::World,
                _ => true,
            }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Cage => "Deformation frame",
            Self::Move => "Move",
            Self::Universal => "Universal",
            Self::Scale => "Scale",
            Self::Rotate => "Rotate",
            Self::PlaceLine => "Set line",
            Self::PlacePivot => "Place pivot",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Cage => {
                "Drag a corner to push or pull. Drag B or T sideways to bend or twist along the chosen axis. Esc cancels a drag."
            }
            Self::Move => "Drag an axis or the middle handle to move the model",
            Self::Universal => {
                "Arrows move · squares scale · rings rotate · centre diamond moves only the pivot"
            }
            Self::Scale => "Drag an axis/end to stretch, or the middle to scale uniformly",
            Self::Rotate => {
                "Drag a colored ring to rotate about that axis. Action Line rotates around its direction. Edge-on rings use a straight drag along the ring"
            }
            Self::PlaceLine => {
                "Drag to place the pivot and direction; drag either endpoint to adjust"
            }
            Self::PlacePivot => {
                "Click the active surface to place the pivot, or empty space at the current pivot depth; drag to adjust in the view plane"
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Axis(Vec3, Vec2),
    ScaleAxis(Vec3, Vec2),
    Free,
    Uniform,
    LineStart,
    LineEnd,
    LineMove,
    LineScale(Vec3, Vec2),
    Rotate(Vec3),
    Pivot,
}
#[derive(Default)]
pub(super) struct TransformControls {
    pub space: TransformSpace,
    pub edit_gizmo: bool,
    model: Option<usize>,
    axes: Option<[Vec3; 3]>,
    drag_start: Option<(Option<Vec3>, Option<[Vec3; 3]>)>,
    duplicate_drag: bool,
    duplicate_line_start: Option<[Vec3; 2]>,
    pub line: Option<[Vec3; 2]>,
    drag: Option<Handle>,
    last: Option<Pos2>,
    pivot: Option<Vec3>,
    drag_pivot: Option<Vec3>,
    rotation: Option<RotationDrag>,
}
fn bounds_center(document: &Document) -> Vec3 {
    if !document.editing_array_source()
        && let Some(pivot) = document.array_world_pivot()
    {
        return pivot;
    }
    if document.mesh().vertices.is_empty() {
        return Vec3::default();
    }
    let mut min = Vec3(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut max = Vec3(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for p in &document.mesh().vertices {
        min = Vec3(min.0.min(p.0), min.1.min(p.1), min.2.min(p.2));
        max = Vec3(max.0.max(p.0), max.1.max(p.1), max.2.max(p.2));
    }
    (min + max) * 0.5
}
fn universal_size(scene: &Scene) -> f32 {
    (scene.rect.width().min(scene.rect.height()) * 0.42).clamp(50., 130.)
}
/// Project the world axes once for both model and instance placement handles.
pub(super) fn world_axes(
    scene: &Scene,
    pivot: Vec3,
) -> impl Iterator<Item = (Vec3, Vec2, Color32, &'static str)> + '_ {
    [
        (Vec3(1., 0., 0.), controls::AXES[0], "X"),
        (Vec3(0., 1., 0.), controls::AXES[1], "Y"),
        (Vec3(0., 0., 1.), controls::AXES[2], "Z"),
    ]
    .into_iter()
    .filter_map(move |(axis, color, label)| {
        let projected = scene.axis_direction(pivot, axis);
        (projected.length() > 0.1).then_some((axis, projected, color, label))
    })
}
pub(super) fn axis_motion(
    scene: &Scene,
    pivot: Vec3,
    axis: Vec3,
    projected: Vec2,
    start: Pos2,
    end: Pos2,
) -> Vec3 {
    let amount = scene
        .axis_parameter(end, pivot, axis)
        .zip(scene.axis_parameter(start, pivot, axis))
        .map_or_else(
            || {
                (end - start).dot(projected)
                    / (projected.length_sq().max(0.01) * scene.scale_at(pivot))
            },
            |(end, start)| end - start,
        );
    axis * amount
}

impl TransformControls {
    fn axes(&self, scene: &Scene) -> [Vec3; 3] {
        self.axes.unwrap_or(match self.space {
            TransformSpace::World => [Vec3(1., 0., 0.), Vec3(0., 1., 0.), Vec3(0., 0., 1.)],
            TransformSpace::Screen => [scene.right, scene.up, scene.view],
        })
    }
    fn projected_axis(&self, scene: &Scene, pivot: Vec3, axis: Vec3, index: usize) -> Vec2 {
        if self.axes.is_none() && self.space == TransformSpace::Screen && index == 2 {
            // View depth has no screen-plane projection. A diagonal depth handle
            // gives it a deliberate, stable drag direction in both projections.
            Vec2::new(-0.6, -0.6)
        } else {
            scene.axis_direction(pivot, axis)
        }
    }
    pub fn sync_model(&mut self, document: &Document) {
        let model = document.active_model_index();
        if self.model.is_some_and(|previous| previous != model) {
            self.finish_drag();
            self.pivot = None;
            self.axes = None;
            self.line = None;
        }
        self.model = Some(model);
    }
    pub fn set_space(&mut self, space: TransformSpace) {
        if self.space != space {
            self.axes = None;
            self.space = space;
        }
    }
    pub fn cancel_gizmo_drag(&mut self) {
        if let Some((pivot, axes)) = self.drag_start.take() {
            self.pivot = pivot;
            self.axes = axes;
        }
        self.finish_drag();
    }
    pub fn reset_axes(&mut self) {
        self.axes = None;
    }
    pub(super) fn duplicate_press(
        &self,
        ui: &egui::Ui,
        document: &Document,
        scene: &Scene,
        mode: TransformMode,
        op: TransformOperation,
    ) -> Option<Pos2> {
        if self.edit_gizmo
            || !document.active_visible()
            || document.mesh().vertices.is_empty()
            || mode == TransformMode::Sculpt
            || matches!(
                op,
                TransformOperation::PlacePivot
                    | TransformOperation::PlaceLine
                    | TransformOperation::Cage
            )
        {
            return None;
        }
        ui.input(|i| {
            i.events.iter().find_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers,
                } if modifiers.ctrl && !modifiers.shift && !modifiers.alt && !modifiers.mac_cmd => {
                    Some(*pos)
                }
                _ => None,
            })
        })
        .filter(|&pos| {
            self.hit(document, scene, mode, op, pos)
                .is_some_and(|handle| !matches!(handle, Handle::Pivot))
        })
    }
    pub(super) fn latch_duplicate_drag(&mut self) {
        self.duplicate_drag = true;
        self.duplicate_line_start = self.line;
    }
    pub(super) fn duplicating(&self) -> bool {
        self.duplicate_drag
    }
    pub(super) fn end_duplicate_drag(&mut self, document: &mut Document, commit: bool) {
        if self.duplicate_drag {
            document.finish_duplicate_transform(commit);
            if !commit {
                self.line = self.duplicate_line_start;
                self.cancel_gizmo_drag();
            }
        }
    }
    pub fn finish_drag(&mut self) {
        self.duplicate_drag = false;
        self.duplicate_line_start = None;
        self.drag_start = None;
        self.drag = None;
        self.last = None;
        self.drag_pivot = None;
        self.rotation = None;
    }
    pub fn reset_pivot(&mut self, document: &Document, mode: TransformMode) {
        if mode == TransformMode::World {
            self.pivot = None;
        }
        if mode == TransformMode::ActionLine
            && let Some(line) = &mut self.line
        {
            let delta = bounds_center(document) - line[0];
            *line = line.map(|p| p + delta);
        }
    }
    fn origin(&self, document: &Document, mode: TransformMode) -> Vec3 {
        self.drag_pivot.unwrap_or_else(|| {
            if mode == TransformMode::ActionLine {
                self.line
                    .map_or_else(|| bounds_center(document), |line| line[0])
            } else {
                self.pivot.unwrap_or_else(|| bounds_center(document))
            }
        })
    }
    fn rings(
        &self,
        document: &Document,
        scene: &Scene,
        mode: TransformMode,
        op: TransformOperation,
    ) -> Vec<Ring> {
        if !matches!(
            op,
            TransformOperation::Rotate | TransformOperation::Universal
        ) || !document.active_visible()
            || document.mesh().vertices.is_empty()
        {
            return vec![];
        }
        let pivot = self.origin(document, mode);
        let radius = if op == TransformOperation::Universal {
            universal_size(scene) * (rotation::RADIUS / 130.)
        } else {
            rotation::RADIUS
        };
        if mode == TransformMode::World {
            self.axes(scene)
                .into_iter()
                .enumerate()
                .map(|(i, axis)| Ring {
                    axis,
                    pivot,
                    color: controls::AXES[i],
                    label: ["Rotate X", "Rotate Y", "Rotate Z"][i],
                    radius,
                })
                .collect()
        } else if let Some([a, b]) = self.line
            && (b - a).len() > 1e-5
        {
            vec![Ring {
                axis: (b - a).norm(),
                pivot,
                color: controls::ACTION,
                label: "Rotate line",
                radius,
            }]
        } else {
            vec![]
        }
    }
    fn handles(
        &self,
        document: &Document,
        scene: &Scene,
        mode: TransformMode,
        op: TransformOperation,
    ) -> Vec<(Pos2, Handle, Color32, &'static str)> {
        if !document.active_visible() || document.mesh().vertices.is_empty() {
            return vec![];
        }
        if self.edit_gizmo && op == TransformOperation::Scale {
            return vec![];
        }
        if matches!(op, TransformOperation::Cage | TransformOperation::Rotate) {
            return vec![];
        }
        if mode == TransformMode::World {
            let pivot = self.origin(document, mode);
            if op == TransformOperation::PlacePivot {
                return vec![(
                    scene.project(pivot),
                    Handle::Pivot,
                    controls::NEUTRAL,
                    "PIVOT",
                )];
            }
            let origin = scene.project(pivot);
            if op == TransformOperation::Universal {
                let size = universal_size(scene);
                let offset = size * (28. / 130.);
                let mut handles = vec![
                    (origin, Handle::Pivot, controls::NEUTRAL, "Move pivot"),
                    (
                        origin + Vec2::new(-offset, offset),
                        Handle::Free,
                        controls::NEUTRAL,
                        "Move freely",
                    ),
                    (
                        origin + Vec2::new(offset, offset),
                        Handle::Uniform,
                        controls::NEUTRAL,
                        "Scale all",
                    ),
                ];
                for (i, axis) in self.axes(scene).into_iter().enumerate() {
                    let color = controls::AXES[i];
                    let label =
                        if self.axes.is_none() && self.space == TransformSpace::Screen && i == 2 {
                            "Z depth"
                        } else {
                            ["X", "Y", "Z"][i]
                        };
                    let projected = self.projected_axis(scene, pivot, axis, i);
                    if projected.length() > 0.1 {
                        let direction = projected.normalized();
                        handles.push((
                            origin + direction * size,
                            Handle::Axis(axis, projected),
                            color,
                            label,
                        ));
                        handles.push((
                            origin + direction * size * 0.4,
                            Handle::ScaleAxis(axis, projected),
                            color,
                            label,
                        ));
                    }
                }
                if self.edit_gizmo {
                    handles.retain(|(_, h, _, _)| {
                        !matches!(h, Handle::ScaleAxis(..) | Handle::Uniform)
                    });
                }
                return handles;
            }
            let mut handles = vec![(
                origin,
                if op == TransformOperation::Scale {
                    Handle::Uniform
                } else {
                    Handle::Free
                },
                controls::NEUTRAL,
                if op == TransformOperation::Scale {
                    "ALL"
                } else {
                    "MOVE"
                },
            )];
            for (i, axis) in self.axes(scene).into_iter().enumerate() {
                let projected = self.projected_axis(scene, pivot, axis, i);
                if projected.length() <= 0.1 {
                    continue;
                }
                handles.push((
                    origin + projected * 85.,
                    Handle::Axis(axis, projected),
                    controls::AXES[i],
                    if self.axes.is_none() && self.space == TransformSpace::Screen && i == 2 {
                        "Z depth"
                    } else {
                        ["X", "Y", "Z"][i]
                    },
                ));
            }
            handles
        } else if let Some([a, b]) = self.line {
            let start = scene.project(a);
            let end = scene.project(b);
            let direction = (b - a).norm();
            let projected = scene.axis_direction(b, direction);
            match op {
                TransformOperation::PlaceLine => vec![
                    (start, Handle::LineStart, controls::ACTION, "START"),
                    (end, Handle::LineEnd, controls::ACTION, "END"),
                ],
                TransformOperation::Move => vec![(
                    start + (end - start) * 0.5,
                    Handle::LineMove,
                    controls::ACTION,
                    "MOVE",
                )],
                TransformOperation::Rotate
                | TransformOperation::Cage
                | TransformOperation::PlacePivot
                | TransformOperation::Universal => vec![],
                TransformOperation::Scale => vec![
                    (
                        end,
                        Handle::LineScale(direction, projected),
                        controls::ACTION,
                        "STRETCH",
                    ),
                    (
                        start + (end - start) * 0.5,
                        Handle::Uniform,
                        controls::NEUTRAL,
                        "ALL",
                    ),
                ],
            }
        } else {
            vec![]
        }
    }
    fn hit(
        &self,
        document: &Document,
        scene: &Scene,
        mode: TransformMode,
        op: TransformOperation,
        pointer: Pos2,
    ) -> Option<Handle> {
        if op == TransformOperation::Universal
            && let Some((_, handle, _, _)) = self
                .handles(document, scene, mode, op)
                .into_iter()
                .filter(|(p, _, _, _)| p.distance(pointer) <= controls::HIT_RADIUS)
                .min_by(|a, b| a.0.distance(pointer).total_cmp(&b.0.distance(pointer)))
        {
            return Some(handle);
        }
        if matches!(
            op,
            TransformOperation::Rotate | TransformOperation::Universal
        ) {
            if pointer.distance(scene.project(self.origin(document, mode))) < 16. {
                return None;
            }
            return self
                .rings(document, scene, mode, op)
                .into_iter()
                .map(|ring| (ring.nearest(scene, pointer).0, ring.axis))
                .filter(|(distance, _)| *distance <= controls::HIT_RADIUS)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, axis)| Handle::Rotate(axis));
        }
        self.handles(document, scene, mode, op)
            .into_iter()
            .find(|(p, _, _, _)| p.distance(pointer) <= controls::HIT_RADIUS)
            .map(|(_, h, _, _)| h)
    }
    pub fn can_drag(
        &self,
        document: &Document,
        scene: &Scene,
        mode: TransformMode,
        op: TransformOperation,
        pointer: Pos2,
    ) -> bool {
        document.active_visible()
            && !document.mesh().vertices.is_empty()
            && (self.hit(document, scene, mode, op, pointer).is_some()
                || (mode == TransformMode::ActionLine && op == TransformOperation::PlaceLine)
                || (mode == TransformMode::World && op == TransformOperation::PlacePivot))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        document: &mut Document,
        scene: &Scene,
        mode: TransformMode,
        op: TransformOperation,
        pointer: Option<Pos2>,
        dragging: bool,
        respect_mask: bool,
    ) -> Result<(), String> {
        if !dragging {
            self.finish_drag();
            return Ok(());
        }
        let Some(pointer) = pointer else {
            return Ok(());
        };
        if self.drag.is_none() {
            self.drag_start = Some((self.pivot, self.axes));
            self.drag_pivot = Some(self.origin(document, mode));
            self.drag = self.hit(document, scene, mode, op, pointer);
            if self.drag == Some(Handle::Pivot) {
                self.pivot = self.drag_pivot;
            }
            if let Some(Handle::Rotate(axis)) = self.drag {
                self.rotation = self
                    .rings(document, scene, mode, op)
                    .into_iter()
                    .find(|ring| ring.axis == axis)
                    .map(|ring| ring.begin(scene, pointer));
            }
            if self.drag.is_none()
                && matches!(
                    op,
                    TransformOperation::PlaceLine | TransformOperation::PlacePivot
                )
            {
                let pivot = self.drag_pivot.unwrap();
                let start = scene
                    .pick(pointer)
                    .map_or_else(|| scene.at_depth(pointer, pivot), |(p, _)| p);
                if op == TransformOperation::PlaceLine {
                    self.line = Some([start, start]);
                    self.drag = Some(Handle::LineEnd);
                } else {
                    self.pivot = Some(start);
                    self.drag_pivot = Some(start);
                    self.drag = Some(Handle::Pivot);
                }
            }
            self.last = Some(pointer);
            return Ok(());
        }
        let delta = pointer - self.last.unwrap_or(pointer);
        self.last = Some(pointer);
        if delta.length_sq() == 0. {
            return Ok(());
        }
        let pivot = self.drag_pivot.unwrap();
        let anchor = match self.drag {
            Some(Handle::LineStart) => self.line.map_or(pivot, |line| line[0]),
            Some(Handle::LineEnd) => self.line.map_or(pivot, |line| line[1]),
            _ => pivot,
        };
        let scale = scene.scale_at(anchor);
        let movement = scene.right * (delta.x / scale) + scene.up * (-delta.y / scale);
        let mut transform = Transform {
            pivot,
            ..Default::default()
        };
        match self.drag.unwrap() {
            Handle::Pivot => {
                self.pivot = Some(pivot + movement);
                self.drag_pivot = self.pivot;
                return Ok(());
            }
            Handle::Rotate(axis) => {
                let angle = self
                    .rotation
                    .as_mut()
                    .expect("rotation handle has drag state")
                    .advance(scene, pointer);
                transform.rotation = Some((axis, angle));
            }
            Handle::LineStart | Handle::LineEnd => {
                if let Some(line) = &mut self.line {
                    let index = usize::from(matches!(self.drag, Some(Handle::LineEnd)));
                    line[index] = line[index] + movement;
                }
                return Ok(());
            }
            Handle::Free | Handle::LineMove => {
                transform.translation = movement;
            }
            Handle::Axis(axis, projected) | Handle::ScaleAxis(axis, projected) => {
                let amount = delta.dot(projected) / projected.length_sq().max(0.01);
                if op == TransformOperation::Scale
                    || matches!(self.drag, Some(Handle::ScaleAxis(..)))
                {
                    let factor = (amount * 0.01).clamp(-2., 2.).exp();
                    transform.stretch = Some((axis, factor));
                } else {
                    transform.translation = if self.space == TransformSpace::Screen
                        && axis.dot(scene.view).abs() > 0.999
                    {
                        axis * (amount / scale)
                    } else {
                        axis_motion(scene, pivot, axis, projected, pointer - delta, pointer)
                    };
                }
            }
            Handle::Uniform => {
                let factor = ((delta.x - delta.y) * 0.008).clamp(-2., 2.).exp();
                transform.scale = Vec3(factor, factor, factor);
            }
            Handle::LineScale(axis, projected) => {
                if axis.len() < 0.9 || projected.length_sq() < 0.01 {
                    return Ok(());
                }
                let amount = delta.dot(projected) / projected.length_sq();
                transform.stretch = Some((axis, (amount * 0.01).clamp(-2., 2.).exp()));
            }
        }
        if self.edit_gizmo && mode == TransformMode::World {
            if let Some((axis, angle)) = transform.rotation {
                let axes = self.axes(scene);
                let x = axes[0].rotated(axis, angle).norm();
                let z = x.cross(axes[1].rotated(axis, angle)).norm();
                self.axes = Some([x, z.cross(x).norm(), z]);
            }
            self.pivot = Some(pivot + transform.translation);
            self.drag_pivot = self.pivot;
            return Ok(());
        }
        let changed = if self.duplicating() {
            document.update_duplicate_transform(transform, respect_mask)?
        } else {
            document.apply_transform(transform, respect_mask)?
        };
        if changed {
            if mode == TransformMode::ActionLine
                && let Some(line) = &mut self.line
            {
                *line = line.map(|p| transform.point(p));
            }
            if mode == TransformMode::World {
                self.drag_pivot = Some(pivot + transform.translation);
                if self.pivot.is_some() {
                    self.pivot = self.drag_pivot;
                }
            }
        }
        Ok(())
    }
    /// Keep the target switch close to the pivot, outside the handle envelope.
    pub fn inline_mode_toggle(
        &self,
        ui: &egui::Ui,
        document: &Document,
        scene: &Scene,
        op: TransformOperation,
        enabled: bool,
    ) -> (Option<bool>, bool) {
        if op == TransformOperation::Cage
            || !document.active_visible()
            || document.mesh().vertices.is_empty()
        {
            return (None, false);
        }
        let origin = scene.project(self.origin(document, TransformMode::World));
        let reach = if op == TransformOperation::Universal {
            universal_size(scene)
        } else {
            rotation::RADIUS
        };
        let size = Vec2::new(74., 40.);
        let bounds = scene.rect.shrink(8.);
        let right = origin + Vec2::new(reach + 12., 20.);
        let left = origin + Vec2::new(-reach - 12. - size.x, 20.);
        let position = if right.x + size.x <= bounds.right() {
            right
        } else if left.x >= bounds.left() {
            left
        } else {
            origin + Vec2::new(-size.x * 0.5, reach + 12.)
        };
        let mut requested = None;
        let response = egui::Area::new(egui::Id::new("gizmo_affect_model_toggle"))
            .order(egui::Order::Foreground)
            .movable(false)
            .fixed_pos(position.clamp(bounds.min, (bounds.max - size).max(bounds.min)))
            .constrain_to(scene.rect)
            .show(ui.ctx(), |ui| {
                requested = crate::ui::gizmo_target_toggle(ui, self.edit_gizmo, enabled);
            });
        (requested, enabled && response.response.contains_pointer())
    }
    pub fn paint(
        &self,
        document: &Document,
        scene: &Scene,
        painter: &egui::Painter,
        mode: TransformMode,
        op: TransformOperation,
    ) {
        if !document.active_visible() || document.mesh().vertices.is_empty() {
            return;
        }
        if op == TransformOperation::Cage {
            return;
        }
        let origin = scene.project(self.origin(document, mode));
        if mode == TransformMode::ActionLine
            && let Some(line) = self.line
        {
            painter.line_segment(
                line.map(|p| scene.project(p)),
                egui::Stroke::new(3_f32, controls::ACTION),
            );
        }
        let pointer = painter.ctx().pointer_hover_pos();
        let hovered = pointer.and_then(|p| self.hit(document, scene, mode, op, p));
        if matches!(
            op,
            TransformOperation::Rotate | TransformOperation::Universal
        ) {
            controls::marker(
                painter,
                origin,
                controls::Marker::Diamond,
                controls::NEUTRAL,
                false,
            );
            for ring in self.rings(document, scene, mode, op) {
                let highlighted = [self.drag, hovered]
                    .into_iter()
                    .flatten()
                    .any(|h| matches!(h, Handle::Rotate(axis) if (axis - ring.axis).len() < 1e-4));
                ring.paint_with_label(
                    scene,
                    painter,
                    highlighted,
                    op != TransformOperation::Universal || highlighted,
                );
            }
            if let Some(rotation) = &self.rotation {
                controls::label(
                    painter,
                    origin + Vec2::new(16., 16.),
                    &format!("{:+.1}°", rotation.angle.to_degrees()),
                    controls::NEUTRAL,
                );
            } else if mode == TransformMode::ActionLine
                && self.line.is_none_or(|[a, b]| (b - a).len() < 1e-5)
            {
                controls::label(
                    painter,
                    origin + Vec2::new(16., 16.),
                    "Set a line with a direction first",
                    controls::ACTION,
                );
            }
        }
        for (point, handle, color, label) in self.handles(document, scene, mode, op) {
            if mode == TransformMode::World {
                if op == TransformOperation::Universal && matches!(handle, Handle::Axis(..)) {
                    painter.arrow(origin, point - origin, egui::Stroke::new(2_f32, color));
                } else if op != TransformOperation::Universal {
                    painter.line_segment([origin, point], egui::Stroke::new(2_f32, color));
                }
            }
            let highlighted =
                self.drag.is_some_and(|h| h == handle) || hovered.is_some_and(|h| h == handle);
            let marker = if matches!(handle, Handle::Pivot) {
                controls::Marker::Diamond
            } else if op == TransformOperation::Scale
                || matches!(handle, Handle::ScaleAxis(..) | Handle::Uniform)
            {
                controls::Marker::Square
            } else {
                controls::Marker::Circle
            };
            if op != TransformOperation::Universal
                || !matches!(handle, Handle::Axis(..))
                || highlighted
            {
                controls::marker(painter, point, marker, color, highlighted);
            }
            let caption = if mode == TransformMode::World
                && matches!(handle, Handle::Axis(..) | Handle::ScaleAxis(..))
            {
                format!(
                    "{} {}",
                    if op == TransformOperation::Scale || matches!(handle, Handle::ScaleAxis(..)) {
                        "Scale"
                    } else {
                        "Move"
                    },
                    label
                )
            } else {
                label.to_owned()
            };
            if op != TransformOperation::Universal || highlighted {
                controls::label(painter, point + Vec2::new(12., -20.), &caption, color);
            }
        }
    }
}
