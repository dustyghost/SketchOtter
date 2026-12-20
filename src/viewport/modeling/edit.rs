//! Shared preview/commit path for measured component operations.
use super::*;
use crate::sculpt::ComponentTransform;
use std::collections::BTreeMap;
pub(super) struct EditOutcome {
    pub mesh: Mesh,
    pub amount: f32,
    pub retain_caps: bool,
    moved_faces: std::collections::BTreeMap<usize, usize>,
    point_tips: BTreeSet<Component>,
    pub snap_target: Option<Component>,
    pub fuse: crate::sculpt::FusePreview,
    pub notice: &'static str,
}
impl EditOutcome {
    fn new(mesh: Mesh, amount: f32, retain_caps: bool) -> Self {
        Self {
            mesh,
            amount,
            retain_caps,
            moved_faces: Default::default(),
            point_tips: Default::default(),
            snap_target: None,
            fuse: Default::default(),
            notice: "",
        }
    }
    pub(super) fn snap_join(
        mesh: Mesh,
        selection: BTreeSet<Component>,
        target: Component,
        amount: f32,
    ) -> Self {
        Self {
            point_tips: selection,
            snap_target: Some(target),
            notice: if matches!(target, Component::Vertex(_)) {
                "Connected to existing vertex"
            } else {
                "Joined open edges"
            },
            ..Self::new(mesh, amount, false)
        }
    }
    pub(super) fn move_weld(
        mesh: Mesh,
        selection: BTreeSet<Component>,
        target: Component,
        amount: f32,
    ) -> Self {
        let mut result = Self::snap_join(mesh, selection, target, amount);
        result.notice = if matches!(target, Component::Vertex(_)) {
            "Welded to existing vertex"
        } else {
            "Welded parallel edges"
        };
        result
    }
    pub(super) fn moved_selection(&self, source: &BTreeSet<Component>) -> BTreeSet<Component> {
        if !self.point_tips.is_empty() {
            return self.point_tips.clone();
        }
        source
            .iter()
            .map(|&c| match c {
                Component::Face(f) => Component::Face(*self.moved_faces.get(&f).unwrap_or(&f)),
                _ => c,
            })
            .collect()
    }
}
pub(super) struct EditDrag {
    pub start: Pos2,
    pub direct: Option<super::transform::DirectDrag>,
    pub detached: bool,
    pub rail: Option<egui::Vec2>,
    pub initial_amount: f32,
    pub preview_options: ModelingOptions,
    pub moved: bool,
    pub scale: f32,
    pub components: BTreeSet<Component>,
    pub anchor: Vec3,
    pub revision: u64,
    pub amount: f32,
    pub result: Option<Result<EditOutcome, String>>,
}
impl ModelTool {
    pub fn is_edit(self) -> bool {
        self.is_component_bevel()
            || self.construction_kind().is_some()
            || matches!(
                self,
                Self::CutCell
                    | Self::Delete
                    | Self::SurfaceSlide
                    | Self::Move
                    | Self::Rotate
                    | Self::Scale
                    | Self::Inset
                    | Self::Bevel
                    | Self::Fuse
                    | Self::Slide
            )
    }
}

