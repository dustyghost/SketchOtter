//! Live attraction during extrusion; release commits the validated connection once.
use super::*;
use edit::{EditDrag, EditOutcome};

impl ModelingState {
    pub(super) fn advance_extrude_snap(
        &mut self,
        document: &Document,
        scene: &Scene,
        pointer: Option<Pos2>,
        options: ModelingOptions,
        free: bool,
    ) {
        if !matches!(
            options.tool,
            ModelTool::PointExtrude | ModelTool::EdgeExtrude
        ) {
            return;
        }
        let Some(drag) = &mut self.edit_drag else {
            return;
        };
        let Some(pointer) = pointer else {
            if matches!(&drag.result,Some(Ok(preview)) if !preview.welded_vertices.is_empty()) {
                drag.result = None;
            }
            return;
        };
        if !drag.moved || drag.detached {
            return;
        }
        // Point dragging refreshes its free result every frame. Edge dragging's
        // amount cache needs an explicit refresh when leaving a snap target.
        if options.tool == ModelTool::EdgeExtrude && drag.direct.is_none() {
            drag.result = Some(Self::edit_result(
                document,
                &drag.components,
                drag.anchor,
                options,
                drag.amount,
            ));
        }
        if free || !options.extrude_snap {
            return;
        }
        let result = if options.tool == ModelTool::PointExtrude {
            point_join(document, scene, drag, options)
        } else {
            edge_join(document, scene, pointer, drag, options)
        };
        if let Some(result) = result {
            if let Some(Component::Vertex(target)) = result.snap_target
                && let Some(direct) = &mut drag.direct
            {
                let delta = document.mesh().vertices[target] - drag.anchor;
                direct.direction = delta.norm();
                drag.amount = delta.len();
            }
            drag.result = Some(Ok(result));
        } else if options.tool == ModelTool::EdgeExtrude
            && options.auto_weld
            && let Some(Ok(preview)) = &mut drag.result
        {
            weld_border_tips(document, scene, preview, options);
        }
    }
}

// Two successive extrusions share a root. Only close the seam if the
// resulting side edges coincide with opposite winding at that root.
fn weld_border_tips(
    document: &Document,
    scene: &Scene,
    preview: &mut EditOutcome,
    options: ModelingOptions,
) {
    let source = document.mesh();
    let mesh = &preview.mesh;
    let n = source.vertices.len();
    if mesh.vertices.len() <= n || !mesh.vertices.starts_with(&source.vertices) {
        return;
    }
    let border = mesh.open_model_edges();
    let mut incoming = BTreeMap::new();
    let mut outgoing = BTreeMap::new();
    for &[a, b] in border.values() {
        if a < n && b < n {
            incoming.insert(b, a);
            outgoing.insert(a, b);
        }
    }
    let mut pairs = Vec::new();
    for &[a, b] in border.values() {
        let (tip, neighbor) = match (a < n, b < n) {
            (true, false) => (b, incoming.get(&a)),
            (false, true) => (a, outgoing.get(&b)),
            _ => continue,
        };
        let Some(&target) = neighbor else { continue };
        let p = mesh.vertices[tip];
        let q = mesh.vertices[target];
        if scene.project(p).distance(scene.project(q)) <= options.weld_distance
            && (p - q).len() * scene.scale_at(q) <= options.weld_distance
            && scene.point_unoccluded(q)
            && scene.point_unoccluded(p)
        {
            pairs.push([tip, target]);
        }
    }
    if pairs.is_empty() {
        return;
    }
    let Ok(symmetry) = ModelingSymmetry::new(mesh, document.symmetry()) else {
        return;
    };
    let Ok((joined, targets)) = mesh.weld_moved_vertices(&pairs, options.protect_mask, &symmetry)
    else {
        return;
    };
    if joined.quads.len() != mesh.quads.len() || joined.triangles.len() != mesh.triangles.len() {
        return;
    }
    preview.welded_vertices = targets.values().map(|&i| joined.vertices[i]).collect();
    preview.mesh = joined;
    preview.notice = "Welded nearby border vertices";
}

