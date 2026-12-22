use super::*;
use crate::command::SelectionHistoryStep;
use crate::command::SelectionResize;
use crate::document::SelectionGroupEdit;
use crate::{
    sculpt::{Geometry, Primitive, PrimitiveKind, Vec3},
    viewport::{ComponentMode, ModelTool, SelectionChange},
};
fn setup() -> (App, egui::Context, egui::Rect) {
    let mut app = App::default();
    let ctx = egui::Context::default();
    let mut p = Primitive::for_kind(PrimitiveKind::Cube);
    p.divisions = [3; 3];
    app.document
        .replace_geometry(Geometry::new(p.mesh().unwrap()))
        .unwrap();
    app.camera.yaw = 0.;
    app.camera.pitch = 0.;
    app.dispatch(Command::ModelingMode(true), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    (app, ctx, rect)
}
fn tap(app: &mut App, ctx: &egui::Context, p: Pos2) {
    navigation_frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(p), primary_event(p, true)],
    );
    navigation_frame(app, ctx, vec![primary_event(p, false)]);
}
#[test]
fn review_new_modeling_cube_supports_symmetry_selection() {
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::RequestModelingPrimitive, &ctx);
    app.dispatch(Command::ConfirmPrimitive, &ctx);
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    tap(&mut app, &ctx, rect.center());
    assert!(app.ui.modeling.count > 0, "{}", app.ui.status);
}
#[test]
fn modeling_notes_parametric_cube_symmetry_after_conversion() {
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::RequestPrimitive, &ctx);
    app.dispatch(Command::ConfirmPrimitive, &ctx);
    let mut primitive = app.document.primitive().unwrap().clone();
    primitive.divisions = [3; 3];
    app.dispatch(Command::UpdatePrimitive(primitive), &ctx);
    app.dispatch(Command::ConvertPrimitive, &ctx);
    app.dispatch(Command::ModelingMode(true), &ctx);
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    tap(&mut app, &ctx, rect.center());
    assert!(app.ui.modeling.count > 0, "{}", app.ui.status);
    app.ui.modeling.set_tool(ModelTool::Extrude);
    app.ui.modeling.amount = 0.2;
    let before = app.document.geometry_snapshot();
    app.dispatch(Command::ModelApply, &ctx);
    assert_ne!(
        app.document.geometry_snapshot(),
        before,
        "{}",
        app.ui.status
    );
}

#[test]
fn modeling_notes_ctrl_switches_extrusion_during_drag() {
    for detached_at_release in [false, true] {
        let (mut app, ctx, rect) = setup();
        app.ui.modeling.set_tool(ModelTool::Extrude);
        let before = app.document.geometry_snapshot();
        let start = rect.center();
        let end = start + Vec2::new(0., -50.);
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        navigation_frame_with_modifiers(&mut app, &ctx, vec![], egui::Modifiers::CTRL);
        let detached = app.viewport.modeling.preview().unwrap().clone();
        assert_eq!(detached.quads.len(), before.mesh.quads.len() + 1);
        let modifiers = if detached_at_release {
            egui::Modifiers::CTRL
        } else {
            egui::Modifiers::NONE
        };
        navigation_frame_with_modifiers(&mut app, &ctx, vec![primary_event(end, false)], modifiers);
        assert_eq!(
            app.document.mesh().quads.len(),
            before.mesh.quads.len() + if detached_at_release { 1 } else { 4 }
        );
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
    }
}

#[test]
fn modeling_notes_click_delete_surface_slide_and_vertex_loops() {
    for mode in [ComponentMode::Face, ComponentMode::Edge] {
        let (mut app, ctx, rect) = selection_grid();
        app.execute_action(Action::ModelTool(ModelTool::Delete), &ctx);
        app.dispatch(Command::ModelingComponent(mode), &ctx);
        let before = app.document.geometry_snapshot();
        let scale = rect.width().min(rect.height()) * 0.35;
        let p = rect.center()
            + Vec2::new(
                if mode == ComponentMode::Edge {
                    scale * 0.2
                } else {
                    0.
                },
                0.,
            );
        tap(&mut app, &ctx, p);
        assert_eq!(
            app.document.mesh().quads.len(),
            before.mesh.quads.len() - if mode == ComponentMode::Edge { 2 } else { 1 },
            "{}",
            app.ui.status
        );
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.execute_action(Action::ModelTool(ModelTool::SurfaceSlide), &ctx);
        pen_drag(&mut app, &ctx, p, p + Vec2::new(8., 4.));
        assert_ne!(
            app.document.mesh().vertices,
            before.mesh.vertices,
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.mesh().triangles, before.mesh.triangles);
        assert!(app.document.mesh().vertices.iter().all(|p| p.2 == 0.));
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
    }
    let (mut app, ctx, rect) = selection_grid();
    app.execute_action(Action::ModelVertices, &ctx);
    app.execute_action(
        Action::ModelTarget(crate::viewport::SelectionSpan::Loop),
        &ctx,
    );
    let scale = rect.width().min(rect.height()) * 0.35;
    tap(
        &mut app,
        &ctx,
        rect.center() + Vec2::new(scale * 0.2 + 2., scale * 0.2),
    );
    let selected = app.viewport.modeling.selected_vertices(app.document.mesh());
    assert_eq!(selected.len(), 6, "{}", app.ui.status);
    let y = app.document.mesh().vertices[selected[0]].1;
    assert!(
        selected
            .iter()
            .all(|&v| app.document.mesh().vertices[v].1 == y)
    );
}

#[test]
fn modeling_notes_ctrl_switches_point_extrusion_during_drag() {
    for detached in [false, true] {
        let (mut app, ctx, rect) = selection_grid();
        app.execute_action(Action::ModelTool(ModelTool::PointExtrude), &ctx);
        let scale = rect.width().min(rect.height()) * 0.35;
        let start = rect.center() + Vec2::new(scale * 0.2, scale * 0.2);
        let end = start + Vec2::new(30., -20.);
        let before = app.document.geometry_snapshot();
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        navigation_frame_with_modifiers(&mut app, &ctx, vec![], egui::Modifiers::CTRL);
        let preview = app.viewport.modeling.preview().unwrap();
        assert!(preview.loose_edges.is_empty());
        assert_eq!(preview.loose_vertices.len(), 1);
        navigation_frame_with_modifiers(
            &mut app,
            &ctx,
            vec![primary_event(end, false)],
            if detached {
                egui::Modifiers::CTRL
            } else {
                egui::Modifiers::NONE
            },
        );
        assert_eq!(
            app.document.mesh().loose_edges.len(),
            usize::from(!detached),
            "{}",
            app.ui.status
        );
        assert_eq!(
            app.document.mesh().loose_vertices.len(),
            usize::from(detached)
        );
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
    }
}
#[test]
fn modeling_face_edge_vertex_selection_and_groups_are_explicit() {
    let (mut app, ctx, rect) = setup();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    tap(&mut app, &ctx, rect.center());
    assert_eq!(app.ui.modeling.count, 1);
    app.ui.modeling.change = SelectionChange::Add;
    tap(&mut app, &ctx, rect.center() + Vec2::new(100., 0.));
    assert_eq!(app.ui.modeling.count, 2);
    app.ui.modeling.change = SelectionChange::Remove;
    tap(&mut app, &ctx, rect.center() + Vec2::new(100., 0.));
    assert_eq!(app.ui.modeling.count, 1);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::Create),
        &ctx,
    );
    assert_eq!(
        app.document.mesh().vertex_groups[0]
            .weights
            .iter()
            .filter(|&&w| w == 1.)
            .count(),
        4
    );
    assert_eq!(app.document.mesh().mask, before.mesh.mask);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::RemoveFrom(0)),
        &ctx,
    );
    assert!(app.document.mesh().vertex_groups.is_empty());
    let scale = rect.width().min(rect.height()) * 0.35;
    app.dispatch(Command::ModelingComponent(ComponentMode::Edge), &ctx);
    app.ui.modeling.change = SelectionChange::Replace;
    tap(&mut app, &ctx, rect.center() + Vec2::new(scale / 3., 0.));
    assert_eq!(app.ui.modeling.count, 1);
    app.dispatch(Command::ModelSelectLoop, &ctx);
    assert!(app.viewport.selected_edges(&app.document).len() > 1);
    app.dispatch(Command::ModelingComponent(ComponentMode::Vertex), &ctx);
    tap(
        &mut app,
        &ctx,
        rect.center() + Vec2::new(scale / 3., scale / 3.),
    );
    assert_eq!(app.ui.modeling.count, 1);
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::Create),
        &ctx,
    );
    assert_eq!(
        app.document.mesh().vertex_groups[0]
            .weights
            .iter()
            .filter(|&&w| w == 1.)
            .count(),
        1
    );
}
#[test]
fn modeling_extrusion_previews_cancel_commit_and_undo_once() {
    for perspective in [false, true] {
        let (mut app, ctx, rect) = setup();
        if perspective {
            app.dispatch(Command::SetPerspective(true), &ctx);
        }
        app.ui.modeling.tool = ModelTool::Extrude;
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        let start = rect.center();
        let end = start + Vec2::new(0., -70.);
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        assert!(app.viewport.modeling.preview().is_some());
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
        navigation_frame(
            &mut app,
            &ctx,
            vec![
                primary_event(end, false),
                slice_key(egui::Key::Escape, false),
            ],
        );
        assert!(app.ui.modeling.active);
        assert_eq!(app.document.geometry_snapshot(), before);
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
        assert_ne!(
            app.document.geometry_snapshot(),
            before,
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        let after = app.document.geometry_snapshot();
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), after);
        let project: crate::sculpt::Project =
            serde_json::from_slice(&serde_json::to_vec(&app.document.project()).unwrap()).unwrap();
        project.validate().unwrap();
    }
}
#[test]
fn modeling_loop_preview_commits_and_navigation_does_not_sculpt() {
    let (mut app, ctx, rect) = setup();
    app.dispatch(Command::ModelingComponent(ComponentMode::Edge), &ctx);
    app.ui.modeling.tool = ModelTool::LoopCut;
    let before = app.document.geometry_snapshot();
    let scale = rect.width().min(rect.height()) * 0.35;
    let point = rect.center() + Vec2::new(scale / 3., 0.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(point)]);
    assert_eq!(app.document.geometry_snapshot(), before);
    tap(&mut app, &ctx, point);
    assert!(
        app.document.mesh().vertices.len() > before.mesh.vertices.len(),
        "{}",
        app.ui.status
    );
    let after = app.document.geometry_snapshot();
    let yaw = app.camera.yaw;
    let start = rect.left_center() + Vec2::new(10., 0.);
    let end = start + Vec2::new(60., 10.);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_ne!(app.camera.yaw, yaw);
    assert_eq!(app.document.geometry_snapshot(), after);
}
#[test]
fn modeling_stale_selection_and_disabled_preview_cannot_commit() {
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    app.dispatch(Command::Undo, &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    assert_eq!(app.ui.modeling.count, 0);
    let (mut app, ctx, rect) = setup();
    app.ui.modeling.tool = ModelTool::Extrude;
    let before = app.document.geometry_snapshot();
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(rect.center()),
            primary_event(rect.center(), true),
        ],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(
            rect.center() + Vec2::new(0., -40.),
        )],
    );
    app.ui.settings_open = true;
    navigation_frame(&mut app, &ctx, vec![primary_event(rect.center(), false)]);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert!(!app.viewport.modeling.dragging());
}

#[test]
fn modeling_partial_quad_group_preserves_quad_labels_and_masks() {
    let (mut app, _, _) = setup();
    let quad = app.document.mesh().quads[0];
    let before = app.document.mesh().mask.clone();
    app.document
        .group_model_selection(&quad[..3], None, "Corners", SelectionGroupEdit::Create)
        .unwrap();
    app.document.mesh().validate().unwrap();
    assert_eq!(
        app.document.mesh().vertex_groups[0]
            .weights
            .iter()
            .filter(|&&w| w > 0.)
            .count(),
        3
    );
    assert_eq!(app.document.mesh().mask, before);
}

#[test]
fn modeling_lost_pointer_discards_draft_and_shortcut_keeps_mode_through_undo() {
    let (mut app, ctx, rect) = setup();
    app.dispatch(Command::ModelingMode(false), &ctx);
    app.ui
        .preferences
        .bind(
            Action::PenModeling,
            crate::preferences::Shortcut::new(egui::Key::F8, egui::Modifiers::NONE),
        )
        .unwrap();
    let _ = ctx.run(
        egui::RawInput {
            events: vec![slice_key(egui::Key::F8, true)],
            ..Default::default()
        },
        |ctx| app.shortcuts(ctx),
    );
    assert!(app.ui.modeling.active);
    app.ui.modeling.tool = ModelTool::Extrude;
    let before = app.document.geometry_snapshot();
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(rect.center()),
            primary_event(rect.center(), true),
        ],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(
            rect.center() + Vec2::new(0., -40.),
        )],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerGone]);
    assert!(!app.viewport.modeling.dragging());
    navigation_frame(&mut app, &ctx, vec![primary_event(rect.center(), false)]);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Undo, &ctx);
    assert!(app.ui.modeling.active);
}

#[test]
fn slide_loop_drag_tracks_the_grabbed_surface_rail_and_reverses_without_a_jump() {
    use crate::viewport::SelectionSpan;
    for dx in [-24., 24.] {
        let (mut app, ctx, rect) = setup();
        app.ui.modeling.mode = ComponentMode::Edge;
        app.ui.modeling.span = SelectionSpan::Loop;
        app.ui.modeling.set_tool(ModelTool::Slide);
        let scale = rect.width().min(rect.height()) * 0.35;
        let start = rect.center() + Vec2::new(scale / 3., 15.);
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        for travel in [dx, -dx, dx] {
            navigation_frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(start + Vec2::new(travel, 0.))],
            );
            let preview = app.viewport.modeling.preview().expect("slide preview");
            let moved: Vec<_> = before
                .mesh
                .vertices
                .iter()
                .zip(&preview.vertices)
                .filter(|(a, b)| a != b)
                .collect();
            assert!(!moved.is_empty(), "horizontal drag must slide the loop");
            for (a, b) in moved {
                assert!(
                    (b.0 - a.0) * travel > 0.,
                    "rail should follow the horizontal drag"
                );
                assert!((b.1 - a.1).abs() < 1e-6 && (b.2 - a.2).abs() < 1e-6);
            }
            assert_eq!(preview.triangles, before.mesh.triangles);
            assert_eq!(app.document.geometry_snapshot(), before);
        }
        let preview = app.viewport.modeling.preview().unwrap().clone();
        navigation_frame(
            &mut app,
            &ctx,
            vec![primary_event(start + Vec2::new(dx, 0.), false)],
        );
        assert_eq!(*app.document.mesh(), preview);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(*app.document.mesh(), preview);
    }
}