fn selected_face_bevel_edges(mesh: &Mesh, faces: &[usize]) -> Vec<[usize; 2]> {
    let polygons = mesh.polygons();
    let selected: BTreeSet<_> = faces.iter().copied().collect();
    let normals: Vec<_> = polygons
        .iter()
        .map(|polygon| {
            let a = mesh.vertices[polygon.vertices[0]];
            (mesh.vertices[polygon.vertices[1]] - a)
                .cross(mesh.vertices[polygon.vertices[2]] - a)
                .norm()
        })
        .collect();
    let mut incident = BTreeMap::<[usize; 2], Vec<usize>>::new();
    for (face, polygon) in polygons.iter().enumerate() {
        for (a, b) in polygon.edges() {
            incident.entry([a.min(b), a.max(b)]).or_default().push(face);
        }
    }
    let boundary: BTreeSet<_> = incident
        .iter()
        .filter_map(|(&edge, adjacent)| {
            let selected_faces: Vec<_> = adjacent
                .iter()
                .filter(|face| selected.contains(face))
                .copied()
                .collect();
            let selection_boundary = !selected_faces.is_empty()
                && (selected_faces.len() < adjacent.len() || adjacent.len() == 1);
            let planar_region_boundary = selected_faces.len() > 1
                && selected_faces.iter().enumerate().any(|(i, &a)| {
                    selected_faces[i + 1..]
                        .iter()
                        .any(|&b| normals[a].dot(normals[b]) < 0.9999)
                });
            (selection_boundary || planar_region_boundary).then_some(edge)
        })
        .collect();
    if !boundary.is_empty() {
        return boundary.into_iter().collect();
    }

    // If a fully selected closed component has no region boundary at all,
    // treat all of its selected edges as the perimeter.
    selected
        .into_iter()
        .filter_map(|face| polygons.get(face))
        .flat_map(|polygon| polygon.edges())
        .map(|(a, b)| [a.min(b), a.max(b)])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

impl ModelingState {
    fn cut_cell(
        components: &BTreeSet<Component>,
        mesh: &Mesh,
        symmetry: &ModelingSymmetry,
        protect: bool,
    ) -> Result<EditOutcome, String> {
        let first = *components
            .first()
            .ok_or("Select a grid face or ridge edge")?;
        let (cell, copies): (_, Vec<Component>) = match first {
            Component::Face(f) => (
                mesh.face_cell_notch(f),
                symmetry
                    .face_copies(f)
                    .into_iter()
                    .map(Component::Face)
                    .collect(),
            ),
            Component::Edge(e) => (
                mesh.cell_notch(e),
                symmetry
                    .edges(&[e])
                    .into_iter()
                    .map(Component::Edge)
                    .collect(),
            ),
            Component::Vertex(_) => return Err("Cut one cell needs a face or ridge edge".into()),
        };
        if !components.iter().all(|c| copies.contains(c)) {
            return Err(
                "Select one grid face or ridge edge. Its symmetry copies can be selected too."
                    .into(),
            );
        }
        let cell = cell.ok_or("Choose a rectangular grid face or a right-angle ridge edge")?;
        let (mesh, moved_faces) = cell.apply(mesh, protect, symmetry)?;
        Ok(EditOutcome {
            moved_faces,
            ..EditOutcome::new(mesh, cell.travel().len(), false)
        })
    }

    pub(super) fn cap_selection(
        source: &Mesh,
        out: &Mesh,
        selected: &BTreeSet<Component>,
    ) -> BTreeSet<Component> {
        selected
            .iter()
            .filter_map(|c| {
                if let Component::Face(f) = *c {
                    let new = if f < source.quads.len() {
                        f
                    } else {
                        out.quads.len() + f - source.quads.len()
                    };
                    (new < out.polygons().len()).then_some(Component::Face(new))
                } else {
                    None
                }
            })
            .collect()
    }

    pub(super) fn update_edit_preview(
        &mut self,
        document: &Document,
        point: Option<Pos2>,
        mut options: ModelingOptions,
    ) {
        if !options.tool.is_edit() {
            self.edit_drag = None;
            return;
        }
        if let Some(drag) = &mut self.edit_drag {
            if options.tool == ModelTool::Slide {
                // Keep the view-relative rail choice fixed for the whole drag.
                options.transform_direction = drag.preview_options.transform_direction;
            }
            if drag.direct.is_some() {
                return;
            }
            let previous_amount = drag.amount;
            if options.tool == ModelTool::CutCell {
                drag.amount = options.amount;
            } else if let Some(point) = point {
                drag.moved |= point.distance(drag.start) > 3.;
                if !drag.moved {
                    if options.tool != ModelTool::Fuse {
                        return;
                    }
                    if !options.tap_repeat {
                        drag.result = None;
                        return;
                    }
                    drag.amount = options.amount;
                } else {
                    let travel = drag.start.y - point.y;
                    drag.amount = match options.tool {
                        ModelTool::Slide => {
                            let rail = drag.rail.unwrap_or(egui::Vec2::ZERO);
                            ((point - drag.start).dot(rail) / rail.length_sq().max(1.))
                                .clamp(-0.999, 0.999)
                        }
                        ModelTool::EdgeSplit | ModelTool::EdgeCollapse => {
                            let rail = drag.rail.unwrap_or(egui::Vec2::ZERO);
                            let fraction = drag.initial_amount
                                + (point - drag.start).dot(rail) / rail.length_sq().max(1.);
                            if options.tool == ModelTool::EdgeSplit {
                                fraction.clamp(0.001, 0.999)
                            } else {
                                fraction.clamp(0., 1.)
                            }
                        }
                        ModelTool::PointSplit => drag.initial_amount + travel / drag.scale,
                        ModelTool::Rotate => travel,
                        ModelTool::Scale => (travel / 150.).exp(),
                        _ => travel / drag.scale,
                    };
                }
            }
            if drag.result.is_some()
                && drag.preview_options == options
                && previous_amount == drag.amount
            {
                return;
            }
            drag.preview_options = options;
            drag.result = Some(Self::edit_result(
                document,
                &drag.components,
                drag.anchor,
                options,
                drag.amount,
            ));
        }
    }
    pub(super) fn edit_result(
        document: &Document,
        components: &BTreeSet<Component>,
        anchor: Vec3,
        options: ModelingOptions,
        amount: f32,
    ) -> Result<EditOutcome, String> {
        if !amount.is_finite() {
            return Err("Amount must be finite".into());
        }
        let mesh = document.mesh();
        if options.tool == ModelTool::Delete {
            let faces: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Face(f) = c {
                        Some(*f)
                    } else {
                        None
                    }
                })
                .collect();
            let edges: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Edge(e) = c {
                        Some(*e)
                    } else {
                        None
                    }
                })
                .collect();
            let vertices: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Vertex(v) = c {
                        Some(*v)
                    } else {
                        None
                    }
                })
                .collect();
            let result = mesh.delete_model_components(
                &faces,
                &edges,
                &vertices,
                options.delete_keep_vertices,
                options.protect_mask,
                &ModelingSymmetry::new(mesh, document.symmetry())?,
            )?;
            return Ok(EditOutcome::new(result, 0., false));
        }
        if options.tool == ModelTool::CutCell {
            let symmetry = ModelingSymmetry::new(mesh, document.symmetry())?;
            return Self::cut_cell(components, mesh, &symmetry, options.protect_mask);
        }
        let polygons = mesh.polygons();
        let vertices: BTreeSet<_> = components
            .iter()
            .flat_map(|c| match *c {
                Component::Vertex(v) => vec![v],
                Component::Edge(e) => e.to_vec(),
                Component::Face(f) => polygons
                    .get(f)
                    .map(|p| p.vertices.clone())
                    .unwrap_or_default(),
            })
            .collect();
        if options.tool == ModelTool::SurfaceSlide {
            let direction = if options.transform_direction.len() > 1e-7 {
                options.transform_direction
            } else {
                options.axis.vector()
            };
            let result = mesh.slide_components(
                &vertices.into_iter().collect::<Vec<_>>(),
                anchor,
                direction * amount,
                options.protect_mask,
                &ModelingSymmetry::new(mesh, document.symmetry())?,
            )?;
            return Ok(EditOutcome::new(result, amount, false));
        }
        if options.tool.is_component_bevel()
            || (options.tool == ModelTool::Bevel && options.span == SelectionSpan::Flat)
            || (options.tool == ModelTool::Bevel && options.span == SelectionSpan::Group)
        {
            let mut edges: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Edge(e) = c {
                        Some(*e)
                    } else {
                        None
                    }
                })
                .collect();
            let mut points: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Vertex(v) = c {
                        Some(*v)
                    } else {
                        None
                    }
                })
                .collect();
            let faces: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Face(f) = c {
                        Some(*f)
                    } else {
                        None
                    }
                })
                .collect();
            if options.tool == ModelTool::FaceChamfer
                || (options.tool == ModelTool::Bevel && options.span == SelectionSpan::Group)
            {
                edges = selected_face_bevel_edges(mesh, &faces);
                points.clear();
            } else if options.tool == ModelTool::Bevel && options.span == SelectionSpan::Flat {
                edges = mesh.expand_flat_island_components(&edges, &points, &faces)?;
                points.clear();
            } else if options.bevel_follow_edge_loop {
                (edges, points) = mesh.follow_bevel_edge_loops(&edges, &points)?;
            }
            let result = mesh.bevel_components(
                &edges,
                &points,
                amount,
                if options.tool != ModelTool::FaceChamfer
                    && (options.tool.rounded_bevel() || options.tool == ModelTool::Bevel)
                {
                    options.bevel_segments
                } else {
                    1
                },
                &ModelingSymmetry::new(mesh, document.symmetry())?,
            )?;
            mesh.check_model_protection(&result, options.protect_mask)?;
            return Ok(EditOutcome::new(result, amount, false));
        }
        if let Some(kind) = options.tool.construction_kind() {
            let faces: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Face(f) = c {
                        Some(*f)
                    } else {
                        None
                    }
                })
                .collect();
            let edges: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Edge(e) = c {
                        Some(*e)
                    } else {
                        None
                    }
                })
                .collect();
            let points: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Vertex(v) = c {
                        Some(*v)
                    } else {
                        None
                    }
                })
                .collect();
            let c = options.construction;
            if options.tool == ModelTool::PointExtrude {
                let symmetry = ModelingSymmetry::new(mesh, document.symmetry())?;
                let touched: Vec<_> = points
                    .iter()
                    .flat_map(|&v| symmetry.vertex_copies(v))
                    .collect();
                mesh.protect_model_vertices(&touched, options.protect_mask)?;
            }
            let result = if options.tool == ModelTool::PointExtrude {
                if options.transform_direction.len() < 1e-7 {
                    return Err("Drag first to set the extrusion direction".into());
                }
                mesh.extrude_points_by(
                    &points,
                    anchor,
                    options.transform_direction * amount,
                    &ModelingSymmetry::new(mesh, document.symmetry())?,
                )?
            } else {
                mesh.build_components(
                    kind,
                    &faces,
                    &edges,
                    &points,
                    anchor,
                    crate::sculpt::ComponentBuildOptions {
                        amount,
                        width: c.width,
                        round: c.round,
                        double_ring: c.double_ring,
                        triangulate: c.triangulate,
                        crease: c.crease,
                        other_side: c.other_side,
                    },
                    &ModelingSymmetry::new(mesh, document.symmetry())?,
                )?
            };
            mesh.check_model_protection(&result, options.protect_mask)?;
            let tips = if options.tool == ModelTool::PointExtrude {
                (mesh.vertices.len()..result.vertices.len())
                    .map(Component::Vertex)
                    .collect()
            } else {
                BTreeSet::new()
            };
            return Ok(EditOutcome {
                point_tips: tips,
                ..EditOutcome::new(result, amount, false)
            });
        }
        if matches!(
            options.tool,
            ModelTool::Extrude | ModelTool::Inset | ModelTool::Bevel | ModelTool::Fuse
        ) {
            let faces: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Face(f) = c {
                        Some(*f)
                    } else {
                        None
                    }
                })
                .collect();
            let symmetry = ModelingSymmetry::new(mesh, document.symmetry())?;
            let result = if options.tool == ModelTool::Fuse || options.tool == ModelTool::Extrude {
                let r = if options.tool == ModelTool::Fuse {
                    mesh.extrude_symmetric_contact(
                        &faces,
                        amount,
                        crate::sculpt::ExtrudeContact {
                            join: options.join,
                            loops: true,
                            snap: options.snap,
                        },
                        &symmetry,
                    )?
                } else {
                    mesh.extrude_model(&faces, amount, options.join, options.individual, &symmetry)?
                };
                EditOutcome {
                    mesh: r.mesh,
                    amount: r.distance,
                    moved_faces: Default::default(),
                    point_tips: Default::default(),
                    snap_target: None,
                    retain_caps: !r.joined && !r.collapsed,
                    fuse: r.preview,
                    notice: if r.partial_contact {
                        "Some regions snapped; others have no compatible contact"
                    } else if r.varying_distance {
                        "Regions snapped at different depths; amount shows requested travel"
                    } else if r.joined && r.collapsed {
                        "Regions snapped to caps and edge loops"
                    } else if r.joined {
                        "Tunnel snapped"
                    } else if r.collapsed {
                        "Edge loop snapped"
                    } else if options.tool == ModelTool::Fuse {
                        "No compatible contact; free extrusion"
                    } else {
                        ""
                    },
                }
            } else {
                let kind = if options.tool == ModelTool::Inset {
                    crate::sculpt::Construction::Inset
                } else {
                    crate::sculpt::Construction::Bevel
                };
                EditOutcome::new(
                    mesh.construct_symmetric(&faces, amount, kind, options.individual, &symmetry)?,
                    amount,
                    true,
                )
            };
            mesh.check_model_protection(&result.mesh, options.protect_mask)?;
            return Ok(result);
        }
        if options.tool == ModelTool::Slide {
            let edges: Vec<_> = components
                .iter()
                .filter_map(|c| {
                    if let Component::Edge(e) = c {
                        Some(*e)
                    } else {
                        None
                    }
                })
                .collect();
            let result = mesh.slide_model_edges(
                &edges,
                amount,
                if options.transform_direction.len() > 0. {
                    options.transform_direction
                } else {
                    options.axis.vector()
                },
                anchor,
                options.protect_mask,
                &ModelingSymmetry::new(mesh, document.symmetry())?,
            )?;
            mesh.check_model_protection(&result, options.protect_mask)?;
            return Ok(EditOutcome::new(result, amount, false));
        }
        if options.tool == ModelTool::LoopCut {
            let edge = components
                .iter()
                .find_map(|c| {
                    if let Component::Edge(e) = c {
                        Some(*e)
                    } else {
                        None
                    }
                })
                .ok_or("Select an edge to repeat the cut")?;
            let result = mesh
                .insert_protected_edge_loops(
                    edge,
                    options.loop_count,
                    amount,
                    options.protect_mask,
                    &ModelingSymmetry::new(mesh, document.symmetry())?,
                )?
                .mesh;
            mesh.check_model_protection(&result, options.protect_mask)?;
            return Ok(EditOutcome::new(result, amount, false));
        }
        let direct = options.interaction != ModelInteraction::Axis;
        let axis = if direct {
            if options.tool == ModelTool::Scale && options.interaction == ModelInteraction::Free {
                Vec3::default()
            } else {
                options.transform_direction
            }
        } else if options.axis == ModelAxis::Normal {
            let mut normal = Vec3::default();
            for p in &polygons {
                if p.vertices.iter().all(|v| vertices.contains(v)) {
                    let a = mesh.vertices[p.vertices[0]];
                    normal = normal
                        + (mesh.vertices[p.vertices[1]] - a)
                            .cross(mesh.vertices[p.vertices[2]] - a);
                }
            }
            if normal.len() < 1e-8 {
                return Err("Normal axis needs a face region with a shared direction".into());
            }
            normal.norm()
        } else {
            options.axis.vector()
        };
        if direct && axis.len() < 1e-8 && options.tool != ModelTool::Scale {
            return Ok(EditOutcome::new(mesh.clone(), amount, false));
        }
        let symmetry = ModelingSymmetry::new(mesh, document.symmetry())?;
        let transform = match options.tool {
            ModelTool::Move => ComponentTransform::Move(axis * amount),
            ModelTool::Rotate => ComponentTransform::Rotate(axis, amount.to_radians()),
            ModelTool::Scale => ComponentTransform::Scale(
                if !direct && options.axis == ModelAxis::Uniform {
                    Vec3::default()
                } else {
                    axis
                },
                amount,
            ),
            _ => return Err("Choose a component edit".into()),
        };
        mesh.transform_components(
            &vertices.into_iter().collect::<Vec<_>>(),
            anchor,
            transform,
            options.protect_mask,
            &symmetry,
        )
        .map(|mesh| EditOutcome::new(mesh, amount, false))
    }
    pub(super) fn commit_edit(
        &mut self,
        document: &mut Document,
        mut options: ModelingOptions,
    ) -> Result<(), String> {
        self.notice = None;
        let Some(drag) = self.edit_drag.take() else {
            return Ok(());
        };
        if options.tool == ModelTool::Slide && drag.moved {
            options.transform_direction = drag.preview_options.transform_direction;
        }
        if drag.detached && !drag.moved {
            return Ok(());
        }
        if let Some(direct) = &drag.direct {
            if !drag.moved && direct.gizmo {
                return Ok(());
            }
            if drag.moved {
                options.transform_direction = direct.direction;
            }
        }
        let result = if options.tool == ModelTool::CutCell
            || (options.tool == ModelTool::Fuse && options.tap_repeat && drag.result.is_some())
        {
            drag.result
                .ok_or("Press a component to preview the edit")??
        } else if !drag.moved {
            if !options.tap_repeat && !options.tool.instant() {
                return Ok(());
            }
            Self::edit_result(
                document,
                &drag.components,
                drag.anchor,
                options,
                options.amount,
            )?
        } else {
            drag.result.ok_or("Drag to preview the edit")??
        };
        if result.mesh == *document.mesh() {
            return Ok(());
        }
        let snapped = result.snap_target.is_some();
        let selection = if snapped
            || options.tool.is_transform()
            || matches!(
                options.tool,
                ModelTool::Slide
                    | ModelTool::SurfaceSlide
                    | ModelTool::CutCell
                    | ModelTool::PointExtrude
            ) {
            result.moved_selection(&drag.components)
        } else if result.retain_caps
            && matches!(
                options.tool,
                ModelTool::Inset | ModelTool::Bevel | ModelTool::Extrude
            )
        {
            Self::cap_selection(document.mesh(), &result.mesh, &drag.components)
        } else {
            BTreeSet::new()
        };
        let amount = result.amount;
        document.commit_modeling(
            result.mesh,
            if drag.detached {
                "Duplicate vertices"
            } else {
                options.tool.label()
            },
            drag.revision,
            options.new_group,
        )?;
        self.sync(document);
        let mut last = options;
        last.amount = amount;
        self.notice = (!result.notice.is_empty()).then_some(result.notice);
        self.last_edit = (!snapped && !drag.detached).then_some(last);
        self.requested_amount = Some(amount);
        if options.tool.is_transform() || options.tool == ModelTool::PointExtrude {
            self.requested_direction = Some(options.transform_direction);
        }
        self.selection_anchor = Some(
            if drag.direct.is_some()
                && matches!(options.tool, ModelTool::Move | ModelTool::PointExtrude)
            {
                drag.anchor + options.transform_direction * amount
            } else {
                drag.anchor
            },
        );
        self.selected = selection;
        Ok(())
    }
    pub fn preview_fuse_amount(
        &mut self,
        document: &Document,
        options: ModelingOptions,
    ) -> Result<(), String> {
        if options.tool != ModelTool::Fuse {
            return Err("Choose Extrude and fuse to preview its distance".into());
        }
        self.update_preview(document, None, Some(options), true, false);
        self.fuse_amount_preview = None;
        if self.selected.is_empty() {
            return Err("Select faces to preview the fuse".into());
        }
        let result = Self::edit_result(
            document,
            &self.selected,
            Vec3::default(),
            options,
            options.amount,
        )?;
        self.fuse_amount_preview = Some(FuseAmountPreview {
            options,
            selected: self.selected.clone(),
            result,
        });
        Ok(())
    }

    pub fn apply_amount(
        &mut self,
        document: &mut Document,
        options: ModelingOptions,
    ) -> Result<(), String> {
        self.notice = None;
        self.sync(document);
        let vertices = self.selected_vertices(document.mesh());
        let anchor = self
            .selection_anchor
            .or_else(|| vertices.first().map(|&v| document.mesh().vertices[v]))
            .ok_or("Select components first")?;
        let result = Self::edit_result(document, &self.selected, anchor, options, options.amount)?;
        if result.mesh == *document.mesh() {
            return Ok(());
        }
        let selection = if options.tool.is_transform()
            || matches!(
                options.tool,
                ModelTool::Slide
                    | ModelTool::SurfaceSlide
                    | ModelTool::CutCell
                    | ModelTool::PointExtrude
            ) {
            result.moved_selection(&self.selected)
        } else if result.retain_caps
            && matches!(
                options.tool,
                ModelTool::Inset | ModelTool::Bevel | ModelTool::Extrude
            )
        {
            Self::cap_selection(document.mesh(), &result.mesh, &self.selected)
        } else {
            BTreeSet::new()
        };
        let mut options = options;
        options.amount = result.amount;
        document.commit_modeling(
            result.mesh,
            options.tool.label(),
            self.revision,
            options.new_group,
        )?;
        self.selected = selection;
        self.revision = document.display_revision();
        self.notice = (!result.notice.is_empty()).then_some(result.notice);
        self.last_edit = Some(options);
        self.requested_amount = Some(options.amount);
        self.symmetry = None;
        Ok(())
    }
}
impl Viewport {
    pub(super) fn update_edit_gesture(
        &mut self,
        document: &Document,
        scene: &Scene,
        mut model: ModelingOptions,
        hover: Option<Component>,
        point: Option<Pos2>,
        pressed: bool,
    ) {
        if !pressed || self.session.gesture.is_some() {
            return;
        }
        let (Some(component), Some(point)) = (hover, point) else {
            return;
        };
        self.modeling.fuse_amount_preview = None;
        let targets = if model.tool == ModelTool::CutCell {
            Ok(vec![component])
        } else if self.modeling.selected.contains(&component) {
            Ok(self.modeling.selected.iter().copied().collect::<Vec<_>>())
        } else {
            Self::selection_target(
                component,
                point,
                model.span,
                model.flat_angle,
                document.mesh(),
                scene,
                None,
            )
        };
        match targets {
            Ok(targets) => {
                let mesh = document.mesh();
                let anchor = match component {
                    Component::Vertex(v)
                        if model.tool == ModelTool::PointExtrude
                            || mesh.loose_vertices.contains(&v)
                            || mesh.loose_edges.iter().any(|e| e.contains(&v)) =>
                    {
                        mesh.vertices[v]
                    }
                    Component::Edge(edge) if mesh.loose_edges.contains(&edge) => {
                        let start = mesh.vertices[edge[0]];
                        let delta = mesh.vertices[edge[1]] - start;
                        let distance = scene
                            .axis_parameter(point, start, delta.norm())
                            .unwrap_or(delta.len() * 0.5)
                            .clamp(0., delta.len());
                        start + delta.norm() * distance
                    }
                    _ => scene.pick(point).map_or(Vec3::default(), |h| h.0),
                };
                if model.tool.is_transform() && model.interaction == ModelInteraction::Gizmo {
                    self.modeling.selected = targets.into_iter().collect();
                    self.modeling.selection_anchor = Some(anchor);
                    self.modeling.symmetry = None;
                    self.session.gesture = Some(Gesture::Modeling);
                    return;
                }
                if model.tool == ModelTool::PointExtrude
                    || model.tool == ModelTool::SurfaceSlide
                    || (model.tool.is_transform() && model.interaction == ModelInteraction::Free)
                {
                    match self.modeling.begin_direct(
                        document,
                        scene,
                        model,
                        point,
                        targets.into_iter().collect(),
                        anchor,
                        super::transform::Handle::Free,
                        false,
                    ) {
                        Ok(()) => self.session.gesture = Some(Gesture::Modeling),
                        Err(e) => self.status = Some(e),
                    }
                    return;
                }
                let components = targets.into_iter().collect();
                let slide_rail = if model.tool == ModelTool::Slide {
                    // Probe the actual surface rails, not the selected edge's
                    // tangent or a world-axis transform. Use the most legible
                    // projection at the grabbed edge and latch it until release.
                    [scene.right, scene.up]
                        .into_iter()
                        .filter_map(|direction| {
                            model.transform_direction = direction;
                            let preview = ModelingState::edit_result(
                                document,
                                &components,
                                anchor,
                                model,
                                0.5,
                            )
                            .ok()?;
                            let Component::Edge([a, b]) = component else {
                                return None;
                            };
                            let rail = scene.project(preview.mesh.vertices[a])
                                - scene.project(document.mesh().vertices[a])
                                + (scene.project(preview.mesh.vertices[b])
                                    - scene.project(document.mesh().vertices[b]));
                            Some((direction, rail))
                        })
                        .max_by(|a, b| a.1.length_sq().total_cmp(&b.1.length_sq()))
                } else {
                    None
                };
                if let Some((direction, _)) = slide_rail {
                    model.transform_direction = direction;
                }
                let preview_on_press =
                    matches!(model.tool, ModelTool::PointSplit | ModelTool::CutCell)
                        || (model.tool == ModelTool::Fuse && model.tap_repeat);
                let result = preview_on_press.then(|| {
                    ModelingState::edit_result(document, &components, anchor, model, model.amount)
                });
                self.modeling.edit_drag = Some(EditDrag {
                    detached: false,
                    direct: None,
                    start: point,
                    rail: if model.tool == ModelTool::Slide {
                        slide_rail.map(|(_, rail)| rail)
                    } else if let Component::Edge([a, b]) = component {
                        let delta = scene.project(document.mesh().vertices[b])
                            - scene.project(document.mesh().vertices[a]);
                        Some(
                            if (document.mesh().vertices[a] - anchor).len()
                                <= (document.mesh().vertices[b] - anchor).len()
                            {
                                delta
                            } else {
                                -delta
                            },
                        )
                    } else {
                        None
                    },
                    initial_amount: model.amount,
                    preview_options: model,
                    moved: false,
                    scale: scene.scale_at(anchor),
                    components,
                    anchor,
                    revision: document.display_revision(),
                    amount: model.amount,
                    result,
                });
                self.session.gesture = Some(Gesture::Modeling);
            }
            Err(e) => self.status = Some(e),
        }
    }
}

