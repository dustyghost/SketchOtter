//! End-to-end input checks for the complete working interface.
use super::*;
use crate::preferences::{
    ViewportControl, ViewportControlIcon, ViewportControlKind, ViewportControlStyle,
};

fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(1440., 1000.),
            )),
            events,
            ..Default::default()
        },
        |ctx| app.workspace_ui(ctx),
    )
}

fn settle(app: &mut App, ctx: &egui::Context) -> egui::FullOutput {
    for _ in 0..3 {
        frame(app, ctx, vec![]);
    }
    frame(app, ctx, vec![])
}

fn key(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    }
}

fn press(app: &mut App, ctx: &egui::Context, key_code: egui::Key, modifiers: egui::Modifiers) {
    frame(app, ctx, vec![key(key_code, true, modifiers)]);
    frame(app, ctx, vec![key(key_code, false, modifiers)]);
}

fn text_center(output: &egui::FullOutput, label: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing interface text: {label}"))
}

fn click(app: &mut App, ctx: &egui::Context, position: Pos2) {
    frame(
        app,
        ctx,
        vec![
            egui::Event::PointerMoved(position),
            primary_event(position, true),
        ],
    );
    frame(app, ctx, vec![primary_event(position, false)]);
}

#[test]
fn guided_retopology_defaults_to_integer_grid_and_retires_old_controls() {
    use crate::sculpt::{
        Axis, Symmetry,
        retopology::{Method, Options},
    };
    assert_eq!(Options::default().method, Method::IntegerGrid);
    assert!(Options::default().preserve_sharp);
    let mut app = App::default();
    app.document
        .set_symmetry(Symmetry {
            enabled: true,
            mirror: [true, false, false],
            ..Default::default()
        })
        .unwrap();
    // An old in-memory choice must not reopen the retired product path.
    app.ui.projection.layout.method = Method::SurfaceField;
    app.ui.projection.layout.symmetry_axis = Some(Axis::Y);
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    app.dispatch(Command::OpenRetopology, &ctx);
    let before = app.document.project();
    let history = app.document.history_counts();
    let output = settle(&mut app, &ctx);
    for label in [
        "Surface field",
        "Layout method",
        "Layout symmetry (experimental)",
    ] {
        assert!(
            !output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text()==label)),
            "retired control {label}"
        );
    }
    assert_eq!(app.ui.projection.layout.method, Method::IntegerGrid);
    assert!(app.ui.projection.layout.preserve_sharp);
    assert_eq!(app.ui.projection.layout.symmetry_axis, None);
    for expected in [false, true] {
        let output = settle(&mut app, &ctx);
        click(&mut app, &ctx, text_center(&output, "Protect sharp bends"));
        settle(&mut app, &ctx);
        assert_eq!(app.ui.projection.layout.preserve_sharp, expected);
        app.dispatch(Command::CancelProjection, &ctx);
        app.dispatch(Command::OpenRetopology, &ctx);
        assert_eq!(app.ui.projection.layout.method, Method::IntegerGrid);
        assert_eq!(app.ui.projection.layout.preserve_sharp, expected);
        assert_eq!(app.ui.projection.layout.symmetry_axis, None);
        app.ui.projection.layout.require_method_settings().unwrap();
    }
    assert!(app.document.project() == before);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn guided_retopology_selection_draws_paths_before_preview_and_can_hide_them() {
    use crate::sculpt::{Geometry, paths::PathMode, retopology::tests::fixture};
    let (mesh, path) = fixture(true);
    let mut app = App::default();
    app.document.replace_geometry(Geometry::new(mesh)).unwrap();
    for name in ["Guide A", "Guide B"] {
        app.document
            .create_path(
                name.into(),
                PathMode::Surface,
                path.points.clone(),
                false,
                0.,
            )
            .unwrap();
    }
    app.camera.yaw = 0.;
    app.camera.pitch = 0.;
    app.ui.guide_paths = false;
    let before = app.document.project();
    let history = app.document.history_counts();
    let ctx = egui::Context::default();
    ctx.style_mut(|s| s.animation_time = 0.);
    app.dispatch(Command::OpenRetopology, &ctx);
    // Selecting paths is useful even when their solver strength is zero.
    app.ui.projection.layout.flow = 0.;
    let lines = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .filter(|s| {
                matches!(&s.shape, egui::Shape::LineSegment { stroke, .. }
            if stroke.width == 2. && stroke.color == egui::Color32::from_rgb(255, 187, 80))
            })
            .count()
    };
    assert_eq!(lines(&settle(&mut app, &ctx)), 0);
    let mut count = 0;
    for name in ["Guide A", "Guide B"] {
        let output = settle(&mut app, &ctx);
        click(&mut app, &ctx, text_center(&output, name));
        let next = lines(&settle(&mut app, &ctx));
        assert!(next > count + 100, "selected guide appears before solving");
        count = next;
    }
    let output = settle(&mut app, &ctx);
    click(
        &mut app,
        &ctx,
        text_center(&output, "Mirror paths across X = 0"),
    );
    assert_eq!(lines(&settle(&mut app, &ctx)), count * 2);
    let output = settle(&mut app, &ctx);
    click(
        &mut app,
        &ctx,
        text_center(&output, "Mirror paths across X = 0"),
    );
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Hide path overlay"));
    assert_eq!(lines(&settle(&mut app, &ctx)), 0);
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Hide path overlay"));
    assert_eq!(lines(&settle(&mut app, &ctx)), count);
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Guide B"));
    assert!(lines(&settle(&mut app, &ctx)) < count);
    assert!(app.projection.draft.is_none() && !app.ui.projection.busy);
    assert!(app.document.project() == before);
    assert_eq!(app.document.history_counts(), history);
    app.dispatch(Command::CancelProjection, &ctx);
    assert_eq!(lines(&settle(&mut app, &ctx)), 0);
}