#[test]
fn slide_loop_drag_follows_tapered_rails_from_oblique_and_reversed_views_with_symmetry() {
    use crate::viewport::SelectionSpan;
    for yaw in [0.65, std::f32::consts::PI - 0.65] {
        let (mut app, ctx, _) = setup();
        let mut primitive = Primitive::for_kind(PrimitiveKind::Grid);
        primitive.divisions = [5, 5, 1];
        let mut mesh = primitive.mesh().unwrap();
        for p in &mut mesh.vertices {
            p.1 *= 1. + 0.2 * p.0 * p.0;
            p.2 = 0.2 * p.0 * p.0;
        }
        // Face both cameras toward the front of the same open surface.
        if yaw > std::f32::consts::FRAC_PI_2 {
            for t in &mut mesh.triangles {
                t.swap(1, 2);
            }
            for q in &mut mesh.quads {
                q.reverse();
            }
        }
        app.document.replace_geometry(Geometry::new(mesh)).unwrap();
        app.document
            .set_symmetry(crate::sculpt::Symmetry {
                enabled: true,
                ..Default::default()
            })
            .unwrap();
        app.camera.yaw = yaw;
        let rect = navigation_frame(&mut app, &ctx, vec![]);
        let scale = rect.width().min(rect.height()) * 0.35;
        let (right, up, _) = app.camera.basis();
        let source = Vec3(0.6, 0., 0.2 * 0.6 * 0.6);
        let start = rect.center() + Vec2::new(source.dot(right), -source.dot(up)) * scale;
        app.ui.modeling.mode = ComponentMode::Edge;
        app.ui.modeling.span = SelectionSpan::Loop;
        app.ui.modeling.set_tool(ModelTool::Slide);
        let before = app.document.geometry_snapshot();
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        let end = start + Vec2::new(20., 0.);
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        let preview = app
            .viewport
            .modeling
            .preview()
            .expect("tapered rail preview");
        assert_ne!(preview.vertices, before.mesh.vertices);
        for (v, (&a, &b)) in before
            .mesh
            .vertices
            .iter()
            .zip(&preview.vertices)
            .enumerate()
        {
            if a == b {
                continue;
            }
            let d = b - a;
            assert!(
                before.mesh.polygon_edges().iter().any(|e| {
                    if !e.contains(&v) {
                        return false;
                    }
                    let w = if e[0] == v { e[1] } else { e[0] };
                    let rail = before.mesh.vertices[w] - a;
                    d.cross(rail).len() < 1e-5 && d.dot(rail) > 0. && d.len() < rail.len()
                }),
                "vertex left its original surface rail"
            );
            if a.0 > 0. {
                assert!(d.dot(right) > 0., "grabbed side must follow the pointer");
            }
        }
        crate::sculpt::ModelingSymmetry::new(preview, app.document.symmetry()).unwrap();
        let expected = preview.clone();
        navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
        assert_eq!(*app.document.mesh(), expected);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
    }
}

#[test]
fn modeling_loop_drag_slides_counts_cancels_and_commits_once() {
    let (mut app, ctx, rect) = setup();
    app.dispatch(Command::Action(Action::ModelLoopCut), &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let scale = rect.width().min(rect.height()) * 0.35;
    let start = rect.center() + Vec2::new(scale / 3., 15.);
    tap(&mut app, &ctx, start);
    let centered = app.document.mesh().clone();
    assert!(centered.vertices.len() > before.mesh.vertices.len());
    app.dispatch(Command::Undo, &ctx);
    let end = start + Vec2::new(0., 30.);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    assert!(app.viewport.modeling.dragging());
    assert_eq!(app.document.geometry_snapshot(), before);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_ne!(app.document.mesh().vertices, centered.vertices);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(Command::Undo, &ctx);
    let zoom = app.camera.zoom;
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    let wheel = |y| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0., y),
        modifiers: egui::Modifiers::NONE,
    };
    for _ in 0..3 {
        navigation_frame(&mut app, &ctx, vec![wheel(30.)]);
    }
    navigation_frame(&mut app, &ctx, vec![wheel(-30.)]);
    assert_eq!(app.ui.modeling.loop_count, 3);
    assert_eq!(app.camera.zoom, zoom);
    assert_eq!(app.document.geometry_snapshot(), before);
    navigation_frame(&mut app, &ctx, vec![primary_event(start, false)]);
    assert_eq!(
        app.document.mesh().vertices.len() - before.mesh.vertices.len(),
        3 * (centered.vertices.len() - before.mesh.vertices.len())
    );
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(Command::Undo, &ctx);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            primary_event(end, false),
            slice_key(egui::Key::Escape, false),
        ],
    );
    assert!(app.ui.modeling.active);
    assert!(!app.viewport.modeling.dragging());
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn modeling_custom_actions_activate_tools_and_preserve_group_selection() {
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    app.dispatch(Command::Action(Action::ModelExtrude), &ctx);
    assert_eq!(app.ui.modeling.tool, ModelTool::Extrude);
    assert_eq!(app.viewport.modeling.selected.len(), 1);
    app.dispatch(Command::Action(Action::ModelCreateGroup), &ctx);
    assert_eq!(app.document.mesh().vertex_groups.len(), 1);
    app.dispatch(Command::Action(Action::ModelRemoveFromGroup), &ctx);
    assert!(app.document.mesh().vertex_groups.is_empty());
    let history = app.document.history_counts();
    app.dispatch(Command::Action(Action::ModelAddToGroup), &ctx);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(Command::Action(Action::ModelCreateGroup), &ctx);
    assert_eq!(
        app.document.mesh().vertex_groups[0]
            .weights
            .iter()
            .filter(|&&w| w == 1.)
            .count(),
        4
    );
    app.dispatch(Command::ModelingMode(false), &ctx);
    app.dispatch(Command::Action(Action::ModelLoopCut), &ctx);
    assert!(app.ui.modeling.active);
    assert_eq!(app.ui.modeling.mode, ComponentMode::Edge);
    assert_eq!(app.ui.modeling.tool, ModelTool::LoopCut);
    assert_eq!(app.viewport.modeling.selected.len(), 4); // Face selection converts to its edges.
    app.dispatch(Command::Action(Action::ModelMoreLoops), &ctx);
    assert_eq!(app.ui.modeling.loop_count, 2);
    app.dispatch(Command::Action(Action::ModelFewerLoops), &ctx);
    assert_eq!(app.ui.modeling.loop_count, 1);
    app.dispatch(Command::Action(Action::ModelVertices), &ctx);
    assert_eq!(app.ui.modeling.mode, ComponentMode::Vertex);
    assert_eq!(app.ui.modeling.tool, ModelTool::Select);
    app.dispatch(Command::Action(Action::ModelAdd), &ctx);
    assert_eq!(app.ui.modeling.change, SelectionChange::Add);
    app.ui.settings_open = true;
    app.dispatch(Command::Action(Action::ModelExtrude), &ctx);
    assert_eq!(app.ui.modeling.mode, ComponentMode::Face);
    assert_eq!(app.ui.modeling.tool, ModelTool::Extrude);
    app.ui.capturing = Some(Action::ModelVertices);
    app.dispatch(Command::Action(Action::ModelVertices), &ctx);
    assert_eq!(app.ui.modeling.mode, ComponentMode::Face);
}

fn selection_grid() -> (App, egui::Context, egui::Rect) {
    let (mut app, ctx, _) = setup();
    let mut p = Primitive::for_kind(PrimitiveKind::Grid);
    p.divisions = [5, 5, 1];
    app.document
        .replace_geometry(Geometry::new(p.mesh().unwrap()))
        .unwrap();
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    (app, ctx, rect)
}
fn pen_drag(app: &mut App, ctx: &egui::Context, start: Pos2, end: Pos2) {
    navigation_frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    navigation_frame(app, ctx, vec![egui::Event::PointerMoved(end)]);
    navigation_frame(app, ctx, vec![primary_event(end, false)]);
}
#[test]
fn modeling_drag_selects_crossed_faces_once_and_cancels_without_geometry_edits() {
    let (mut app, ctx, rect) = selection_grid();
    let scale = rect.width().min(rect.height()) * 0.35;
    let p = |x: f32, y: f32| rect.center() + Vec2::new(x * scale, -y * scale);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    tap(&mut app, &ctx, p(0., 0.8));
    let original = app.viewport.modeling.selected.clone();
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(p(-0.8, 0.)),
            primary_event(p(-0.8, 0.), true),
        ],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(p(0.8, 0.))]);
    assert_eq!(
        app.ui.modeling.count, 5,
        "Fast drag must collect the intermediate faces"
    );
    assert_eq!(app.viewport.modeling.selected, original);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            primary_event(p(0.8, 0.), false),
            slice_key(egui::Key::Escape, false),
        ],
    );
    assert_eq!(app.viewport.modeling.selected, original);
    assert!(app.ui.modeling.active);
    pen_drag(&mut app, &ctx, p(-0.8, 0.), p(0.8, 0.));
    assert_eq!(app.ui.modeling.count, 5, "Replace clears only at the start");
    app.ui.modeling.change = SelectionChange::Add;
    pen_drag(&mut app, &ctx, p(-0.8, 0.4), p(0.8, 0.4));
    assert_eq!(app.ui.modeling.count, 10);
    app.ui.modeling.change = SelectionChange::Remove;
    pen_drag(&mut app, &ctx, p(0., 0.), p(0., 0.4));
    assert_eq!(app.ui.modeling.count, 8);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    let original = app.viewport.modeling.selected.clone();
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(p(-0.8, 0.)),
            primary_event(p(-0.8, 0.), true),
        ],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(p(0.8, 0.)),
            egui::Event::PointerGone,
        ],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(p(0.8, 0.), false)]);
    assert_eq!(app.viewport.modeling.selected, original);
}
#[test]
fn modeling_selection_keeps_coalesced_pen_path_and_paints_edges_and_vertices() {
    let (mut app, ctx, rect) = selection_grid();
    let scale = rect.width().min(rect.height()) * 0.35;
    let p = |x: f32, y: f32| rect.center() + Vec2::new(x * scale, -y * scale);
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(p(-0.8, 0.)),
            primary_event(p(-0.8, 0.), true),
        ],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(p(0.8, 0.)),
            egui::Event::PointerMoved(p(0.8, 0.8)),
        ],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(p(0.8, 0.8), false)]);
    assert_eq!(app.ui.modeling.count, 7);
    app.dispatch(Command::Action(Action::ModelEdges), &ctx);
    pen_drag(&mut app, &ctx, p(-0.6, 0.), p(0.6, 0.));
    assert_eq!(app.ui.modeling.count, 4);
    assert_eq!(app.viewport.selected_edges(&app.document).len(), 4);
    app.dispatch(Command::Action(Action::ModelVertices), &ctx);
    pen_drag(&mut app, &ctx, p(-0.6, 0.2), p(0.6, 0.2));
    assert_eq!(app.ui.modeling.count, 4);
}
#[test]
fn modeling_face_loop_direction_and_parallel_edge_selection_are_explicit() {
    let (mut app, ctx, rect) = selection_grid();
    let scale = rect.width().min(rect.height()) * 0.35;
    let p = |x: f32, y: f32| rect.center() + Vec2::new(x * scale, -y * scale);
    app.dispatch(Command::Action(Action::ModelSelectLoops), &ctx);
    tap(&mut app, &ctx, p(0.18, 0.));
    let row = app.viewport.modeling.selected.clone();
    assert_eq!(row.len(), 5);
    tap(&mut app, &ctx, p(0., 0.18));
    assert_eq!(app.ui.modeling.count, 5);
    assert_eq!(row.intersection(&app.viewport.modeling.selected).count(), 1);
    app.dispatch(Command::Action(Action::ModelSelectRing), &ctx);
    tap(&mut app, &ctx, p(0.2, 0.));
    let ring = app.viewport.selected_edges(&app.document).to_vec();
    assert_eq!(ring.len(), 6);
    app.dispatch(Command::Action(Action::ModelSelectLoops), &ctx);
    tap(&mut app, &ctx, p(0.2, 0.));
    let line = app.viewport.selected_edges(&app.document);
    assert_eq!(line.len(), 5);
    assert_eq!(line.iter().filter(|e| ring.contains(e)).count(), 1);
    app.dispatch(Command::Action(Action::ModelSelectSingle), &ctx);
    tap(&mut app, &ctx, p(0.2, 0.));
    assert_eq!(app.ui.modeling.count, 1);
}

