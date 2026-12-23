use super::*;
use crate::viewport::{Component, ComponentMode, RegionShape};
use crate::{sculpt::Vec3, viewport::ModelTool};
#[test]
#[ignore = "requires Vulkan; actual Q topology and Z selection controls"]
fn region_selection_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for size in [[1100, 900], [760, 720]] {
        let mut g = Guide::new(&directory, size);
        g.interactive = true;
        g.toolbar = false;
        let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
        cube.divisions = [3; 3];
        g.app
            .document
            .replace_geometry(crate::sculpt::Geometry::new(cube.mesh().unwrap()))
            .unwrap();
        g.app.camera.yaw = 0.;
        g.app.camera.pitch = 0.;
        g.app.camera.zoom = 0.6;
        g.app.dispatch(Command::ModelingMode(true), &g.ctx);
        g.app
            .dispatch(Command::ModelingComponent(ComponentMode::Vertex), &g.ctx);
        let rect = g.frame(vec![]).0;
        let q = g.app.document.mesh().quads[0];
        g.app.viewport.modeling.selected =
            [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
        g.frame(vec![]);
        g.app.open_quick_menu(&g.ctx, Action::ViewportContextMenu);
        g.app.ui.viewport_menu.position = Some(rect.min + egui::vec2(15., 15.));
        g.save(&format!("modeling-topology-q-{}", size[0]));
        let before = g.app.document.geometry_snapshot();
        click_guide_label(&mut g, "Connect vertices");
        assert_eq!(
            g.app.document.mesh().quads.len(),
            before.mesh.quads.len() - 1
        );
        assert!(g.app.ui.viewport_menu.context.is_none());
        g.app.dispatch(Command::Undo, &g.ctx);
        g.app.ui.preferences.selection_mode = preferences::SelectionMode::Components;
        g.app.ui.preferences.component_region_shape = RegionShape::Lasso;
        g.frame(vec![]);
        g.app.open_quick_menu(&g.ctx, Action::MaskVisibilityMenu);
        g.app.ui.viewport_menu.position = Some(rect.min + egui::vec2(15., 15.));
        g.save(&format!("modeling-selection-z-{}", size[0]));
        click_guide_label(&mut g, "Through mesh");
        assert!(g.app.ui.preferences.component_select_through);
        click_guide_label(&mut g, "Rectangle");
        assert_eq!(
            g.app.ui.preferences.component_region_shape,
            RegionShape::Rectangle
        );
        assert!(g.app.ui.viewport_menu.context.is_none());
        g.frame(vec![]); // Let the closed menu release its pointer capture.
        let area = rect.shrink(70.);
        g.modifiers = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
        g.frame(vec![
            egui::Event::PointerMoved(area.min),
            primary_event(area.min, true),
        ]);
        g.frame(vec![egui::Event::PointerMoved(area.max)]);
        g.save(&format!("modeling-region-drag-{}", size[0]));
        g.frame(vec![primary_event(area.max, false)]);
        g.modifiers = egui::Modifiers::NONE;
        g.frame(vec![]);
        assert_eq!(
            g.app.viewport.modeling.selected.len(),
            before.mesh.vertices.len(),
            "{}",
            g.app.ui.status
        );
        g.save(&format!("modeling-through-selection-{}", size[0]));
        g.app.open_quick_menu(&g.ctx, Action::MaskVisibilityMenu);
        click_guide_label(&mut g, "Mask");
        click_guide_label(&mut g, "Rectangle");
        assert_eq!(
            g.app.ui.preferences.mask_preset.shape,
            preferences::MaskShape::Rectangle
        );
        g.app.open_quick_menu(&g.ctx, Action::MaskVisibilityMenu);
        click_viewport_menu_label(&mut g, "Visible only");
        assert!(g.app.ui.preferences.mask_preset.visible_only);
        g.save(&format!("mask-depth-z-{}", size[0]));
        assert_eq!(g.app.document.geometry_snapshot(), before);
    }
}