impl ModelingState {
    pub fn topology_edit(
        &mut self,
        document: &mut Document,
        edit: crate::sculpt::TopologyEdit,
        protect: bool,
        new_group: bool,
        bridge_segments: u32,
    ) -> Result<(), String> {
        self.sync(document);
        let result = self.build_topology_edit(document, edit, protect, bridge_segments, None)?;
        document.commit_modeling(result, edit.label(), self.revision, new_group)?;
        self.sync(document);
        Ok(())
    }

    pub fn preview_boundary(
        &mut self,
        document: &Document,
        protect: bool,
        new_group: bool,
        options: crate::sculpt::CapOptions,
    ) -> Result<(), String> {
        self.sync(document);
        self.cancel_boundary();
        use crate::sculpt::CapStrategy;
        let request = BoundaryRequest {
            options,
            selected: self.selected.clone(),
            symmetry: document.symmetry().clone(),
            protect,
            new_group,
            revision: document.display_revision(),
        };
        let edit = crate::sculpt::TopologyEdit::Fill;
        let edges: Vec<_> = self
            .selected
            .iter()
            .filter_map(|component| match component {
                Component::Edge(edge) => Some(*edge),
                _ => None,
            })
            .collect();
        if matches!(options.strategy, CapStrategy::Quads | CapStrategy::Adaptive)
            && edges.len() > 128
        {
            document.require_modeling()?;
            let source = document.mesh().clone();
            let symmetry = request.symmetry.clone();
            let worker = crate::background_job::BackgroundJob::start(
                "preview-dense-boundary-fill",
                move |cancel| {
                    let symmetry = ModelingSymmetry::new(&source, &symmetry)?;
                    let touched: Vec<_> = edges
                        .iter()
                        .flatten()
                        .copied()
                        .flat_map(|v| symmetry.vertex_copies(v))
                        .collect();
                    source.protect_model_vertices(&touched, protect)?;
                    let candidate = source
                        .fill_model_boundary_cancellable(&edges, &symmetry, options, cancel)?;
                    source.check_model_protection(&candidate, protect)?;
                    Ok(candidate)
                },
            )?;
            self.boundary_job = Some(BoundaryJob { worker, request });
            return Ok(());
        }

        let mesh = self.build_topology_edit(document, edit, protect, 1, Some(options))?;
        self.install_boundary_preview(document, mesh, request)
    }