#[test]
fn modeling_symmetry_selects_groups_and_dissolves_atomically_with_undo() {
    let (mut app, ctx, rect) = selection_grid();
    let scale = rect.width().min(rect.height()) * 0.35;
    let p = |x: f32, y: f32| rect.center() + Vec2::new(x * scale, -y * scale);
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    tap(&mut app, &ctx, p(0.4, 0.));
    assert_eq!(app.ui.modeling.count, 2);
    app.dispatch(Command::Action(Action::ModelCreateGroup), &ctx);
    assert_eq!(
        app.document.mesh().vertex_groups[0]
            .weights
            .iter()
            .filter(|&&w| w > 0.)
            .count(),
        8
    );
    app.dispatch(Command::Undo, &ctx);
    app.dispatch(Command::Action(Action::ModelEdges), &ctx);
    app.dispatch(Command::Action(Action::ModelSelectLoops), &ctx);
    tap(&mut app, &ctx, p(0.2, 0.));
    assert_eq!(app.ui.modeling.count, 10);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::Action(Action::ModelDissolveLoops), &ctx);
    assert_eq!(
        (
            app.document.mesh().vertices.len(),
            app.document.mesh().quads.len()
        ),
        (24, 15),
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    assert_eq!(app.document.undo_label(), Some("Dissolve selected loops"));
    assert!(app.viewport.selected_edges(&app.document).is_empty());
    let after = app.document.geometry_snapshot();
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), after);
    app.document.project().validate().unwrap();
}
#[test]
fn modeling_symmetry_extrudes_both_sides_and_mismatch_blocks_edits() {
    let (mut app, ctx, rect) = setup();
    let scale = rect.width().min(rect.height()) * 0.35;
    let p = rect.center() + Vec2::new(scale * 2. / 3., 0.);
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    app.dispatch(Command::Action(Action::ModelExtrude), &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    pen_drag(&mut app, &ctx, p, p + Vec2::new(0., -30.));
    assert_eq!(
        app.document.mesh().quads.len(),
        before.mesh.quads.len() + 8,
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    crate::sculpt::ModelingSymmetry::new(app.document.mesh(), app.document.symmetry()).unwrap();
    app.dispatch(Command::Undo, &ctx);
    let mut geometry = app.document.geometry_snapshot();
    geometry.mesh.vertices[0].0 += 0.1;
    app.document.replace_geometry(geometry).unwrap();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    pen_drag(&mut app, &ctx, p, p + Vec2::new(0., -30.));
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(Command::Action(Action::ModelSelect), &ctx);
    tap(&mut app, &ctx, p);
    assert!(app.ui.modeling.count > 0);
    assert!(app.ui.modeling.symmetry_error.is_some());
}
#[test]
fn modeling_dissolve_partial_loop_is_atomic_and_keeps_selection() {
    let (mut app, ctx, rect) = selection_grid();
    app.dispatch(Command::Action(Action::ModelEdges), &ctx);
    let scale = rect.width().min(rect.height()) * 0.35;
    tap(&mut app, &ctx, rect.center() + Vec2::new(scale * 0.2, 0.));
    let selection = app.viewport.modeling.selected.clone();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::Action(Action::ModelDissolveLoops), &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    assert_eq!(app.viewport.modeling.selected, selection);
    assert!(app.ui.status.contains("complete"), "{}", app.ui.status);
}

#[test]
fn modeling_symmetry_change_expands_existing_selection_and_cancels_held_preview() {
    let (mut app, ctx, rect) = selection_grid();
    let scale = rect.width().min(rect.height()) * 0.35;
    app.dispatch(Command::Action(Action::ModelEdges), &ctx);
    tap(&mut app, &ctx, rect.center() + Vec2::new(scale * 0.2, 0.));
    assert_eq!(app.viewport.selected_edges(&app.document).len(), 1);
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    navigation_frame(&mut app, &ctx, vec![]);
    assert_eq!(app.ui.modeling.count, 2);
    assert_eq!(app.viewport.selected_edges(&app.document).len(), 2);
    app.dispatch(Command::Action(Action::ModelLoopCut), &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let start = rect.center() + Vec2::new(0., scale * 0.2);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start + Vec2::new(10., 0.))],
    );
    assert!(app.viewport.modeling.dragging());
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry::default()),
        &ctx,
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(start, false)]);
    assert!(!app.viewport.modeling.dragging());
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn modeling_shared_targets_conversion_and_measured_move() {
    use crate::viewport::{ModelAxis, SelectionSpan};
    let (mut app, ctx, rect) = setup();
    app.ui.modeling.span = SelectionSpan::Flat;
    tap(&mut app, &ctx, rect.center());
    assert_eq!(app.viewport.modeling.selected.len(), 9);
    app.dispatch(Command::ModelBoundary, &ctx);
    assert_eq!(app.viewport.modeling.selected.len(), 12);
    app.dispatch(Command::ModelingComponent(ComponentMode::Vertex), &ctx);
    assert_eq!(app.viewport.modeling.selected.len(), 12);
    app.ui.modeling.tool = ModelTool::Move;
    app.ui.modeling.interaction = crate::viewport::ModelInteraction::Axis;
    app.ui.modeling.axis = ModelAxis::Z;
    app.ui.modeling.amount = 0.1;
    let before = app.document.mesh().clone();
    let history = app.document.history_counts().0;
    app.dispatch(Command::ModelApply, &ctx);
    assert_ne!(app.document.mesh(), &before);
    assert_eq!(app.viewport.modeling.selected.len(), 12);
    assert_eq!(app.document.history_counts().0, history + 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.mesh(), &before);
}
#[test]
fn modeling_component_drag_is_transactional() {
    let (mut app, ctx, rect) = setup();
    app.ui.modeling.tool = ModelTool::Move;
    let before = app.document.mesh().clone();
    let p = rect.center();
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(p), primary_event(p, true)],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(p + Vec2::new(0., -30.))],
    );
    assert_eq!(app.document.mesh(), &before);
    assert_ne!(app.viewport.modeling.preview().unwrap(), &before);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(p, false)]);
    assert_eq!(app.document.mesh(), &before);
    pen_drag(&mut app, &ctx, p, p + Vec2::new(0., -30.));
    assert_ne!(app.document.mesh(), &before);
    assert!(!app.viewport.modeling.selected.is_empty());
}
#[test]
fn modeling_construction_numeric_and_pen_share_valid_results() {
    for tool in [ModelTool::Inset, ModelTool::Bevel, ModelTool::Fuse] {
        let (mut app, ctx, rect) = setup();
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [1; 3];
        app.document
            .replace_geometry(Geometry::new(p.mesh().unwrap()))
            .unwrap();
        navigation_frame(&mut app, &ctx, vec![]);
        tap(&mut app, &ctx, rect.center());
        app.dispatch(Command::Action(Action::ModelTool(tool)), &ctx);
        app.ui.modeling.amount = 0.1;
        let before = app.document.mesh().clone();
        let history = app.document.history_counts().0;
        app.dispatch(Command::ModelApply, &ctx);
        assert_ne!(
            app.document.mesh(),
            &before,
            "{}: {}",
            tool.label(),
            app.ui.status
        );
        assert_eq!(app.document.history_counts().0, history + 1);
        if tool != ModelTool::Fuse {
            assert_eq!(app.viewport.modeling.selected.len(), 1);
        } else {
            assert_eq!(
                app.viewport.modeling.notice,
                Some("No compatible contact; free extrusion")
            );
            navigation_frame(&mut app, &ctx, vec![]);
            assert!(app.ui.status.contains("No compatible contact"));
        }
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.mesh(), &before);
        pen_drag(
            &mut app,
            &ctx,
            rect.center(),
            rect.center() + Vec2::new(0., -20.),
        );
        assert_ne!(
            app.document.mesh(),
            &before,
            "{}: {}",
            tool.label(),
            app.ui.status
        );
    }
}
#[test]
fn flat_island_target_face_bevel_uses_the_selected_faces_coplanar_perimeter() {
    let (mut app, ctx, rect) = setup();
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [3; 3];
    app.document
        .replace_geometry(Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    navigation_frame(&mut app, &ctx, vec![]);
    tap(&mut app, &ctx, rect.center());
    assert_eq!(app.ui.modeling.mode, ComponentMode::Face);
    assert!(!app.viewport.modeling.selected.is_empty());

    app.dispatch(
        Command::Action(Action::ModelTarget(crate::viewport::SelectionSpan::Flat)),
        &ctx,
    );
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Bevel)), &ctx);
    app.ui.modeling.amount = 0.05;
    let before = app.document.mesh().clone();
    app.dispatch(Command::ModelApply, &ctx);

    assert_ne!(app.document.mesh(), &before, "{}", app.ui.status);
    app.document.mesh().validate_closed().unwrap();
}

#[test]
fn face_group_bevel_boundary_works_on_default_divided_cube() {
    let (mut app, ctx, rect) = setup();
    app.dispatch(
        Command::Action(Action::ModelTarget(crate::viewport::SelectionSpan::Group)),
        &ctx,
    );
    tap(&mut app, &ctx, rect.center());
    assert_eq!(app.ui.modeling.span, crate::viewport::SelectionSpan::Group);
    assert!(!app.viewport.modeling.selected.is_empty());
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Bevel)), &ctx);
    app.ui.modeling.amount = 0.05;
    let before = app.document.mesh().clone();

    app.dispatch(Command::ModelApply, &ctx);

    assert_ne!(app.document.mesh(), &before, "{}", app.ui.status);
    app.document.mesh().validate_closed().unwrap();
}

#[test]
fn face_mode_offers_flat_chamfer_boundary() {
    let (mut app, ctx, rect) = setup();
    let entries = app.ui.viewport_menu_entries(
        crate::ui::context_menu::ViewportMenuContext::Modeling,
        &app.document,
    );
    assert!(entries.iter().any(|entry| {
        entry.action == Action::ModelTool(ModelTool::FaceChamfer)
            && entry.label == "Chamfer boundary"
    }));

    tap(&mut app, &ctx, rect.center());
    app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::FaceChamfer)),
        &ctx,
    );
    app.ui.modeling.amount = 0.05;
    let before = app.document.mesh().clone();
    app.dispatch(Command::ModelApply, &ctx);

    assert_ne!(app.document.mesh(), &before, "{}", app.ui.status);
    app.document.mesh().validate_closed().unwrap();
}

#[test]
fn modeling_topology_commands_are_atomic_and_undoable() {
    use crate::sculpt::TopologyEdit;
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    let before = app.document.mesh().clone();
    let history = app.document.history_counts().0;
    app.dispatch(Command::ModelTopology(TopologyEdit::DeleteFaces), &ctx);
    assert_eq!(
        app.document.mesh().polygons().len(),
        before.polygons().len() - 1
    );
    assert_eq!(app.document.history_counts().0, history + 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.mesh(), &before);
    navigation_frame(&mut app, &ctx, vec![]);
    tap(&mut app, &ctx, rect.center());
    app.dispatch(Command::ModelTopology(TopologyEdit::Bridge), &ctx);
    assert_eq!(app.document.mesh(), &before);
    assert_eq!(app.viewport.modeling.selected.len(), 1);
}
#[test]
fn modeling_presets_roundtrip_repeat_and_smooth_preview_do_not_lose_the_cage() {
    use crate::viewport::ModelAxis;
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Move)), &ctx);
    app.ui.modeling.interaction = crate::viewport::ModelInteraction::Axis;
    app.ui.modeling.axis = ModelAxis::Z;
    app.ui.modeling.amount = 0.1;
    app.ui.modeling.preset_name = "Measured lift".into();
    let original = app.document.mesh().clone();
    app.dispatch(Command::Action(Action::ModelSavePreset), &ctx);
    let id = app.ui.modeling.preset.unwrap();
    let serialized = serde_json::to_string(&app.ui.preferences).unwrap();
    let prefs: crate::preferences::Preferences = serde_json::from_str(&serialized).unwrap();
    prefs.validate().unwrap();
    app.ui.preferences = prefs;
    app.ui.modeling.amount = 0.9;
    app.dispatch(Command::Action(Action::ModelPreset(id)), &ctx);
    assert_eq!(app.ui.modeling.amount, 0.1);
    assert_eq!(app.document.mesh(), &original);
    app.dispatch(Command::ModelApply, &ctx);
    let once = app.document.mesh().clone();
    app.ui.modeling.amount = 0.8;
    app.dispatch(Command::ModelRepeat, &ctx);
    let twice = app.document.mesh().clone();
    assert_eq!(app.ui.modeling.amount, 0.1);
    for v in app.viewport.modeling.selected_vertices(&twice) {
        assert!((twice.vertices[v].2 - once.vertices[v].2 - 0.1).abs() < 1e-5);
    }
    navigation_frame(&mut app, &ctx, vec![]);
    let history = app.document.history_counts();
    app.ui.modeling.amount = 0.;
    app.dispatch(Command::ModelApply, &ctx);
    tap(&mut app, &ctx, rect.center());
    assert_eq!(app.viewport.modeling.last_edit.unwrap().amount, 0.1);
    assert_eq!(app.document.history_counts(), history);
    app.ui.modeling.smooth_preview = true;
    navigation_frame(&mut app, &ctx, vec![]);
    assert_eq!(app.document.mesh(), &twice);
    assert_eq!(app.document.history_counts(), history);
    assert!(app.viewport.modeling.preview().unwrap().quads.len() > twice.quads.len());
    app.dispatch(Command::ModelingMode(false), &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    assert!(app.viewport.modeling.preview().is_none());
    app.dispatch(Command::Action(Action::ModelDeletePreset(id)), &ctx);
    app.dispatch(Command::ModelingMode(true), &ctx);
    app.dispatch(Command::Action(Action::ModelSavePreset), &ctx);
    assert!(app.ui.modeling.preset.unwrap() > id);
}
#[test]
fn modeling_tool_amounts_are_remembered_without_brush_size() {
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Inset)), &ctx);
    app.ui.modeling.amount = 0.07;
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Scale)), &ctx);
    assert_eq!(app.ui.modeling.amount, 1.);
    app.ui.modeling.amount = 1.3;
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Inset)), &ctx);
    assert_eq!(app.ui.modeling.amount, 0.07);
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Scale)), &ctx);
    assert_eq!(app.ui.modeling.amount, 1.3);
}

#[test]
fn modeling_taps_apply_visible_settings_like_numeric_edits() {
    use crate::viewport::ModelAxis;
    for tool in [
        ModelTool::Extrude,
        ModelTool::Inset,
        ModelTool::Bevel,
        ModelTool::Fuse,
        ModelTool::Move,
        ModelTool::Rotate,
        ModelTool::Scale,
    ] {
        let (mut app, ctx, rect) = setup();
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [1; 3];
        app.document
            .replace_geometry(Geometry::new(p.mesh().unwrap()))
            .unwrap();
        navigation_frame(&mut app, &ctx, vec![]);
        tap(&mut app, &ctx, rect.center());
        app.dispatch(Command::Action(Action::ModelTool(tool)), &ctx);
        app.ui.modeling.interaction = crate::viewport::ModelInteraction::Axis;
        app.ui.modeling.axis = if tool == ModelTool::Scale {
            ModelAxis::Uniform
        } else {
            ModelAxis::Normal
        };
        app.ui.modeling.amount = match tool {
            ModelTool::Scale => 1.1,
            ModelTool::Rotate => 10.,
            _ => 0.08,
        };
        let before = app.document.mesh().clone();
        app.dispatch(Command::ModelApply, &ctx);
        let expected = app.document.mesh().clone();
        assert_ne!(expected, before, "{}: {}", tool.label(), app.ui.status);
        app.dispatch(Command::Undo, &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        let history = app.document.history_counts().0;
        // A small amount of pen jitter still counts as a tap.
        pen_drag(
            &mut app,
            &ctx,
            rect.center(),
            rect.center() + Vec2::new(1., 1.),
        );
        assert_eq!(
            app.document.mesh(),
            &expected,
            "{}: {}",
            tool.label(),
            app.ui.status
        );
        assert_eq!(app.document.history_counts().0, history + 1);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.mesh(), &before);
    }
}