#[test]
#[ignore = "requires Vulkan; clicks both Delete loop choices and checks Undo/Redo"]
fn delete_loop_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for size in [[1100, 900], [760, 720]] {
        let mut g = Guide::new(&directory, size);
        g.interactive = true;
        g.toolbar = false;
        let mut grid = Primitive::for_kind(PrimitiveKind::Grid);
        grid.divisions = [5, 5, 1];
        g.app
            .document
            .replace_geometry(crate::sculpt::Geometry::new(grid.mesh().unwrap()))
            .unwrap();
        g.app.camera.yaw = 0.;
        g.app.camera.pitch = 0.;
        g.app.camera.zoom = 0.6;
        g.app.dispatch(Command::ModelingMode(true), &g.ctx);
        g.app
            .dispatch(Command::ModelingComponent(ComponentMode::Edge), &g.ctx);
        let edges: Vec<_> = g
            .app
            .document
            .mesh()
            .polygon_edges()
            .into_iter()
            .filter(|e| {
                e.iter()
                    .all(|&v| (g.app.document.mesh().vertices[v].0 - 0.2).abs() < 1e-5)
            })
            .collect();
        let before = g.app.document.geometry_snapshot();
        for (label, remaining, name) in [
            ("Delete loop (keep surface)", 20, "keep-surface"),
            ("Delete loop (leave gap)", 15, "leave-gap"),
        ] {
            let rect = g.frame(vec![]).0;
            g.app.viewport.modeling.selected = edges.iter().copied().map(Component::Edge).collect();
            g.frame(vec![]);
            let history = g.app.document.history_counts().0;
            g.app.open_quick_menu(&g.ctx, Action::ViewportContextMenu);
            g.app.ui.viewport_menu.position = Some(rect.min + egui::vec2(10., 10.));
            if name == "keep-surface" {
                g.save(&format!("delete-loop-options-{}", size[0]));
            }
            for _ in 0..8 {
                g.frame(vec![]);
                let menu = g
                    .ctx
                    .memory(|memory| memory.area_rect(egui::Id::new("viewport_tool_menu")))
                    .expect("Modeling menu is open");
                if g.text_positions
                    .iter()
                    .any(|(text, point)| text == label && menu.shrink(20.).contains(*point))
                {
                    break;
                }
                g.frame(vec![
                    egui::Event::PointerMoved(menu.center()),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0., -100.),
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                g.frame(vec![egui::Event::PointerGone]);
            }
            let menu = g
                .ctx
                .memory(|memory| memory.area_rect(egui::Id::new("viewport_tool_menu")))
                .expect("Modeling menu is open");
            assert!(
                g.text_positions
                    .iter()
                    .any(|(text, point)| { text == label && menu.shrink(20.).contains(*point) })
            );
            click_guide_label(&mut g, label);
            assert!(g.app.ui.viewport_menu.context.is_none());
            assert_eq!(
                g.app.document.mesh().quads.len(),
                remaining,
                "{}",
                g.app.ui.status
            );
            assert_eq!(g.app.document.history_counts().0, history + 1);
            let after = g.app.document.geometry_snapshot();
            g.save(&format!("delete-loop-{name}-{}", size[0]));
            g.app.dispatch(Command::Undo, &g.ctx);
            assert_eq!(g.app.document.geometry_snapshot(), before);
            g.app.dispatch(Command::Redo, &g.ctx);
            assert_eq!(g.app.document.geometry_snapshot(), after);
            g.app.dispatch(Command::Undo, &g.ctx);
        }
    }
}

#[test]
#[ignore = "manual review of selected rear components; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_selection_backfaces_capture() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1100, 900]);
    g.interactive = true;
    g.toolbar = false;
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [3; 3];
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(cube.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.55;
    g.app.camera.pitch = -0.35;
    g.app.camera.zoom = 0.6;
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app
        .dispatch(Command::ModelingComponent(ComponentMode::Face), &g.ctx);
    g.frame(vec![]);
    g.app.viewport.modeling.selected = (0..g.app.document.mesh().polygons().len())
        .map(Component::Face)
        .collect();
    g.frame(vec![]);
    g.save("modeling-selection-backfaces");
}

#[test]
#[ignore = "requires Vulkan; clicks vertex and face deletion and checks Undo/Redo"]
fn component_delete_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for size in [[1100, 900], [760, 720]] {
        for (mode, label, count, name) in [
            (ComponentMode::Vertex, "Delete vertices", 21, "vertices"),
            (ComponentMode::Face, "Delete faces", 24, "faces"),
        ] {
            let mut g = Guide::new(&directory, size);
            g.interactive = true;
            g.toolbar = false;
            let mut grid = Primitive::for_kind(PrimitiveKind::Grid);
            grid.divisions = [5, 5, 1];
            g.app
                .document
                .replace_geometry(crate::sculpt::Geometry::new(grid.mesh().unwrap()))
                .unwrap();
            g.app.camera.yaw = 0.;
            g.app.camera.pitch = 0.;
            g.app.camera.zoom = 0.6;
            g.app.dispatch(Command::ModelingMode(true), &g.ctx);
            g.app.dispatch(Command::ModelingComponent(mode), &g.ctx);
            let rect = g.frame(vec![]).0;
            let component = if mode == ComponentMode::Vertex {
                Component::Vertex(
                    g.app
                        .document
                        .mesh()
                        .vertices
                        .iter()
                        .position(|p| (p.0 - 0.2).abs() < 1e-5 && (p.1 - 0.2).abs() < 1e-5)
                        .unwrap(),
                )
            } else {
                Component::Face(12)
            };
            g.app.viewport.modeling.selected = [component].into();
            g.frame(vec![]);
            let before = g.app.document.geometry_snapshot();
            let history = g.app.document.history_counts().0;
            g.app.open_quick_menu(&g.ctx, Action::ViewportContextMenu);
            g.app.ui.viewport_menu.position = Some(rect.min + egui::vec2(10., 10.));
            g.save(&format!("delete-{name}-options-{}", size[0]));
            click_guide_label(&mut g, label);
            assert!(g.app.ui.viewport_menu.context.is_none());
            assert_eq!(
                g.app.document.mesh().quads.len(),
                count,
                "{}",
                g.app.ui.status
            );
            assert_eq!(g.app.document.history_counts().0, history + 1);
            let after = g.app.document.geometry_snapshot();
            g.save(&format!("delete-{name}-result-{}", size[0]));
            g.app.dispatch(Command::Undo, &g.ctx);
            assert_eq!(g.app.document.geometry_snapshot(), before);
            g.app.dispatch(Command::Redo, &g.ctx);
            assert_eq!(g.app.document.geometry_snapshot(), after);
        }
    }
}