#[test]
fn editable_paths_ring_controls_create_reorient_and_preserve_drafts() {
    use crate::{
        command::PathCommand,
        sculpt::{Geometry, Primitive, PrimitiveKind, paths::PathMode},
        viewport::paths::{PathTool, RingAxis},
    };
    let mut app = App::default();
    let mut cylinder = Primitive::for_kind(PrimitiveKind::Cylinder);
    cylinder.segments = 24;
    app.document
        .replace_geometry(Geometry::new(cylinder.mesh().unwrap()))
        .unwrap();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let button = |app: &mut App, label: &str| {
        let output = settle(app, &ctx);
        click(app, &ctx, text_center(&output, label));
        settle(app, &ctx);
    };
    let axis = |app: &mut App, label: &str| {
        let output = settle(app, &ctx);
        let anchor = text_center(&output, "Ring axis");
        let position = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    let center = text.pos + text.galley.size() * 0.5;
                    (center.x > anchor.x && (center.y - anchor.y).abs() < 5.).then_some(center)
                }
                _ => None,
            })
            .expect("ring-axis control must be visible beside its label");
        click(app, &ctx, position);
        settle(app, &ctx);
    };
    button(&mut app, "New free path");
    assert_eq!(
        app.viewport.paths.draft.as_ref().unwrap().mode,
        PathMode::Free
    );
    button(&mut app, "New surface path");
    assert_eq!(
        app.viewport.paths.draft.as_ref().unwrap().mode,
        PathMode::Surface
    );
    button(&mut app, "New ring");
    assert!(app.viewport.paths.tool == PathTool::Ring);
    assert!(app.viewport.paths.brush.is_none());
    for (label, expected) in [
        ("X", RingAxis::X),
        ("Z", RingAxis::Z),
        ("Auto", RingAxis::Auto),
        ("Y", RingAxis::Y),
    ] {
        axis(&mut app, label);
        assert_eq!(app.viewport.paths.ring_orientation(), expected);
    }
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);

    let hit = app.ui.viewport_menu.viewport_rect.unwrap().center() + Vec2::new(45., 30.);
    click(&mut app, &ctx, hit);
    settle(&mut app, &ctx);
    let draft = app.viewport.paths.draft.clone().unwrap();
    assert!(
        draft.closed && draft.points.len() >= 12,
        "{}",
        app.ui.status
    );
    assert_eq!(draft.ring_orientation, Some(RingAxis::Y));
    assert!(
        draft
            .points
            .iter()
            .all(|p| (p.position.1 - draft.points[0].position.1).abs() < 1e-4)
    );
    assert_eq!(app.document.geometry_snapshot(), before);
    button(&mut app, "New ring");
    assert_eq!(
        app.viewport.paths.draft.as_ref(),
        Some(&draft),
        "an unfinished ring must not be discarded"
    );
    button(&mut app, "Save path");
    assert_eq!(app.document.paths().len(), 1);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    let saved = app.document.paths()[0].clone();

    axis(&mut app, "X");
    let turned = app.viewport.paths.draft.as_ref().unwrap();
    assert_eq!(
        turned.ring_orientation,
        Some(RingAxis::X),
        "{}",
        app.ui.status
    );
    assert!(
        turned
            .points
            .iter()
            .all(|p| (p.position.0 - turned.points[0].position.0).abs() < 1e-4)
    );
    assert_ne!(turned.points, saved.points);
    assert_eq!(
        app.document.path(saved.id),
        Some(&saved),
        "axis edits remain private until Save"
    );
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    button(&mut app, "Save path");
    assert_eq!(app.document.history_counts().0, history.0 + 2);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.path(saved.id), Some(&saved));
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(
        app.document.path(saved.id).unwrap().ring_orientation,
        Some(RingAxis::X)
    );
}

fn search(app: &mut App, ctx: &egui::Context, query: &str) -> egui::FullOutput {
    app.execute_action(Action::Search, ctx);
    settle(app, ctx);
    frame(app, ctx, vec![egui::Event::Text(query.into())]);
    settle(app, ctx)
}

#[test]
fn search_runs_a_command_and_undoes_it_through_the_normal_dispatcher() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    settle(&mut app, &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    search(&mut app, &ctx, "invert mask");
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!app.ui.search_open());
    assert!(app.document.mesh().mask.iter().all(|weight| *weight == 1.));
    assert_eq!(app.document.history_counts().0, history.0 + 1);

    search(&mut app, &ctx, "undo");
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!app.ui.search_open());
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts().0, history.0);
}

#[test]
fn search_uses_the_current_configured_shortcut() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    settle(&mut app, &ctx);
    press(&mut app, &ctx, egui::Key::K, egui::Modifiers::CTRL);
    assert!(!app.ui.search_open());
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::CTRL);
    assert!(app.ui.search_open());
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!app.ui.search_open());
    app.ui
        .preferences
        .bind(
            Action::Search,
            Shortcut::new(egui::Key::J, egui::Modifiers::CTRL),
        )
        .unwrap();
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::CTRL);
    assert!(!app.ui.search_open());
    press(&mut app, &ctx, egui::Key::J, egui::Modifiers::CTRL);
    assert!(app.ui.search_open());
}

#[test]
fn plain_search_shortcuts_leave_text_input_intact_but_ctrl_f_stays_global() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    app.ui
        .preferences
        .bind(
            Action::Search,
            Shortcut::new(egui::Key::K, egui::Modifiers::NONE),
        )
        .unwrap();
    search(&mut app, &ctx, "mas");
    assert!(ctx.wants_keyboard_input());
    let output = frame(
        &mut app,
        &ctx,
        vec![
            key(egui::Key::K, true, egui::Modifiers::NONE),
            egui::Event::Text("k".into()),
        ],
    );
    assert!(
        output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.text() == "mask")),
        "a plain Search binding must not reopen the modal and clear its query"
    );
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::K, false, egui::Modifiers::NONE)],
    );
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    app.ui
        .preferences
        .bind(
            Action::Search,
            Shortcut::new(egui::Key::F, egui::Modifiers::CTRL),
        )
        .unwrap();
    app.ui.layout_open = true;
    let output = settle(&mut app, &ctx);
    let field = text_center(&output, "New workspace name");
    click(&mut app, &ctx, field);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Detail desk".into())],
    );
    assert!(ctx.wants_keyboard_input());
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::CTRL);
    assert!(
        app.ui.search_open(),
        "Ctrl+F should work from an existing text field"
    );
}

#[test]
fn running_zen_from_search_closes_quick_menus_and_leaves_the_canvas_usable() {
    for custom_menu in [false, true] {
        let mut app = App::default();
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        settle(&mut app, &ctx);
        if custom_menu {
            app.ui.customization.popup_menu = Some(app.ui.preferences.menus[0].id);
            app.ui.customization.popup_blocks_viewport = true;
        } else {
            app.open_viewport_menu(&ctx);
            assert!(app.ui.viewport_menu.context.is_some());
        }
        search(&mut app, &ctx, "zen mode");
        press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&mut app, &ctx);
        assert!(app.ui.zen_mode);
        assert!(!app.ui.search_open());
        assert!(app.ui.customization.popup_menu.is_none());
        assert!(!app.ui.customization.popup_blocks_viewport);
        assert!(app.ui.viewport_menu.context.is_none());
        assert!(!egui::Popup::is_any_open(&ctx));
        let start = app.ui.viewport_menu.viewport_rect.unwrap().center();
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start + Vec2::new(30., 0.))],
        );
        frame(&mut app, &ctx, vec![primary_event(start, false)]);
        assert!(
            app.document.can_undo(),
            "old popup state must not block the canvas"
        );
    }
}