#[test]
fn modeling_tap_repeat_retargets_remembers_amount_and_respects_cancellation() {
    let (mut app, ctx, rect) = setup();
    let scale = rect.width().min(rect.height()) * 0.35;
    let center = rect.center();
    let next = center + Vec2::new(scale * 2. / 3., 0.);
    app.dispatch(Command::Action(Action::ModelExtrude), &ctx);
    pen_drag(&mut app, &ctx, center, center + Vec2::new(0., -30.));
    let amount = app.ui.modeling.amount;
    let after_drag = app.document.mesh().clone();
    app.dispatch(Command::Action(Action::ModelSelect), &ctx);
    tap(&mut app, &ctx, next);
    assert_eq!(app.document.mesh(), &after_drag);
    app.dispatch(Command::Action(Action::ModelExtrude), &ctx);
    assert_eq!(app.ui.modeling.amount, amount);
    let selected = app.viewport.modeling.selected_vertices(app.document.mesh());
    tap(&mut app, &ctx, next);
    let after_tap = app.document.mesh().clone();
    assert_eq!(after_tap.quads.len(), after_drag.quads.len() + 4);
    // Original vertices stay put, and each new cap corner is displaced by the remembered amount.
    for v in selected {
        let target = after_drag.vertices[v] + crate::sculpt::Vec3(0., 0., amount);
        assert!(
            after_tap
                .vertices
                .iter()
                .any(|p| (*p - target).len() < 1e-5)
        );
    }
    let history = app.document.history_counts();
    app.dispatch(Command::Action(Action::ModelTapRepeat), &ctx);
    assert!(!app.ui.modeling.tap_repeat);
    tap(&mut app, &ctx, next);
    assert_eq!(app.document.mesh(), &after_tap);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(Command::Action(Action::ModelTapRepeat), &ctx);
    navigation_frame(&mut app, &ctx, vec![primary_event(next, true)]);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(next, false)]);
    assert_eq!(app.document.mesh(), &after_tap);
    assert_eq!(app.document.history_counts(), history);
    // A real drag returning to its origin is a zero-distance drag, not a repeat tap.
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            slice_key(egui::Key::Escape, false),
            primary_event(next, true),
        ],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(next + Vec2::new(0., -30.))],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(next)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(next, false)]);
    assert_eq!(app.document.mesh(), &after_tap);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn modeling_repeat_taps_obey_symmetry_and_protection() {
    let (mut app, ctx, rect) = setup();
    let scale = rect.width().min(rect.height()) * 0.35;
    let p = rect.center() + Vec2::new(scale * 2. / 3., 0.);
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    app.dispatch(Command::Action(Action::ModelExtrude), &ctx);
    let before = app.document.mesh().clone();
    let history = app.document.history_counts().0;
    tap(&mut app, &ctx, p);
    assert_eq!(app.document.mesh().quads.len(), before.quads.len() + 8);
    assert_eq!(app.document.history_counts().0, history + 1);
    crate::sculpt::ModelingSymmetry::new(app.document.mesh(), app.document.symmetry()).unwrap();
    app.dispatch(Command::Undo, &ctx);
    let mut geometry = app.document.geometry_snapshot();
    geometry.mesh.mask.fill(1.);
    app.document.replace_geometry(geometry).unwrap();
    let protected = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    tap(&mut app, &ctx, p);
    assert_eq!(app.document.geometry_snapshot(), protected);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn modeling_presets_store_tap_repeat_and_accept_older_settings() {
    let (mut app, ctx, _) = setup();
    let mut old = serde_json::to_value(app.ui.modeling.options()).unwrap();
    old.as_object_mut().unwrap().remove("tap_repeat");
    let restored: crate::viewport::ModelingOptions = serde_json::from_value(old).unwrap();
    assert!(restored.tap_repeat);
    app.ui.modeling.tap_repeat = false;
    app.ui.modeling.preset_name = "Drag only".into();
    app.dispatch(Command::Action(Action::ModelSavePreset), &ctx);
    let id = app.ui.modeling.preset.unwrap();
    app.ui.modeling.tap_repeat = true;
    app.dispatch(Command::Action(Action::ModelPreset(id)), &ctx);
    assert!(!app.ui.modeling.tap_repeat);
}

#[test]
fn modeling_face_group_assignment_keeps_unselected_gaps_and_neighbors() {
    let (mut app, ctx, rect) = setup();
    app.dispatch(
        Command::SetSymmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    let scale = rect.width().min(rect.height()) * 0.35;
    let outer = rect.center() + Vec2::new(scale * 2. / 3., 0.);
    tap(&mut app, &ctx, rect.center());
    let middle = app.viewport.modeling.selected_faces()[0];
    app.ui.modeling.group_name = "Middle".into();
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::Create),
        &ctx,
    );
    assert_eq!(app.document.mesh().polygons()[middle].group, 1);
    tap(&mut app, &ctx, outer);
    let selected: std::collections::BTreeSet<_> =
        app.viewport.modeling.selected_faces().into_iter().collect();
    assert_eq!(selected.len(), 2);
    assert!(!selected.contains(&middle));
    // Every corner of the unselected middle face belongs to a selected neighbor.
    let corners = app.viewport.modeling.selected_vertices(app.document.mesh());
    assert!(
        app.document.mesh().polygons()[middle]
            .vertices
            .iter()
            .all(|v| corners.contains(v))
    );
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts().0;
    app.ui.modeling.group_name = "Outer".into();
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::Create),
        &ctx,
    );
    for (i, face) in app.document.mesh().polygons().iter().enumerate() {
        let expected = if selected.contains(&i) {
            2
        } else {
            before.mesh.polygons()[i].group
        };
        assert_eq!(
            face.group, expected,
            "Create changed face {i} outside the selection"
        );
    }
    assert_eq!(app.document.mesh().mask, before.mesh.mask);
    assert_eq!(app.document.history_counts().0, history + 1);
    assert!(
        corners
            .iter()
            .all(|&v| app.document.mesh().vertex_groups[1].weights[v] == 1.)
    );
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    navigation_frame(&mut app, &ctx, vec![]);
    tap(&mut app, &ctx, outer);
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::AddTo(0)),
        &ctx,
    );
    for (i, face) in app.document.mesh().polygons().iter().enumerate() {
        let expected = if selected.contains(&i) {
            1
        } else {
            before.mesh.polygons()[i].group
        };
        assert_eq!(
            face.group, expected,
            "Add changed face {i} outside the selection"
        );
    }
    let added = app.document.geometry_snapshot();
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::RemoveFrom(0)),
        &ctx,
    );
    for (i, face) in app.document.mesh().polygons().iter().enumerate() {
        let expected = if selected.contains(&i) {
            0
        } else {
            before.mesh.polygons()[i].group
        };
        assert_eq!(
            face.group, expected,
            "Remove changed face {i} outside the selection"
        );
    }
    assert_eq!(app.document.mesh().mask, before.mesh.mask);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), added);
}

#[test]
fn modeling_component_construction_taps_preview_cancel_and_undo() {
    for tool in [
        ModelTool::FacePoint,
        ModelTool::FaceSplit,
        ModelTool::EdgeSplit,
        ModelTool::EdgeCollapse,
        ModelTool::EdgeExtrude,
        ModelTool::PointSplit,
        ModelTool::PointExtrude,
    ] {
        let (mut app, ctx, rect) = setup();
        let scale = rect.width().min(rect.height()) * 0.35;
        app.dispatch(Command::Action(Action::ModelTool(tool)), &ctx);
        let point = match tool.required_mode().unwrap() {
            ComponentMode::Face => rect.center(),
            ComponentMode::Edge => rect.center() + Vec2::new(scale / 3., 0.),
            ComponentMode::Vertex => rect.center() + Vec2::new(scale / 3., scale / 3.),
        };
        app.ui.modeling.amount = if matches!(tool, ModelTool::EdgeSplit | ModelTool::EdgeCollapse) {
            0.25
        } else {
            0.1
        };
        app.ui.modeling.construction.width = 0.08;
        app.ui.modeling.construction.double_ring = tool == ModelTool::PointSplit;
        if tool == ModelTool::PointExtrude {
            app.ui.modeling.transform_direction = Vec3(1., 0., 0.);
        }
        app.ui.modeling.options().validate().unwrap();
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts().0;
        tap(&mut app, &ctx, point);
        assert_ne!(
            app.document.geometry_snapshot(),
            before,
            "{}: {}",
            tool.label(),
            app.ui.status
        );
        if tool == ModelTool::PointExtrude {
            assert!(app.document.mesh().validate_closed().is_err());
        } else {
            app.document.mesh().validate_closed().unwrap();
        }
        assert_eq!(app.document.history_counts().0, history + 1);
        app.dispatch(Command::Undo, &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        assert_eq!(app.document.geometry_snapshot(), before);
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(point), primary_event(point, true)],
        );
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(point + Vec2::new(0., -20.))],
        );
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_ne!(
            app.viewport.modeling.preview().unwrap(),
            &before.mesh,
            "{}",
            tool.label()
        );
        navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
        navigation_frame(
            &mut app,
            &ctx,
            vec![
                primary_event(point, false),
                slice_key(egui::Key::Escape, false),
            ],
        );
        assert_eq!(app.document.geometry_snapshot(), before);
        let mut protected = before.clone();
        protected.mesh.mask.fill(1.);
        app.document.replace_geometry(protected).unwrap();
        let protected = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        tap(&mut app, &ctx, point);
        assert_eq!(
            app.document.geometry_snapshot(),
            protected,
            "{} ignored protection",
            tool.label()
        );
        assert_eq!(app.document.history_counts(), history);
    }
}
#[test]
fn modeling_construction_presets_roundtrip_and_keep_older_preferences_compatible() {
    let (mut app, ctx, _) = setup();
    let mut old = serde_json::to_value(app.ui.modeling.options()).unwrap();
    old.as_object_mut().unwrap().remove("construction");
    old.as_object_mut().unwrap().remove("flat_angle");
    old.as_object_mut().unwrap().remove("loop_stop_angle");
    old.as_object_mut().unwrap().remove("extrude_snap");
    old.as_object_mut().unwrap().remove("move_snap");
    old.as_object_mut().unwrap().remove("new_group");
    old.as_object_mut().unwrap().remove("bevel_segments");
    old.as_object_mut()
        .unwrap()
        .remove("bevel_follow_edge_loop");
    // Older presets may still contain the removed checkbox setting; it is
    // ignored, and the Flat island target is now the single control.
    old.as_object_mut().unwrap().insert(
        "bevel_flat_island_edge".into(),
        serde_json::Value::Bool(true),
    );
    let options: crate::viewport::ModelingOptions = serde_json::from_value(old).unwrap();
    options.validate().unwrap();
    assert_eq!(options.construction.width, 0.1);
    assert_eq!(options.flat_angle, 0.);
    assert_eq!(options.loop_stop_angle, None);
    assert!(options.extrude_snap);
    assert_eq!(options.move_snap, crate::viewport::MoveSnap::Off);
    assert!(!options.new_group);
    assert_eq!(options.bevel_segments, 3);
    assert!(options.bevel_follow_edge_loop);
    app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::PointSplit)),
        &ctx,
    );
    app.ui.modeling.construction.double_ring = true;
    app.ui.modeling.construction.round = true;
    app.ui.modeling.construction.crease = true;
    app.ui.modeling.construction.triangulate = true;
    app.ui.modeling.amount = 0.08;
    app.ui.modeling.flat_angle = 25.;
    app.ui.modeling.loop_stop_angle = Some(32.);
    app.ui.modeling.move_snap = crate::viewport::MoveSnap::Edge;
    app.ui.modeling.new_group = true;
    app.ui.modeling.bevel_follow_edge_loop = Some(false);
    let options = app.ui.modeling.options();
    app.ui.modeling.preset_name = "Round point socket".into();
    app.dispatch(Command::Action(Action::ModelSavePreset), &ctx);
    let id = app.ui.modeling.preset.unwrap();
    app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::FaceSplit)),
        &ctx,
    );
    app.ui.modeling.construction.round = false;
    app.ui.modeling.loop_stop_angle = None;
    app.dispatch(Command::Action(Action::ModelPreset(id)), &ctx);
    assert_eq!(app.ui.modeling.options(), options);
    app.dispatch(Command::ModelingComponent(ComponentMode::Face), &ctx);
    app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::PointSplit)),
        &ctx,
    );
    assert_eq!(app.ui.modeling.amount, 0.08);
}

#[test]
fn modeling_free_move_tracks_pen_in_both_projections_and_repeats_the_vector() {
    use crate::sculpt::Vec3;
    for perspective in [false, true] {
        let (mut app, ctx, rect) = setup();
        assert_eq!(
            app.ui.modeling.interaction,
            crate::viewport::ModelInteraction::Free
        );
        app.camera.perspective = perspective;
        navigation_frame(&mut app, &ctx, vec![]);
        tap(&mut app, &ctx, rect.center());
        let vertices = app.viewport.modeling.selected_vertices(app.document.mesh());
        app.dispatch(Command::Action(Action::ModelTool(ModelTool::Move)), &ctx);
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts().0;
        let pixels = Vec2::new(28., -18.);
        let distance = app.camera.eye_distance();
        let scale = rect.width().min(rect.height())
            * 0.35
            * if perspective {
                distance / (distance - 1.)
            } else {
                1.
            };
        let movement = Vec3(pixels.x / scale, -pixels.y / scale, 0.);
        pen_drag(&mut app, &ctx, rect.center(), rect.center() + pixels);
        assert_eq!(app.document.history_counts().0, history + 1);
        for (v, &p) in before.mesh.vertices.iter().enumerate() {
            let expected = p + if vertices.contains(&v) {
                movement
            } else {
                Vec3::default()
            };
            assert!(
                (app.document.mesh().vertices[v] - expected).len() < 1e-5,
                "projection {perspective}, vertex {v}: {}",
                app.ui.status
            );
        }
        tap(&mut app, &ctx, rect.center() + pixels);
        for &v in &vertices {
            assert!(
                (app.document.mesh().vertices[v] - before.mesh.vertices[v] - movement * 2.).len()
                    < 1e-5
            );
        }
        app.dispatch(Command::Undo, &ctx);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
    }
}

#[test]
fn modeling_gizmo_handles_move_scale_rotate_and_cancel_without_camera_motion() {
    use crate::viewport::ModelInteraction;
    for perspective in [false, true] {
        for (tool, offset, delta) in [
            (ModelTool::Move, Vec2::new(85., 0.), Vec2::new(25., 10.)),
            (ModelTool::Move, Vec2::new(26., -26.), Vec2::new(15., -20.)),
            (ModelTool::Scale, Vec2::new(85., 0.), Vec2::new(25., 0.)),
            (ModelTool::Scale, Vec2::ZERO, Vec2::new(0., -25.)),
            (ModelTool::Rotate, Vec2::new(60., -60.), Vec2::new(10., 12.)),
            (ModelTool::Rotate, Vec2::ZERO, Vec2::new(15., -20.)),
        ] {
            let (mut app, ctx, rect) = setup();
            app.camera.perspective = perspective;
            navigation_frame(&mut app, &ctx, vec![]);
            tap(&mut app, &ctx, rect.center());
            let selected = app.viewport.modeling.selected.clone();
            let vertices = app.viewport.modeling.selected_vertices(app.document.mesh());
            app.dispatch(Command::Action(Action::ModelTool(tool)), &ctx);
            app.dispatch(
                Command::Action(Action::ModelInteraction(ModelInteraction::Gizmo)),
                &ctx,
            );
            let before = app.document.geometry_snapshot();
            let history = app.document.history_counts().0;
            let p = rect.center() + offset;
            // Merely tapping a handle must not repeat a nonzero numeric amount.
            app.ui.modeling.amount = if tool == ModelTool::Scale { 1.2 } else { 0.2 };
            tap(&mut app, &ctx, p);
            assert_eq!(app.document.geometry_snapshot(), before);
            navigation_frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(p), primary_event(p, true)],
            );
            navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(p + delta)]);
            assert_eq!(app.document.geometry_snapshot(), before);
            assert_ne!(
                app.viewport.modeling.preview().unwrap(),
                &before.mesh,
                "{}",
                tool.label()
            );
            navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
            navigation_frame(
                &mut app,
                &ctx,
                vec![
                    primary_event(p + delta, false),
                    slice_key(egui::Key::Escape, false),
                ],
            );
            assert_eq!(app.document.geometry_snapshot(), before);
            pen_drag(&mut app, &ctx, p, p + delta);
            assert_ne!(
                app.document.geometry_snapshot(),
                before,
                "{}: {}",
                tool.label(),
                app.ui.status
            );
            assert_eq!(app.document.history_counts().0, history + 1);
            assert_eq!(app.viewport.modeling.selected, selected);
            assert_eq!(app.camera.yaw, 0.);
            assert_eq!(app.camera.pitch, 0.);
            for (v, &p) in before.mesh.vertices.iter().enumerate() {
                if !vertices.contains(&v) {
                    assert_eq!(app.document.mesh().vertices[v], p);
                }
                if offset.x == 85. {
                    assert!((app.document.mesh().vertices[v].1 - p.1).abs() < 1e-5);
                    assert!((app.document.mesh().vertices[v].2 - p.2).abs() < 1e-5);
                }
            }
            app.dispatch(Command::Undo, &ctx);
            assert_eq!(app.document.geometry_snapshot(), before);
        }
    }
}