#[test]
#[ignore = "requires Vulkan; point extrusion, endpoint picking and Undo/Redo"]
fn point_extrude_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for perspective in [false, true] {
        let mut g = Guide::new(&directory, [1100, 900]);
        g.interactive = true;
        g.toolbar = false;
        let mut primitive = Primitive::for_kind(PrimitiveKind::Grid);
        primitive.divisions = [3, 3, 1];
        g.app
            .document
            .replace_geometry(crate::sculpt::Geometry::new(primitive.mesh().unwrap()))
            .unwrap();
        g.app.camera.yaw = 0.6;
        g.app.camera.pitch = -0.25;
        g.app.camera.roll = 0.2;
        g.app.camera.zoom = 0.65;
        g.app.camera.perspective = perspective;
        g.app.dispatch(Command::ModelingMode(true), &g.ctx);
        g.app
            .execute_action(Action::ModelTool(ModelTool::PointExtrude), &g.ctx);
        g.app.ui.modeling.extrude_snap = Some(false);
        let rect = g.frame(vec![]).0;
        let project = |camera: &crate::camera::Camera, p: Vec3| {
            let (right, up, _) = camera.basis();
            rect.center()
                + camera.pan
                + Vec2::new(p.dot(right), -p.dot(up)) * camera.scale_at(rect.size(), p)
        };
        let root = g
            .app
            .document
            .mesh()
            .vertices
            .iter()
            .position(|p| p.0 > 0. && p.0 < 0.5 && p.1 > 0. && p.1 < 0.5)
            .unwrap();
        let before = g.app.document.geometry_snapshot();
        let start = project(&g.app.camera, before.mesh.vertices[root]);
        let destination = start + Vec2::new(-85., -45.);
        g.stroke(start, destination);
        let after = g.app.document.geometry_snapshot();
        assert_eq!(
            after.mesh.vertices.len(),
            before.mesh.vertices.len() + 1,
            "{}",
            g.app.ui.status
        );
        assert_eq!(
            after.mesh.loose_edges,
            vec![[root, before.mesh.vertices.len()]]
        );
        assert_eq!(after.mesh.triangles, before.mesh.triangles);
        let tip = before.mesh.vertices.len();
        assert!(project(&g.app.camera, after.mesh.vertices[tip]).distance(destination) < 1.);
        let (_, _, view) = g.app.camera.basis();
        assert!(
            (after.mesh.vertices[tip] - before.mesh.vertices[root])
                .dot(view)
                .abs()
                < 1e-5
        );
        assert_eq!(
            g.app.viewport.modeling.selected,
            [Component::Vertex(tip)].into()
        );
        let name = if perspective {
            "perspective"
        } else {
            "orthographic"
        };
        g.save(&format!("point-extrude-{name}"));
        let next = destination + Vec2::new(-45., 35.);
        g.stroke(destination, next);
        let second_tip = after.mesh.vertices.len();
        assert!(
            project(&g.app.camera, g.app.document.mesh().vertices[second_tip]).distance(next) < 1.
        );
        assert_eq!(g.app.document.mesh().loose_edges.len(), 2);
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), after);
        g.app.execute_action(Action::ModelSelect, &g.ctx);
        g.app.execute_action(Action::ModelClearSelection, &g.ctx);
        let point = project(&g.app.camera, after.mesh.vertices[tip]);
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false)]);
        assert_eq!(
            g.app.viewport.modeling.selected,
            [Component::Vertex(tip)].into()
        );
        g.app
            .execute_action(Action::ModelTool(ModelTool::Move), &g.ctx);
        let destination = point + Vec2::new(40., -20.);
        g.stroke(point, destination);
        assert_eq!(g.app.document.mesh().loose_edges, after.mesh.loose_edges);
        assert!(
            project(&g.app.camera, g.app.document.mesh().vertices[tip]).distance(destination) < 2.,
            "{}",
            g.app.ui.status
        );
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), after);
        g.app.execute_action(Action::ModelSelect, &g.ctx);
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.dispatch(Command::Redo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), after);
        g.app.execute_action(Action::ModelClearSelection, &g.ctx);
        g.app.execute_action(Action::ModelEdges, &g.ctx);
        let midpoint = (after.mesh.vertices[root] + after.mesh.vertices[tip]) * 0.5;
        let point = project(&g.app.camera, midpoint);
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false)]);
        assert_eq!(
            g.app.viewport.modeling.selected,
            [Component::Edge([root, tip])].into()
        );
    }
}