#[test]
fn switching_workspaces_after_a_search_reveal_keeps_the_saved_hidden_panel() {
    use crate::preferences::{Dock, Tool};
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    app.ui
        .preferences
        .panels
        .iter_mut()
        .find(|p| p.tool == Tool::Tablet)
        .unwrap()
        .dock = Dock::Hidden;
    // Let the sidebar settle its measured minimum width before saving a layout.
    settle(&mut app, &ctx);
    app.ui.preferences.save_workspace_as("Sculpt A").unwrap();
    app.ui.preferences.save_workspace_as("Sculpt B").unwrap();
    app.ui
        .preferences
        .panels
        .iter_mut()
        .find(|p| p.tool == Tool::Tablet)
        .unwrap()
        .dock = Dock::Right;
    app.ui.preferences.switch_workspace(0);
    settle(&mut app, &ctx);
    // App::update normally syncs the active layout after workspace_ui returns.
    app.ui.preferences.sync_active_workspace();
    let saved_a = app.ui.preferences.workspaces[0].clone();
    let output = search(&mut app, &ctx, "tablet pressure");
    let show = text_center(&output, "Show in UI");
    click(&mut app, &ctx, show);
    assert!(!app.ui.search_open());
    assert_ne!(
        app.ui
            .preferences
            .panels
            .iter()
            .find(|p| p.tool == Tool::Tablet)
            .unwrap()
            .dock,
        Dock::Hidden
    );
    let output = settle(&mut app, &ctx);
    let selector = text_center(&output, "Workspace: Sculpt A");
    click(&mut app, &ctx, selector);
    let output = settle(&mut app, &ctx);
    let next = text_center(&output, "Sculpt B");
    click(&mut app, &ctx, next);
    settle(&mut app, &ctx);
    assert_eq!(app.ui.preferences.active_workspace, Some(1));
    assert_eq!(app.ui.preferences.workspaces[0], saved_a);
    assert!(!app.ui.search_has_reveal());
}

#[test]
fn search_escape_and_pointer_dismissal_preserve_the_active_slice_tool() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    app.ui.slice_active = true;
    settle(&mut app, &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let selected = app.ui.selected;
    let camera = app.camera;
    search(&mut app, &ctx, "cut");
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!app.ui.search_open());
    assert!(app.ui.slice_active, "search Escape must not cancel Slice");
    assert_eq!(app.ui.selected, selected);

    let output = search(&mut app, &ctx, "roll");
    let close = text_center(&output, "Close");
    click(&mut app, &ctx, close);
    assert!(!app.ui.search_open());
    assert!(app.ui.slice_active);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    assert_eq!(app.camera.basis(), camera.basis());
    assert_eq!(app.camera.pan, camera.pan);
    assert!(app.viewport.session.gesture.is_none());
}

#[test]
fn dismissing_search_does_not_discard_an_existing_surface_preview() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    settle(&mut app, &ctx);
    app.open_projection().unwrap();
    // Supply an already-computed private draft. This exercises dismissal rather
    // than spending time on an unrelated geometry solver.
    let mesh = std::sync::Arc::new(app.document.mesh().clone());
    app.projection.draft = Some(crate::app::projection::ProjectionDraft {
        panels: None,
        display: None,
        mesh: mesh.clone(),
        revision: app.document.display_revision(),
        settings: app.document.capture_edit_settings(),
        retopology_paths: Vec::new(),
    });
    app.viewport.session.projection_preview = Some(mesh.clone());
    settle(&mut app, &ctx);
    search(&mut app, &ctx, "cut");
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.ui.projection.open);
    assert!(std::sync::Arc::ptr_eq(
        &app.projection.draft.as_ref().unwrap().mesh,
        &mesh,
    ));
    assert!(std::sync::Arc::ptr_eq(
        app.viewport.session.projection_preview.as_ref().unwrap(),
        &mesh,
    ));
    assert!(!app.document.can_undo());
}

#[test]
fn search_typing_and_outside_pointer_drag_cannot_sculpt_or_run_shortcuts() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    settle(&mut app, &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let wire = app.ui.wire;
    let model = app.document.active_model_index();
    search(&mut app, &ctx, "wire");
    // W is a viewport command, but it belongs to the search input while open.
    press(&mut app, &ctx, egui::Key::W, egui::Modifiers::NONE);
    assert_eq!(app.ui.wire, wire);
    let start = app.ui.viewport_menu.viewport_rect.unwrap().center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start + Vec2::new(45., 40.))],
    );
    frame(&mut app, &ctx, vec![primary_event(start, false)]);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    assert_eq!(app.document.active_model_index(), model);
    assert!(app.viewport.session.gesture.is_none());
}