#[test]
fn modeling_direct_transforms_preserve_symmetry_and_respect_masks() {
    use crate::sculpt::{ModelingSymmetry, Symmetry};
    for interaction in [
        crate::viewport::ModelInteraction::Free,
        crate::viewport::ModelInteraction::Gizmo,
    ] {
        for tool in [ModelTool::Move, ModelTool::Scale, ModelTool::Rotate] {
            let (mut app, ctx, rect) = setup();
            app.dispatch(
                Command::SetSymmetry(Symmetry {
                    enabled: true,
                    mirror: [true, false, false],
                    ..Default::default()
                }),
                &ctx,
            );
            let scale = rect.width().min(rect.height()) * 0.35;
            let p = rect.center() + Vec2::new(scale * 0.65, 0.);
            tap(&mut app, &ctx, p);
            app.dispatch(Command::Action(Action::ModelTool(tool)), &ctx);
            app.ui.modeling.interaction = interaction;
            let before = app.document.geometry_snapshot();
            pen_drag(&mut app, &ctx, p, p + Vec2::new(15., -20.));
            assert_ne!(
                app.document.geometry_snapshot(),
                before,
                "{}: {}",
                tool.label(),
                app.ui.status
            );
            ModelingSymmetry::new(app.document.mesh(), app.document.symmetry()).unwrap();
            app.dispatch(Command::Undo, &ctx);
            let mut protected = before.clone();
            protected.mesh.mask.fill(1.);
            app.document.replace_geometry(protected).unwrap();
            let protected = app.document.geometry_snapshot();
            if interaction == crate::viewport::ModelInteraction::Gizmo {
                tap(&mut app, &ctx, p);
            }
            let history = app.document.history_counts();
            pen_drag(&mut app, &ctx, p, p + Vec2::new(15., -20.));
            assert_eq!(app.document.geometry_snapshot(), protected);
            assert_eq!(app.document.history_counts(), history);
        }
    }
}

#[test]
fn modeling_transform_presets_preserve_modes_vectors_and_legacy_axes() {
    use crate::viewport::ModelInteraction;
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Move)), &ctx);
    app.ui.modeling.transform_direction = crate::sculpt::Vec3(0.6, 0.8, 0.);
    app.ui.modeling.amount = 0.25;
    let options = app.ui.modeling.options();
    let encoded = serde_json::to_value(options).unwrap();
    let decoded: crate::viewport::ModelingOptions =
        serde_json::from_value(encoded.clone()).unwrap();
    decoded.validate().unwrap();
    assert_eq!(decoded, options);
    app.ui.modeling.load_options(decoded);
    app.ui.modeling.set_tool(ModelTool::Scale);
    assert_eq!(
        app.ui.modeling.transform_direction,
        crate::sculpt::Vec3::default()
    );
    app.ui.modeling.set_tool(ModelTool::Move);
    assert_eq!(
        app.ui.modeling.transform_direction,
        options.transform_direction
    );
    let mut old = encoded;
    old.as_object_mut().unwrap().remove("interaction");
    old.as_object_mut().unwrap().remove("transform_direction");
    old["snap_cell"] = true.into();
    old["snap_face_cell"] = true.into();
    let old: crate::viewport::ModelingOptions = serde_json::from_value(old).unwrap();
    old.validate().unwrap();
    assert_eq!(old.interaction, ModelInteraction::Axis);
    assert_eq!(old.tool, ModelTool::Move);
}

#[test]
fn modeling_new_mesh_requires_confirmation_and_restores_everything_with_one_undo() {
    let (mut app, ctx, _) = setup();
    app.document.duplicate_model(false).unwrap();
    let mut geometry = app.document.geometry_snapshot();
    geometry.mesh.mask.fill(0.7);
    geometry.scene.active_metadata.temporary_thickness = 0.2;
    app.document.replace_geometry(geometry).unwrap();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::Action(Action::ModelNewMesh), &ctx);
    assert!(app.ui.primitive_warning.is_some());
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(Command::CancelPrimitive, &ctx);
    assert!(app.ui.modeling_primitive.is_none());
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::RequestModelingPrimitive, &ctx);
    app.ui.modeling_primitive.as_mut().unwrap().0.divisions = [2, 3, 4];
    app.dispatch(Command::ConfirmPrimitive, &ctx);
    assert!(app.ui.primitive_warning.is_none());
    assert!(app.ui.modeling.active);
    assert_eq!(app.ui.modeling.mode, ComponentMode::Face);
    assert_eq!(app.ui.modeling.tool, ModelTool::Select);
    app.document.require_modeling().unwrap();
    app.document.mesh().validate_closed().unwrap();
    assert_eq!(app.document.mesh().quads.len(), 2 * (2 * 3 + 3 * 4 + 2 * 4));
    assert!(app.document.mesh().mask.iter().all(|&m| m == 0.));
    assert_eq!(app.document.geometry_snapshot().submodels, before.submodels);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    // A stale warning cannot replace geometry changed outside the modal dispatcher.
    app.dispatch(Command::RequestModelingPrimitive, &ctx);
    app.document.replace_geometry(before.clone()).unwrap();
    let history = app.document.history_counts();
    app.dispatch(Command::ConfirmPrimitive, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn modeling_group_reassignment_compacts_indices_and_keeps_the_target_selected() {
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    app.ui.modeling.group_name = "First".into();
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::Create),
        &ctx,
    );
    let center = app.viewport.modeling.selected_faces()[0];
    let scale = rect.width().min(rect.height()) * 0.35;
    tap(
        &mut app,
        &ctx,
        rect.center() + Vec2::new(scale * 2. / 3., 0.),
    );
    app.ui.modeling.group_name = "Target".into();
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::Create),
        &ctx,
    );
    assert_eq!(app.ui.modeling.group, 1);
    let before = app.document.geometry_snapshot();
    tap(&mut app, &ctx, rect.center());
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::AddTo(1)),
        &ctx,
    );
    assert_eq!(app.document.mesh().vertex_groups.len(), 1);
    assert_eq!(app.document.mesh().vertex_groups[0].name, "Target");
    assert_eq!(app.document.mesh().polygons()[center].group, 1);
    assert_eq!(app.ui.modeling.group, 0);
    assert_eq!(
        app.ui.selected_vertex_group,
        Some((app.document.active_model_index(), 0))
    );
    app.dispatch(
        Command::GroupModelSelection(SelectionGroupEdit::Create),
        &ctx,
    );
    assert_eq!(
        app.document.mesh().vertex_groups.len(),
        2,
        "Partial replacement must keep the old remainder"
    );
    app.dispatch(Command::Undo, &ctx);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn symmetric_fuse_drag_and_single_tap_commit_the_midpoint_preview_once() {
    let (mut app, ctx, _) = setup();
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [1; 3];
    let mut mesh = primitive.mesh().unwrap();
    let mut other = mesh.clone();
    for p in &mut mesh.vertices {
        p.0 -= 2.;
    }
    for p in &mut other.vertices {
        p.0 += 2.;
    }
    let offset = mesh.vertices.len();
    mesh.vertices.extend(other.vertices);
    mesh.triangles
        .extend(other.triangles.iter().map(|t| t.map(|v| v + offset)));
    mesh.quads
        .extend(other.quads.iter().map(|q| q.map(|v| v + offset)));
    mesh.mask.resize(mesh.vertices.len(), 0.);
    app.document.replace_geometry(Geometry::new(mesh)).unwrap();
    app.document
        .set_symmetry(crate::sculpt::Symmetry {
            enabled: true,
            ..Default::default()
        })
        .unwrap();
    app.camera.yaw = 0.7;
    app.camera.zoom = 0.5;
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let scale = rect.width().min(rect.height()) * 0.35 * app.camera.zoom;
    let (right, up, _) = app.camera.basis();
    let source = Vec3(-1., 0., 0.);
    let start = rect.center() + Vec2::new(source.dot(right), -source.dot(up)) * scale;
    tap(&mut app, &ctx, start);
    assert!(
        !app.viewport.modeling.selected.is_empty(),
        "select the inward-facing cap"
    );
    app.ui.modeling.set_tool(ModelTool::Fuse);
    app.ui.modeling.join = true;
    app.ui.modeling.tap_repeat = true;
    app.ui.modeling.amount = 1.;
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::ModelPreviewFuse, &ctx);
    let expected = app
        .viewport
        .modeling
        .preview()
        .expect("midpoint preview")
        .clone();
    assert_ne!(expected, before.mesh);
    for click in [false, true] {
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        let end = if click {
            start
        } else {
            start + Vec2::new(0., -1.1 * scale)
        };
        if !click {
            navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
            assert_eq!(app.viewport.modeling.preview(), Some(&expected));
            assert_eq!(app.document.geometry_snapshot(), before);
        }
        navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
        assert_eq!(*app.document.mesh(), expected, "{}", app.ui.status);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(*app.document.mesh(), expected);
        app.dispatch(Command::Undo, &ctx);
        app.ui.modeling.tool = ModelTool::Select;
        tap(&mut app, &ctx, start);
        app.ui.modeling.tool = ModelTool::Fuse;
        app.ui.modeling.amount = 1.;
    }
}

#[test]
fn modeling_region_fuse_preview_numeric_cancel_and_history_agree() {
    for (individual, separate) in [(false, false), (true, false), (false, true), (true, true)] {
        let (mut app, ctx, _) = setup();
        let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
        primitive.divisions = [4, 4, 1];
        let mut mesh = primitive.mesh().unwrap();
        for p in &mut mesh.vertices {
            p.2 *= 0.1;
        }
        let faces: Vec<_> = mesh
            .polygons()
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.vertices.iter().all(|&v| mesh.vertices[v].2 > 0.)
                    && p.vertices
                        .iter()
                        .all(|&v| mesh.vertices[v].1 >= -0.5 && mesh.vertices[v].1 <= 0.)
                    && p.vertices.iter().all(|&v| mesh.vertices[v].0.abs() <= 0.5)
            })
            .map(|(i, _)| i)
            .collect();
        assert_eq!(faces.len(), 2);
        app.document.replace_geometry(Geometry::new(mesh)).unwrap();
        let rect = navigation_frame(&mut app, &ctx, vec![]);
        let scale = rect.width().min(rect.height()) * 0.35;
        let x = if separate { 0.75 } else { 0.25 };
        let select = |app: &mut App| {
            app.ui.modeling.tool = ModelTool::Select;
            app.ui.modeling.change = SelectionChange::Replace;
            tap(
                app,
                &ctx,
                rect.center() + Vec2::new(x * scale, 0.25 * scale),
            );
            app.ui.modeling.change = SelectionChange::Add;
            tap(
                app,
                &ctx,
                rect.center() + Vec2::new(-x * scale, 0.25 * scale),
            );
            app.ui.modeling.change = SelectionChange::Replace;
            assert_eq!(app.viewport.modeling.selected.len(), 2);
            app.ui.modeling.tool = ModelTool::Fuse;
        };
        select(&mut app);
        app.ui.modeling.tool = ModelTool::Fuse;
        app.ui.modeling.individual = individual;
        app.ui.modeling.join = true;
        app.ui.modeling.amount = -0.8;
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.dispatch(Command::ModelPreviewFuse, &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        let preview = app.viewport.modeling.preview().unwrap().clone();
        let overlay = app.viewport.modeling.fuse_contact_preview().unwrap();
        assert_eq!(overlay.targets.len(), 2);
        assert!(
            overlay
                .targets
                .iter()
                .flatten()
                .all(|p| (p.2 + 0.1).abs() < 1e-5)
        );
        assert_eq!(overlay.walls.len(), if separate { 2 } else { 0 });
        assert!(overlay.loop_edges.is_empty());
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        app.ui.modeling.amount = -0.05;
        navigation_frame(&mut app, &ctx, vec![]);
        assert!(
            app.viewport.modeling.preview().is_none(),
            "old amount must not stay on screen"
        );
        app.dispatch(Command::ModelPreviewFuse, &ctx);
        let free = app.viewport.modeling.fuse_contact_preview().unwrap();
        assert!(free.targets.is_empty() && free.walls.is_empty() && free.loop_edges.is_empty());
        navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
        assert!(app.viewport.modeling.preview().is_none());
        assert!(
            app.ui.modeling.active,
            "Esc dismisses the preview without leaving Modeling"
        );
        navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, false)]);
        app.ui.modeling.amount = -0.8;
        app.dispatch(Command::ModelPreviewFuse, &ctx);
        app.dispatch(Command::ModelApply, &ctx);
        assert_ne!(
            app.document.geometry_snapshot(),
            before,
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.mesh(), &preview);
        let expected = app.document.geometry_snapshot();
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        assert!((app.viewport.modeling.requested_amount.unwrap() + 0.2).abs() < 1e-5);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        select(&mut app);
        let scale = rect.width().min(rect.height()) * 0.35;
        let start = rect.center() + Vec2::new(x * scale, 0.25 * scale);
        let end = start + Vec2::new(0., 0.35 * scale);
        let far = start + Vec2::new(0., 0.8 * scale);
        for cancel in [true, false] {
            app.pressure = if individual { 0.4 } else { 1. };
            navigation_frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(start), primary_event(start, true)],
            );
            navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
            let overlay = app.viewport.modeling.fuse_contact_preview().unwrap();
            assert_eq!(overlay.targets.len(), 2);
            assert_eq!(overlay.walls.len(), if separate { 2 } else { 0 });
            assert_eq!(app.viewport.modeling.preview().unwrap(), &expected.mesh);
            navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(far)]);
            assert_eq!(app.viewport.modeling.preview().unwrap(), &expected.mesh);
            assert_eq!(app.document.geometry_snapshot(), before);
            assert_eq!(app.document.history_counts().0, history.0);
            if cancel {
                navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
                navigation_frame(
                    &mut app,
                    &ctx,
                    vec![
                        primary_event(far, false),
                        slice_key(egui::Key::Escape, false),
                    ],
                );
                assert_eq!(app.document.geometry_snapshot(), before);
                assert!(app.viewport.modeling.preview().is_none());
                select(&mut app);
            } else {
                navigation_frame(&mut app, &ctx, vec![primary_event(far, false)]);
                assert_eq!(app.document.geometry_snapshot(), expected);
                assert_eq!(app.document.history_counts().0, history.0 + 1);
                app.document.mesh().validate_closed().unwrap();
                app.dispatch(Command::Undo, &ctx);
                assert_eq!(app.document.geometry_snapshot(), before);
                app.dispatch(Command::Redo, &ctx);
                assert_eq!(app.document.geometry_snapshot(), expected);
            }
        }
        let mut protected = before.clone();
        for (v, weight) in protected.mesh.vertices.iter().zip(&mut protected.mesh.mask) {
            *weight = if separate && v.0 < 0.5 { 0. } else { 1. };
        }
        app.document.replace_geometry(protected).unwrap();
        select(&mut app);
        app.ui.modeling.protect_mask = true;
        let protected = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.dispatch(Command::ModelApply, &ctx);
        assert_eq!(app.document.geometry_snapshot(), protected);
        assert_eq!(app.document.history_counts(), history);
        assert!(app.ui.status.contains("mask"), "{}", app.ui.status);
    }
}