fn point_join(
    document: &Document,
    scene: &Scene,
    drag: &EditDrag,
    options: ModelingOptions,
) -> Option<EditOutcome> {
    let mesh = document.mesh();
    let source = drag
        .components
        .iter()
        .filter_map(|c| match *c {
            Component::Vertex(v) => Some(v),
            _ => None,
        })
        .min_by(|&a, &b| {
            (mesh.vertices[a] - drag.anchor)
                .len()
                .total_cmp(&(mesh.vertices[b] - drag.anchor).len())
        })?;
    let symmetry = ModelingSymmetry::new(mesh, document.symmetry()).ok()?;
    let copies: BTreeSet<_> = symmetry.vertex_copies(source).into_iter().collect();
    if !drag
        .components
        .iter()
        .all(|c| matches!(c, Component::Vertex(v) if copies.contains(v)))
    {
        return None;
    }
    let pointer =
        scene.project(mesh.vertices[source] + drag.direct.as_ref()?.direction * drag.amount);
    let visible: BTreeSet<_> = mesh
        .polygons()
        .into_iter()
        .filter(|p| p.visible)
        .flat_map(|p| p.vertices)
        .chain(mesh.visible_loose_edges().into_iter().flatten())
        .chain(mesh.loose_vertices.iter().copied())
        .collect();
    let existing: BTreeSet<_> = mesh.model_edges().into_iter().collect();
    let mut targets: Vec<_> = visible
        .into_iter()
        .filter(|v| !copies.contains(v))
        .filter(|&v| !existing.contains(&[source.min(v), source.max(v)]))
        .filter_map(|v| {
            let distance = scene.project(mesh.vertices[v]).distance(pointer);
            (distance <= options.snap_radius && scene.point_unoccluded(mesh.vertices[v]))
                .then_some((distance, v))
        })
        .collect();
    targets.sort_by(|a, b| a.0.total_cmp(&b.0));
    targets.into_iter().take(8).find_map(|(_, target)| {
        let (out, tips) = mesh
            .connect_extruded_point(source, target, options.protect_mask, &symmetry)
            .ok()?;
        Some(EditOutcome::snap_join(
            out,
            tips.into_iter().map(Component::Vertex).collect(),
            Component::Vertex(target),
            (mesh.vertices[target] - mesh.vertices[source]).len(),
        ))
    })
}