fn zen_frame(
    app: &mut App,
    ctx: &egui::Context,
    size: Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| app.workspace_ui(ctx),
    )
}
fn zen_settle(app: &mut App, ctx: &egui::Context, size: Vec2) -> egui::FullOutput {
    for _ in 0..3 {
        zen_frame(app, ctx, size, vec![]);
    }
    zen_frame(app, ctx, size, vec![])
}
fn zen_click(app: &mut App, ctx: &egui::Context, size: Vec2, position: Pos2) {
    zen_frame(
        app,
        ctx,
        size,
        vec![
            egui::Event::PointerMoved(position),
            primary_event(position, true),
        ],
    );
    zen_frame(app, ctx, size, vec![primary_event(position, false)]);
}
#[test]
fn boundary_preview_search_reveals_compact_panel_without_editing_then_caps_selected_rim() {
    use crate::{
        preferences::Dock,
        sculpt::{CapStrategy, Geometry, Mesh, Vec3},
        viewport::{ComponentMode, ModelTool, SelectionSpan},
    };
    let size = Vec2::new(760., 720.);
    let ctx = egui::Context::default();
    ctx.style_mut(|style| {
        style.animation_time = 0.;
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    let mut app = App::default();
    // A square opening in front of a single open shell. The fractionally
    // wider rear rim makes the front rim an actual visible hit target.
    let quads: Vec<_> = (0..4)
        .map(|i| {
            let j = (i + 1) % 4;
            [j, i, i + 4, j + 4]
        })
        .collect();
    let triangles = quads
        .iter()
        .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
        .collect();
    let vertices = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
        .into_iter()
        .map(|[x, y]| Vec3(x * 0.6, y * 0.6, 0.5))
        .chain(
            [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
                .into_iter()
                .map(|[x, y]| Vec3(x * 0.9, y * 0.9, -0.5)),
        )
        .collect();
    app.document
        .replace_geometry(Geometry::new(Mesh {
            vertices,
            quads,
            triangles,
            mask: vec![0.; 8],
            ..Default::default()
        }))
        .unwrap();
    app.camera = Default::default();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();

    app.execute_action(Action::Search, &ctx);
    zen_settle(&mut app, &ctx, size);
    zen_frame(
        &mut app,
        &ctx,
        size,
        vec![egui::Event::Text("preview boundary fill".into())],
    );
    let found = zen_settle(&mut app, &ctx, size);
    assert!(found.shapes.iter().any(|shape| matches!(
        &shape.shape, egui::Shape::Text(text) if text.galley.text() == "Preview boundary fill"
    )));
    assert!(!found.shapes.iter().any(|shape| matches!(
        &shape.shape, egui::Shape::Text(text) if text.galley.text() == "Run"
    )));
    zen_click(&mut app, &ctx, size, text_center(&found, "Show in UI"));

    let shown = zen_settle(&mut app, &ctx, size);
    assert_eq!(app.ui.narrow_panel, Some(Dock::Right));
    assert!(!app.ui.modeling.active);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    let setup = shown
        .shapes
        .iter()
        .find_map(|shape| {
            if let egui::Shape::Text(text) = &shape.shape {
                let centre = text.pos + text.galley.size() * 0.5;
                if text.galley.text() == "Set up rim selection" && shape.clip_rect.contains(centre)
                {
                    return Some(centre);
                }
            }
            None
        })
        .unwrap_or_else(|| {
            let drawn: Vec<_> = shown
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Text(text) = &shape.shape {
                        Some(text.galley.text())
                    } else {
                        None
                    }
                })
                .collect();
            panic!("Search did not reveal a visible rim setup button. Drawn: {drawn:?}");
        });
    zen_click(&mut app, &ctx, size, setup);
    assert!(app.ui.modeling.active);
    assert_eq!(app.ui.modeling.mode, ComponentMode::Edge);
    assert_eq!(app.ui.modeling.tool, ModelTool::Select);
    assert_eq!(app.ui.modeling.span, SelectionSpan::Border);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);

    zen_settle(&mut app, &ctx, size);
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    let rim = Vec3(0., -0.6, 0.5);
    let (right, up, _) = app.camera.basis();
    let px = app.camera.scale_at(viewport.size(), rim);
    let hit = viewport.center() + app.camera.pan + Vec2::new(rim.dot(right), -rim.dot(up)) * px;
    zen_click(&mut app, &ctx, size, hit);
    let picked = zen_settle(&mut app, &ctx, size);
    assert_eq!(app.viewport.modeling.selected.len(), 4, "{}", app.ui.status);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);

    zen_click(&mut app, &ctx, size, text_center(&picked, "Basic"));
    let choices = zen_settle(&mut app, &ctx, size);
    zen_click(&mut app, &ctx, size, text_center(&choices, "Quad-oriented"));
    assert_eq!(app.ui.modeling.cap_options.strategy, CapStrategy::Quads);
    let controls = zen_settle(&mut app, &ctx, size);
    zen_click(
        &mut app,
        &ctx,
        size,
        text_center(&controls, "Preview boundary fill"),
    );
    let preview = app
        .viewport
        .modeling
        .preview()
        .unwrap_or_else(|| panic!("{}", app.ui.status))
        .clone();
    assert_eq!(preview.quads.len(), before.mesh.quads.len() + 1);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);

    let shown = zen_settle(&mut app, &ctx, size);
    zen_click(
        &mut app,
        &ctx,
        size,
        text_center(&shown, "Apply boundary fill"),
    );
    assert_eq!(app.document.mesh(), &preview);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    app.execute_action(Action::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

fn zen_controls(ctx: &egui::Context) -> Vec<egui::Rect> {
    (0..2)
        .map(|index| {
            ctx.data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(("viewport_control_response", index)))
            })
            .unwrap()
        })
        .collect()
}
fn assert_navigation_tracks_viewport(app: &App, ctx: &egui::Context) {
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    assert_eq!(
        app.viewport.navigation_rect,
        Some(viewport),
        "Axis gizmo must use the current viewport edges"
    );
    let bounds = viewport.shrink(24.);
    for (control, saved) in zen_controls(ctx)
        .iter()
        .zip(&app.ui.preferences.viewport_controls)
    {
        let expected = bounds.min
            + (bounds.size() - control.size()).max(Vec2::ZERO)
                * Vec2::new(saved.position[0], saved.position[1])
            + Vec2::new(saved.offset[0], saved.offset[1]);
        assert!(
            (control.min - expected).length() < 1.,
            "Control does not follow its saved relative anchor: {control:?} vs {expected:?}"
        );
    }
    let launcher = ctx
        .data(|data| {
            data.get_temp::<egui::Rect>(egui::Id::new("viewport_controls_launcher_response"))
        })
        .unwrap();
    assert!(
        (launcher.left() - viewport.left() - 24.).abs() < 1.,
        "Editor launcher must follow the expanded viewport's left edge"
    );
}

#[test]
fn zen_navigation_follows_expanded_edges_and_restores_after_reveal_and_exit() {
    for size in [
        Vec2::new(1440., 1000.),
        Vec2::new(800., 720.),
        Vec2::new(640., 480.),
    ] {
        let mut app = App::default();
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        app.ui.preferences.viewport_controls = vec![
            ViewportControl {
                kind: ViewportControlKind::Roll,
                label: "My roll control".into(),
                style: ViewportControlStyle::Text,
                icon: ViewportControlIcon::Auto,
                position: [1., 1.],
                offset: [-7., -11.],
            },
            ViewportControl {
                kind: ViewportControlKind::Pan,
                label: "My pan control".into(),
                style: ViewportControlStyle::Text,
                icon: ViewportControlIcon::Auto,
                position: [0., 0.45],
                offset: [4., -9.],
            },
        ];
        app.ui
            .preferences
            .save_workspace_as("Personal sculpt")
            .unwrap();
        app.camera.yaw = 0.35;
        app.camera.pitch = 0.2;
        app.camera.roll = -0.4;
        app.camera.pan = Vec2::new(20., -10.);
        let camera = app.camera;
        let before = app.document.geometry_snapshot();
        let selected = app.ui.selected;
        zen_settle(&mut app, &ctx, size);
        let preferences = app.ui.preferences.clone();
        let normal = zen_controls(&ctx);
        let normal_viewport = app.ui.viewport_menu.viewport_rect.unwrap();
        assert_navigation_tracks_viewport(&app, &ctx);
        app.execute_action(Action::ToggleZen, &ctx);
        zen_settle(&mut app, &ctx, size);
        assert!(app.ui.zen_mode);
        let zen = zen_controls(&ctx);
        let zen_viewport = app.ui.viewport_menu.viewport_rect.unwrap();
        assert!(zen_viewport.height() > normal_viewport.height());
        assert_navigation_tracks_viewport(&app, &ctx);
        if size.x > 1000. {
            assert!(
                zen[0].right() > normal[0].right() + 100.,
                "Right control should move into the freed sidebar space"
            );
            assert!(
                zen[1].left() < normal[1].left() - 100.,
                "Left control should move into the freed sidebar space"
            );
        }
        assert_eq!(app.camera.basis(), camera.basis());
        assert_eq!(app.camera.pan, camera.pan);
        assert_eq!(app.camera.zoom, camera.zoom);
        assert_eq!(app.ui.preferences, preferences);
        assert_eq!(app.ui.selected, selected);
        assert_eq!(app.document.geometry_snapshot(), before);

        app.execute_action(Action::Search, &ctx);
        zen_settle(&mut app, &ctx, size);
        zen_frame(
            &mut app,
            &ctx,
            size,
            vec![egui::Event::Text("mesh capacity".into())],
        );
        let output = zen_settle(&mut app, &ctx, size);
        zen_click(&mut app, &ctx, size, text_center(&output, "Show in UI"));
        assert!(!app.ui.zen_mode);
        assert!(app.ui.mesh_capacity_open);
        let output = zen_settle(&mut app, &ctx, size);
        zen_click(
            &mut app,
            &ctx,
            size,
            text_center(&output, "Return to workspace"),
        );
        zen_settle(&mut app, &ctx, size);
        assert!(app.ui.zen_mode);
        assert!(!app.ui.mesh_capacity_open);
        assert_navigation_tracks_viewport(&app, &ctx);
        assert_eq!(
            zen_controls(&ctx),
            zen,
            "Return from search must recover expanded Zen anchors"
        );
        app.execute_action(Action::ToggleZen, &ctx);
        zen_settle(&mut app, &ctx, size);
        assert!(!app.ui.zen_mode);
        assert_eq!(zen_controls(&ctx), normal);
        assert_eq!(app.ui.preferences, preferences);
    }
}