#[test]
fn modeling_label_preserves_saved_action_identity() {
    assert_eq!(Action::PenModeling.label(), "Modeling");
    assert_eq!(
        serde_json::to_string(&Action::PenModeling).unwrap(),
        "\"PenModeling\""
    );
    assert_eq!(
        serde_json::from_str::<Action>("\"PenModeling\"").unwrap(),
        Action::PenModeling
    );
}

#[test]
fn modeling_separate_fuse_reports_partial_contacts_and_requested_travel() {
    let (mut app, ctx, _) = setup();
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [4, 4, 1];
    let mut mesh = primitive.mesh().unwrap();
    for p in &mut mesh.vertices {
        p.2 *= if p.0 >= 0.5 && p.2 < 0. { 0.2 } else { 0.1 };
    }
    for (amount, message) in [
        (-0.25, "Some regions snapped"),
        (-0.8, "Regions snapped at different depths"),
    ] {
        app.document
            .replace_geometry(Geometry::new(mesh.clone()))
            .unwrap();
        app.ui.modeling.tool = ModelTool::Select;
        let rect = navigation_frame(&mut app, &ctx, vec![]);
        let scale = rect.width().min(rect.height()) * 0.35;
        app.ui.modeling.change = SelectionChange::Replace;
        tap(
            &mut app,
            &ctx,
            rect.center() + Vec2::new(-0.75 * scale, 0.25 * scale),
        );
        app.ui.modeling.change = SelectionChange::Add;
        tap(
            &mut app,
            &ctx,
            rect.center() + Vec2::new(0.75 * scale, 0.25 * scale),
        );
        assert_eq!(app.viewport.modeling.selected.len(), 2);
        app.ui.modeling.tool = ModelTool::Fuse;
        app.ui.modeling.join = true;
        app.ui.modeling.amount = amount;
        let history = app.document.history_counts();
        app.dispatch(Command::ModelApply, &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        assert!(app.ui.status.contains(message), "{}", app.ui.status);
        assert!((app.ui.modeling.amount - amount).abs() < 1e-5);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        app.document.mesh().validate_closed().unwrap();
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.mesh(), &mesh);
    }
}

#[test]
fn modeling_double_ring_drag_reverses_cancels_and_repeats_remembered_radius() {
    let (mut app, ctx, rect) = setup();
    let mut p = Primitive::for_kind(PrimitiveKind::Cube);
    p.divisions = [6; 3];
    app.document
        .replace_geometry(Geometry::new(p.mesh().unwrap()))
        .unwrap();
    navigation_frame(&mut app, &ctx, vec![]);
    let scale = rect.width().min(rect.height()) * 0.35;
    let point = rect.center() + Vec2::new(scale / 3., scale / 3.);
    app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::PointSplit)),
        &ctx,
    );
    app.ui.modeling.amount = 0.08;
    app.ui.modeling.construction.double_ring = true;
    app.ui.modeling.construction.crease = true;
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(point), primary_event(point, true)],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(point + Vec2::new(0., -12.))],
    );
    let larger = app.viewport.modeling.preview().unwrap().clone();
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(point + Vec2::new(0., -4.))],
    );
    let smaller = app.viewport.modeling.preview().unwrap().clone();
    assert_ne!(larger.vertices, smaller.vertices);
    assert_eq!(larger.triangles, smaller.triangles);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(point + Vec2::new(0., -12.))],
    );
    assert_eq!(app.viewport.modeling.preview().unwrap(), &larger);
    assert_eq!(app.document.geometry_snapshot(), before);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            primary_event(point, false),
            slice_key(egui::Key::Escape, false),
        ],
    );
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    tap(&mut app, &ctx, point);
    assert_eq!(app.document.mesh().creases.len(), 8);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::FaceSplit)),
        &ctx,
    );
    app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::PointSplit)),
        &ctx,
    );
    assert_eq!(app.ui.modeling.amount, 0.08);
    assert!(app.ui.modeling.construction.double_ring);
    let other = rect.center() + Vec2::new(-scale / 3., -scale / 3.);
    tap(&mut app, &ctx, other);
    assert_eq!(app.document.mesh().creases.len(), 16, "{}", app.ui.status);
    app.dispatch(Command::Undo, &ctx);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn modeling_selection_eraser_removes_a_disk_and_escape_restores_selection() {
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    app.ui.modeling.change = SelectionChange::Add;
    tap(&mut app, &ctx, rect.center() + Vec2::new(100., 0.));
    let selected = app.viewport.modeling.selected.clone();
    assert_eq!(selected.len(), 2);
    let before = app.document.geometry_snapshot();
    app.ui.modeling.erase_radius = 80.;
    let p = rect.center() + Vec2::new(50., 0.);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(p), primary_event(p, true)],
    );
    assert!(app.viewport.modeling.selection().is_empty());
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(p, false)]);
    assert_eq!(app.viewport.modeling.selected, selected);
    tap(&mut app, &ctx, p);
    assert!(app.viewport.modeling.selected.is_empty());
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn modeling_selection_eraser_respects_depth_and_covers_edges_and_points() {
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    let front = *app.viewport.modeling.selected.iter().next().unwrap();
    let all = app.document.mesh().polygons().len();
    app.viewport.modeling.selected = (0..all).map(crate::viewport::Component::Face).collect();
    app.ui.modeling.erase_radius = 4.;
    tap(&mut app, &ctx, rect.center());
    assert!(!app.viewport.modeling.selected.contains(&front));
    assert_eq!(
        app.viewport.modeling.selected.len(),
        all - 1,
        "faces behind the visible surface stay selected"
    );
    for mode in [ComponentMode::Edge, ComponentMode::Vertex] {
        app.ui.modeling.erase_radius = 0.;
        app.dispatch(Command::ModelingComponent(mode), &ctx);
        app.dispatch(Command::ClearModelSelection, &ctx);
        let scale = rect.width().min(rect.height()) * 0.35;
        let p = rect.center()
            + Vec2::new(
                scale / 3.,
                if mode == ComponentMode::Vertex {
                    scale / 3.
                } else {
                    0.
                },
            );
        tap(&mut app, &ctx, p);
        assert_eq!(app.viewport.modeling.selected.len(), 1, "{mode:?}");
        app.ui.modeling.erase_radius = 32.;
        tap(&mut app, &ctx, p + Vec2::new(20., 0.));
        assert!(
            app.viewport.modeling.selected.is_empty(),
            "brush reaches {mode:?} away from its centre"
        );
    }
}

#[test]
fn modeling_cell_notch_from_middle_top_front_edge() {
    use crate::sculpt::Vec3;

    for perspective in [false, true] {
        let (mut app, ctx, rect) = setup();
        app.ui.modeling.tap_repeat = false;
        app.camera.perspective = perspective;
        app.camera.yaw = 0.65;
        app.camera.pitch = -0.38;
        app.dispatch(Command::ModelingComponent(ComponentMode::Edge), &ctx);
        app.dispatch(Command::Action(Action::ModelTool(ModelTool::CutCell)), &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        let (right, up, _) = app.camera.basis();
        let project = |p: Vec3| {
            rect.center()
                + Vec2::new(p.dot(right), -p.dot(up)) * app.camera.scale_at(rect.size(), p)
        };
        let start = project(Vec3(0., 1., 1.));
        let target = project(Vec3(0., 1. / 3., 1. / 3.));
        let end = start + (target - start) * 1.15;
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        navigation_frame(&mut app, &ctx, vec![]);
        let preview = app
            .viewport
            .modeling
            .preview()
            .expect("press previews the cut without dragging")
            .clone();
        assert_eq!(
            preview.quads.len(),
            before.mesh.quads.len() + 2,
            "two new side walls"
        );
        assert_eq!(app.document.geometry_snapshot(), before);
        navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
        navigation_frame(
            &mut app,
            &ctx,
            vec![
                primary_event(end, false),
                slice_key(egui::Key::Escape, false),
            ],
        );
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        tap(&mut app, &ctx, start);
        assert_eq!(app.document.mesh(), &preview);
        preview.validate_closed().unwrap();
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        let moved = app.viewport.modeling.selected_vertices(app.document.mesh());
        assert_eq!(moved.len(), 2);
        for v in moved {
            let p = preview.vertices[v];
            assert!((p.1 - 1. / 3.).abs() < 1e-5 && (p.2 - 1. / 3.).abs() < 1e-5);
        }
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.mesh(), &preview);
        if !perspective {
            app.dispatch(Command::Undo, &ctx);
            app.dispatch(Command::Action(Action::ModelTool(ModelTool::Move)), &ctx);
            pen_drag(&mut app, &ctx, start, end);
            assert_eq!(app.document.mesh().quads, before.mesh.quads);
            assert_ne!(app.document.mesh().vertices, before.mesh.vertices);
        }
    }
}

#[test]
fn modeling_cut_one_cell_requires_a_grid_face_or_ridge_and_leaves_move_separate() {
    let (mut app, ctx, rect) = setup();
    app.dispatch(Command::ModelingComponent(ComponentMode::Vertex), &ctx);
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::CutCell)), &ctx);
    let options = app.ui.modeling.options();
    assert_eq!(options.mode, ComponentMode::Face);
    assert_eq!(options.tool, ModelTool::CutCell);
    let saved: crate::viewport::ModelingOptions =
        serde_json::from_value(serde_json::to_value(options).unwrap()).unwrap();
    assert_eq!(saved, options);
    assert!(
        crate::viewport::ModelingOptions {
            mode: ComponentMode::Vertex,
            ..saved
        }
        .validate()
        .is_err()
    );

    let mut mesh = app.document.mesh().clone();
    mesh.quads.clear();
    app.document.replace_geometry(Geometry::new(mesh)).unwrap();
    navigation_frame(&mut app, &ctx, vec![]);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    pen_drag(&mut app, &ctx, rect.center(), rect.center() + Vec2::Y * 45.);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn modeling_face_cell_notch_pushes_one_square_from_the_viewport() {
    use crate::sculpt::Vec3;
    // Front center, top edge, and top corner initially expose one, two, and three faces.
    for (x, y, expected_quads) in [(0., 0., 58), (0., 2. / 3., 56), (2. / 3., 2. / 3., 54)] {
        let (mut app, ctx, rect) = setup();
        app.camera.yaw = 0.55;
        app.camera.pitch = -0.27;
        app.dispatch(Command::Action(Action::ModelTool(ModelTool::CutCell)), &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        let (right, up, _) = app.camera.basis();
        let project = |p: Vec3| {
            rect.center()
                + Vec2::new(p.dot(right), -p.dot(up)) * app.camera.scale_at(rect.size(), p)
        };
        let start = project(Vec3(x, y, 1.));
        let before = app.document.geometry_snapshot();
        tap(&mut app, &ctx, start);
        assert_eq!(
            app.document.mesh().quads.len(),
            expected_quads,
            "face ({x}, {y})"
        );
        let selected = app.viewport.modeling.selected_vertices(app.document.mesh());
        assert_eq!(selected.len(), 4);
        assert!(
            selected
                .iter()
                .all(|&v| (app.document.mesh().vertices[v].2 - 1. / 3.).abs() < 1e-5)
        );
        app.document.mesh().validate_closed().unwrap();
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
    }
}

#[test]
fn modeling_face_cell_notch_straight_on_preview_and_apply_to_selection_agree() {
    let (mut app, ctx, rect) = setup();
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Move)), &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let start = rect.center();
    let end = start + Vec2::Y * (rect.size().min_elem() * 0.35 * 0.7);
    // Move never changes topology.
    pen_drag(&mut app, &ctx, start, end);
    assert_eq!(app.document.mesh().quads, before.mesh.quads);
    assert_ne!(app.document.mesh().vertices, before.mesh.vertices);
    app.dispatch(Command::Undo, &ctx);
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::CutCell)), &ctx);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    navigation_frame(&mut app, &ctx, vec![]);
    let preview = app.viewport.modeling.preview().unwrap().clone();
    assert_eq!(preview.quads.len(), 58);
    assert_eq!(app.document.geometry_snapshot(), before);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            primary_event(end, false),
            slice_key(egui::Key::Escape, false),
        ],
    );
    assert_eq!(app.document.geometry_snapshot(), before);

    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Select)), &ctx);
    tap(&mut app, &ctx, start);
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::CutCell)), &ctx);

    app.dispatch(Command::ModelApply, &ctx);
    assert_eq!(app.document.mesh(), &preview);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.mesh(), &preview);
}

#[test]
fn modeling_manual_topology_connect_is_immediate_undoable_and_leaves_no_draft() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::ModelingComponent(ComponentMode::Vertex), &ctx);
    let q = app.document.mesh().quads[0];
    app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::ModelTopology(TopologyEdit::Connect), &ctx);
    let connected = app.document.geometry_snapshot();
    assert_eq!(connected.mesh.quads.len(), before.mesh.quads.len() - 1);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    assert!(app.viewport.modeling.preview().is_none());
    assert!(app.viewport.modeling.selected.is_empty());
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), connected);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    assert_eq!(app.document.geometry_snapshot(), connected);
    assert!(!app.ui.modeling.active);
    app.execute_action(
        Action::SelectBrush(app.document.brushes()[0].identity()),
        &ctx,
    );
    assert!(app.ui.tool_change.is_none());
    assert_eq!(app.document.geometry_snapshot(), connected);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
}

#[test]
fn modeling_manual_topology_delete_create_and_fill_each_commit_one_history_step() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    for edit in [TopologyEdit::CreateFace, TopologyEdit::Fill] {
        let (mut app, ctx, _) = setup();
        let q = app.document.mesh().quads[0];
        let original = app.document.geometry_snapshot();
        let history = app.document.history_counts().0;
        app.viewport.modeling.selected = [Component::Face(0)].into();
        app.dispatch(Command::ModelTopology(TopologyEdit::DeleteFaces), &ctx);
        let open = app.document.geometry_snapshot();
        assert_eq!(open.mesh.quads.len(), original.mesh.quads.len() - 1);
        assert_eq!(app.document.history_counts().0, history + 1);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), original);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), open);
        app.dispatch(
            Command::ModelingComponent(if edit == TopologyEdit::Fill {
                ComponentMode::Edge
            } else {
                ComponentMode::Vertex
            }),
            &ctx,
        );
        app.viewport.modeling.selected = if edit == TopologyEdit::Fill {
            (0..4)
                .map(|i| {
                    let a = q[i];
                    let b = q[(i + 1) % 4];
                    Component::Edge([a.min(b), a.max(b)])
                })
                .collect()
        } else {
            q.map(Component::Vertex).into()
        };
        app.dispatch(Command::ModelTopology(edit), &ctx);
        let capped = app.document.geometry_snapshot();
        assert_eq!(
            capped.mesh.quads.len(),
            original.mesh.quads.len(),
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.history_counts().0, history + 2);
        assert!(app.viewport.modeling.preview().is_none());
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), open);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), capped);
        let saved = serde_json::to_vec(&app.document.project()).unwrap();
        let restored: crate::sculpt::Project = serde_json::from_slice(&saved).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.mesh, capped.mesh);
    }
}