    pub fn boundary_preview_busy(&self) -> bool {
        self.boundary_job.is_some()
    }

    pub fn poll_boundary_preview(
        &mut self,
        document: &Document,
        protect: bool,
        new_group: bool,
        options: crate::sculpt::CapOptions,
    ) -> Result<(), String> {
        let Some(job) = self.boundary_job.as_mut() else {
            return Ok(());
        };
        if !job
            .request
            .matches(document, &self.selected, protect, new_group)
            || job.request.options != options
            || document.require_modeling().is_err()
        {
            self.cancel_boundary();
            return Ok(());
        }
        let Some(result) = job.worker.poll() else {
            return Ok(());
        };
        let job = self.boundary_job.take().unwrap();
        self.install_boundary_preview(document, result?, job.request)
    }

    fn install_boundary_preview(
        &mut self,
        document: &Document,
        mut mesh: Mesh,
        request: BoundaryRequest,
    ) -> Result<(), String> {
        if request.new_group {
            document
                .prepare_modeling_group(&mut mesh, crate::sculpt::TopologyEdit::Fill.label())?;
        }
        let options = request.options;
        let source = document.mesh();
        let quads = mesh.quads.len() - source.quads.len();
        let added_faces = &mesh.triangles[source.triangles.len()..];
        let triangles = added_faces.len() - 2 * quads;
        let mut summary = format!("{quads} quads · {triangles} triangles");
        if options.strategy == crate::sculpt::CapStrategy::Quads && triangles > 0 {
            summary.push_str(" · Triangles retained where the quad layout did not fit");
        }
        if options.strategy == crate::sculpt::CapStrategy::Adaptive {
            summary.push_str(&format!(
                " · Fairing movement limit {}% of target spacing",
                options.fairing_limit
            ));
            let worst_aspect = added_faces
                .iter()
                .map(|face| {
                    let [a, b, c] = face.map(|v| mesh.vertices[v]);
                    let longest_squared = [(b - a), (c - b), (a - c)]
                        .into_iter()
                        .map(|edge| edge.dot(edge))
                        .fold(0_f32, f32::max);
                    longest_squared / (b - a).cross(c - a).len()
                })
                .fold(0_f32, f32::max);
            if worst_aspect > 12. {
                summary.push_str(" · Some faces are narrow. Compare a coarser preview.");
            }
        }
        if options.strategy == crate::sculpt::CapStrategy::Grid {
            let added = mesh.vertices.len() - source.vertices.len();
            summary.push_str(&format!(" · {added} interior vertices"));
        }
        self.boundary_preview = Some(BoundaryPreview {
            mesh,
            show_opening: false,
            summary,
            request,
        });
        Ok(())
    }