#[test]
#[ignore = "requires Vulkan; pointer snapping, Shift override, real joins and Undo/Redo"]
fn extrusion_snap_join_offscreen_review() {
    use crate::sculpt::{Geometry, Mesh};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for perspective in [false, true] {
        let mut g = Guide::new(&directory, [1100, 900]);
        g.interactive = true;
        g.toolbar = false;
        let mesh = Mesh {
            vertices: vec![
                Vec3(-1., -0.5, 0.),
                Vec3(-0.3, -0.5, 0.),
                Vec3(-0.3, 0.5, 0.),
                Vec3(-1., 0.5, 0.),
                Vec3(0.3, -0.5, 0.),
                Vec3(1., -0.5, 0.),
                Vec3(1., 0.5, 0.),
                Vec3(0.3, 0.5, 0.),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
            quads: vec![[0, 1, 2, 3], [4, 5, 6, 7]],
            mask: vec![0.; 8],
            ..Default::default()
        };
        g.app
            .document
            .replace_geometry(Geometry::new(mesh.clone()))
            .unwrap();
        g.app.camera.yaw = 0.;
        g.app.camera.pitch = 0.;
        g.app.camera.roll = 0.15;
        g.app.camera.zoom = 0.8;
        g.app.camera.perspective = perspective;
        g.app.dispatch(Command::ModelingMode(true), &g.ctx);
        g.app
            .execute_action(Action::ModelTool(ModelTool::PointExtrude), &g.ctx);
        let rect = g.frame(vec![]).0;
        let project = |p: Vec3| {
            let (right, up, _) = g.app.camera.basis();
            rect.center()
                + g.app.camera.pan
                + Vec2::new(p.dot(right), -p.dot(up)) * g.app.camera.scale_at(rect.size(), p)
        };
        let start = project(mesh.vertices[1]);
        let target = project(mesh.vertices[4]) + Vec2::new(-4., -3.);
        let edge_start = project((mesh.vertices[1] + mesh.vertices[2]) * 0.5);
        let edge_target = project((mesh.vertices[4] + mesh.vertices[7]) * 0.5) + Vec2::new(-4., 0.);
        let before = g.app.document.geometry_snapshot();
        let history = g.app.document.history_counts().0;
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        g.frame(vec![egui::Event::PointerMoved(target)]);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        assert_eq!(
            g.app.viewport.modeling.preview().unwrap().loose_edges,
            vec![[1, 4]]
        );
        assert_eq!(g.app.viewport.modeling.preview().unwrap().vertices.len(), 8);
        g.save(&format!("extrusion-snap-vertex-{perspective}"));
        g.modifiers = egui::Modifiers::SHIFT;
        g.frame(vec![]);
        assert_eq!(
            g.app.viewport.modeling.preview().unwrap().vertices.len(),
            9,
            "Shift must restore free extrusion"
        );
        g.modifiers = egui::Modifiers::NONE;
        g.frame(vec![]);
        assert_eq!(g.app.viewport.modeling.preview().unwrap().vertices.len(), 8);
        g.frame(vec![primary_event(target, false)]);
        let point_joined = g.app.document.geometry_snapshot();
        assert_eq!(point_joined.mesh.vertices, mesh.vertices);
        assert_eq!(point_joined.mesh.loose_edges, vec![[1, 4]]);
        assert_eq!(g.app.document.history_counts().0, history + 1);
        assert_eq!(
            g.app.viewport.modeling.selected,
            [Component::Vertex(4)].into()
        );
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.dispatch(Command::Redo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), point_joined);
        g.app.dispatch(Command::Undo, &g.ctx);
        g.app
            .execute_action(Action::ModelTool(ModelTool::EdgeExtrude), &g.ctx);
        g.frame(vec![]);
        let history = g.app.document.history_counts().0;
        g.frame(vec![
            egui::Event::PointerMoved(edge_start),
            primary_event(edge_start, true),
        ]);
        g.frame(vec![egui::Event::PointerMoved(edge_target)]);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        assert_eq!(g.app.viewport.modeling.preview().unwrap().quads.len(), 3);
        assert_eq!(g.app.viewport.modeling.preview().unwrap().vertices.len(), 8);
        g.save(&format!("extrusion-snap-edge-{perspective}"));
        g.modifiers = egui::Modifiers::SHIFT;
        g.frame(vec![]);
        assert_ne!(g.app.viewport.modeling.preview().unwrap().vertices.len(), 8);
        g.modifiers = egui::Modifiers::NONE;
        g.frame(vec![]);
        assert_eq!(g.app.viewport.modeling.preview().unwrap().vertices.len(), 8);
        g.frame(vec![primary_event(edge_target, false)]);
        let joined = g.app.document.geometry_snapshot();
        assert_eq!(joined.mesh.quads.len(), 3);
        assert_eq!(joined.mesh.vertices, mesh.vertices);
        assert_eq!(g.app.document.history_counts().0, history + 1);
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.dispatch(Command::Redo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), joined);
        let saved = crate::persistence::json_bytes(&g.app.document.project()).unwrap();
        let restored: crate::sculpt::Project = serde_json::from_slice(&saved).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.mesh, joined.mesh);
    }
}

#[test]
#[ignore = "requires Vulkan; clicks Create face for selected vertices and edge endpoints"]
fn create_selected_face_offscreen_review() {
    use crate::sculpt::{Geometry, Mesh};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for (name, selection) in [
        (
            "triangle",
            vec![
                Component::Vertex(0),
                Component::Vertex(1),
                Component::Vertex(2),
            ],
        ),
        (
            "quad",
            vec![
                Component::Vertex(0),
                Component::Vertex(1),
                Component::Vertex(2),
                Component::Vertex(3),
            ],
        ),
        (
            "edges",
            vec![Component::Edge([0, 1]), Component::Edge([2, 3])],
        ),
    ] {
        let mut g = Guide::new(&directory, [1100, 900]);
        g.interactive = true;
        g.toolbar = false;
        let mesh = Mesh {
            vertices: vec![
                Vec3(-0.5, -0.5, 0.),
                Vec3(0.5, -0.5, 0.),
                Vec3(0.5, 0.5, 0.),
                Vec3(-0.5, 0.5, 0.),
            ],
            mask: vec![0.; 4],
            loose_edges: vec![[0, 1], [1, 2], [2, 3]],
            ..Default::default()
        };
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        g.app.camera.yaw = 0.;
        g.app.camera.pitch = 0.;
        g.app.camera.zoom = 0.8;
        g.app.dispatch(Command::ModelingMode(true), &g.ctx);
        g.app.dispatch(
            Command::ModelingComponent(if name == "edges" {
                ComponentMode::Edge
            } else {
                ComponentMode::Vertex
            }),
            &g.ctx,
        );
        let rect = g.frame(vec![]).0;
        g.app.viewport.modeling.selected = selection.into_iter().collect();
        g.frame(vec![]);
        let before = g.app.document.geometry_snapshot();
        let history = g.app.document.history_counts();
        g.app.open_quick_menu(&g.ctx, Action::ViewportContextMenu);
        g.app.ui.viewport_menu.position = Some(rect.min + egui::vec2(15., 15.));
        // The edge menu has more topology actions than fit at once. Reach
        // Create face through the real scroll area before clicking it.
        for _ in 0..8 {
            g.frame(vec![]);
            let menu = g
                .ctx
                .memory(|memory| memory.area_rect(egui::Id::new("viewport_tool_menu")))
                .expect("Modeling menu is open");
            if g.text_positions
                .iter()
                .any(|(text, point)| text == "Create face" && menu.shrink(20.).contains(*point))
            {
                break;
            }
            g.frame(vec![
                egui::Event::PointerMoved(menu.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., -100.),
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            g.frame(vec![egui::Event::PointerGone]);
        }
        g.save(&format!("create-selected-face-{name}-q"));
        click_guide_label(&mut g, "Create face");
        assert!(g.app.viewport.modeling.preview().is_none());
        assert_eq!(
            g.app.document.mesh().triangles.len(),
            if name == "triangle" { 1 } else { 2 },
            "{}",
            g.app.ui.status
        );
        assert_eq!(
            g.app.document.mesh().quads.len(),
            usize::from(name != "triangle")
        );
        assert_eq!(
            g.app.document.mesh().loose_edges.len(),
            usize::from(name == "triangle")
        );
        assert_eq!(g.app.document.history_counts().0, history.0 + 1);
        let after = g.app.document.geometry_snapshot();
        g.save(&format!("create-selected-face-{name}-applied"));
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.dispatch(Command::Redo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), after);
        let saved = crate::persistence::json_bytes(&g.app.document.project()).unwrap();
        let restored: crate::sculpt::Project = serde_json::from_slice(&saved).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.mesh, after.mesh);
    }
}