fn edge_join(
    document: &Document,
    scene: &Scene,
    pointer: Pos2,
    drag: &EditDrag,
    options: ModelingOptions,
) -> Option<EditOutcome> {
    let mesh = document.mesh();
    let boundaries = mesh.open_model_edges();
    let source = drag
        .components
        .iter()
        .filter_map(|c| match *c {
            Component::Edge(e) => Some(e),
            _ => None,
        })
        .min_by(|a, b| {
            let distance = |e: &[usize; 2]| {
                ((mesh.vertices[e[0]] + mesh.vertices[e[1]]) * 0.5 - drag.anchor).len()
            };
            distance(a).total_cmp(&distance(b))
        })?;
    if !boundaries.contains_key(&source) {
        return None;
    }
    let symmetry = ModelingSymmetry::new(mesh, document.symmetry()).ok()?;
    let copies: BTreeSet<_> = symmetry.edges(&[source]).into_iter().collect();
    if !drag
        .components
        .iter()
        .all(|c| matches!(c, Component::Edge(e) if copies.contains(e)))
    {
        return None;
    }
    let excluded: BTreeSet<_> = copies.iter().flatten().copied().collect();
    let mut targets: Vec<_> = boundaries
        .keys()
        .copied()
        .filter(|e| e.iter().all(|v| !excluded.contains(v)))
        .filter_map(|e| {
            let point = snapping::nearest_edge_point(
                scene,
                pointer,
                mesh.vertices[e[0]],
                mesh.vertices[e[1]],
            );
            let distance = scene.project(point).distance(pointer);
            (distance <= options.snap_radius && scene.point_unoccluded(point))
                .then_some((distance, e))
        })
        .collect();
    targets.sort_by(|a, b| a.0.total_cmp(&b.0));
    targets.into_iter().take(8).find_map(|(_, target)| {
        let out = mesh
            .join_extruded_edge(source, target, options.protect_mask, &symmetry)
            .ok()?;
        let selection = symmetry
            .edges(&[target])
            .into_iter()
            .map(Component::Edge)
            .collect();
        Some(EditOutcome::snap_join(
            out,
            selection,
            Component::Edge(target),
            drag.amount,
        ))
    })
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn extrusion_snap_auto_weld_adjacent_quads_and_undo() {
        let mut mesh = Mesh::default();
        for y in 0..4 {
            for x in 0..5 {
                mesh.vertices
                    .push(Vec3((x as f32 - 2.) * 0.2, (y as f32 - 1.5) * 0.2, 0.));
                if x < 4 && y < 3 {
                    let i = y * 5 + x;
                    mesh.quads.push([i, i + 1, i + 6, i + 5]);
                    mesh.triangles
                        .extend([[i, i + 1, i + 6], [i, i + 6, i + 5]]);
                }
            }
        }
        // First extrusion at the upper right. The next drag should reuse 20.
        mesh.vertices
            .extend([Vec3(0.2, 0.51, 0.), Vec3(0.4, 0.51, 0.)]);
        mesh.quads.push([18, 19, 21, 20]);
        mesh.triangles.extend([[18, 19, 21], [18, 21, 20]]);
        mesh.mask.resize(22, 0.);
        let mut document = Document::default();
        let mut geometry = crate::sculpt::Geometry::new(mesh.clone());
        geometry.submodels.push(crate::sculpt::Submodel {
            name: "Reference".into(),
            metadata: Default::default(),
            mesh_settings: Default::default(),
            mesh: Mesh {
                vertices: vec![
                    Vec3(-1., -1., -0.02),
                    Vec3(1., -1., -0.02),
                    Vec3(1., 1., -0.02),
                    Vec3(-1., 1., -0.02),
                ],
                triangles: vec![[0, 1, 2], [0, 2, 3]],
                quads: vec![[0, 1, 2, 3]],
                mask: vec![0.; 4],
                ..Default::default()
            },
        });
        document.replace_geometry(geometry).unwrap();
        let mut symmetry = document.symmetry().clone();
        symmetry.enabled = false;
        document.set_symmetry(symmetry).unwrap();
        let scene = Scene::from_geometry(
            egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 800.)),
            &Default::default(),
            std::sync::Arc::new(super::super::super::gpu::DisplayMesh::new(&document)),
            false,
        );
        let mut ui = crate::ui::UiState::default();
        ui.modeling.mode = ComponentMode::Edge;
        ui.modeling.set_tool(ModelTool::EdgeExtrude);
        let mut options = ui.modeling.options();
        assert!(options.auto_weld && options.extrude_snap);
        let mut state = ModelingState::default();
        state.sync(&document);
        let anchor = Vec3(0.1, 0.3, 0.);
        state.edit_drag = Some(EditDrag {
            start: scene.project(anchor),
            direct: None,
            detached: false,
            rail: None,
            initial_amount: 0.,
            preview_options: options,
            moved: true,
            scale: scene.scale_at(anchor),
            components: [Component::Edge([17, 18])].into(),
            anchor,
            revision: document.display_revision(),
            amount: 0.2,
            result: None,
        });
        let pointer = scene.project(Vec3(0.1, 0.5, 0.));
        for (snap, weld, shift, radius, expected) in [
            (true, true, false, 12., 23),
            (true, true, true, 12., 24),
            (false, true, false, 12., 24),
            (true, false, false, 12., 24),
            (true, true, false, 1., 24),
            (true, true, false, 12., 23),
        ] {
            options.extrude_snap = snap;
            options.auto_weld = weld;
            options.weld_distance = radius;
            state.advance_extrude_snap(&document, &scene, Some(pointer), options, shift);
            let preview = state
                .edit_drag
                .as_ref()
                .unwrap()
                .result
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap();
            assert_eq!(preview.mesh.vertices.len(), expected);
            assert_eq!(preview.mesh.quads.len(), 14);
            assert_eq!(preview.welded_vertices.len(), 24 - expected);
            assert_eq!(document.mesh(), &mesh);
        }
        state.advance_extrude_snap(&document, &scene, None, options, true);
        assert!(state.preview().is_none());
        state.cancel();
        options.projection.enabled = true;
        options.projection.offset = 0.02;
        state
            .begin_direct(
                &document,
                &scene,
                options,
                scene.project(anchor),
                [Component::Edge([17, 18])].into(),
                anchor,
                super::super::transform::Handle::Free,
                false,
            )
            .unwrap();
        for shift in [false, true, false] {
            state.advance_direct_transform(&document, &scene, Some(pointer), options);
            state.advance_extrude_snap(&document, &scene, Some(pointer), options, shift);
            assert_eq!(
                state.preview().unwrap().vertices.len(),
                if shift { 24 } else { 23 }
            );
        }
        state.commit_edit(&mut document, options).unwrap();
        assert_eq!(document.mesh().vertices.len(), 23);
        assert_eq!(
            document
                .mesh()
                .quads
                .iter()
                .filter(|q| q.contains(&20))
                .count(),
            2
        );
        assert!(!document.mesh().open_model_edges().contains_key(&[18, 20]));
        document.undo();
        assert_eq!(document.mesh(), &mesh);
        document.redo();
        assert_eq!(document.mesh().vertices.len(), 23);
    }

    #[test]
    fn extrusion_snap_join_targets_respect_depth_radius_masks_and_toggle() {
        for perspective in [false, true] {
            let mesh = Mesh {
                vertices: vec![
                    Vec3(-1., -1., 0.),
                    Vec3(1., -1., 0.),
                    Vec3(1., 1., 0.),
                    Vec3(-1., 1., 0.),
                    Vec3(0., 0., -0.5),
                    Vec3(1.4, 1.2, 0.4),
                ],
                triangles: vec![[0, 1, 2], [0, 2, 3]],
                quads: vec![[0, 1, 2, 3]],
                loose_edges: vec![[0, 4], [2, 5]],
                mask: vec![0.; 6],
                ..Default::default()
            };
            let mut document = Document::default();
            document
                .replace_geometry(crate::sculpt::Geometry::new(mesh.clone()))
                .unwrap();
            let camera = crate::camera::Camera {
                yaw: 0.,
                pitch: 0.,
                perspective,
                ..Default::default()
            };
            let scene = Scene::from_geometry(
                egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 800.)),
                &camera,
                std::sync::Arc::new(super::super::super::gpu::DisplayMesh::new(&document)),
                false,
            );
            let mut ui = crate::ui::UiState::default();
            ui.modeling.set_tool(ModelTool::PointExtrude);
            ui.modeling.mode = ComponentMode::Vertex;
            let mut options = ui.modeling.options();
            let mut state = ModelingState::default();
            state.sync(&document);
            let start = scene.project(mesh.vertices[5]);
            state
                .begin_direct(
                    &document,
                    &scene,
                    options,
                    start,
                    [Component::Vertex(5)].into(),
                    mesh.vertices[5],
                    super::super::transform::Handle::Free,
                    false,
                )
                .unwrap();
            let pointer = scene.project(mesh.vertices[1]) + Vec2::new(3., 3.);
            state.advance_direct_transform(&document, &scene, Some(pointer), options);
            state.advance_extrude_snap(&document, &scene, Some(pointer), options, false);
            assert_eq!(
                state
                    .edit_drag
                    .as_ref()
                    .unwrap()
                    .result
                    .as_ref()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .snap_target,
                Some(Component::Vertex(1))
            );
            for (free, enabled) in [(true, true), (false, false)] {
                options.extrude_snap = enabled;
                state.advance_direct_transform(&document, &scene, Some(pointer), options);
                state.advance_extrude_snap(&document, &scene, Some(pointer), options, free);
                assert!(
                    state
                        .edit_drag
                        .as_ref()
                        .unwrap()
                        .result
                        .as_ref()
                        .unwrap()
                        .as_ref()
                        .unwrap()
                        .snap_target
                        .is_none()
                );
            }
            options.extrude_snap = true;
            for pointer in [
                scene.project(mesh.vertices[4]),
                scene.project(mesh.vertices[1]) + Vec2::new(30., 30.),
            ] {
                state.advance_direct_transform(&document, &scene, Some(pointer), options);
                state.advance_extrude_snap(&document, &scene, Some(pointer), options, false);
                assert!(
                    state
                        .edit_drag
                        .as_ref()
                        .unwrap()
                        .result
                        .as_ref()
                        .unwrap()
                        .as_ref()
                        .unwrap()
                        .snap_target
                        .is_none()
                );
            }
            let mut protected = document.geometry_snapshot();
            protected.mesh.mask[1] = 1.;
            document.replace_geometry(protected).unwrap();
            state.advance_direct_transform(&document, &scene, Some(pointer), options);
            state.advance_extrude_snap(&document, &scene, Some(pointer), options, false);
            assert!(
                state
                    .edit_drag
                    .as_ref()
                    .unwrap()
                    .result
                    .as_ref()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .snap_target
                    .is_none()
            );
        }
    }
}