#[test]
fn tab_toggles_zen_only_with_viewport_focus() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    settle(&mut app, &ctx);
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(viewport.center())],
    );
    ctx.memory_mut(|memory| {
        if let Some(id) = memory.focused() {
            memory.surrender_focus(id);
        }
    });
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(app.ui.zen_mode);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(!app.ui.zen_mode);

    search(&mut app, &ctx, "mesh capacity");
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(app.ui.search_open());
    assert!(!app.ui.zen_mode, "Tab in a text field must navigate focus");
    assert!(ctx.memory(|memory| memory.focused().is_some()));
}

#[test]
fn brush_switch_dialog_buttons_keep_then_apply_path_edits() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            paths::{PathMode, PathPoint},
        },
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    let id = app
        .document
        .create_path(
            "Original".into(),
            PathMode::Free,
            [Vec3(-0.2, 0., 0.), Vec3(0.2, 0., 0.)]
                .into_iter()
                .map(|position| PathPoint {
                    position,
                    normal: Vec3(0., 0., 1.),
                })
                .collect(),
            false,
            0.,
        )
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    app.viewport.paths.draft.as_mut().unwrap().name = "Keep this edit".into();
    let action = Action::SelectBrush(app.document.brushes()[1].identity());
    app.dispatch(Command::Action(action.clone()), &ctx);
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Keep editing"));
    assert!(app.ui.tool_change.is_none());
    assert!(app.viewport.paths.active);
    assert_eq!(
        app.viewport.paths.draft.as_ref().unwrap().name,
        "Keep this edit"
    );
    assert_eq!(app.document.path(id).unwrap().name, "Original");
    app.dispatch(Command::Action(action), &ctx);
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Apply and switch"));
    assert!(!app.viewport.paths.active);
    assert!(app.ui.tool_change.is_none());
    assert_eq!(app.document.path(id).unwrap().name, "Keep this edit");
    assert_eq!(app.ui.selected, 1);
    assert!(
        app.viewport.session.gesture.is_none(),
        "dialog click must not begin a sculpt stroke"
    );
}

#[test]
fn x_swaps_once_z_opens_chooser_and_text_focus_keeps_both_keys() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    let index = app
        .document
        .brushes()
        .iter()
        .position(|b| b.kind == crate::sculpt::Kind::Paint)
        .unwrap();
    app.ui.select_brush(index, &app.document);
    let mut brush = app.document.brushes()[index].clone();
    brush.material.base_color = [0.1, 0.2, 0.3];
    brush.secondary_colour = [0.8, 0.7, 0.6];
    app.document.update_brush(index, brush.clone()).unwrap();
    settle(&mut app, &ctx);
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::X, true, egui::Modifiers::NONE)],
    );
    assert_eq!(
        app.document.brushes()[index].material.base_color,
        brush.secondary_colour
    );
    let swapped = app.document.brushes()[index].clone();
    let mut repeated = key(egui::Key::X, true, egui::Modifiers::NONE);
    if let egui::Event::Key { repeat, .. } = &mut repeated {
        *repeat = true;
    }
    frame(&mut app, &ctx, vec![repeated]);
    assert!(app.document.brushes()[index] == swapped);
    frame(
        &mut app,
        &ctx,
        vec![key(egui::Key::X, false, egui::Modifiers::NONE)],
    );
    press(&mut app, &ctx, egui::Key::Z, egui::Modifiers::NONE);
    assert!(app.ui.viewport_menu.context.is_some());
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    let mut text = String::new();
    for events in [
        vec![],
        vec![
            key(egui::Key::X, true, egui::Modifiers::NONE),
            key(egui::Key::Z, true, egui::Modifiers::NONE),
            egui::Event::Text("xz".into()),
        ],
    ] {
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.text_edit_singleline(&mut text).request_focus();
                });
                app.shortcuts(ctx);
            },
        );
    }
    assert_eq!(text, "xz");
    assert!(app.ui.viewport_menu.context.is_none());
    assert!(app.document.brushes()[index] == swapped);
}

#[test]
fn history_chords_win_over_shared_selection_menu_and_keep_custom_bindings() {
    for command in [false, true] {
        let mut app = App::default();
        let ctx = egui::Context::default();
        let modifier = if command {
            egui::Modifiers::MAC_CMD
        } else {
            egui::Modifiers::CTRL
        };
        if command {
            app.ui
                .preferences
                .bind(
                    Action::Undo,
                    preferences::Shortcut::new(egui::Key::Z, modifier),
                )
                .unwrap();
            app.ui
                .preferences
                .bind(
                    Action::Redo,
                    preferences::Shortcut::new(egui::Key::Z, modifier | egui::Modifiers::SHIFT),
                )
                .unwrap();
        }
        let before = app.document.geometry_snapshot();
        app.document.invert_mask().unwrap();
        let edited = app.document.geometry_snapshot();
        settle(&mut app, &ctx);
        press(&mut app, &ctx, egui::Key::Z, modifier);
        assert_eq!(app.document.geometry_snapshot(), before);
        press(
            &mut app,
            &ctx,
            egui::Key::Z,
            modifier | egui::Modifiers::SHIFT,
        );
        assert_eq!(app.document.geometry_snapshot(), edited);
        assert!(app.ui.viewport_menu.context.is_none());
    }
}