#[test]
fn modeling_boundary_preview_cancels_and_applies_as_one_edit() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    let (mut app, ctx, _) = setup();
    let q = app.document.mesh().quads[0];
    app.viewport.modeling.selected = [Component::Face(0)].into();
    app.dispatch(Command::ModelTopology(TopologyEdit::DeleteFaces), &ctx);
    app.dispatch(Command::ModelingComponent(ComponentMode::Edge), &ctx);
    app.viewport.modeling.selected = (0..4)
        .map(|index| {
            let a = q[index];
            let b = q[(index + 1) % 4];
            Component::Edge([a.min(b), a.max(b)])
        })
        .collect();
    app.ui.modeling.new_group = true;
    let open = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::ModelPreviewBoundary, &ctx);
    let preview = app.viewport.modeling.preview().unwrap().clone();
    navigation_frame(&mut app, &ctx, vec![]);
    assert_eq!(app.viewport.modeling.preview(), Some(&preview));
    assert_eq!(preview.quads.len(), open.mesh.quads.len() + 1);
    assert_eq!(app.document.geometry_snapshot(), open);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(Command::ModelCancelBoundary, &ctx);
    assert!(app.viewport.modeling.preview().is_none());
    assert_eq!(app.document.history_counts(), history);

    app.dispatch(Command::ModelPreviewBoundary, &ctx);
    app.ui.modeling.protect_mask = !app.ui.modeling.protect_mask;
    app.dispatch(Command::ModelApplyBoundary, &ctx);
    assert!(app.viewport.modeling.preview().is_none());
    assert_eq!(app.document.geometry_snapshot(), open);
    assert_eq!(app.document.history_counts(), history);

    app.dispatch(Command::ModelPreviewBoundary, &ctx);
    app.dispatch(Command::ModelApplyBoundary, &ctx);
    assert_eq!(app.document.mesh(), &preview);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), open);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.mesh(), &preview);
}

#[test]
fn modeling_manual_topology_failed_connect_preserves_geometry_history_and_redo() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::ModelingComponent(ComponentMode::Vertex), &ctx);
    let q = app.document.mesh().quads[0];
    app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
    let before = app.document.geometry_snapshot();
    app.dispatch(Command::ModelTopology(TopologyEdit::Connect), &ctx);
    let connected = app.document.geometry_snapshot();
    app.dispatch(Command::Undo, &ctx);
    let history = app.document.history_counts();
    app.viewport.modeling.sync(&app.document);
    app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[1])].into();
    app.dispatch(Command::ModelTopology(TopologyEdit::Connect), &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    assert!(app.ui.status.contains("opposite"), "{}", app.ui.status);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), connected);
    let mut protected = before;
    protected.mesh.mask[q[0]] = 1.;
    app.document.replace_geometry(protected.clone()).unwrap();
    app.viewport.modeling.sync(&app.document);
    app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
    let history = app.document.history_counts();
    app.dispatch(Command::ModelTopology(TopologyEdit::Connect), &ctx);
    assert!(app.ui.status.contains("masked"), "{}", app.ui.status);
    assert_eq!(app.document.geometry_snapshot(), protected);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn modeling_manual_topology_caps_protect_masked_hidden_and_incomplete_boundaries() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    for edit in [TopologyEdit::CreateFace, TopologyEdit::Fill] {
        let (mut app, ctx, _) = setup();
        let q = app.document.mesh().quads[0];
        app.viewport.modeling.selected = [Component::Face(0)].into();
        app.dispatch(Command::ModelTopology(TopologyEdit::DeleteFaces), &ctx);
        app.dispatch(
            Command::ModelingComponent(if edit == TopologyEdit::Fill {
                ComponentMode::Edge
            } else {
                ComponentMode::Vertex
            }),
            &ctx,
        );
        let open = app.document.geometry_snapshot();
        let select = |app: &mut App| {
            app.viewport.modeling.sync(&app.document);
            app.viewport.modeling.selected = if edit == TopologyEdit::Fill {
                (0..4)
                    .map(|i| {
                        let a = q[i];
                        let b = q[(i + 1) % 4];
                        Component::Edge([a.min(b), a.max(b)])
                    })
                    .collect()
            } else {
                q.map(Component::Vertex).into()
            };
        };
        let mut protected = open.clone();
        protected.mesh.mask[q[0]] = 1.;
        app.document.replace_geometry(protected.clone()).unwrap();
        select(&mut app);
        let history = app.document.history_counts();
        app.dispatch(Command::ModelTopology(edit), &ctx);
        assert!(app.ui.status.contains("masked"), "{}", app.ui.status);
        assert_eq!(app.document.geometry_snapshot(), protected);
        assert_eq!(app.document.history_counts(), history);
        app.ui.modeling.protect_mask = false;
        app.dispatch(Command::ModelTopology(edit), &ctx);
        assert_eq!(
            app.document.mesh().quads.len(),
            open.mesh.quads.len() + 1,
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.mesh().mask[q[0]], 1.);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        let mut hidden = open.clone();
        hidden.mesh.hidden_faces = vec![true; hidden.mesh.triangles.len()];
        app.document.replace_geometry(hidden.clone()).unwrap();
        select(&mut app);
        let history = app.document.history_counts();
        app.dispatch(Command::ModelTopology(edit), &ctx);
        assert!(app.ui.status.contains("hidden"), "{}", app.ui.status);
        assert_eq!(app.document.geometry_snapshot(), hidden);
        assert_eq!(app.document.history_counts(), history);
        app.document.replace_geometry(open.clone()).unwrap();
        select(&mut app);
        app.viewport.modeling.selected.pop_first();
        if edit == TopologyEdit::CreateFace {
            app.viewport.modeling.selected.pop_first();
        }
        let history = app.document.history_counts();
        app.dispatch(Command::ModelTopology(edit), &ctx);
        assert_eq!(app.document.geometry_snapshot(), open);
        assert_eq!(app.document.history_counts(), history);
    }
}

#[test]
fn modeling_manual_topology_actions_reopen_modeling_and_commit_from_other_tools() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::ModelingComponent(ComponentMode::Vertex), &ctx);
    let q = app.document.mesh().quads[0];
    app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
    navigation_frame(&mut app, &ctx, vec![]);
    app.dispatch(Command::ModelingMode(false), &ctx);
    let before = app.document.geometry_snapshot();
    app.dispatch(
        Command::Action(Action::ModelTopology(TopologyEdit::Connect)),
        &ctx,
    );
    assert!(app.ui.modeling.active);
    assert_eq!(app.document.mesh().quads.len(), before.mesh.quads.len() - 1);
    app.dispatch(Command::Undo, &ctx);
    app.viewport.modeling.sync(&app.document);
    app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
    app.execute_action(Action::ModelTool(ModelTool::Move), &ctx);
    app.dispatch(Command::ModelTopology(TopologyEdit::Connect), &ctx);
    assert_eq!(app.ui.modeling.tool, ModelTool::Select);
    assert_eq!(app.document.mesh().quads.len(), before.mesh.quads.len() - 1);
}

#[test]
fn modeling_manual_topology_interacts_with_selection_history_and_snapping() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    let (mut app, ctx, _) = setup();
    app.dispatch(Command::ModelingComponent(ComponentMode::Vertex), &ctx);
    let q = app.document.mesh().quads[0];
    app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::ModelResizeSelection(SelectionResize::Grow), &ctx);
    app.dispatch(
        Command::ModelSelectionHistory(SelectionHistoryStep::Undo),
        &ctx,
    );
    assert_eq!(app.viewport.modeling.selected.len(), 2);
    app.execute_action(Action::ModelTool(ModelTool::Move), &ctx);
    app.dispatch(Command::ModelSnap, &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    assert!(app.viewport.modeling.snap_active(), "{}", app.ui.status);
    app.dispatch(Command::ModelTopology(TopologyEdit::Connect), &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    assert!(!app.viewport.modeling.snap_active());
    assert_eq!(app.document.mesh().quads.len(), before.mesh.quads.len() - 1);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    assert!(
        !app.viewport
            .modeling
            .can_restore_selection(&app.document, SelectionHistoryStep::Undo)
    );
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn precision_selection_controls_history_and_tool_choices() {
    let (mut app, ctx, rect) = setup();
    tap(&mut app, &ctx, rect.center());
    let selected = app.viewport.modeling.selected.clone();
    app.dispatch(Command::Action(Action::ModelTool(ModelTool::Move)), &ctx);
    let options = app.ui.modeling.options();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::Action(Action::ModelGrowSelection), &ctx);
    let grown = app.viewport.modeling.selected.clone();
    assert_eq!(grown.len(), 5, "{}", app.ui.status);
    assert_eq!(app.ui.modeling.options(), options);
    navigation_frame(&mut app, &ctx, vec![]);
    app.dispatch(Command::Action(Action::ModelUndoSelection), &ctx);
    assert_eq!(app.viewport.modeling.selected, selected);
    navigation_frame(&mut app, &ctx, vec![]);
    app.dispatch(Command::Action(Action::ModelRedoSelection), &ctx);
    assert_eq!(app.viewport.modeling.selected, grown);
    app.dispatch(Command::Action(Action::ModelShrinkSelection), &ctx);
    assert_eq!(app.viewport.modeling.selected, selected);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(Command::ClearModelSelection, &ctx);
    assert!(
        !app.viewport
            .modeling
            .can_restore_selection(&app.document, SelectionHistoryStep::Undo)
    );
}

pub(super) fn precision_snap_mesh() -> crate::sculpt::Mesh {
    use crate::sculpt::{Mesh, Vec3};
    Mesh {
        vertices: vec![
            Vec3(-1., -0.4, 0.),
            Vec3(-0.4, -0.4, 0.),
            Vec3(-0.4, 0.4, 0.),
            Vec3(-1., 0.4, 0.),
            Vec3(0.4, -0.4, 0.),
            Vec3(1., -0.4, 0.),
            Vec3(1., 0.4, 0.),
            Vec3(0.4, 0.4, 0.),
        ],
        quads: vec![[0, 1, 2, 3], [4, 5, 6, 7]],
        triangles: vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
        mask: vec![0.; 8],
        ..Default::default()
    }
}
#[test]
fn precision_snap_pointer_preview_navigation_cancel_apply_and_switch() {
    for perspective in [false, true] {
        let (mut app, ctx, _) = setup();
        let mesh = precision_snap_mesh();
        app.document
            .replace_geometry(Geometry::new(mesh.clone()))
            .unwrap();
        app.camera.perspective = perspective;
        let rect = navigation_frame(&mut app, &ctx, vec![]);
        let scale = rect.width().min(rect.height()) * 0.35;
        let point = |x: f32, y: f32| rect.center() + Vec2::new(x, -y) * scale;
        tap(&mut app, &ctx, point(-0.7, 0.));
        assert_eq!(app.ui.modeling.count, 1);
        app.dispatch(Command::Action(Action::ModelTool(ModelTool::Move)), &ctx);
        app.dispatch(Command::Action(Action::ModelSnap), &ctx);
        assert!(app.viewport.modeling.snap_active(), "{}", app.ui.status);
        tap(&mut app, &ctx, point(-0.4, -0.4));
        tap(&mut app, &ctx, point(0.4, -0.4));
        assert!(
            app.viewport.modeling.snap_ready(),
            "{:?} · {}",
            app.viewport.modeling.snap_hint(),
            app.ui.status
        );
        let preview = app.viewport.modeling.preview().unwrap().clone();
        assert!((preview.vertices[1] - mesh.vertices[4]).len() < 1e-5);
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.dispatch(Command::ZoomIn, &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        assert_eq!(app.viewport.modeling.preview(), Some(&preview));
        app.camera.yaw = 0.25;
        navigation_frame(&mut app, &ctx, vec![]);
        assert_eq!(app.viewport.modeling.preview(), Some(&preview));
        app.dispatch(Command::Action(Action::NextBrush), &ctx);
        assert!(app.ui.tool_change.is_some());
        navigation_frame(&mut app, &ctx, vec![]);
        assert!(app.viewport.modeling.snap_ready());
        app.resolve_tool_change(crate::app::tool_change::Decision::KeepEditing, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::ModelSnapCancel, &ctx);
        assert!(!app.viewport.modeling.snap_active());
        assert_eq!(app.document.history_counts(), history);
        app.camera.yaw = 0.;
        app.camera.zoom = 1.;
        navigation_frame(&mut app, &ctx, vec![]);
        app.dispatch(Command::ModelSnap, &ctx);
        tap(&mut app, &ctx, point(-0.4, -0.4));
        tap(&mut app, &ctx, point(0.4, -0.4));
        app.dispatch(Command::ModelSnapApply, &ctx);
        assert_eq!(app.document.mesh(), &preview);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.mesh(), &preview);
        let encoded = serde_json::to_string(&app.document.project()).unwrap();
        let restored: crate::sculpt::Project = serde_json::from_str(&encoded).unwrap();
        assert_eq!(restored.mesh, preview);
    }
}

#[test]
fn modeling_delete_loop_gap_symmetry_undo_redo_and_failed_action_history() {
    use crate::sculpt::TopologyEdit;
    for mirror in [false, true] {
        let (mut app, ctx, rect) = selection_grid();
        app.dispatch(
            Command::SetSymmetry(crate::sculpt::Symmetry {
                enabled: mirror,
                ..Default::default()
            }),
            &ctx,
        );
        app.execute_action(Action::ModelEdges, &ctx);
        app.execute_action(Action::ModelSelectLoops, &ctx);
        let scale = rect.width().min(rect.height()) * 0.35;
        tap(&mut app, &ctx, rect.center() + Vec2::new(scale * 0.2, 0.));
        let edges = app.viewport.selected_edges(&app.document).to_vec();
        assert_eq!(edges.len(), if mirror { 10 } else { 5 });
        let entries = app.ui.viewport_menu_entries(
            crate::ui::context_menu::ViewportMenuContext::Modeling,
            &app.document,
        );
        for action in [
            Action::ModelDissolveLoops,
            Action::ModelTopology(TopologyEdit::DeleteLoop),
        ] {
            assert!(entries.iter().any(|e| e.action == action && e.enabled));
        }
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.execute_action(Action::ModelTopology(TopologyEdit::DeleteLoop), &ctx);
        let after = app.document.geometry_snapshot();
        assert_eq!(
            after.mesh.quads.len(),
            if mirror { 10 } else { 15 },
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        assert_eq!(app.document.undo_label(), Some("Delete loop (leave gap)"));
        assert!(app.viewport.modeling.selected.is_empty());
        assert!(app.viewport.modeling.preview().is_none());
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), after);
        app.document.project().validate().unwrap();
        app.dispatch(Command::Undo, &ctx);
        navigation_frame(&mut app, &ctx, vec![]);
        app.viewport.modeling.selected = [crate::viewport::Component::Edge(edges[0])].into();
        navigation_frame(&mut app, &ctx, vec![]);
        let history = app.document.history_counts();
        let selection = app.viewport.modeling.selected.clone();
        app.execute_action(Action::ModelTopology(TopologyEdit::DeleteLoop), &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        assert_eq!(app.viewport.modeling.selected, selection);
        assert!(app.ui.status.contains("complete"), "{}", app.ui.status);
    }
}

#[test]
fn modeling_delete_loop_options_preserve_masked_geometry() {
    use crate::sculpt::TopologyEdit;
    for action in [
        Action::ModelDissolveLoops,
        Action::ModelTopology(TopologyEdit::DeleteLoop),
    ] {
        let (mut app, ctx, _) = selection_grid();
        app.execute_action(Action::ModelEdges, &ctx);
        let mut geometry = app.document.geometry_snapshot();
        let edges: Vec<_> = geometry
            .mesh
            .polygon_edges()
            .into_iter()
            .filter(|e| {
                e.iter()
                    .all(|&v| (geometry.mesh.vertices[v].0 - 0.2).abs() < 1e-5)
            })
            .collect();
        geometry.mesh.mask[edges[0][0]] = 1.;
        app.document.replace_geometry(geometry.clone()).unwrap();
        navigation_frame(&mut app, &ctx, vec![]);
        app.viewport.modeling.selected = edges
            .into_iter()
            .map(crate::viewport::Component::Edge)
            .collect();
        navigation_frame(&mut app, &ctx, vec![]);
        let history = app.document.history_counts();
        app.execute_action(action, &ctx);
        assert_ne!(
            app.document.geometry_snapshot(),
            geometry,
            "{}",
            app.ui.status
        );
        geometry
            .mesh
            .check_model_protection(app.document.mesh(), true)
            .unwrap();
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), geometry);
    }
}