    pub fn boundary_preview_ready(
        &self,
        document: &Document,
        protect: bool,
        new_group: bool,
    ) -> bool {
        self.boundary_preview.as_ref().is_some_and(|preview| {
            preview
                .request
                .matches(document, &self.selected, protect, new_group)
        })
    }

    pub fn boundary_preview_summary(&self) -> Option<&str> {
        self.boundary_preview
            .as_ref()
            .map(|preview| preview.summary.as_str())
    }

    pub fn boundary_show_opening(&self) -> bool {
        self.boundary_preview
            .as_ref()
            .is_some_and(|preview| preview.show_opening)
    }

    pub fn toggle_boundary_comparison(&mut self) {
        if let Some(preview) = &mut self.boundary_preview {
            preview.show_opening = !preview.show_opening;
        }
    }

    pub fn cancel_boundary(&mut self) {
        self.boundary_preview = None;
        self.boundary_job = None;
    }

    pub fn apply_boundary(
        &mut self,
        document: &mut Document,
        protect: bool,
        new_group: bool,
        options: crate::sculpt::CapOptions,
    ) -> Result<(), String> {
        if !self.boundary_preview_ready(document, protect, new_group)
            || self
                .boundary_preview
                .as_ref()
                .is_some_and(|preview| preview.request.options != options)
        {
            self.cancel_boundary();
            return Err("Preview the selected boundary again before applying".into());
        }
        let preview = self.boundary_preview.take().unwrap();
        document.commit_modeling(
            preview.mesh,
            crate::sculpt::TopologyEdit::Fill.label(),
            preview.request.revision,
            false,
        )?;
        self.sync(document);
        Ok(())
    }