#[test]
#[ignore = "requires Vulkan; adjoining border weld preview"]
fn extrusion_snap_auto_weld_offscreen() {
    use crate::sculpt::{Geometry, Mesh};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [900, 720]);
    g.interactive = true;
    g.toolbar = false;
    let mesh = Mesh {
        vertices: vec![
            Vec3(-0.5, -0.5, 0.),
            Vec3(0., -0.5, 0.),
            Vec3(0.5, -0.5, 0.),
            Vec3(-0.5, 0., 0.),
            Vec3(0., 0., 0.),
            Vec3(0.5, 0., 0.),
            Vec3(0., 0.51, 0.),
            Vec3(0.5, 0.51, 0.),
        ],
        quads: vec![[0, 1, 4, 3], [1, 2, 5, 4], [4, 5, 7, 6]],
        triangles: vec![
            [0, 1, 4],
            [0, 4, 3],
            [1, 2, 5],
            [1, 5, 4],
            [4, 5, 7],
            [4, 7, 6],
        ],
        mask: vec![0.; 8],
        ..Default::default()
    };
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    let mut symmetry = g.app.document.symmetry().clone();
    symmetry.enabled = false;
    g.app.document.set_symmetry(symmetry).unwrap();
    g.app.camera = Default::default();
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app
        .execute_action(Action::ModelTool(ModelTool::EdgeExtrude), &g.ctx);
    let rect = g.frame(vec![]).0;
    let scale = g.app.camera.scale_at(rect.size(), Vec3::default());
    let start = rect.center() + Vec2::new(-0.25, 0.) * scale;
    let tip = start - Vec2::new(0., 0.5) * scale;
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(tip)]);
    g.save("auto-weld-preview");
    assert_eq!(g.app.viewport.modeling.preview().unwrap().vertices.len(), 9);
    g.frame(vec![primary_event(tip, false)]);
    assert_eq!(g.app.document.mesh().vertices.len(), 9);
    assert_eq!(g.app.document.mesh().quads.len(), 4);
}

#[test]
#[ignore = "requires Vulkan; exercise Wire settings with two submodels"]
fn wire_scope_offscreen_review() {
    let directory = std::env::var_os("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 600]);
    g.toolbar = false;
    g.interactive = true;
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::Wireframe, Dock::Right);
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [6; 3];
    let mut mesh = cube.mesh().unwrap();
    for v in &mut mesh.vertices {
        *v = *v * 0.4 + Vec3(-0.57, 0., 0.);
    }
    let mut geometry = crate::sculpt::Geometry::new(mesh.clone());
    for v in &mut mesh.vertices {
        v.0 += 1.14;
    }
    geometry.submodels.push(crate::sculpt::Submodel {
        name: "Other cube".into(),
        mesh,
        metadata: Default::default(),
        mesh_settings: Default::default(),
    });
    g.app.document.replace_geometry(geometry).unwrap();
    g.app.camera.yaw = 0.2;
    g.app.camera.pitch = 0.25;
    g.frame(vec![]);
    click_guide_label(&mut g, "Show wireframe");
    assert!(g.app.ui.wire && !g.app.ui.wire_active_only);
    g.save("wire-all");
    click_guide_label(&mut g, "Active submodel only");
    assert!(g.app.ui.wire_active_only);
    g.save("wire-active");
    g.app.document.select_submodel(1).unwrap();
    click_guide_label(&mut g, "Transparent (all edges)");
    assert!(g.app.ui.wire_mode == crate::viewport::WireMode::Transparent);
    g.save("wire-switched");
    click_guide_label(&mut g, "All submodels");
    assert!(g.app.ui.wire && !g.app.ui.wire_active_only);
}