#[test]
fn modeling_delete_vertices_pointer_selection_symmetry_and_undo_redo() {
    use crate::sculpt::TopologyEdit;
    for mirror in [false, true] {
        let (mut app, ctx, rect) = selection_grid();
        app.dispatch(
            Command::SetSymmetry(crate::sculpt::Symmetry {
                enabled: mirror,
                ..Default::default()
            }),
            &ctx,
        );
        app.execute_action(Action::ModelVertices, &ctx);
        let scale = rect.width().min(rect.height()) * 0.35;
        tap(
            &mut app,
            &ctx,
            rect.center() + Vec2::new(scale * 0.6, -scale * 0.6),
        );
        assert_eq!(
            app.viewport.modeling.selected.len(),
            if mirror { 2 } else { 1 }
        );
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.execute_action(Action::ModelTopology(TopologyEdit::DeleteVertices), &ctx);
        let after = app.document.geometry_snapshot();
        assert_eq!(
            after.mesh.quads.len(),
            if mirror { 17 } else { 21 },
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        assert_eq!(app.document.undo_label(), Some("Delete vertices"));
        assert!(app.viewport.modeling.selected.is_empty());
        assert!(app.viewport.modeling.preview().is_none());
        crate::sculpt::ModelingSymmetry::new(&after.mesh, app.document.symmetry()).unwrap();
        app.document.project().validate().unwrap();
        app.dispatch(Command::Undo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), before);
        app.dispatch(Command::Redo, &ctx);
        assert_eq!(app.document.geometry_snapshot(), after);
    }
}

#[test]
fn modeling_delete_vertices_protects_attached_masked_faces_and_redo_history() {
    use crate::sculpt::TopologyEdit;
    let (mut app, ctx, _) = selection_grid();
    app.execute_action(Action::ModelVertices, &ctx);
    let mut geometry = app.document.geometry_snapshot();
    let vertex = geometry
        .mesh
        .vertices
        .iter()
        .position(|p| (p.0 - 0.6).abs() < 1e-5 && (p.1 - 0.6).abs() < 1e-5)
        .unwrap();
    let face = geometry
        .mesh
        .quads
        .iter()
        .find(|q| q.contains(&vertex))
        .unwrap();
    let neighbor = *face.iter().find(|&&v| v != vertex).unwrap();
    geometry.mesh.mask[neighbor] = 1.;
    app.document.replace_geometry(geometry.clone()).unwrap();
    navigation_frame(&mut app, &ctx, vec![]);
    app.viewport.modeling.selected = [crate::viewport::Component::Vertex(vertex)].into();
    navigation_frame(&mut app, &ctx, vec![]);
    app.ui.modeling.protect_mask = false;
    app.execute_action(Action::ModelTopology(TopologyEdit::DeleteVertices), &ctx);
    assert_eq!(app.document.mesh().quads.len(), 21, "{}", app.ui.status);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), geometry);
    navigation_frame(&mut app, &ctx, vec![]);
    app.viewport.modeling.selected = [crate::viewport::Component::Vertex(vertex)].into();
    app.ui.modeling.protect_mask = true;
    navigation_frame(&mut app, &ctx, vec![]);
    let selection = app.viewport.modeling.selected.clone();
    let history = app.document.history_counts();
    app.execute_action(Action::ModelTopology(TopologyEdit::DeleteVertices), &ctx);
    assert_eq!(app.document.geometry_snapshot(), geometry);
    assert_eq!(app.document.history_counts(), history);
    assert_eq!(app.viewport.modeling.selected, selection);
    assert!(app.ui.status.contains("masked"), "{}", app.ui.status);
}

#[test]
fn point_extrude_keeps_tip_selected_moves_deletes_and_round_trips_with_undo() {
    let (mut app, ctx, rect) = setup();
    app.execute_action(Action::ModelVertices, &ctx);
    let scale = rect.width().min(rect.height()) * 0.35;
    tap(
        &mut app,
        &ctx,
        rect.center() + Vec2::new(scale / 3., scale / 3.),
    );
    app.execute_action(Action::ModelTool(ModelTool::PointExtrude), &ctx);
    app.ui.modeling.transform_direction = Vec3(1., 0., 0.);
    app.ui.modeling.amount = 0.4;
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    app.dispatch(Command::ModelApply, &ctx);
    let after = app.document.geometry_snapshot();
    assert_eq!(
        after.mesh.vertices.len(),
        before.mesh.vertices.len() + 1,
        "{}",
        app.ui.status
    );
    assert_eq!(after.mesh.triangles, before.mesh.triangles);
    assert_eq!(after.mesh.loose_edges.len(), 1);
    let tip = before.mesh.vertices.len();
    assert_eq!(
        app.viewport.modeling.selected,
        [crate::viewport::Component::Vertex(tip)].into()
    );
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.dispatch(Command::ModelApply, &ctx);
    assert_eq!(
        app.document.mesh().loose_edges.len(),
        2,
        "{}",
        app.ui.status
    );
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), after);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), after);
    let json = crate::persistence::json_bytes(&app.document.project()).unwrap();
    let restored: crate::sculpt::Project = serde_json::from_slice(&json).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored.mesh, after.mesh);
    navigation_frame(&mut app, &ctx, vec![]);
    app.viewport.modeling.selected = [crate::viewport::Component::Vertex(tip)].into();
    navigation_frame(&mut app, &ctx, vec![]);
    app.execute_action(Action::ModelTool(ModelTool::Move), &ctx);
    app.ui.modeling.axis = crate::viewport::ModelAxis::X;
    app.ui.modeling.interaction = crate::viewport::ModelInteraction::Axis;
    app.ui.modeling.amount = 0.2;
    app.dispatch(Command::ModelApply, &ctx);
    assert_eq!(app.document.mesh().loose_edges, after.mesh.loose_edges);
    assert!(
        (app.document.mesh().vertices[tip] - after.mesh.vertices[tip] - Vec3(0.2, 0., 0.)).len()
            < 1e-6,
        "{}",
        app.ui.status
    );
    app.execute_action(
        Action::ModelTopology(crate::sculpt::TopologyEdit::DeleteVertices),
        &ctx,
    );
    assert_eq!(app.document.mesh(), &before.mesh, "{}", app.ui.status);
}

#[test]
fn point_extrude_protects_masked_roots_and_loose_tips() {
    let (mut app, ctx, _) = setup();
    let mut geometry = app.document.geometry_snapshot();
    geometry.mesh.mask[0] = 1.;
    app.document.replace_geometry(geometry.clone()).unwrap();
    app.execute_action(Action::ModelTool(ModelTool::PointExtrude), &ctx);
    app.ui.modeling.transform_direction = Vec3(1., 0., 0.);
    navigation_frame(&mut app, &ctx, vec![]);
    app.viewport.modeling.selected = [crate::viewport::Component::Vertex(0)].into();
    let history = app.document.history_counts();
    app.dispatch(Command::ModelApply, &ctx);
    assert_eq!(app.document.geometry_snapshot(), geometry);
    assert_eq!(app.document.history_counts(), history);
    assert!(app.ui.status.contains("masked"), "{}", app.ui.status);
    app.ui.modeling.protect_mask = false;
    app.ui.modeling.amount = 0.4;
    app.dispatch(Command::ModelApply, &ctx);
    let after = app.document.geometry_snapshot();
    assert_eq!(after.mesh.loose_edges.len(), 1, "{}", app.ui.status);
    app.ui.modeling.protect_mask = true;
    navigation_frame(&mut app, &ctx, vec![]);
    let history = app.document.history_counts();
    app.execute_action(
        Action::ModelTopology(crate::sculpt::TopologyEdit::DeleteVertices),
        &ctx,
    );
    assert_eq!(app.document.geometry_snapshot(), after);
    assert_eq!(app.document.history_counts(), history);
    assert!(app.ui.status.contains("masked"), "{}", app.ui.status);
}

#[test]
fn modeling_auto_groups_commit_with_geometry_and_undo_redo() {
    use crate::{sculpt::TopologyEdit, viewport::Component};
    let (mut app, ctx, _) = setup();
    app.ui.modeling.new_group = true;
    app.viewport.modeling.selected = [Component::Face(0)].into();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts().0;
    app.dispatch(Command::ModelTopology(TopologyEdit::DeleteFaces), &ctx);
    let after = app.document.geometry_snapshot();
    assert_eq!(
        after.mesh.vertex_groups.len(),
        before.mesh.vertex_groups.len() + 1,
        "{}",
        app.ui.status
    );
    assert_eq!(
        after.mesh.vertex_groups.last().unwrap().name,
        "Delete faces"
    );
    assert!(
        after
            .mesh
            .vertex_groups
            .last()
            .unwrap()
            .weights
            .iter()
            .any(|w| *w > 0.)
    );
    assert_eq!(app.document.history_counts().0, history + 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), after);
    app.viewport.modeling.sync(&app.document);
    app.viewport.modeling.selected.clear();
    app.dispatch(Command::ModelTopology(TopologyEdit::CreateFace), &ctx);
    assert_eq!(app.document.geometry_snapshot(), after);
}

#[test]
fn manual_projection_builds_shared_cells_and_preserves_reference_on_undo() {
    use crate::sculpt::{
        manual::Layout,
        paths::{PathMode, PathPoint},
    };
    let (mut app, ctx, _) = setup();
    let data = app.document.mesh().clone();
    let [a, b, c] = data.triangles[0].map(|i| data.vertices[i]);
    let normal = (b - a).cross(c - a).norm();
    let point = |x: f32, y: f32| PathPoint {
        position: a + (b - a) * x + (c - a) * y,
        normal,
    };
    for line in [
        [point(0.1, 0.05), point(0.1, 0.45)],
        [point(0.2, 0.05), point(0.2, 0.45)],
        [point(0.3, 0.05), point(0.3, 0.45)],
        [point(0.05, 0.1), point(0.4, 0.1)],
        [point(0.05, 0.3), point(0.4, 0.3)],
    ] {
        app.document
            .create_path("Grid".into(), PathMode::Surface, line.to_vec(), false, 0.)
            .unwrap();
    }
    let before = app.document.geometry_snapshot();
    app.ui.modeling.layout = Layout::Network;
    app.ui.modeling.width = 0.0001;
    app.dispatch(Command::ModelBuildPaths, &ctx);
    assert!(app.viewport.modeling.path_preview.is_some());
    navigation_frame(&mut app, &ctx, vec![]);
    assert_eq!(before, app.document.geometry_snapshot());
    app.dispatch(Command::ModelAcceptPaths, &ctx);
    assert_eq!(app.document.mesh().quads.len(), 2);
    assert_eq!(app.document.mesh().vertices.len(), 6);
    assert_eq!(app.document.model(1).unwrap().mesh, &data);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn edge_loop_corner_limit_stops_at_rectangle_and_preserves_selection_history() {
    use crate::viewport::SelectionSpan;
    let (mut app, ctx, _) = setup();
    let mut grid = Primitive::for_kind(PrimitiveKind::Grid);
    grid.divisions = [5, 3, 1];
    grid.size.1 = 1.;
    let mesh = grid.mesh().unwrap();
    let side: Vec<_> = (0..5).map(|i| [i, i + 1]).collect();
    for limit in [1., 45., 90.] {
        assert_eq!(
            mesh.expand_edge_loop_until(&[[2, 3]], Some(limit)).unwrap(),
            side
        );
    }
    for limit in [None, Some(91.)] {
        assert_eq!(
            mesh.expand_edge_loop_until(&[[2, 3]], limit).unwrap().len(),
            16
        );
    }
    // Fold the two right columns out of the screen. Each edge still looks
    // straight from the front, but the third joint now turns by 45 degrees.
    let mut folded = mesh.clone();
    let hinge = mesh.vertices[3].0;
    for v in &mut folded.vertices {
        v.2 = (v.0 - hinge).max(0.);
    }
    assert_eq!(
        folded.expand_edge_loop_until(&[[1, 2]], Some(40.)).unwrap(),
        side[..3]
    );
    assert_eq!(
        folded.expand_edge_loop_until(&[[1, 2]], Some(50.)).unwrap(),
        side
    );
    app.document.replace_geometry(Geometry::new(mesh)).unwrap();
    app.dispatch(Command::ModelingComponent(ComponentMode::Edge), &ctx);
    app.ui.modeling.span = SelectionSpan::Loop;
    app.ui.modeling.loop_stop_angle = Some(90.);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let history = app.document.history_counts();
    let before = app.document.geometry_snapshot();
    let scale = rect.width().min(rect.height()) * 0.35;
    let seed = rect.center() + Vec2::new(0., scale * 0.5 - 1.);
    tap(&mut app, &ctx, seed);
    assert_eq!(app.viewport.selected_edges(&app.document), side);
    app.dispatch(Command::ModelSelectLoop, &ctx);
    assert_eq!(app.viewport.selected_edges(&app.document), side);
    // Selection history covers growth and region edits. Ordinary taps replace it.
    let limited = app.viewport.modeling.selected.clone();
    navigation_frame(&mut app, &ctx, vec![]);
    app.dispatch(Command::Action(Action::ModelGrowSelection), &ctx);
    let grown = app.viewport.modeling.selected.clone();
    assert_eq!(grown.len(), 11); // five border edges plus six incident edges
    navigation_frame(&mut app, &ctx, vec![]);
    app.dispatch(Command::Action(Action::ModelUndoSelection), &ctx);
    assert_eq!(app.viewport.modeling.selected, limited);
    navigation_frame(&mut app, &ctx, vec![]);
    app.dispatch(Command::Action(Action::ModelRedoSelection), &ctx);
    assert_eq!(app.viewport.modeling.selected, grown);
    app.ui.modeling.loop_stop_angle = None;
    tap(&mut app, &ctx, seed);
    assert_eq!(app.viewport.selected_edges(&app.document).len(), 16);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
}