#[test]
fn tube_undo_shortcut_discards_unsaved_curve_before_document_history() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            instances::Thickness,
            paths::{PathMode, PathPoint},
        },
        viewport::paths::PathEditor,
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    let points: Vec<_> = [Vec3(-0.5, 0., 0.), Vec3(0.5, 0., 0.)]
        .into_iter()
        .map(|position| PathPoint {
            position,
            normal: Vec3(0., 0., 1.),
        })
        .collect();
    let mut tube = PathEditor::new_draft(&app.document, PathMode::Free);
    tube.points = points.clone();
    let (id, _) = app
        .document
        .apply_tube(
            tube,
            0.035,
            Thickness::default(),
            crate::sculpt::instances::tube::Profile::Round,
        )
        .unwrap();
    let saved = app.document.project();
    let count = app.document.history_counts();
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.dispatch(Command::Path(PathCommand::New(PathMode::Free)), &ctx);
    app.viewport.paths.draft.as_mut().unwrap().points = points;
    settle(&mut app, &ctx);
    assert!(app.viewport.paths.panel);
    assert!(app.viewport.paths.dirty(&app.document));
    assert!(app.ui.paths_undo_draft);

    press(&mut app, &ctx, egui::Key::Z, egui::Modifiers::CTRL);
    assert!(app.document.project() == saved, "{}", app.ui.status);
    assert_eq!(app.document.history_counts(), count);
    assert!(!app.viewport.paths.dirty(&app.document));
    assert!(app.viewport.paths.panel);

    press(&mut app, &ctx, egui::Key::Z, egui::Modifiers::CTRL);
    assert!(app.document.paths().is_empty(), "{}", app.ui.status);
    assert!(app.document.instances().sets.is_empty());
    assert!(app.viewport.paths.panel);

    press(
        &mut app,
        &ctx,
        egui::Key::Z,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert!(app.document.path(id).is_some(), "{}", app.ui.status);
    assert!(app.document.project() == saved);
    assert!(app.viewport.paths.panel);
}

#[test]
fn tube_undo_available_without_committed_history_but_generic_draft_is_protected() {
    use crate::{
        command::PathCommand,
        sculpt::{Vec3, paths::PathPoint},
    };
    for is_tube in [true, false] {
        let mut app = App::default();
        let ctx = egui::Context::default();
        app.dispatch(
            Command::Path(if is_tube {
                PathCommand::ActivateTube
            } else {
                PathCommand::Open
            }),
            &ctx,
        );
        let draft = app.viewport.paths.draft.as_mut().unwrap();
        draft.points.push(PathPoint {
            position: Vec3(0., 0., 1.),
            normal: Vec3(0., 0., 1.),
        });
        settle(&mut app, &ctx);
        assert!(!app.document.can_undo());
        press(&mut app, &ctx, egui::Key::Z, egui::Modifiers::CTRL);
        assert_eq!(app.viewport.paths.dirty(&app.document), !is_tube);
        assert_eq!(app.document.history_counts(), (0, 0));
    }
}