#[test]
#[ignore = "requires Vulkan; click the edge loop corner control and inspect selection"]
fn edge_loop_corner_limit_offscreen_review() {
    let directory = std::env::var_os("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1120, 720]);
    g.toolbar = false;
    g.interactive = true;
    let mut grid = Primitive::for_kind(PrimitiveKind::Grid);
    grid.divisions = [5, 3, 1];
    grid.size.1 = 1.;
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(grid.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app
        .dispatch(Command::ModelingComponent(ComponentMode::Edge), &g.ctx);
    g.app.ui.modeling.span = crate::viewport::SelectionSpan::Loop;
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::Modeling, Dock::Right);
    g.frame(vec![]);
    click_guide_label(&mut g, "Stop at corners");
    assert_eq!(g.app.ui.modeling.loop_stop_angle, Some(45.));
    let rect = g.frame(vec![]).0;
    let seed = rect.center() + Vec2::new(0., rect.width().min(rect.height()) * 0.175 - 1.);
    g.frame(vec![
        egui::Event::PointerMoved(seed),
        primary_event(seed, true),
    ]);
    g.frame(vec![primary_event(seed, false), egui::Event::PointerGone]);
    g.save("loop-corners");
    assert_eq!(g.app.viewport.selected_edges(&g.app.document).len(), 5);
}

#[test]
#[ignore = "requires Vulkan; zero offset edge extrusion through a sphere"]
fn projected_picking_zero_offset_offscreen() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [900, 720]);
    g.interactive = true;
    g.toolbar = false;
    let mut grid = Primitive::for_kind(PrimitiveKind::Grid);
    grid.divisions = [2, 2, 1];
    grid.size = Vec3(0.8, 0.8, 1.);
    let mut mesh = grid.mesh().unwrap();
    for v in &mut mesh.vertices {
        v.2 = (1. - v.0 * v.0 - v.1 * v.1).sqrt();
    }
    let mut geo = crate::sculpt::Geometry::new(mesh);
    geo.submodels.push(crate::sculpt::Submodel {
        name: "Reference".into(),
        mesh: crate::sculpt::Mesh::sphere(),
        metadata: Default::default(),
        mesh_settings: Default::default(),
    });
    g.app.document.replace_geometry(geo).unwrap();
    let mut sym = g.app.document.symmetry().clone();
    sym.enabled = false;
    g.app.document.set_symmetry(sym).unwrap();
    g.app.camera = Default::default();
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app
        .execute_action(Action::ModelTool(ModelTool::EdgeExtrude), &g.ctx);
    g.app.ui.wire = true;
    g.app.ui.wire_active_only = true;
    g.app.ui.modeling.projection.enabled = true;
    g.app.ui.modeling.projection.references_block_selection = true;
    let before = g.app.document.geometry_snapshot();
    let rect = g.frame(vec![]).0;
    let scale = g.app.camera.scale_at(rect.size(), Vec3::default());
    let start = rect.center() + Vec2::new(0.2, -0.4) * scale;
    let end = start - Vec2::new(0., 0.18) * scale;
    for block in [true, false] {
        g.app.ui.modeling.projection.references_block_selection = block;
        g.frame(vec![egui::Event::PointerMoved(start)]);
        g.save(if block {
            "reference-blocked"
        } else {
            "reference-hover"
        });
        g.frame(vec![primary_event(start, true)]);
        g.frame(vec![egui::Event::PointerMoved(end)]);
        if !block {
            g.save("reference-extrude");
        }
        g.frame(vec![primary_event(end, false)]);
        if block {
            assert_eq!(g.app.document.geometry_snapshot(), before);
        }
    }
    assert_eq!(g.app.document.mesh().quads.len(), 5, "{}", g.app.ui.status);
    assert_eq!(
        g.app.document.model(1).unwrap().mesh,
        &before.submodels[0].mesh
    );
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "requires Vulkan, rendered brush strokes and history"]
fn topology_ink_offscreen() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1100, 1000]);
    g.interactive = true;
    g.toolbar = false;
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(crate::sculpt::Mesh::sphere()))
        .unwrap();
    g.app.camera = Default::default();
    let before = g.app.document.geometry_snapshot();
    g.panel(Tool::Library, Dock::Left);
    g.app.ui.preferences.left_width = 345.;
    g.save("topology-library");
    click_guide_label(&mut g, "Topology Brush");
    g.panel(Tool::Library, Dock::Hidden);
    assert!(g.app.ui.topology_active, "{}", g.app.ui.status);
    let center = g.frame(vec![]).0.center();
    g.frame(vec![]);
    let at = |x: f32, y: f32| center + Vec2::new(x, y);
    let stroke = |g: &mut Guide, a: Pos2, b: Pos2, m: egui::Modifiers| {
        g.modifiers = m;
        g.frame(vec![
            egui::Event::PointerMoved(a),
            egui::Event::PointerButton {
                pos: a,
                pressed: true,
                modifiers: m,
                button: egui::PointerButton::Primary,
            },
        ]);
        g.frame(vec![egui::Event::PointerMoved(a.lerp(b, 0.5))]);
        g.frame(vec![egui::Event::PointerMoved(b)]);
        g.frame(vec![primary_event(b, false)]);
        g.modifiers = egui::Modifiers::NONE;
    };
    for y in [-65., 65.] {
        stroke(&mut g, at(-135., y), at(135., y), egui::Modifiers::NONE);
    }
    let original = g
        .app
        .viewport
        .paths
        .topology
        .as_ref()
        .unwrap()
        .recipe
        .lines
        .clone();
    stroke(&mut g, at(135., 65.), at(141., 65.), egui::Modifiers::NONE);
    assert_eq!(
        g.app.viewport.paths.topology.as_ref().unwrap().recipe.lines,
        original
    );
    stroke(&mut g, at(135., 65.), at(180., 65.), egui::Modifiers::NONE);
    let extended = &g.app.viewport.paths.topology.as_ref().unwrap().recipe.lines;
    assert_eq!(extended.len(), 2);
    assert!(extended[1].len() > original[1].len());
    for x in [-90., 0., 90.] {
        stroke(&mut g, at(x, -112.), at(x, 112.), egui::Modifiers::SHIFT);
    }
    g.save("topology-ink");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    let draft = g.app.viewport.paths.topology.as_ref().unwrap();
    assert_eq!(draft.recipe.lines.len(), 5);
    let preview = draft.mesh(&g.app.document).unwrap();
    assert_eq!((preview.quads.len(), preview.vertices.len()), (2, 6));
    stroke(&mut g, at(-90., -65.), at(0., 65.), egui::Modifiers::SHIFT);
    g.save("topology-triangles");
    let split = g
        .app
        .viewport
        .paths
        .topology
        .as_ref()
        .unwrap()
        .mesh(&g.app.document)
        .unwrap();
    assert_eq!((split.quads.len(), split.triangles.len()), (1, 4));
    let recipe = g
        .app
        .viewport
        .paths
        .topology
        .as_ref()
        .unwrap()
        .recipe
        .clone();
    stroke(&mut g, at(-45., -18.), at(-45., 18.), egui::Modifiers::ALT);
    g.save("topology-hole");
    let erased = g.app.viewport.paths.topology.as_ref().unwrap();
    assert_eq!(erased.mesh(&g.app.document).unwrap().quads.len(), 1);
    assert_eq!(erased.recipe.holes.len(), 1);
    click_guide_label(&mut g, "Move");
    stroke(
        &mut g,
        at(-90., -65.),
        at(-99., -70.),
        egui::Modifiers::NONE,
    );
    let shifted = g.app.viewport.paths.topology.as_ref().unwrap();
    assert_ne!(shifted.recipe.lines, recipe.lines);
    assert_eq!(shifted.recipe.holes.len(), 1);
    assert_eq!(shifted.mesh(&g.app.document).unwrap().quads.len(), 1);
    g.app.dispatch(Command::Undo, &g.ctx);
    click_guide_label(&mut g, "Draw");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(
        g.app.viewport.paths.topology.as_ref().unwrap().recipe,
        recipe
    );
    g.app.dispatch(Command::Redo, &g.ctx);
    stroke(&mut g, at(-90., -65.), at(0., 65.), egui::Modifiers::SHIFT);
    g.save("topology-repair");
    assert_eq!(
        g.app
            .viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .mesh(&g.app.document)
            .unwrap()
            .triangles
            .len(),
        4
    );
    g.app.dispatch(Command::Undo, &g.ctx);
    g.app.dispatch(Command::Undo, &g.ctx);
    g.app.dispatch(Command::Undo, &g.ctx);
    stroke(&mut g, at(35., 45.), at(35., 88.), egui::Modifiers::ALT);
    assert_eq!(
        g.app
            .viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .mesh(&g.app.document)
            .unwrap()
            .quads
            .len(),
        1
    );
    g.app.dispatch(Command::Undo, &g.ctx);
    let draw = g
        .app
        .viewport
        .paths
        .topology
        .as_ref()
        .unwrap()
        .recipe
        .clone();
    stroke(&mut g, at(-90., -65.), at(-90., -65.), egui::Modifiers::ALT);
    g.save("topology-vertex-erased");
    assert_eq!(
        g.app
            .viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .mesh(&g.app.document)
            .unwrap()
            .quads
            .len(),
        1
    );
    g.app.dispatch(Command::Undo, &g.ctx);
    g.frame(vec![
        egui::Event::PointerMoved(center),
        primary_event(center, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(at(120., 60.))]);
    g.frame(vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    g.frame(vec![primary_event(at(120., 60.), false)]);
    assert_eq!(g.app.viewport.paths.topology.as_ref().unwrap().recipe, draw);
    let orbit = |p, down| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Secondary,
        pressed: down,
        modifiers: egui::Modifiers::NONE,
    };
    let yaw = g.app.camera.yaw;
    g.frame(vec![egui::Event::PointerMoved(center), orbit(center, true)]);
    g.frame(vec![egui::Event::PointerMoved(at(40., 0.))]);
    g.frame(vec![orbit(at(40., 0.), false)]);
    assert_ne!(g.app.camera.yaw, yaw);
    g.save("topology-orbit");
    stroke(
        &mut g,
        at(-125., -140.),
        at(125., -140.),
        egui::Modifiers::NONE,
    );
    assert!(
        g.app
            .viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .recipe
            .lines
            .len()
            > draw.lines.len()
    );
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.viewport.paths.topology.as_ref().unwrap().recipe, draw);
    g.app.camera = Default::default();
    g.frame(vec![]);
    click_guide_label(&mut g, "Keep strokes");
    assert!(!g.app.viewport.paths.active, "{}", g.app.ui.status);
    let file = directory.join("drawing.clay");
    let path = file.to_str().unwrap();
    crate::persistence::save_project(path, &g.app.document.project()).unwrap();
    let project = crate::persistence::load_project(path).unwrap();
    g.app.document.replace_project(project, path).unwrap();
    assert_eq!(g.app.document.mesh(), &before.mesh);
    let before = g.app.document.geometry_snapshot();
    g.app.dispatch(
        Command::Path(crate::command::PathCommand::ActivateTopology),
        &g.ctx,
    );
    g.frame(vec![]);
    assert_eq!(g.app.viewport.paths.topology.as_ref().unwrap().recipe, draw);
    g.save("topology-reopened");
    click_guide_label(&mut g, "Move");
    stroke(&mut g, at(0., 65.), at(425., 0.), egui::Modifiers::NONE);
    assert_eq!(
        g.app
            .viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .mesh(&g.app.document)
            .unwrap(),
        preview
    );
    stroke(&mut g, at(0., 65.), at(12., 76.), egui::Modifiers::NONE);
    let moved = g
        .app
        .viewport
        .paths
        .topology
        .as_ref()
        .unwrap()
        .mesh(&g.app.document)
        .unwrap();
    assert_ne!(moved.vertices, preview.vertices);
    assert_eq!(moved.quads.len(), 2);
    click_guide_label(&mut g, "Draw");
    g.app.ui.wire = true;
    g.app.ui.wire_active_only = false;
    stroke(&mut g, center, center, egui::Modifiers::NONE);
    assert_eq!(g.app.document.model_count(), 2, "{}", g.app.ui.status);
    assert_eq!(*g.app.document.mesh(), moved);
    let after = g.app.document.geometry_snapshot();
    g.save("topology-generated");
    let target = g.app.ui.modeling.projection.target.unwrap();
    assert_ne!(target, 0);
    g.app.dispatch(Command::Undo, &g.ctx);
    assert!(!g.app.ui.modeling.projection.enabled);
    assert!(g.app.ui.wire && !g.app.ui.wire_active_only);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert_eq!(
        g.app
            .viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .mesh(&g.app.document)
            .unwrap(),
        moved
    );
    g.app.dispatch(Command::Redo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), after);
    assert_eq!(g.app.ui.modeling.projection.target, Some(target));
    assert!(g.app.ui.modeling.projection.enabled);
}