    /// Build and validate a candidate without changing the document or history.
    fn build_topology_edit(
        &self,
        document: &Document,
        edit: crate::sculpt::TopologyEdit,
        protect: bool,
        bridge_segments: u32,
        cap_options: Option<crate::sculpt::CapOptions>,
    ) -> Result<Mesh, String> {
        document.require_modeling()?;
        let mut faces = Vec::new();
        let mut edges = Vec::new();
        let mut vertices = Vec::new();
        for c in &self.selected {
            match *c {
                Component::Face(f) => faces.push(f),
                Component::Edge(e) => edges.push(e),
                Component::Vertex(v) => vertices.push(v),
            }
        }
        let symmetry = ModelingSymmetry::new(document.mesh(), document.symmetry())?;
        if matches!(
            edit,
            crate::sculpt::TopologyEdit::Connect
                | crate::sculpt::TopologyEdit::Fill
                | crate::sculpt::TopologyEdit::CreateFace
                | crate::sculpt::TopologyEdit::BridgeChains
        ) {
            // Caps add faces without removing existing polygons, so also check
            // their boundary vertices, including all symmetry copies.
            let touched: Vec<_> = edges
                .iter()
                .flatten()
                .copied()
                .chain(vertices.iter().copied())
                .flat_map(|v| symmetry.vertex_copies(v))
                .collect();
            document.mesh().protect_model_vertices(&touched, protect)?;
        }
        let result = if let Some(options) = cap_options {
            document
                .mesh()
                .fill_model_boundary(&edges, &symmetry, options)?
        } else if edit == crate::sculpt::TopologyEdit::DeleteLoop {
            document
                .mesh()
                .remove_protected_loops(&edges, true, protect, &symmetry)?
        } else if edit == crate::sculpt::TopologyEdit::BridgeChains {
            document
                .mesh()
                .bridge_model_chains(&edges, bridge_segments, &symmetry)?
        } else {
            document
                .mesh()
                .edit_model_topology(edit, &faces, &edges, &vertices, &symmetry)?
        };
        document.mesh().check_model_protection(&result, protect)?;
        Ok(result)
    }
}

impl BoundaryRequest {
    fn matches(
        &self,
        document: &Document,
        selection: &std::collections::BTreeSet<Component>,
        protect: bool,
        new_group: bool,
    ) -> bool {
        self.revision == document.display_revision()
            && &self.selected == selection
            && &self.symmetry == document.symmetry()
            && self.protect == protect
            && self.new_group == new_group
    }
}

impl ModelingState {
    pub fn repeat_last(
        &mut self,
        document: &mut Document,
        mode: ComponentMode,
        protect_mask: bool,
    ) -> Result<(), String> {
        let mut options = self
            .last_edit
            .ok_or("Complete a measured edit before repeating")?;
        if mode != options.mode {
            return Err("Choose the same component mode as the last edit before repeating".into());
        }
        options.protect_mask = protect_mask;
        self.apply_amount(document, options)
    }
}