#[test]
fn spiral_preview_cancels_then_applies_one_editable_free_path_reused_by_tube() {
    use crate::{command::PathCommand, sculpt::paths::PathMode};
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let start = |app: &mut App| {
        let output = settle(app, &ctx);
        click(app, &ctx, text_center(&output, "New spiral…"));
        assert!(app.viewport.paths.spiral.is_some(), "{}", app.ui.status);
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
    };

    start(&mut app);
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.viewport.paths.spiral.is_none());
    assert!(app.viewport.paths.panel);
    assert_eq!(app.document.geometry_snapshot(), before);

    start(&mut app);
    app.viewport.paths.spiral.as_mut().unwrap().settings.height = 0.8;
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Apply spiral"));
    assert!(app.viewport.paths.spiral.is_none(), "{}", app.ui.status);
    let path = app.document.paths()[0].clone();
    assert_eq!(path.mode, PathMode::Free);
    assert!(!path.closed);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&path));
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    assert_ne!(
        path.points[0].position.2,
        path.points.last().unwrap().position.2
    );

    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    assert!(app.ui.tube_brush_active);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&path));
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Tube from this path"));
    assert_eq!(app.document.paths(), &[path]);
    assert_eq!(app.document.instances().sets.len(), 1, "{}", app.ui.status);
    assert_eq!(app.document.history_counts(), (history.0 + 2, 0));
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.instances().sets.is_empty());
    assert_eq!(app.document.paths().len(), 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn tube_settings_charts_apply_once_and_hide_generic_sculpt_path_controls() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            instances::{Thickness, ThicknessMode, TwistProfile, tube::Profile},
            paths::{PathMode, PathPoint},
        },
        viewport::paths::PathEditor,
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.scroll_animation = egui::style::ScrollAnimation::none());
    let mut path = PathEditor::new_draft(&app.document, PathMode::Free);
    path.points = [-0.7, 0.7]
        .map(|x| PathPoint {
            position: Vec3(x, 0., 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    let (id, _) = app
        .document
        .apply_tube(path, 0.035, Thickness::default(), Profile::Round)
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let output = settle(&mut app, &ctx);
    assert!(output.shapes.iter().all(|s| {
        !matches!(&s.shape, egui::Shape::Text(text) if text.galley.text() == "Automatic whole-path stroke" || text.galley.text() == "Save & sculpt")
    }));
    click(&mut app, &ctx, text_center(&output, "Rotation (°)"));
    let output = settle(&mut app, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    // The tab must reveal a clickable control in the sidebar, not just
    // render a label behind the scroll clip. Switching tabs is read-only.
    click(&mut app, &ctx, text_center(&output, "Add key"));
    assert_eq!(
        app.document.tube_curves(id).unwrap().1.points.len(),
        3,
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);

    let thickness = Thickness {
        mode: ThicknessMode::Taper,
        start: 0.9,
        end: 1.3,
        ..Default::default()
    };
    let mut twist = TwistProfile::default();
    twist.points[1].degrees = 135.;
    app.dispatch(
        Command::Path(PathCommand::SetTubeCurves {
            path: id,
            thickness: Box::new(thickness.clone()),
            twist: Box::new(twist.clone()),
            fit_to_bends: false,
        }),
        &ctx,
    );
    assert_eq!(
        app.document.tube_curves(id),
        Some((&thickness, &twist)),
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[test]
fn tube_settings_profile_and_thickness_widgets_apply_to_the_selected_tube() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            instances::{Thickness, ThicknessMode, TwistProfile, tube::Profile},
            paths::{PathMode, PathPoint},
        },
        viewport::paths::PathEditor,
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    let make = |document: &mut crate::document::Document, y| {
        let mut path = PathEditor::new_draft(document, PathMode::Free);
        path.points = [-0.7, 0.7]
            .map(|x| PathPoint {
                position: Vec3(x, y, 0.),
                normal: Vec3(0., 0., 1.),
            })
            .to_vec();
        document
            .apply_tube(path, 0.04, Thickness::default(), Profile::Round)
            .unwrap()
            .0
    };
    let other = make(&mut app.document, 0.2);
    let target = make(&mut app.document, -0.4);
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.dispatch(Command::Path(PathCommand::Select(target)), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let before = app.document.history_counts();
    let output = settle(&mut app, &ctx);
    assert!(app.viewport.paths.panel);
    click(&mut app, &ctx, text_center(&output, "Profile: Round"));
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Oval"));
    assert_eq!(
        app.document.tube_profile(target),
        Some(Profile::Oval),
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.tube_profile(other), Some(Profile::Round));
    assert_eq!(app.document.history_counts(), (before.0 + 1, 0));

    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Add key"));
    assert_eq!(app.document.history_counts(), (before.0 + 2, 0));
    settle(&mut app, &ctx);
    let plot_state = || {
        ctx.data(|d| {
            let (plot, max) = d
                .get_temp::<(egui::Rect, f32)>(egui::Id::new("path_thickness_plot"))
                .unwrap();
            let clip = d
                .get_temp::<egui::Rect>(egui::Id::new("path_thickness_plot_clip"))
                .unwrap();
            (plot, max, clip)
        })
    };
    let (plot, _, clip) = plot_state();
    // Inline point controls can push the chart below the visible sidebar.
    // Scroll it into view before driving the real chart drag.
    if plot.bottom() > clip.bottom() {
        let cursor = egui::pos2(plot.center().x, clip.center().y);
        frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., clip.bottom() - plot.bottom() - 32.),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        for _ in 0..40 {
            frame(&mut app, &ctx, vec![]);
        }
    }
    let (plot, max, clip) = plot_state();
    let start = egui::pos2(plot.center().x, plot.bottom() - plot.height() / max);
    let end = egui::pos2(start.x, plot.bottom() - 1.5 * plot.height() / max);
    assert!(
        clip.contains(start) && clip.contains(end),
        "thickness chart must scroll into reach: {plot:?}, {clip:?}"
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    assert_eq!(app.document.tube_thickness_at(target, 0.5), Some(1.));
    assert_eq!(app.document.history_counts(), (before.0 + 2, 0));
    frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert!(
        app.document.tube_thickness_at(target, 0.5).unwrap() > 1.35,
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.tube_thickness_at(other, 0.5), Some(1.));
    settle(&mut app, &ctx);
    assert_eq!(app.document.history_counts(), (before.0 + 3, 0));
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.tube_thickness_at(target, 0.5), Some(1.));
    assert_eq!(app.document.tube_profile(target), Some(Profile::Oval));

    let thickness = Thickness {
        mode: ThicknessMode::Uniform,
        uniform: 1.4,
        ..Default::default()
    };
    let mut twist = TwistProfile::default();
    twist.points[1].degrees = 90.;
    let seed = |app: &mut App| {
        app.dispatch(
            Command::Path(PathCommand::SetTubeCurves {
                path: target,
                thickness: Box::new(thickness.clone()),
                twist: Box::new(twist.clone()),
                fit_to_bends: false,
            }),
            &ctx,
        );
    };
    seed(&mut app);
    let count = app.document.history_counts().0;
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Reset thickness"));
    let (actual_thickness, actual_twist) = app.document.tube_curves(target).unwrap();
    assert_eq!(actual_thickness, &Thickness::default(), "{}", app.ui.status);
    assert_eq!(actual_twist, &twist);
    assert_eq!(app.document.history_counts(), (count + 1, 0));

    seed(&mut app);
    let count = app.document.history_counts().0;
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Rotation (°)"));
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Reset rotation"));
    let (actual_thickness, actual_twist) = app.document.tube_curves(target).unwrap();
    assert_eq!(actual_thickness, &thickness);
    assert_eq!(actual_twist, &TwistProfile::default(), "{}", app.ui.status);
    assert_eq!(app.document.history_counts(), (count + 1, 0));
}

#[test]
fn tube_draw_and_settings_use_the_existing_sidebar_section() {
    use crate::{
        command::PathCommand,
        preferences::{Dock, Tool},
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    let labels = |output: &egui::FullOutput, label| {
        output
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, egui::Shape::Text(text) if text.galley.text() == label))
            .count()
    };
    // Both workspace choices use the ordinary Brush settings section.
    for dock in [Dock::Left, Dock::Right] {
        app.dispatch(Command::Path(PathCommand::Close), &ctx);
        app.ui
            .preferences
            .panels
            .iter_mut()
            .find(|panel| panel.tool == Tool::Brush)
            .unwrap()
            .dock = dock;
        let _ = settle(&mut app, &ctx);
        let available = app.ui.viewport_menu.viewport_rect.unwrap();
        app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
        let output = settle(&mut app, &ctx);
        assert!(app.viewport.paths.panel);
        let canvas = app.ui.viewport_menu.viewport_rect.unwrap();
        let settings = text_center(&output, "Tube settings");
        assert!(if dock == Dock::Left {
            settings.x < canvas.left()
        } else {
            settings.x > canvas.right()
        });
        assert!(canvas.width() >= available.width() - 1.);
        assert_eq!(labels(&output, "Place points"), 1);
        assert_eq!(labels(&output, "Tube settings…"), 0);
        let header = text_center(&output, "Brush settings");
        click(&mut app, &ctx, header);
        let output = settle(&mut app, &ctx);
        assert!(!app.viewport.paths.panel);
        assert_eq!(labels(&output, "Place points"), 0);
        let header = text_center(&output, "Brush settings");
        click(&mut app, &ctx, header);
        let output = settle(&mut app, &ctx);
        assert!(app.viewport.paths.panel);
        assert_eq!(labels(&output, "Place points"), 1);
    }
}

#[test]
fn tube_symmetry_toggle_and_surface_guide_keep_the_current_draft() {
    use crate::{
        action::Action,
        command::PathCommand,
        sculpt::{
            Vec3,
            paths::{PathMode, PathPoint},
        },
        viewport::paths::{PathBrush, PathEditor},
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.ui.guide_opacity = 1.;
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Free);
    let mut draft = PathEditor::new_draft(&app.document, PathMode::Free);
    draft.points = [Vec3(-0.4, 0.6, 0.), Vec3(0.4, 0.6, 0.)]
        .map(|position| PathPoint {
            position,
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    app.viewport.paths.select(draft.clone());
    let guide = |output: &egui::FullOutput| {
        let pieces: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.color == egui::Color32::from_rgb(255, 120, 140) =>
                {
                    Some(points)
                }
                _ => None,
            })
            .collect();
        assert!(
            pieces
                .iter()
                .all(|points| points[0].distance(points[1]) < 250.),
            "Tube must keep the ordinary segmented model guide, not a screen-wide line"
        );
        pieces.len() > 1
    };

    let initial = settle(&mut app, &ctx);
    assert!(!guide(&initial));
    click(&mut app, &ctx, text_center(&initial, "Enable symmetry"));
    assert!(app.document.symmetry().enabled, "{}", app.ui.status);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));
    assert!(guide(&settle(&mut app, &ctx)));
    app.execute_action(Action::Guides, &ctx);
    assert!(!guide(&settle(&mut app, &ctx)));
    app.execute_action(Action::Guides, &ctx);
    assert!(guide(&settle(&mut app, &ctx)));
    app.execute_action(Action::Symmetry, &ctx);
    assert!(!app.document.symmetry().enabled);
    assert!(!guide(&settle(&mut app, &ctx)));
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));

    // The new allowance cannot turn an unrelated Editable Paths session
    // into a way around the existing edit policy.
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.execute_action(Action::Symmetry, &ctx);
    assert!(!app.document.symmetry().enabled);
}