#[test]
#[ignore = "requires Vulkan to compare boundary patch previews"]
fn retopo_acceptance_caps_offscreen() {
    use crate::sculpt::{CapStrategy, Geometry, Mesh};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [800, 680]);
    g.interactive = true;
    g.toolbar = false;
    let mut tube = Mesh::default();
    let n = 9;
    for z in [0.35, -0.65] {
        for i in 0..n {
            let angle = std::f32::consts::TAU * i as f32 / n as f32;
            tube.vertices.push(Vec3(
                0.68 * angle.cos(),
                0.68 * angle.sin(),
                z + 0.02 * (angle * 2.).cos(),
            ));
        }
    }
    tube.mask.resize(n * 2, 0.);
    for i in 0..n {
        let j = (i + 1) % n;
        tube.quads.push([j, i, i + n, j + n]);
        tube.triangles.extend([[j, i, i + n], [j, i + n, j + n]]);
    }
    g.app
        .document
        .replace_geometry(Geometry::new(tube))
        .unwrap();
    let mut sym = g.app.document.symmetry().clone();
    sym.enabled = false;
    g.app.document.set_symmetry(sym).unwrap();
    g.app.camera = Default::default();
    g.app.camera.pitch = 0.46;
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app
        .dispatch(Command::ModelingComponent(ComponentMode::Edge), &g.ctx);
    let mut counts = vec![];
    for (name, strategy, spacing) in [
        ("quads", CapStrategy::Quads, 100),
        ("coarse", CapStrategy::Adaptive, 160),
        ("dense", CapStrategy::Adaptive, 32),
    ] {
        g.frame(vec![]);
        g.app.viewport.modeling.selected = (0..n)
            .map(|i| {
                let j = (i + 1) % n;
                Component::Edge([i.min(j), i.max(j)])
            })
            .collect();
        g.app.ui.modeling.cap_options.strategy = strategy;
        g.app.ui.modeling.cap_options.spacing = spacing;
        let before = g.app.document.geometry_snapshot();
        g.app.dispatch(Command::ModelPreviewBoundary, &g.ctx);
        let preview = g
            .app
            .viewport
            .modeling
            .preview()
            .expect("cap preview")
            .clone();
        let summary = g.app.viewport.modeling.boundary_preview_summary().unwrap();
        if name == "dense" {
            let worst = preview.triangles[2 * n..]
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| preview.vertices[i]);
                    let length = (b - a).len().max((b - c).len()).max((c - a).len());
                    length * length / (b - a).cross(c - a).len()
                })
                .fold(0_f32, f32::max);
            assert!(worst < 32., "worst aspect {worst}");
            assert_eq!(summary.contains("narrow"), worst > 12., "{summary}");
        }
        if name == "quads" {
            assert!(summary.contains("Triangles retained"), "{summary}");
        }
        counts.push(preview.triangles.len());
        g.app.ui.wire = true;
        g.save(&format!("boundary-{name}"));
        g.app.ui.wire = false;
        g.save(&format!("shaded-{name}"));
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.dispatch(Command::ModelCancelBoundary, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.dispatch(Command::ModelPreviewBoundary, &g.ctx);
        g.app.dispatch(Command::ModelApplyBoundary, &g.ctx);
        assert_eq!(g.app.document.mesh(), &preview);
        let file = directory.join(format!("cap-{name}.clay"));
        let path = file.to_str().unwrap();
        crate::persistence::save_project(path, &g.app.document.project()).unwrap();
        assert_eq!(
            crate::persistence::load_project(path).unwrap().mesh,
            preview
        );
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.dispatch(Command::Redo, &g.ctx);
        assert_eq!(g.app.document.mesh(), &preview);
        g.app.dispatch(Command::Undo, &g.ctx);
    }
    assert!(counts[2] > counts[1]);
}