#[test]
fn selected_tube_curve_controls_are_inline_once_before_the_charts() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            instances::{Thickness, tube::Profile},
            paths::{PathMode, PathPoint},
        },
        viewport::paths::PathEditor,
    };

    let mut app = App::default();
    let ctx = egui::Context::default();
    let mut path = PathEditor::new_draft(&app.document, PathMode::Free);
    path.points = [-0.7, 0., 0.7]
        .map(|x| PathPoint {
            position: Vec3(x, 0., 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    let id = app
        .document
        .apply_tube(path, 0.04, Thickness::default(), Profile::Round)
        .unwrap()
        .0;
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);

    let output = settle(&mut app, &ctx);
    let chart = text_center(&output, "Along the tube");
    let canvas = app.ui.viewport_menu.viewport_rect.unwrap();
    for label in [
        "Curve points",
        "Smooth",
        "Close loop",
        "Sharpen corner",
        "Insert point",
        "Extend end",
        "Remove point",
        "Add branch",
    ] {
        let count = output
            .shapes
            .iter()
            .filter(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == label))
            .count();
        assert_eq!(count, 1, "{label}");
        let point = text_center(&output, label);
        assert!(point.y < chart.y, "{label} should be above the charts");
        assert!(!canvas.contains(point), "{label} should be in the sidebar");
    }
}

#[path = "tube_end_controls.rs"]
mod tube_end_controls;

#[test]
fn viewport_symmetry_and_make_tube_sculptable_use_real_buttons_and_pointer_strokes() {
    use crate::{command::PathCommand, preferences::ViewportControlKind, sculpt::Vec3};
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    settle(&mut app, &ctx);

    let button = |app: &mut App, label: &str| {
        let output = settle(app, &ctx);
        click(app, &ctx, text_center(&output, label));
        settle(app, &ctx);
    };
    let toggle = |app: &mut App| {
        settle(app, &ctx);
        let pos = ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("viewport_stock_symmetry_response")))
            .expect("the viewport needs a direct symmetry toggle")
            .center();
        click(app, &ctx, pos);
        settle(app, &ctx);
    };
    let controls = app.ui.preferences.viewport_controls.clone();
    assert!(!app.document.symmetry().enabled);
    let initial_path = app.viewport.paths.draft.clone();
    let initial_history = app.document.history_counts();
    toggle(&mut app);
    assert!(app.document.symmetry().enabled, "{}", app.ui.status);
    assert_eq!(app.viewport.paths.draft, initial_path);
    assert_eq!(app.document.history_counts(), initial_history);
    assert_eq!(app.ui.preferences.viewport_controls, controls);
    assert!(
        controls
            .iter()
            .all(|c| c.kind != ViewportControlKind::Action(Action::Symmetry))
    );

    // Draw far enough above the model to pick the finished tube unambiguously.
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    let start = viewport.center() + Vec2::new(40., -viewport.height() * 0.40);
    let end = start + Vec2::new(155., 0.);
    let stroke = |app: &mut App, start: Pos2, end: Pos2| {
        frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        for i in 1..=7 {
            frame(
                app,
                &ctx,
                vec![egui::Event::PointerMoved(start.lerp(end, i as f32 / 7.))],
            );
        }
        frame(app, &ctx, vec![primary_event(end, false)]);
        settle(app, &ctx);
    };
    stroke(&mut app, start, end);
    let tube_path = app.viewport.paths.draft.as_ref().unwrap().id;
    let original_set = app
        .document
        .tube_set_id(tube_path)
        .expect("draw-on-lift creates tube");
    let live_before = app.document.project();
    assert_eq!(app.document.instances().sets.len(), 2, "{}", app.ui.status);
    let live_mirror = app
        .document
        .instances()
        .sets
        .iter()
        .find(|set| set.id != original_set)
        .unwrap()
        .clone();
    let source = app.document.mesh().clone();

    button(&mut app, "Make sculptable…");
    button(&mut app, "Cancel");
    assert!(app.mesh_job.is_none());
    assert!(app.document.project() == live_before);
    assert!(app.viewport.paths.active);

    button(&mut app, "Make sculptable…");
    button(&mut app, "Make sculptable");
    finish_slice_job(&mut app);
    let converted = app.document.mesh().clone();
    assert_eq!(app.document.model_count(), 2, "{}", app.ui.status);
    assert_eq!(app.document.active_model_index(), 1);
    assert_eq!(app.document.model(0).unwrap().mesh, &source);
    assert_eq!(app.document.paths(), live_before.paths.as_slice());
    assert_eq!(app.document.instances().sets.as_slice(), &[live_mirror]);
    assert!(!app.viewport.paths.active);
    assert_eq!(app.document.history_counts(), (initial_history.0 + 2, 0));

    // Project a portion of the guide after the panel shifts back to the
    // ordinary sculpt UI, and then send real canvas press/moves/release.
    toggle(&mut app);
    assert!(!app.document.symmetry().enabled);
    assert_eq!(app.document.mesh(), &converted);
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    let points = &app.document.path(tube_path).unwrap().points;
    let p = points[points.len() / 2].position;
    let q = p + (points.last().unwrap().position - p) * 0.45;
    let (right, up, _) = app.camera.basis();
    let project = |p: Vec3| {
        viewport.center()
            + app.camera.pan
            + Vec2::new(p.dot(right), -p.dot(up)) * app.camera.scale_at(viewport.size(), p)
    };
    let (p, q) = (project(p), project(q));
    stroke(&mut app, p, q);
    assert_ne!(
        app.document.mesh().vertices,
        converted.vertices,
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.model(0).unwrap().mesh, &source);
    assert_eq!(app.document.history_counts(), (initial_history.0 + 3, 0));

    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.mesh(), &converted);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.model_count(), 1);
    assert_eq!(app.document.mesh(), &source);
    assert_eq!(app.document.paths(), live_before.paths.as_slice());
    assert_eq!(
        app.document.instances().sets.as_slice(),
        live_before.scene.instances.sets.as_slice()
    );

    // The same explicit action is available after clicking a live Tube
    // from normal sculpt mode, without re-entering the Tube tool.
    settle(&mut app, &ctx);
    click(&mut app, &ctx, p);
    assert_eq!(app.document.selected_instance, Some((original_set, 0)));
    button(&mut app, "Make sculptable…");
    button(&mut app, "Make sculptable");
    finish_slice_job(&mut app);
    assert_eq!(app.document.model_count(), 2);
    assert_eq!(app.document.mesh(), &converted);
    assert!(app.document.tube_set_id(tube_path).is_none());
    assert_eq!(app.document.model(0).unwrap().mesh, &source);
}
