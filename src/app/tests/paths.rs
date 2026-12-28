use super::*;
use crate::command::PathCommand;
use crate::sculpt::paths::{PathMode, PathPoint};
use crate::viewport::paths::PathTool;

fn click(app: &mut App, ctx: &egui::Context, point: Pos2) {
    navigation_frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(point), primary_event(point, true)],
    );
    navigation_frame(app, ctx, vec![primary_event(point, false)]);
}

#[test]
fn path_authoring_orbit_move_cancel_and_save_preserve_transaction_boundaries() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    // Keep the authored surface beside the floating path palette.
    app.camera.pan = Vec2::new(180., 0.);
    navigation_frame(&mut app, &ctx, vec![]);
    let original = app.document.geometry_snapshot();
    app.dispatch(Command::Path(PathCommand::New(PathMode::Surface)), &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    let first = Pos2::new(650., 430.);
    click(&mut app, &ctx, first);
    click(&mut app, &ctx, Pos2::new(720., 390.));
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().points.len(), 2);
    assert_eq!(app.document.geometry_snapshot(), original);
    assert_eq!(app.document.history_counts(), (0, 0));

    // Cancelling a point drag restores the complete pre-drag draft.
    let before = app.viewport.paths.draft.clone();
    app.viewport.paths.tool = PathTool::Move;
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(first), primary_event(first, true)],
    );
    let moved = first + Vec2::new(30., 30.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(moved)]);
    assert_ne!(app.viewport.paths.draft, before);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(moved, false)]);
    assert_eq!(app.viewport.paths.draft, before);

    let orbit = Pos2::new(780., 500.);
    let secondary = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let yaw = app.camera.yaw;
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(orbit), secondary(orbit, true)],
    );
    let end = orbit + Vec2::new(55., 25.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    navigation_frame(&mut app, &ctx, vec![secondary(end, false)]);
    assert!((app.camera.yaw - yaw).abs() > 0.1);
    assert_eq!(app.viewport.paths.draft, before);
    assert_eq!(app.document.geometry_snapshot(), original);

    app.dispatch(Command::Path(PathCommand::Save), &ctx);
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    assert_eq!(app.document.history_counts(), (1, 0));
    let saved = app.document.geometry_snapshot();
    app.viewport.paths.draft.as_mut().unwrap().name = "Uncommitted rename".into();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    assert!(!app.viewport.paths.active);
    assert_eq!(app.document.geometry_snapshot(), saved);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), original);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a Vulkan adapter (software lavapipe supported)"]
fn closed_cylinder_path_offscreen_preview() {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Vec3};
    let mut capture = crate::viewport::UiCapture::new([1000, 800]);
    let ctx = egui::Context::default();
    let mut app = App::default();
    app.viewport.initialize_renderer(&capture.state).unwrap();
    let mut cylinder = Primitive::for_kind(PrimitiveKind::Cylinder);
    cylinder.segments = 96;
    app.document
        .replace_geometry(Geometry::new(cylinder.mesh().unwrap()))
        .unwrap();
    let points = (0..32)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / 32.;
            let radial = Vec3(angle.cos(), 0., angle.sin());
            PathPoint {
                position: radial,
                normal: radial,
            }
        })
        .collect();
    let id = app
        .document
        .create_path("Cylinder ring".into(), PathMode::Surface, points, true, 1.)
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    app.viewport.paths.selected = Some(4);
    app.camera.pitch = 0.35;
    app.camera.zoom = 0.85;
    app.camera.pan = Vec2::new(160., 0.);
    let before = app.document.geometry_snapshot();
    let prefix = std::env::var("CLAY_PATHS_PREVIEW").unwrap_or_else(|_| "/tmp/clay-paths".into());
    for (name, yaw) in [("front", 0.5), ("back", 3.6)] {
        app.camera.yaw = yaw;
        let mut images = Vec::new();
        for guide in [false, true] {
            let draft = app.viewport.paths.draft.clone();
            if !guide {
                app.viewport.paths.draft = None;
            }
            for frame in 0..3 {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1000., 800.),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                    },
                );
                let rgba = capture.render(&ctx, output);
                if frame == 2 {
                    if guide {
                        capture.save(format!("{prefix}-{name}.png"), &rgba);
                    }
                    images.push(rgba);
                }
            }
            app.viewport.paths.draft = draft;
        }
        let changed = (200..650)
            .flat_map(|y| (450..950).map(move |x| (y * 1000 + x) * 4))
            .filter(|&i| images[0][i..i + 3] != images[1][i..i + 3])
            .count();
        assert!(
            changed > 400,
            "the closed guide must be visible over the rendered cylinder: {changed}"
        );
    }
    assert_eq!(app.document.geometry_snapshot(), before);
    app.viewport.destroy_renderer();
}

fn live_guide_setup(kind: crate::sculpt::Kind) -> (App, egui::Context, u64, egui::Rect) {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Vec3};
    let mut app = App::default();
    let mut grid = Primitive::for_kind(PrimitiveKind::Grid);
    grid.divisions = [60; 3];
    app.document
        .replace_geometry(Geometry::new(grid.mesh().unwrap()))
        .unwrap();
    app.ui.selected = app
        .document
        .brushes()
        .iter()
        .position(|b| b.kind == kind)
        .unwrap();
    let mut brush = app.document.brushes()[app.ui.selected].clone();
    brush.radius = 25.;
    brush.strength = 0.45;
    brush.spacing = 0.2;
    brush.pressure_radius = false;
    brush.stabilize = false;
    app.document.update_brush(app.ui.selected, brush).unwrap();
    let id = app
        .document
        .create_path(
            "Live guide".into(),
            PathMode::Surface,
            [-0.7, 0., 0.7]
                .into_iter()
                .map(|x| PathPoint {
                    position: Vec3(x, 0., 0.),
                    normal: Vec3(0., 0., 1.),
                })
                .collect(),
            false,
            0.,
        )
        .unwrap();
    app.document.mark_saved("guided-live.clay");
    let ctx = egui::Context::default();
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    assert!(
        !app.viewport.paths.active,
        "saved guides operate in normal sculpt mode"
    );
    (app, ctx, id, rect)
}
fn guide_screen(rect: egui::Rect, x: f32, y: f32) -> Pos2 {
    rect.center() + Vec2::new(x, -y) * (rect.width().min(rect.height()) * 0.35)
}
fn live_drag(
    app: &mut App,
    ctx: &egui::Context,
    rect: egui::Rect,
    start_y: f32,
    end_y: f32,
) -> Pos2 {
    let start = guide_screen(rect, -0.3, start_y);
    navigation_frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    let mut end = start;
    for i in 1..=20 {
        let t = i as f32 / 20.;
        end = guide_screen(rect, -0.3 + 0.55 * t, start_y + (end_y - start_y) * t);
        navigation_frame(app, ctx, vec![egui::Event::PointerMoved(end)]);
    }
    end
}
#[test]
fn live_saved_guide_constrains_partial_drag_and_commits_once_on_release() {
    let (mut app, ctx, id, rect) = live_guide_setup(crate::sculpt::Kind::Standard);
    let before = app.document.geometry_snapshot();
    let counts = app.document.history_counts();
    let end = live_drag(&mut app, &ctx, rect, 0.02, 0.3);
    assert_eq!(
        app.document.geometry_snapshot(),
        before,
        "guided preview stays private until release"
    );
    assert_eq!(app.document.history_counts(), counts);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    let after = app.document.geometry_snapshot();
    assert_ne!(after.mesh, before.mesh, "{}", app.ui.status);
    assert_eq!(app.document.history_counts().0, counts.0 + 1);
    assert!(
        !app.document.path(id).unwrap().is_stale(app.document.mesh()),
        "{}",
        app.ui.status
    );
    let moved: Vec<_> = before
        .mesh
        .vertices
        .iter()
        .zip(&after.mesh.vertices)
        .filter(|(a, b)| (**a - **b).len() > 1e-6)
        .map(|(a, _)| *a)
        .collect();
    assert!(!moved.is_empty());
    assert!(
        moved.iter().all(|p| p.1.abs() < 0.13),
        "the brush must stay on the saved guide when the pointer moves away"
    );
    assert!(
        moved.iter().all(|p| p.0 < 0.5 && p.0 > -0.55),
        "a partial gesture must not replay the untouched path ends"
    );
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Redo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), after);
}
#[test]
fn live_saved_guide_escape_discards_mesh_path_and_history() {
    let (mut app, ctx, _, rect) = live_guide_setup(crate::sculpt::Kind::Standard);
    let before = app.document.geometry_snapshot();
    let counts = app.document.history_counts();
    let end = live_drag(&mut app, &ctx, rect, 0.02, 0.2);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), counts);
    assert!(!app.document.is_dirty());
}
#[test]
fn off_guide_pointer_stroke_remains_freehand() {
    let (mut app, ctx, _, rect) = live_guide_setup(crate::sculpt::Kind::Standard);
    let before = app.document.geometry_snapshot();
    let count = app.document.history_counts().0;
    let end = live_drag(&mut app, &ctx, rect, 0.5, 0.5);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.document.history_counts().0, count + 1);
    let moved: Vec<_> = before
        .mesh
        .vertices
        .iter()
        .zip(&app.document.mesh().vertices)
        .filter(|(a, b)| (**a - **b).len() > 1e-6)
        .map(|(a, _)| *a)
        .collect();
    assert!(!moved.is_empty());
    assert!(
        moved.iter().all(|p| (p.1 - 0.5).abs() < 0.13),
        "off-guide strokes retain the pointer's freehand trajectory"
    );
}
#[test]
fn live_detail_brush_uses_the_guide_and_can_repeat_without_manual_reprojection() {
    let (mut app, ctx, id, rect) = live_guide_setup(crate::sculpt::Kind::Detail);
    let before = app.document.geometry_snapshot();
    let counts = app.document.history_counts();
    let end = live_drag(&mut app, &ctx, rect, 0.02, 0.25);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_ne!(
        app.document.mesh(),
        &before.mesh,
        "Detail must sculpt along a live path: {}",
        app.ui.status
    );
    assert_eq!(app.document.history_counts().0, counts.0 + 1);
    assert!(
        !app.document.path(id).unwrap().is_stale(app.document.mesh()),
        "{}",
        app.ui.status
    );
    let first = app.document.geometry_snapshot();
    let end = live_drag(&mut app, &ctx, rect, 0.02, 0.2);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.document.history_counts().0, counts.0 + 2);
    assert_ne!(app.document.mesh(), &first.mesh);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), first);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a Vulkan adapter (software lavapipe supported)"]
fn live_detail_path_offscreen_preview() {
    let (mut app, _, _, rect) = live_guide_setup(crate::sculpt::Kind::Detail);
    // Capture the first font-atlas upload as well as the mesh callbacks.
    let ctx = egui::Context::default();
    app.camera.pitch = -0.45;
    let mut capture = crate::viewport::UiCapture::new([1000, 800]);
    app.viewport.initialize_renderer(&capture.state).unwrap();
    let prefix =
        std::env::var("CLAY_LIVE_PATH_PREVIEW").unwrap_or_else(|_| "/tmp/clay-live-path".into());
    let capture_stage = |app: &mut App, capture: &mut crate::viewport::UiCapture, name: &str| {
        for frame in 0..3 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(1000., 800.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
            let rgba = capture.render(&ctx, output);
            if frame == 2 {
                let guide_pixels = (300..500)
                    .flat_map(|y| (280..720).map(move |x| (y * 1000 + x) * 4))
                    .filter(|&i| rgba[i] < 130 && rgba[i + 1] > 150 && rgba[i + 2] > 120)
                    .count();
                assert!(
                    guide_pixels > 100,
                    "saved guide must remain visible during {name}: {guide_pixels}"
                );
                capture.save(format!("{prefix}-{name}.png"), &rgba);
            }
        }
    };
    capture_stage(&mut app, &mut capture, "before");
    let before = app.document.geometry_snapshot();
    let end = live_drag(&mut app, &ctx, rect, 0.02, 0.25);
    assert_eq!(app.document.geometry_snapshot(), before);
    capture_stage(&mut app, &mut capture, "during");
    navigation_frame(
        &mut app,
        &ctx,
        vec![primary_event(end, false), egui::Event::PointerGone],
    );
    assert_ne!(app.document.mesh(), &before.mesh);
    capture_stage(&mut app, &mut capture, "after");
    for (index, name) in ["after-second", "after-third"].into_iter().enumerate() {
        let before = app.document.mesh().clone();
        let id = app.document.paths()[0].id;
        repeat_guide_drag(&mut app, &ctx, rect, id, if index == 0 { -1. } else { 1. });
        let (bins, _) = guide_coverage(&before, app.document.mesh());
        assert!(
            bins.iter().all(|&motion| motion > 1e-6),
            "repeat capture {name} stalled: {bins:?}"
        );
        capture_stage(&mut app, &mut capture, name);
    }
    app.viewport.destroy_renderer();
}

fn project_guide_world(app: &App, rect: egui::Rect, point: crate::sculpt::Vec3) -> Pos2 {
    let (right, up, _) = app.camera.basis();
    rect.center()
        + app.camera.pan
        + Vec2::new(point.dot(right), -point.dot(up))
            * (rect.width().min(rect.height()) * 0.35 * app.camera.zoom)
}

/// Repeat the pointer trajectory against the current attached guide, so this
/// checks brush traversal rather than an assumption that a deformed guide stays
/// at its original screen coordinates. Alternate the side used to capture it.
fn repeat_guide_drag(app: &mut App, ctx: &egui::Context, rect: egui::Rect, id: u64, side: f32) {
    let samples = app.document.path_samples(id, 0.003).unwrap();
    let route_point = |x: f32| {
        samples
            .iter()
            .min_by(|a, b| {
                (a.position.0 - x)
                    .abs()
                    .total_cmp(&(b.position.0 - x).abs())
            })
            .unwrap()
            .position
    };
    let start = project_guide_world(app, rect, route_point(-0.3)) + Vec2::new(0., side * 5.);
    navigation_frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    assert!(
        app.viewport.session.guided.dragging(),
        "a repeated stroke must capture the visible guide: {}",
        app.ui.status
    );
    let mut end = start;
    for i in 1..=24 {
        let t = i as f32 / 24.;
        end = project_guide_world(app, rect, route_point(-0.3 + 0.55 * t))
            + Vec2::new(0., side * (5. + 15. * t));
        navigation_frame(app, ctx, vec![egui::Event::PointerMoved(end)]);
        assert!(
            app.viewport.session.guided.dragging(),
            "guided traversal ended at {t}: {}",
            app.ui.status
        );
    }
    navigation_frame(app, ctx, vec![primary_event(end, false)]);
}

fn guide_coverage(before: &crate::sculpt::Mesh, after: &crate::sculpt::Mesh) -> ([f32; 8], f32) {
    assert_eq!(
        before.vertices.len(),
        after.vertices.len(),
        "nonadaptive fixture keeps vertex identity"
    );
    let mut bins = [0_f32; 8];
    let mut total = 0.;
    for (a, b) in before.vertices.iter().zip(&after.vertices) {
        if !(-0.3..=0.25).contains(&a.0) || a.1.abs() > 0.11 {
            continue;
        }
        let index = (((a.0 + 0.3) / 0.55 * 8.) as usize).min(7);
        let motion = (*b - *a).len();
        bins[index] = bins[index].max(motion);
        total += motion;
    }
    (bins, total)
}

#[test]
fn repeated_live_guides_cover_the_complete_trajectory_after_surface_deformation() {
    for kind in [crate::sculpt::Kind::Standard, crate::sculpt::Kind::Detail] {
        for oblique in [false, true] {
            let (mut app, ctx, id, rect) = live_guide_setup(kind);
            if oblique {
                app.camera.pitch = -0.55;
                app.camera.yaw = 0.25;
            }
            navigation_frame(&mut app, &ctx, vec![]);
            let initial_count = app.document.history_counts().0;
            let mut previous_total = 0.;
            for pass in 0..3 {
                let before = app.document.mesh().clone();
                repeat_guide_drag(
                    &mut app,
                    &ctx,
                    rect,
                    id,
                    if pass % 2 == 0 { 1. } else { -1. },
                );
                let (bins, total) = guide_coverage(&before, app.document.mesh());
                eprintln!(
                    "repeat guide {kind:?} oblique={oblique} pass={pass} bins={bins:?} motion={total}"
                );
                assert_eq!(app.document.history_counts().0, initial_count + pass + 1);
                assert!(
                    !app.document.path(id).unwrap().is_stale(app.document.mesh()),
                    "{}",
                    app.ui.status
                );
                assert!(
                    bins.iter().all(|&motion| motion > 1e-6),
                    "{kind:?} oblique={oblique} pass={pass} must sculpt every traversed section, not just a start dab: {bins:?}"
                );
                if pass > 0 {
                    assert!(
                        total > previous_total * 0.2,
                        "{kind:?} oblique={oblique} pass={pass} lost most of its effect: {total} versus {previous_total}"
                    );
                }
                previous_total = total;
            }
        }
    }
}

#[test]
fn path_only_start_policy_latches_rejection_until_release_and_allows_near_guide() {
    let (mut app, ctx, _, rect) = live_guide_setup(crate::sculpt::Kind::Standard);
    app.dispatch(Command::Action(Action::TogglePathOnlyStrokes), &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    assert!(app.ui.path_starts_only);
    let before = app.document.geometry_snapshot();
    let counts = app.document.history_counts();
    // Beginning outside the guide remains ignored even after crossing onto it.
    let end = live_drag(&mut app, &ctx, rect, 0.5, 0.);
    assert!(!app.viewport.session.guided.dragging());
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), counts);
    assert!(!app.document.is_dirty());
    assert!(
        app.ui.status.contains("Start near a surface path"),
        "{}",
        app.ui.status
    );
    navigation_frame(&mut app, &ctx, vec![]);
    let end = live_drag(&mut app, &ctx, rect, 0.02, 0.15);
    assert!(app.viewport.session.guided.dragging());
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_ne!(app.document.mesh(), &before.mesh);
    assert_eq!(app.document.history_counts().0, counts.0 + 1);
}

#[test]
fn freehand_is_available_when_path_only_policy_or_global_guidance_is_off() {
    for disable_global in [false, true] {
        let (mut app, ctx, _, rect) = live_guide_setup(crate::sculpt::Kind::Standard);
        if disable_global {
            app.dispatch(Command::Action(Action::TogglePathOnlyStrokes), &ctx);
            app.dispatch(Command::Action(Action::TogglePathGuides), &ctx);
            assert!(app.ui.path_starts_only);
            assert!(!app.ui.guide_paths);
        } else {
            assert!(!app.ui.path_starts_only);
            assert!(app.ui.guide_paths);
        }
        navigation_frame(&mut app, &ctx, vec![]);
        let before = app.document.geometry_snapshot();
        let count = app.document.history_counts().0;
        let end = live_drag(&mut app, &ctx, rect, 0.5, 0.5);
        assert!(!app.viewport.session.guided.dragging());
        navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
        assert_ne!(
            app.document.mesh(),
            &before.mesh,
            "global guidance disabled={disable_global}: {}",
            app.ui.status
        );
        assert_eq!(app.document.history_counts().0, count + 1);
    }
}

fn ring_setup() -> (App, egui::Context, egui::Rect) {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind};
    let mut app = App::default();
    let mut cylinder = Primitive::for_kind(PrimitiveKind::Cylinder);
    cylinder.segments = 48;
    cylinder.divisions[1] = 8;
    app.document
        .replace_geometry(Geometry::new(cylinder.mesh().unwrap()))
        .unwrap();
    let ctx = egui::Context::default();
    app.dispatch(Command::Path(PathCommand::NewRing), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    assert!(app.viewport.paths.tool == PathTool::Ring);
    (app, ctx, rect)
}
fn assert_complete_cylinder_ring(points: &[PathPoint]) {
    assert!(
        points.len() >= 16,
        "a whole circumference needs a resolved route"
    );
    let components: [fn(&PathPoint) -> f32; 2] = [|p| p.position.0, |p| p.position.2];
    for component in components {
        assert!(points.iter().map(component).fold(f32::INFINITY, f32::min) < -0.9);
        assert!(
            points
                .iter()
                .map(component)
                .fold(f32::NEG_INFINITY, f32::max)
                > 0.9
        );
    }
    assert_ne!(
        points.first().unwrap().position,
        points.last().unwrap().position
    );
}
#[test]
fn one_pen_drag_creates_and_positions_a_complete_ring_without_document_edits() {
    let (mut app, ctx, rect) = ring_setup();
    let before = app.document.geometry_snapshot();
    let count = app.document.history_counts();
    let start = guide_screen(rect, 0.25, -0.25);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    let first = app.viewport.paths.draft.as_ref().unwrap().clone();
    assert!(first.closed, "{}", app.ui.status);
    assert_complete_cylinder_ring(&first.points);
    assert!(
        first
            .points
            .iter()
            .all(|p| (p.position.1 + 0.25).abs() < 0.02)
    );
    let end = guide_screen(rect, 0.25, 0.5);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    let moved = app.viewport.paths.draft.as_ref().unwrap().clone();
    assert_complete_cylinder_ring(&moved.points);
    assert!(
        moved
            .points
            .iter()
            .all(|p| (p.position.1 - 0.5).abs() < 0.02),
        "ring drag must reposition the entire loop: {}",
        app.ui.status
    );
    assert_ne!(moved.points, first.points);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), count);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&moved));
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Path(PathCommand::SaveAndSculpt), &ctx);
    assert!(!app.viewport.paths.active, "{}", app.ui.status);
    assert_eq!(app.document.paths().len(), 1);
    assert!(app.document.paths()[0].closed);
    assert_eq!(app.document.history_counts().0, count.0 + 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), before);
}
#[test]
fn ring_drag_escape_restores_the_draft_and_failed_motion_keeps_last_valid_preview() {
    let (mut app, ctx, rect) = ring_setup();
    let original = app.viewport.paths.draft.clone();
    let before = app.document.geometry_snapshot();
    let count = app.document.history_counts();
    let start = guide_screen(rect, 0.25, -0.25);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    let valid = app.viewport.paths.draft.clone();
    assert!(valid.as_ref().unwrap().closed);
    let outside = guide_screen(rect, 1.4, 0.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(outside)]);
    // show_paths delivers the previous viewport frame's notice before drawing
    // the next frame. Let the off-model notice reach the status bar.
    navigation_frame(&mut app, &ctx, vec![]);
    assert_eq!(app.viewport.paths.draft, valid);
    assert!(
        app.ui.status.contains("last valid ring"),
        "{}",
        app.ui.status
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(outside, false)]);
    assert_eq!(app.viewport.paths.draft, original);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), count);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a Vulkan adapter (software lavapipe supported)"]
fn one_drag_ring_authoring_offscreen_preview() {
    let (mut app, _, rect) = ring_setup();
    let ctx = egui::Context::default();
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    app.viewport.paths.brush = Some(crate::viewport::paths::PathBrush::Ring);
    app.viewport.paths.panel = false;
    let mut capture = crate::viewport::UiCapture::new([1000, 800]);
    app.viewport.initialize_renderer(&capture.state).unwrap();
    app.camera.pan = Vec2::new(180., 0.);
    app.camera.pitch = 0.3;
    app.camera.yaw = 0.5;
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let render = |app: &mut App, capture: &mut crate::viewport::UiCapture, name: Option<&str>| {
        for frame in 0..3 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(1000., 800.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
            if frame == 2 && name == Some("editable-panel") {
                for label in ["New ring", "Ring axis", "Auto", "X", "Y", "Z"] {
                    assert!(
                        output.shapes.iter().any(|shape| matches!(
                            &shape.shape, egui::Shape::Text(text) if text.galley.text() == label
                        )),
                        "Missing Editable paths control: {label}"
                    );
                }
            }
            let rgba = capture.render(&ctx, output);
            if frame == 2
                && let Some(name) = name
            {
                capture.save(format!("/tmp/clay-ring-{name}.png"), &rgba);
            }
        }
    };
    render(&mut app, &mut capture, None);
    let start = rect.center() + app.camera.pan;
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    let end = start + Vec2::new(0., -65.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    assert!(
        app.viewport.paths.draft.as_ref().unwrap().closed,
        "{}",
        app.ui.status
    );
    assert_complete_cylinder_ring(&app.viewport.paths.draft.as_ref().unwrap().points);
    render(&mut app, &mut capture, Some("level"));
    navigation_frame(
        &mut app,
        &ctx,
        vec![primary_event(end, false), egui::Event::PointerGone],
    );
    assert_eq!(app.document.mesh(), &before.mesh);
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    render(&mut app, &mut capture, Some("pen-hud"));
    app.viewport.paths.brush = None;
    app.viewport.paths.panel = true;
    render(&mut app, &mut capture, Some("editable-panel"));
    app.viewport.destroy_renderer();
}

fn corner_path_setup() -> (App, egui::Context, egui::Rect) {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Vec3};
    let mut app = App::default();
    let mut grid = Primitive::for_kind(PrimitiveKind::Grid);
    grid.divisions = [12; 3];
    app.document
        .replace_geometry(Geometry::new(grid.mesh().unwrap()))
        .unwrap();
    app.camera.pan = Vec2::new(180., 0.);
    let ctx = egui::Context::default();
    app.dispatch(Command::Path(PathCommand::New(PathMode::Surface)), &ctx);
    let draft = app.viewport.paths.draft.as_mut().unwrap();
    draft.name = "Individual rounded corner".into();
    draft.points = [(-0.65, -0.45), (0., 0.45), (0.65, -0.45)]
        .into_iter()
        .map(|(x, y)| PathPoint {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        })
        .collect();
    draft.smoothing = 0.;
    app.viewport.paths.tool = PathTool::Move;
    app.viewport.paths.selected = Some(1);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    (app, ctx, rect)
}

#[test]
fn path_corner_handle_drag_cancel_navigation_and_save_are_transactional() {
    let (mut app, ctx, rect) = corner_path_setup();
    let original = app.viewport.paths.draft.clone();
    let geometry = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let tip = project_guide_world(&app, rect, original.as_ref().unwrap().points[1].position);
    let diamond = tip + Vec2::new(0., 22.);
    let end = diamond + Vec2::new(0., 40.);
    for cancel in [true, false] {
        navigation_frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(diamond),
                primary_event(diamond, true),
            ],
        );
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        let draft = app.viewport.paths.draft.as_ref().unwrap();
        assert!(
            draft.corner_rounding(1) > 0.2,
            "diamond drag must round the selected corner"
        );
        assert_eq!(
            draft.points,
            original.as_ref().unwrap().points,
            "rounding keeps control points fixed"
        );
        assert_eq!(draft.corner_rounding(0), 0.);
        assert_eq!(draft.corner_rounding(2), 0.);
        assert_eq!(app.document.geometry_snapshot(), geometry);
        assert_eq!(app.document.history_counts(), history);
        if cancel {
            navigation_frame(
                &mut app,
                &ctx,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
        if cancel {
            assert_eq!(app.viewport.paths.draft, original);
            navigation_frame(
                &mut app,
                &ctx,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
    }
    let rounded = app.viewport.paths.draft.clone();
    let secondary = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let yaw = app.camera.yaw;
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(end), secondary(end, true)],
    );
    let orbit_end = end + Vec2::new(50., 25.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(orbit_end)]);
    navigation_frame(&mut app, &ctx, vec![secondary(orbit_end, false)]);
    assert_ne!(app.camera.yaw, yaw);
    assert_eq!(
        app.viewport.paths.draft, rounded,
        "orbit must not move a rounding handle"
    );
    app.dispatch(Command::Path(PathCommand::Save), &ctx);
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    assert_eq!(
        app.document.paths()[0].corner_rounding,
        rounded.unwrap().corner_rounding
    );
    assert_eq!(app.document.history_counts().0, history.0 + 1);
    // Closing the editor also leaves the saved edit available to ordinary Undo.
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), geometry);
}

#[test]
fn closed_path_seam_corner_has_an_editable_rounding_handle() {
    let (mut app, ctx, rect) = corner_path_setup();
    let draft = app.viewport.paths.draft.as_mut().unwrap();
    draft.set_closed(true).unwrap();
    draft.set_seam(1).unwrap();
    let original = draft.clone();
    let tip = project_guide_world(&app, rect, original.points[1].position);
    let diamond = tip + Vec2::new(0., 22.);
    let end = diamond + Vec2::new(0., 32.);
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(diamond),
            primary_event(diamond, true),
        ],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    let rounded = app.viewport.paths.draft.as_ref().unwrap();
    assert!(rounded.corner_rounding(1) > 0.15);
    assert_eq!(rounded.seam, 1);
    assert_eq!(rounded.points, original.points);
    let before_amount = rounded.corner_rounding(1);
    let direction = (rounded.points[2].position - rounded.points[1].position).norm();
    let edge_handle = project_guide_world(
        &app,
        rect,
        rounded.points[1].position + direction * before_amount,
    );
    let screen_direction = (edge_handle - tip).normalized();
    let reduced = edge_handle - screen_direction * 14.;
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(edge_handle),
            primary_event(edge_handle, true),
        ],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(reduced)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(reduced, false)]);
    let rounded = app.viewport.paths.draft.as_ref().unwrap();
    assert!(
        rounded.corner_rounding(1) < before_amount - 0.02,
        "the outgoing trim handle must also adjust rounding"
    );
    assert_eq!(rounded.points, original.points);
    assert!(app.document.paths().is_empty());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a Vulkan adapter (software lavapipe supported)"]
fn rounded_path_corners_offscreen_preview() {
    let (mut app, _, _) = corner_path_setup();
    app.viewport
        .paths
        .draft
        .as_mut()
        .unwrap()
        .set_corner_rounding(1, 0.45)
        .unwrap();
    let before = app.document.geometry_snapshot();
    let ctx = egui::Context::default();
    let mut capture = crate::viewport::UiCapture::new([1000, 800]);
    app.viewport.initialize_renderer(&capture.state).unwrap();
    for frame in 0..4 {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(1000., 800.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
            },
        );
        let rgba = capture.render(&ctx, output);
        if frame == 3 {
            capture.save("/tmp/clay-rounded-path-corners.png", &rgba);
        }
    }
    let path = app.viewport.paths.draft.as_ref().unwrap();
    assert!(path.corner_rounding(1) > 0.4);
    let max_y = path
        .dense_curve()
        .iter()
        .map(|point| point.position.1)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_y < 0.40,
        "the rendered route must cut around the sharp corner"
    );
    assert_eq!(app.document.geometry_snapshot(), before);
    app.viewport.destroy_renderer();
}

#[test]
fn path_explorer_saves_and_starts_another_path_without_losing_the_first() {
    use crate::sculpt::Vec3;
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    let draft = app.viewport.paths.draft.as_ref().unwrap();
    assert_eq!(draft.mode, PathMode::Surface);
    assert!(draft.points.is_empty());
    assert!(!app.viewport.paths.dirty(&app.document));

    app.dispatch(Command::Path(PathCommand::New(PathMode::Free)), &ctx);
    let draft = app.viewport.paths.draft.as_mut().unwrap();
    draft.points = [0., 0.5]
        .map(|x| PathPoint {
            position: Vec3(x, 0., 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    app.dispatch(Command::Path(PathCommand::SaveAndNext), &ctx);
    let saved = app.document.paths()[0].id;
    let draft = app.viewport.paths.draft.as_ref().unwrap();
    assert_eq!(draft.id, 0);
    assert_eq!(draft.mode, PathMode::Free);
    assert!(draft.points.is_empty());
    assert_eq!(app.document.history_counts(), (1, 0));

    app.dispatch(Command::Path(PathCommand::Select(saved)), &ctx);
    app.viewport.paths.draft.as_mut().unwrap().name = "Forearm".into();
    app.dispatch(Command::Path(PathCommand::Save), &ctx);
    assert_eq!(app.document.path(saved).unwrap().name, "Forearm");
    app.dispatch(Command::Undo, &ctx);
    assert_ne!(app.document.path(saved).unwrap().name, "Forearm");
}

#[test]
fn path_camera_tools_keep_the_draft_and_history_intact() {
    use crate::viewport::paths::PathNavigation;

    let mut app = App::default();
    let ctx = egui::Context::default();
    app.camera.pan = Vec2::new(180., 0.);
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, Pos2::new(650., 430.));
    click(&mut app, &ctx, Pos2::new(720., 390.));
    let draft = app.viewport.paths.draft.clone().unwrap();
    assert_eq!(draft.points.len(), 2);
    let history = app.document.history_counts();
    for (index, mode) in [
        PathNavigation::Orbit,
        PathNavigation::Pan,
        PathNavigation::Zoom,
    ]
    .into_iter()
    .enumerate()
    {
        let before = (
            app.camera.yaw,
            app.camera.pitch,
            app.camera.pan,
            app.camera.zoom,
        );
        let start = rect.right_top() + Vec2::new(-124. + index as f32 * 46., 166.);
        let end = start + Vec2::new(25., 30.);
        // Pen contacts can arrive without a preceding hover frame.
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerGone]);
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        assert_eq!(
            (
                app.camera.yaw,
                app.camera.pitch,
                app.camera.pan,
                app.camera.zoom
            ),
            before
        );
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        navigation_frame(
            &mut app,
            &ctx,
            vec![primary_event(end, false), egui::Event::PointerGone],
        );
        match mode {
            PathNavigation::Orbit => {
                assert_ne!((app.camera.yaw, app.camera.pitch), (before.0, before.1))
            }
            PathNavigation::Pan => assert_ne!(app.camera.pan, before.2),
            PathNavigation::Zoom => assert_ne!(app.camera.zoom, before.3),
        }
        assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));
        assert_eq!(app.document.history_counts(), history);
    }

    // The normal zoom modifier also takes priority over adding a path point.
    app.viewport.paths.tool = PathTool::Add;
    let modifiers = egui::Modifiers {
        ctrl: true,
        ..Default::default()
    };
    let start = Pos2::new(650., 430.);
    let end = start + Vec2::new(0., -25.);
    let zoom = app.camera.zoom;
    navigation_frame_with_modifiers(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            },
        ],
        modifiers,
    );
    navigation_frame_with_modifiers(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(end)],
        modifiers,
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert!(app.camera.zoom > zoom);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn ring_tilt_drag_resections_the_surface_and_can_be_cancelled() {
    let (mut app, ctx, rect) = ring_setup();
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let start = guide_screen(rect, 0.25, -0.1);
    click(&mut app, &ctx, start);
    let level = app.viewport.paths.draft.clone().unwrap();
    assert_complete_cylinder_ring(&level.points);

    let handle = start + Vec2::new(36., -28.);
    let end = handle + Vec2::new(10., 25.);
    let drag = |app: &mut App| {
        navigation_frame(app, &ctx, vec![egui::Event::PointerMoved(handle)]);
        navigation_frame(app, &ctx, vec![primary_event(handle, true)]);
        navigation_frame(app, &ctx, vec![egui::Event::PointerMoved(end)]);
    };
    drag(&mut app);
    let tilted = app.viewport.paths.draft.clone().unwrap();
    assert_ne!(level.points, tilted.points);
    assert_complete_cylinder_ring(&tilted.points);
    let (lo, hi) = tilted
        .points
        .iter()
        .map(|p| p.position.1)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| {
            (lo.min(y), hi.max(y))
        });
    assert!(hi - lo > 0.25, "ring should tilt through the cylinder");
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);

    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&level));
    drag(&mut app);
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&tilted));
    app.dispatch(Command::Path(PathCommand::Save), &ctx);
    assert!(app.document.paths()[0].closed);
    assert_eq!(app.document.history_counts().0, history.0 + 1);
}

#[test]
fn path_brush_releases_multiple_paths_and_picks_existing_handles() {
    use crate::viewport::paths::PathBrush;

    let (mut app, ctx, rect) = ring_setup();
    app.viewport.paths.brush = Some(PathBrush::Ring);
    let first = guide_screen(rect, 0.25, -0.1);
    let second = guide_screen(rect, 0.25, 0.5);
    let history = app.document.history_counts().0;
    for pos in [first, second] {
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), primary_event(pos, true)],
        );
        navigation_frame(&mut app, &ctx, vec![primary_event(pos, false)]);
    }
    assert_eq!(app.document.paths().len(), 2, "{}", app.ui.status);
    assert_eq!(app.document.history_counts().0, history + 2);
    let first_id = app.document.paths()[0].id;
    let original = app.document.path(first_id).unwrap().clone();

    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(first), primary_event(first, true)],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(first, false)]);
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().id, first_id);
    assert_eq!(app.document.history_counts().0, history + 2);

    assert!(app.viewport.paths.tool == PathTool::Ring);
    let handle = first + egui::vec2(36., -28.);
    let moved = handle + egui::vec2(10., 25.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(handle)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(handle, true)]);
    assert!(app.viewport.paths.gesture_active(), "{}", app.ui.status);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(moved)]);
    assert!(app.viewport.paths.dirty(&app.document), "{}", app.ui.status);
    navigation_frame(&mut app, &ctx, vec![primary_event(moved, false)]);
    assert!(
        app.document.path(first_id).unwrap().points != original.points,
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.history_counts().0, history + 3);

    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Delete, true)]);
    assert_eq!(app.viewport.paths.confirm_delete, Some(first_id));
    assert_eq!(app.document.paths().len(), 2);
    app.dispatch(Command::Path(PathCommand::Delete(first_id)), &ctx);
    assert!(app.document.path(first_id).is_none());
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.path(first_id).is_some());
}

fn path_hud_button_once(app: &mut App, ctx: &egui::Context, label: &str) -> Option<Pos2> {
    // Give a newly opened floating control a frame to measure its size.
    navigation_frame(app, ctx, vec![]);
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(1000., 800.),
            )),
            ..Default::default()
        },
        |ctx| {
            if app.ui.tube_brush_active {
                for command in app.show_brush_panel(ctx, "Test tablet", 1.) {
                    app.dispatch(command, ctx);
                }
            }
            egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
        },
    );
    output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Text(text) if text.galley.text() == label => {
            let pos = text.pos + text.galley.size() * 0.5;
            shape.clip_rect.contains(pos).then_some(pos)
        }
        _ => None,
    })
}

fn path_hud_button(app: &mut App, ctx: &egui::Context, label: &str) -> Pos2 {
    if let Some(pos) = path_hud_button_once(app, ctx, label) {
        return pos;
    }
    if app.viewport.paths.tube.is_some()
        && matches!(label, "Insert point" | "Extend end" | "Remove point")
    {
        // After a canvas edit, the inline actions may be above the
        // current scroll position. Reveal them in the real sidebar.
        let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
        let cursor = Pos2::new(viewport.left() * 0.5, viewport.center().y);
        navigation_frame(app, ctx, vec![egui::Event::PointerMoved(cursor)]);
        navigation_frame(
            app,
            ctx,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Page,
                delta: Vec2::Y,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        for _ in 0..30 {
            navigation_frame(app, ctx, vec![]);
        }
        return path_hud_button_once(app, ctx, label)
            .unwrap_or_else(|| panic!("Missing inline Tube action {label} after scrolling"));
    }
    panic!("Missing viewport action {label}");
}

#[test]
fn path_brush_selects_a_saved_guide_without_losing_a_draft() {
    let (mut app, ctx, rect) = ring_setup();
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    let point = |x, y| guide_screen(rect, x, y);
    click(&mut app, &ctx, point(-0.4, 0.55));
    click(&mut app, &ctx, point(0.35, 0.55));
    let complete = path_hud_button(&mut app, &ctx, "Complete path");
    click(&mut app, &ctx, complete);
    let saved = app.document.paths()[0].id;
    click(&mut app, &ctx, point(-0.4, -0.5));
    click(&mut app, &ctx, point(0.35, -0.5));
    let draft = app.viewport.paths.draft.as_ref().unwrap().clone();
    assert_eq!(draft.points.len(), 2);
    click(&mut app, &ctx, point(-0.4, 0.55));
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().id, saved);
    let resume = path_hud_button(&mut app, &ctx, "Resume draft");
    click(&mut app, &ctx, resume);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));
}

#[test]
fn path_brush_can_switch_modes_and_cancels_unfinished_strokes() {
    use crate::viewport::paths::PathBrush;

    let (mut app, ctx, rect) = ring_setup();
    let history = app.document.history_counts().0;
    let stroke = |app: &mut App, y, cancel| {
        let start = guide_screen(rect, 0.2, y);
        let end = guide_screen(rect, 0.6, y);
        navigation_frame(app, &ctx, vec![primary_event(start, true)]);
        navigation_frame(app, &ctx, vec![egui::Event::PointerMoved(end)]);
        if cancel {
            navigation_frame(app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
        }
        navigation_frame(app, &ctx, vec![primary_event(end, false)]);
    };

    app.viewport.paths.brush = Some(PathBrush::Surface);
    stroke(&mut app, -0.1, false);
    assert_eq!(app.document.paths().len(), 0);
    stroke(&mut app, 0.2, true);
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().points.len(), 2);
    click(&mut app, &ctx, guide_screen(rect, -0.15, 0.4));
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().points.len(), 3);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Enter, true)]);
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Enter, false)]);
    app.viewport.paths.brush = Some(PathBrush::Free);
    stroke(&mut app, 0.5, false);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Enter, true)]);

    assert_eq!(app.document.paths().len(), 2, "{}", app.ui.status);
    assert_eq!(app.document.paths()[0].mode, PathMode::Surface);
    assert_eq!(app.document.paths()[1].mode, PathMode::Free);
    assert_eq!(app.document.history_counts().0, history + 2);
}

#[test]
fn path_brush_auto_ring_move_refits_on_a_different_axis() {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Vec3, paths::RingOrientation};
    use crate::viewport::paths::PathBrush;

    let mut app = App::default();
    let ctx = egui::Context::default();
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cylinder);
    primitive.segments = 48;
    primitive.divisions[1] = 12;
    let cylinder = |height, angle| {
        let mut mesh = primitive.mesh().unwrap();
        for p in &mut mesh.vertices {
            *p = Vec3(p.0 * 0.26, p.1 * 0.42, p.2 * 0.26).rotated(Vec3(0., 0., 1.), angle)
                + Vec3(0., height, 0.);
        }
        mesh
    };
    let mesh = cylinder(-0.64, 0.)
        .merged_with(&cylinder(0.64, 0.65))
        .unwrap();
    app.document.replace_geometry(Geometry::new(mesh)).unwrap();
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Ring);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, guide_screen(rect, 0.08, -0.64));
    let original = app.document.paths()[0].clone();
    assert_eq!(original.ring_orientation, Some(RingOrientation::Auto));
    let move_button = path_hud_button(&mut app, &ctx, "Refit ring");
    click(&mut app, &ctx, move_button);
    click(&mut app, &ctx, guide_screen(rect, 0.08, 0.64));
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    let moved = &app.document.paths()[0];
    assert!(
        moved.points[moved.seam].position.1 > 0.5,
        "{}",
        app.ui.status
    );
    assert_eq!(moved.ring_orientation, Some(RingOrientation::Auto));
    let normal = |path: &crate::sculpt::paths::SurfacePath| {
        let origin = path.points[path.seam].position;
        path.points
            .iter()
            .zip(path.points.iter().cycle().skip(1))
            .fold(Vec3::default(), |sum, (a, b)| {
                sum + (a.position - origin).cross(b.position - origin)
            })
            .norm()
    };
    assert!(normal(&original).dot(normal(moved)).abs() < 0.9);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.paths()[0], original);
}

#[test]
fn path_brush_free_point_axis_drag_changes_only_that_coordinate() {
    use crate::viewport::paths::PathBrush;

    let mut app = App::default();
    let ctx = egui::Context::default();
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Free);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let end = guide_screen(rect, 0.3, -0.1);
    click(&mut app, &ctx, guide_screen(rect, -0.3, -0.1));
    click(&mut app, &ctx, end);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Enter, true)]);
    let original = app.document.paths()[0].points[1].position;
    let handle = end + Vec2::new(48., 0.);
    let moved = handle + Vec2::new(27., 6.);
    navigation_frame(&mut app, &ctx, vec![primary_event(handle, true)]);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(moved)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(moved, false)]);
    let changed = app.document.paths()[0].points[1].position;
    assert!(changed.0 > original.0 + 0.05, "{}", app.ui.status);
    assert_eq!((changed.1, changed.2), (original.1, original.2));
}

#[test]
fn hand_drawn_loop_goes_straight_from_draft_to_guided() {
    let (mut app, ctx, rect) = ring_setup();
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    app.viewport.paths.panel = false;
    navigation_frame(&mut app, &ctx, vec![]);
    for (x, y) in [(-0.4, 0.3), (0.4, 0.3), (0.4, -0.3), (-0.4, -0.3)] {
        click(&mut app, &ctx, guide_screen(rect, x, y));
    }
    for label in ["Close loop", "Save & guide"] {
        let button = path_hud_button(&mut app, &ctx, label);
        click(&mut app, &ctx, button);
    }
    assert!(app.ui.projection.open, "{}", app.ui.status);
    let path = &app.document.paths()[0];
    assert!(path.closed && path.mode == PathMode::Surface);
    assert_eq!(app.ui.projection.flow_paths, [path.id]);
    assert!(app.ui.projection.layout.requires_loop(path));
}

#[test]
fn section_ring_can_turn_as_a_whole_with_undo() {
    let (mut app, ctx, rect) = ring_setup();
    app.viewport.paths.brush = Some(crate::viewport::paths::PathBrush::Ring);
    app.viewport.paths.panel = false;
    click(&mut app, &ctx, guide_screen(rect, 0.25, 0.));
    let before = app.document.paths()[0].clone();
    assert!(before.ring_orientation.is_some());
    let button = path_hud_button(&mut app, &ctx, "Rotate");
    click(&mut app, &ctx, button);
    navigation_frame(&mut app, &ctx, vec![]);
    let center = ctx
        .data(|d| {
            d.get_temp::<(Pos2, Vec<(String, Pos2)>)>(egui::Id::new(
                "whole_path_transform_controls",
            ))
        })
        .unwrap()
        .0;
    let from = center + Vec2::X * 100.;
    let to = center + Vec2::angled(0.15) * 100.;
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(from), primary_event(from, true)],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(to)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(to, false)]);
    let after = &app.document.paths()[0];
    assert!(
        after.closed && after.ring_orientation.is_none() && !after.is_stale(app.document.mesh()),
        "{} {:?}",
        app.ui.status,
        app.viewport.paths.notice
    );
    assert_eq!(before.points.len(), after.points.len());
    assert!(after.points.iter().any(|p| p.position.1.abs() > 0.05));
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.paths()[0], before);
}

#[test]
fn local_circle_moves_as_a_surface_guide_in_one_history_step() {
    let (mut app, ctx, rect) = ring_setup();
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    app.viewport.paths.panel = false;
    let drag = |app: &mut App, from: Pos2, to: Pos2| {
        navigation_frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(from), primary_event(from, true)],
        );
        navigation_frame(app, &ctx, vec![egui::Event::PointerMoved(to)]);
        navigation_frame(
            app,
            &ctx,
            vec![primary_event(to, false), egui::Event::PointerGone],
        );
    };
    let draw = path_hud_button(&mut app, &ctx, "Draw circle");
    click(&mut app, &ctx, draw);
    navigation_frame(&mut app, &ctx, vec![]);
    drag(&mut app, rect.center(), guide_screen(rect, 0.3, 0.));
    assert!(
        app.viewport.paths.draft.as_ref().is_some_and(|p| p.closed),
        "{} {:?}",
        app.ui.status,
        app.viewport.paths.notice
    );
    assert!(app.document.paths().is_empty());
    let original = app.viewport.paths.draft.clone();
    let history = app.document.history_counts();
    for label in ["Smooth path", "Cancel"] {
        let button = path_hud_button(&mut app, &ctx, label);
        click(&mut app, &ctx, button);
    }
    assert_eq!(app.viewport.paths.draft, original);
    assert_eq!(app.document.history_counts(), history);
    for label in ["Complete path", "Move whole"] {
        let button = path_hud_button(&mut app, &ctx, label);
        click(&mut app, &ctx, button);
    }
    let before = app.document.paths()[0].clone();
    let history = app.document.history_counts().0;
    navigation_frame(&mut app, &ctx, vec![]);
    let center = ctx
        .data(|d| {
            d.get_temp::<(Pos2, Vec<(String, Pos2)>)>(egui::Id::new(
                "whole_path_transform_controls",
            ))
        })
        .unwrap()
        .0;
    drag(&mut app, center, center + Vec2::new(0., 15.));
    let after = &app.document.paths()[0];
    assert_eq!(
        app.document.history_counts().0,
        history + 1,
        "{:?}",
        app.viewport.paths.notice
    );
    assert!(
        after.closed && after.mode == PathMode::Surface && !after.is_stale(app.document.mesh())
    );
    assert_eq!(before.points.len(), after.points.len());
    for (p, q) in before.points.iter().zip(&after.points) {
        assert!(q.position.1 < p.position.1);
    }
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.paths()[0], before);
}

#[test]
fn path_brush_closes_drafts_and_smooths_every_corner_from_the_tool_strip() {
    let (mut app, ctx, rect) = ring_setup();
    app.dispatch(Command::Path(PathCommand::ActivateBrush), &ctx);
    app.viewport.paths.panel = false;
    navigation_frame(&mut app, &ctx, vec![]);
    for (x, y) in [(-0.4, 0.3), (0.4, 0.3), (0.4, -0.3), (-0.4, -0.3)] {
        click(&mut app, &ctx, guide_screen(rect, x, y));
    }
    let draft = app.viewport.paths.draft.as_mut().unwrap();
    draft.set_corner_rounding(1, 0.15).unwrap();

    let close = path_hud_button(&mut app, &ctx, "Close loop");
    assert!(close.y < rect.top() + 150.);
    click(&mut app, &ctx, close);
    assert!(app.viewport.paths.draft.as_ref().unwrap().closed);
    assert!(app.document.paths().is_empty());

    click(&mut app, &ctx, guide_screen(rect, 0., -0.1));
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().points.len(), 4);
    let complete = path_hud_button(&mut app, &ctx, "Complete path");
    click(&mut app, &ctx, complete);
    let before = app.document.paths()[0].clone();
    assert!(before.closed);
    assert!(before.corner_rounding(1) > 0.);

    let smooth = path_hud_button(&mut app, &ctx, "Curve");
    click(&mut app, &ctx, smooth);
    let smoothed = &app.document.paths()[0];
    assert_eq!(smoothed.smoothing, 1.);
    assert!(smoothed.corner_rounding.is_empty());
    assert_eq!(smoothed.points.len(), before.points.len());
    for (a, b) in smoothed.points.iter().zip(&before.points) {
        assert!((a.position - b.position).len() < 1e-5);
    }
    assert_ne!(smoothed.dense_curve(), before.dense_curve());
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.paths()[0], before);

    let open = path_hud_button(&mut app, &ctx, "Open loop");
    click(&mut app, &ctx, open);
    assert!(!app.document.paths()[0].closed);
}

#[test]
fn tube_point_placement_commits_each_valid_step() {
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    assert!(app.ui.tube_brush_active);
    let place_points = path_hud_button(&mut app, &ctx, "Place points");
    click(&mut app, &ctx, place_points);
    assert!(app.viewport.paths.tube.as_ref().unwrap().place_points);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let before = app.document.project();
    let history = app.document.history_counts();
    let a = guide_screen(rect, -0.5, 0.05);
    let b = guide_screen(rect, -0.1, 0.05);
    click(&mut app, &ctx, a);
    assert!(app.document.project() == before);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, false)]);
    assert!(app.document.project() == before);
    click(&mut app, &ctx, a);
    click(&mut app, &ctx, b);
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    let first = app.document.project();
    click(&mut app, &ctx, guide_screen(rect, 0.45, 0.05));
    assert_eq!(app.document.paths()[0].points.len(), 3, "{}", app.ui.status);
    assert_eq!(app.document.history_counts(), (history.0 + 2, 0));
    navigation_frame(&mut app, &ctx, vec![slice_key(egui::Key::Escape, true)]);
    assert!(!app.viewport.paths.placing_more);
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.project() == first);
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.project() == before);
    app.dispatch(Command::Redo, &ctx);
    assert!(app.document.project() == first);
}

#[test]
fn tube_brush_stroke_lift_creates_a_live_editable_tube() {
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let history = app.document.history_counts();
    let end = live_drag(&mut app, &ctx, rect, -0.5, -0.15);
    assert!(app.document.paths().is_empty());
    assert!(app.viewport.paths.tube.as_ref().unwrap().has_preview());
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    let path = app.document.paths()[0].clone();
    assert_eq!(app.document.instances().sets.len(), 1);
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&path));
    assert!(app.viewport.paths.tool == crate::viewport::paths::PathTool::Move);

    let start = guide_screen(rect, -0.3, -0.5);
    let moved = start + Vec2::new(-24., 18.);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(moved)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(moved, false)]);
    assert_ne!(app.document.path(path.id).unwrap().points, path.points);
    assert_eq!(app.document.instances().sets.len(), 1);
    assert_eq!(app.document.history_counts(), (history.0 + 2, 0));
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.path(path.id), Some(&path));
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.paths().is_empty());
    assert!(app.document.instances().sets.is_empty());
}

#[test]
fn tube_symmetry_preview_and_apply_share_the_same_reflected_paths() {
    use crate::{
        sculpt::{
            Symmetry, Vec3,
            paths::{PathMode, PathPoint},
        },
        viewport::paths::{PathBrush, PathEditor},
    };
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Free);
    let mut draft = PathEditor::new_draft(&app.document, PathMode::Free);
    draft.points = [Vec3(0.9, 0.6, 0.), Vec3(1.7, 1.2, 0.)]
        .map(|position| PathPoint {
            position,
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    app.viewport.paths.select(draft.clone());
    navigation_frame(&mut app, &ctx, vec![]);
    assert_eq!(
        app.viewport
            .paths
            .tube
            .as_ref()
            .unwrap()
            .preview_meshes()
            .len(),
        1
    );
    app.dispatch(
        Command::SetSymmetry(Symmetry {
            enabled: true,
            center: Vec3(0.25, 0., 0.),
            ..Default::default()
        }),
        &ctx,
    );
    navigation_frame(&mut app, &ctx, vec![]);
    let preview = app
        .viewport
        .paths
        .tube
        .as_ref()
        .unwrap()
        .preview_meshes()
        .to_vec();
    assert_eq!(preview.len(), 2);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));
    assert!(
        app.document.paths().is_empty(),
        "previews cannot author a tube"
    );

    let history = app.document.history_counts();
    app.dispatch(Command::Path(PathCommand::ApplyTube), &ctx);
    let resolved = app.document.instance_placements().unwrap();
    assert_eq!(resolved.meshes.len(), 2);
    for expected in preview {
        assert!(
            resolved
                .meshes
                .values()
                .any(|mesh| expected.vertices == mesh.vertices),
            "the preview should match one of the meshes created by Apply"
        );
    }
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.paths().is_empty());
}

#[test]
fn tube_symmetry_freehand_shows_both_sides_before_lift_and_saves_one_undo() {
    use crate::{sculpt::Symmetry, viewport::paths::PathBrush};
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Free);
    app.camera.yaw = 0.;
    app.camera.pitch = 0.;
    app.camera.roll = 0.;
    app.dispatch(
        Command::SetSymmetry(Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &ctx,
    );
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let start = guide_screen(rect, 0.3, -0.6);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    let mut end = start;
    for i in 1..=16 {
        let t = i as f32 / 16.;
        end = guide_screen(rect, 0.3 + 0.65 * t, -0.6 + 0.25 * t);
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    }
    let tube = app.viewport.paths.tube.as_ref().unwrap();
    assert_eq!(tube.preview_meshes().len(), 2, "{:?}", tube.error);
    assert!(app.document.paths().is_empty());
    let history = app.document.history_counts();
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.document.paths().len(), 2, "{}", app.ui.status);
    assert_eq!(app.document.instances().sets.len(), 2);
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.paths().is_empty());
    assert!(app.document.instances().sets.is_empty());
}

#[test]
fn tube_freehand_recovers_small_bends_at_the_previewed_radius() {
    check_tube_bend_recovery(false);
}

#[test]
fn tube_freehand_recovers_small_bends_with_x_symmetry() {
    check_tube_bend_recovery(true);
}

fn check_tube_bend_recovery(mirror: bool) {
    use crate::sculpt::{Symmetry, Vec3, instances::tube};
    use crate::viewport::paths::PathBrush;
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Free);
    if mirror {
        app.dispatch(
            Command::SetSymmetry(Symmetry {
                enabled: true,
                ..Default::default()
            }),
            &ctx,
        );
    }
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let end = live_drag(&mut app, &ctx, rect, -0.5, -0.15);
    let radius = 0.09;
    app.viewport.paths.tube.as_mut().unwrap().radius = radius;
    // Trace the reported stroke, including the short turn near pen lift.
    let recorded = [
        (160., 199.),
        (175., 200.),
        (191., 199.),
        (203., 195.),
        (231., 187.),
        (247., 180.),
        (258., 171.),
        (268., 165.),
        (281., 161.),
        (294., 156.),
        (308., 154.),
        (351., 147.),
        (364., 147.),
        (377., 149.),
        (394., 155.),
        (406., 160.),
        (418., 163.),
        (430., 164.),
        (443., 165.),
        (458., 145.),
    ]
    .map(|(x, y)| PathPoint {
        position: Vec3((x - 308.) * 0.01, (170. - y) * 0.01, 0.),
        normal: Vec3(0., 0., 1.),
    });
    let draft = app.viewport.paths.draft.as_mut().unwrap();
    draft.points = recorded.to_vec();
    let mut raw = draft.clone();
    raw.id = 1;
    let recipe = tube::recipe(1, 1, radius, Default::default());
    assert!(tube::check_bends(&raw, &recipe).is_err());

    navigation_frame(&mut app, &ctx, vec![]);
    let tube = app.viewport.paths.tube.as_ref().unwrap();
    assert!(tube.has_preview(), "{:?}", tube.error);
    let preview = tube.preview_meshes().to_vec();
    let expected_count = if mirror { 2 } else { 1 };
    assert_eq!(preview.len(), expected_count);
    let history = app.document.history_counts().0;
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    let paths = app.document.paths();
    assert_eq!(paths.len(), expected_count, "{}", app.ui.status);
    for path in paths {
        assert_eq!(app.document.tube_radius(path.id), Some(radius));
    }
    let path = &paths[0];
    assert_eq!(path.points.first(), recorded.first());
    assert_eq!(path.points.last(), recorded.last());
    assert!(
        path.points
            .iter()
            .zip(&recorded)
            .all(|(p, r)| { (p.position - r.position).len() <= radius / 4. + 1e-6 })
    );
    let resolved = app.document.instance_placements().unwrap();
    assert_eq!(resolved.meshes.len(), expected_count);
    for expected in preview {
        assert!(
            resolved.meshes.values().any(|mesh| {
                mesh.vertices == expected.vertices && mesh.triangles == expected.triangles
            }),
            "every recovered preview mesh must match a committed tube"
        );
    }
    assert_eq!(app.document.history_counts().0, history + 1);
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.paths().is_empty());
    assert!(app.document.instances().sets.is_empty());
}

#[test]
fn tube_brush_rejected_lift_does_not_continue_on_next_pen_contact() {
    use crate::{
        sculpt::{Vec3, paths::PathPoint},
        viewport::paths::{PathBrush, PathTool},
    };
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Free);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let history = app.document.history_counts();
    let end = live_drag(&mut app, &ctx, rect, -0.5, -0.15);
    // Replace the sampled points with a reproducible hairpin while the
    // pointer is still down. Lift goes through the real bend rejection.
    app.viewport.paths.draft.as_mut().unwrap().points = [(-1., 0.), (0., 0.), (-0.9, 0.1)]
        .map(|(x, y)| PathPoint {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    app.viewport.paths.tube.as_mut().unwrap().radius = 0.3;
    let draft = app.viewport.paths.draft.clone().unwrap();
    navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert!(
        app.ui.status.contains("The stroke ended"),
        "{}",
        app.ui.status
    );
    assert!(
        !app.viewport.paths.tube.as_ref().unwrap().has_preview(),
        "do not leave a shorter ghost tube from before the rejection"
    );
    assert!(app.viewport.paths.tool == PathTool::Move);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));

    let next = guide_screen(rect, 0.7, 0.65);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(next), primary_event(next, true)],
    );
    let moved = next + Vec2::new(25., 15.);
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(moved)]);
    navigation_frame(&mut app, &ctx, vec![primary_event(moved, false)]);
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));
    assert_eq!(app.document.history_counts(), history);
    assert!(app.document.paths().is_empty());
}

#[test]
fn tube_draft_fit_radius_button_previews_before_creating() {
    use crate::{
        sculpt::{
            Vec3,
            paths::{PathMode, PathPoint},
        },
        viewport::paths::{PathBrush, PathEditor},
    };
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.viewport.paths.brush = Some(PathBrush::Free);
    app.viewport.paths.tube.as_mut().unwrap().radius = 0.3;
    let mut draft = PathEditor::new_draft(&app.document, PathMode::Free);
    draft.points = [(-1., 0.), (0., 0.), (-0.9, 0.1)]
        .map(|(x, y)| PathPoint {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    app.viewport.paths.select(draft.clone());
    let before = app.document.history_counts();
    let fit = path_hud_button(&mut app, &ctx, "Fit radius to bends");
    click(&mut app, &ctx, fit);
    navigation_frame(&mut app, &ctx, vec![]);
    let tube = app.viewport.paths.tube.as_ref().unwrap();
    let fitted = tube.radius;
    assert!(
        fitted < 0.3 && tube.error.is_none() && tube.has_preview(),
        "radius={fitted}, error={:?}, preview={}",
        tube.error,
        tube.has_preview()
    );
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&draft));
    assert!(app.document.paths().is_empty());
    assert_eq!(app.document.history_counts(), before);

    let apply = path_hud_button(&mut app, &ctx, "Apply tube");
    click(&mut app, &ctx, apply);
    assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
    assert_eq!(
        app.document.tube_radius(app.document.paths()[0].id),
        Some(fitted)
    );
    assert_eq!(app.document.history_counts(), (before.0 + 1, 0));
}

#[test]
fn tube_brush_curve_tools_insert_extend_and_remove_saved_points() {
    let (mut app, ctx, _) = ring_setup();
    ctx.style_mut(|style| style.animation_time = 0.);
    // Test actual native sidebar widgets without unrelated panels pushing
    // them out of view. Default/custom placements are covered separately.
    for panel in &mut app.ui.preferences.panels {
        if panel.tool != crate::preferences::Tool::Brush {
            panel.dock = crate::preferences::Dock::Hidden;
        }
    }
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let start = guide_screen(rect, -0.55, -0.45);
    let end = guide_screen(rect, 0.35, -0.45);
    click(&mut app, &ctx, start);
    click(&mut app, &ctx, end);
    let original = app.document.paths()[0].clone();
    assert_eq!(original.points.len(), 2);

    let insert = path_hud_button(&mut app, &ctx, "Insert point");
    click(&mut app, &ctx, insert);
    let middle = start + (end - start) * 0.5;
    click(&mut app, &ctx, middle);
    let inserted = app.document.path(original.id).unwrap().clone();
    assert_eq!(inserted.points.len(), 3, "{}", app.ui.status);
    assert_eq!(inserted.points[0], original.points[0]);
    assert_eq!(inserted.points[2], original.points[1]);
    assert_eq!(app.viewport.paths.selected, Some(1));

    let remove = path_hud_button(&mut app, &ctx, "Remove point");
    click(&mut app, &ctx, remove);
    assert_eq!(
        app.document.path(original.id),
        Some(&original),
        "{}; remove at {remove:?}",
        app.ui.status
    );
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.path(original.id), Some(&inserted));

    let extend = path_hud_button(&mut app, &ctx, "Extend end");
    click(&mut app, &ctx, extend);
    click(&mut app, &ctx, guide_screen(rect, 0.65, -0.45));
    let extended = app.document.path(original.id).unwrap();
    assert_eq!(extended.points.len(), 4, "{}", app.ui.status);
    assert_eq!(&extended.points[..3], &inserted.points);
    assert_eq!(app.document.instances().sets.len(), 1);
}

#[test]
fn tube_symmetry_sidebar_insert_drag_other_side_and_unlink() {
    let (mut app, ctx, _) = ring_setup();
    ctx.style_mut(|style| style.animation_time = 0.);
    for panel in &mut app.ui.preferences.panels {
        if panel.tool != crate::preferences::Tool::Brush {
            panel.dock = crate::preferences::Dock::Hidden;
        }
    }
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let symmetry = path_hud_button(&mut app, &ctx, "Enable symmetry");
    click(&mut app, &ctx, symmetry);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let start = guide_screen(rect, 0.2, -0.45);
    let end = guide_screen(rect, 0.85, -0.45);
    click(&mut app, &ctx, start);
    click(&mut app, &ctx, end);
    assert_eq!(app.document.paths().len(), 2, "{}", app.ui.status);
    let insert = path_hud_button(&mut app, &ctx, "Insert point");
    click(&mut app, &ctx, insert);
    let partner = &app.document.paths()[1];
    let midpoint = (partner.points[0].position + partner.points[1].position) * 0.5;
    let insertion = project_guide_world(&app, rect, midpoint);
    click(&mut app, &ctx, insertion);
    for p in app.document.paths() {
        assert_eq!(p.points.len(), 3, "{}", app.ui.status);
    }
    let before = app.document.project();
    let point = project_guide_world(&app, rect, app.document.paths()[0].points[1].position);
    let target = point + egui::vec2(0., 24.);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(point), primary_event(point, true)],
    );
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
    assert!(app.document.project() == before);
    navigation_frame(&mut app, &ctx, vec![primary_event(target, false)]);
    let paths = app.document.paths();
    assert_eq!(paths.len(), 2);
    assert_ne!(
        paths[0].points[1], before.paths[0].points[1],
        "{}",
        app.ui.status
    );
    let a = paths[0].points[1].position;
    let b = paths[1].points[1].position;
    assert!((a.0 + b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5);
    let id = paths[1].id;
    let unlink = path_hud_button(&mut app, &ctx, "Unlink mirrors");
    click(&mut app, &ctx, unlink);
    assert!(app.document.tube_partners(id).is_empty());
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.tube_partners(id).len(), 1);
}

#[test]
fn tube_brush_insert_follows_visible_smoothed_curve() {
    use crate::sculpt::paths::{PathMode, PathPoint};
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let mut path = crate::viewport::paths::PathEditor::new_draft(&app.document, PathMode::Free);
    path.smoothing = 1.;
    path.points = [(-0.72, -0.55), (-0.20, -0.25), (0.32, -0.25), (0.72, -0.58)]
        .map(|(x, y)| PathPoint {
            position: crate::sculpt::Vec3(x, y, 0.),
            normal: crate::sculpt::Vec3(0., 0., 1.),
        })
        .to_vec();
    let visible = path.dense_curve()[24].position;
    assert!((visible.1 - path.points[1].position.1).abs() > 0.02);
    let (id, _) = app
        .document
        .apply_tube(
            path,
            0.015,
            Default::default(),
            crate::sculpt::instances::tube::Profile::Round,
        )
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    navigation_frame(&mut app, &ctx, vec![]);
    let insert = path_hud_button(&mut app, &ctx, "Insert point");
    click(&mut app, &ctx, insert);
    // Selecting a tube and revealing its sidebar actions can resize the canvas.
    // Aim at the visible sample using the layout and camera at insertion time.
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let target = project_guide_world(&app, rect, visible);
    click(&mut app, &ctx, target);
    let points = &app.document.path(id).unwrap().points;
    assert_eq!(points.len(), 5, "{}", app.ui.status);
    assert!(
        (points[2].position - visible).len() < 0.008,
        "target {target:?} in {rect:?}, expected {visible:?}, inserted {:?}",
        points[2].position
    );
}

#[test]
fn tube_corner_handle_snaps_to_a_real_sharp_bend_and_undo_restores_the_fillet() {
    use crate::sculpt::{
        Vec3,
        paths::{PathMode, PathPoint},
    };
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let mut path = crate::viewport::paths::PathEditor::new_draft(&app.document, PathMode::Free);
    path.points = [(-0.65, -0.68), (0., -0.20), (0.65, -0.68)]
        .map(|(x, y)| PathPoint {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    path.smoothing = 1.;
    path.set_corner_rounding(1, 0.22).unwrap();
    let (id, _) = app
        .document
        .apply_tube(
            path,
            0.018,
            Default::default(),
            crate::sculpt::instances::tube::Profile::Round,
        )
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    app.viewport.paths.tool = PathTool::Move;
    app.viewport.paths.selected = Some(1);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let original = app.document.path(id).unwrap().clone();
    let knot = original.points[1];
    let tip = project_guide_world(&app, rect, knot.position);
    let scale = tip.distance(project_guide_world(
        &app,
        rect,
        knot.position + Vec3(0., -1., 0.),
    ));
    let diamond = tip + Vec2::new(0., 22. + original.corner_rounding(1) * scale * 0.5);
    let near_zero = tip + Vec2::new(0., 25.);
    let history = app.document.history_counts();
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(diamond),
            primary_event(diamond, true),
        ],
    );
    assert_eq!(app.viewport.paths.draft.as_ref(), Some(&original));
    navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(near_zero)]);
    let draft = app.viewport.paths.draft.as_ref().unwrap();
    assert_eq!(draft.corner_rounding(1), 0.);
    assert_eq!(draft.smoothing, 0.);
    assert!(draft.dense_curve().contains(&knot));
    navigation_frame(&mut app, &ctx, vec![primary_event(near_zero, false)]);
    assert_eq!(app.document.path(id).unwrap().smoothing, 0.);
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    assert_eq!(app.document.instances().sets.len(), 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.path(id), Some(&original));
}

#[test]
fn tube_corner_sharpen_stops_at_a_fit_without_changing_radius_or_other_corners() {
    use crate::sculpt::{
        Vec3,
        instances::tube::Profile,
        paths::{PathMode, PathPoint},
    };
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let mut draft = crate::viewport::paths::PathEditor::new_draft(&app.document, PathMode::Free);
    draft.points = [(-1., 0.), (0., 0.), (0., 1.), (1., 1.)]
        .map(|(x, y)| PathPoint {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    draft.set_corner_rounding(1, 0.4).unwrap();
    draft.set_corner_rounding(2, 0.4).unwrap();
    let (id, _) = app
        .document
        .apply_tube(draft, 0.08, Default::default(), Profile::Round)
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    let before = app.document.path(id).unwrap().clone();
    let history = app.document.history_counts();
    app.viewport.paths.selected = Some(1);
    app.viewport
        .paths
        .draft
        .as_mut()
        .unwrap()
        .set_sharp_corner(1)
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Save), &ctx);
    let after = app.document.path(id).unwrap();
    assert!(after.corner_rounding(1) < before.corner_rounding(1));
    assert!(after.corner_rounding(1) > 0.);
    assert_eq!(after.corner_rounding(2), before.corner_rounding(2));
    assert_eq!(after.points, before.points);
    assert_eq!(app.document.tube_radius(id), Some(0.08));
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    assert!(app.ui.status.starts_with("Corner sharpened to fit"));
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.path(id), Some(&before));
}

#[test]
fn tube_symmetry_from_app_uses_active_x_and_undoes_in_one_step() {
    use crate::sculpt::{
        Symmetry, Vec3,
        paths::{PathMode, PathPoint},
    };
    let (mut app, ctx, _) = ring_setup();
    app.document
        .set_symmetry(Symmetry {
            enabled: true,
            ..Default::default()
        })
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let mut draft = crate::viewport::paths::PathEditor::new_draft(&app.document, PathMode::Free);
    draft.points = [1., 1.7]
        .map(|x| PathPoint {
            position: Vec3(x, 0., 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    app.viewport.paths.select(draft);
    let history = app.document.history_counts();
    app.dispatch(Command::Path(PathCommand::ApplyTube), &ctx);
    assert_eq!(app.document.paths().len(), 2, "{}", app.ui.status);
    assert_eq!(app.document.paths()[1].points[0].position.0, -1.);
    assert_eq!(app.document.history_counts(), (history.0 + 1, 0));
    assert!(app.ui.status.contains("1 mirrored copy"));
    app.dispatch(Command::Undo, &ctx);
    assert!(app.document.paths().is_empty());
}

#[test]
fn tube_body_selects_its_live_curve_instead_of_starting_a_new_draft() {
    use crate::sculpt::{
        Vec3,
        instances::tube::Profile,
        paths::{PathMode, PathPoint},
    };
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let mut make = |y| {
        let mut path = crate::viewport::paths::PathEditor::new_draft(&app.document, PathMode::Free);
        path.points = [-0.62, 0.62]
            .map(|x| PathPoint {
                position: Vec3(x, y, 1.8),
                normal: Vec3(0., 0., 1.),
            })
            .to_vec();
        app.document
            .apply_tube(path, 0.22, Default::default(), Profile::Round)
            .unwrap()
            .0
    };
    let first = make(0.1);
    let second = make(-0.65);
    app.dispatch(Command::Path(PathCommand::Select(first)), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let body = project_guide_world(&app, rect, Vec3(0., -0.49, 1.8));
    let history = app.document.history_counts();
    click(&mut app, &ctx, body);
    assert_eq!(
        app.viewport.paths.draft.as_ref().map(|path| path.id),
        Some(second),
        "{}",
        app.ui.status
    );
    assert!(!app.viewport.paths.has_unfinished(&app.document));
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn tube_freehand_chart_updates_generated_shape_and_offers_fit_for_tight_bends() {
    use crate::sculpt::instances::{Thickness, ThicknessMode, ThicknessPoint, TwistProfile};
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);

    let point = |t: f32| {
        guide_screen(
            rect,
            -0.7 + 1.4 * t,
            -0.58 + 0.32 * (std::f32::consts::PI * t).sin(),
        )
    };
    let start = point(0.);
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    for i in 1..=36 {
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(point(i as f32 / 36.))],
        );
    }
    navigation_frame(&mut app, &ctx, vec![primary_event(point(1.), false)]);
    let path = app.viewport.paths.draft.clone().unwrap();
    assert!(path.points.len() > 5, "{}", app.ui.status);
    let set = app.document.instances().sets[0].id;
    let before = app.document.instance_placements().unwrap();
    let history = app.document.history_counts().0;
    let apply = |app: &mut App, factor: f32, fit_to_bends| {
        let thickness = Thickness {
            mode: ThicknessMode::Profile,
            points: [0., 0.5, 1.]
                .map(|position| ThicknessPoint {
                    position,
                    factor: if position == 0.5 { factor } else { 1. },
                })
                .to_vec(),
            ..Default::default()
        };
        let mut twist = TwistProfile::default();
        twist.points[1].degrees = 45.;
        app.dispatch(
            Command::Path(PathCommand::SetTubeCurves {
                path: path.id,
                thickness: Box::new(thickness),
                twist: Box::new(twist),
                fit_to_bends,
            }),
            &ctx,
        );
    };
    apply(&mut app, 1.1, false);
    assert_eq!(
        app.document.tube_thickness_at(path.id, 0.5),
        Some(1.1),
        "{}",
        app.ui.status
    );
    let after = app.document.instance_placements().unwrap();
    assert_ne!(after.meshes[&(set, 0)], before.meshes[&(set, 0)]);
    assert_eq!(app.document.history_counts().0, history + 1);

    apply(&mut app, 10., false);
    let notice = app.paths.tube_chart_notice.as_ref().unwrap();
    assert!(notice.offer_fit, "{}", notice.message);
    assert!(notice.message.starts_with("Not applied"));
    assert_eq!(notice.path, path.id);
    assert_eq!(app.document.instance_placements().unwrap(), after);
    assert_eq!(app.document.history_counts().0, history + 1);

    apply(&mut app, 10., true);
    let applied = app.document.tube_thickness_at(path.id, 0.5).unwrap();
    assert!(
        applied > 1.1 && applied < 10.,
        "{}: {applied}",
        app.ui.status
    );
    assert!(app.ui.status.starts_with("Applied. Thickness adjusted"));
    assert_eq!(app.document.path(path.id), Some(&path));
    assert_eq!(app.document.history_counts().0, history + 2);
    assert_ne!(app.document.instance_placements().unwrap(), after);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.instance_placements().unwrap(), after);
}

#[test]
fn path_branch_draft_cancels_without_changing_the_trunk() {
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let release = live_drag(&mut app, &ctx, rect, -0.25, -0.25);
    navigation_frame(&mut app, &ctx, vec![primary_event(release, false)]);
    let initial = app.document.geometry_snapshot();
    let count = app.document.history_counts();
    let trunk = app.document.paths()[0].id;
    app.viewport.paths.selected = Some(0);
    app.dispatch(Command::Path(PathCommand::AddBranch), &ctx);
    // A stale selection must not secretly choose where the branch starts.
    assert!(app.viewport.paths.branch_pick);
    assert!(app.viewport.paths.branch_origin.is_none());
    let anchor = app.document.path(trunk).unwrap().points[0].position;
    let pos = project_guide_world(&app, rect, anchor);
    navigation_frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, pos);
    assert!(app.viewport.paths.branch_origin.is_some());
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().points.len(), 1);
    assert_eq!(app.document.geometry_snapshot(), initial);
    app.dispatch(Command::Path(PathCommand::CancelBranch), &ctx);
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().id, trunk);
    assert_eq!(app.document.geometry_snapshot(), initial);
    assert_eq!(app.document.history_counts(), count);
}

#[test]
fn path_branch_tube_segment_draw_is_one_undo_and_preserves_trunk_recipe() {
    branch_tube_from_segment(false);
}

#[test]
fn path_branch_tube_drag_from_highlight_adds_branch_on_lift() {
    branch_tube_from_segment(true);
}

fn branch_tube_from_segment(drag_from_guide: bool) {
    use crate::sculpt::{
        Vec3,
        instances::{Thickness, tube::Profile},
        paths::{PathBranchAnchor, PathMode, PathPoint},
    };
    let (mut app, ctx, _) = ring_setup();
    app.dispatch(Command::Path(PathCommand::Close), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let mut path = crate::viewport::paths::PathEditor::new_draft(&app.document, PathMode::Free);
    path.points = [-0.65, 0.65]
        .map(|x| PathPoint {
            position: Vec3(x, -0.3, 1.6),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    let (trunk, _) = app
        .document
        .apply_tube(path, 0.08, Thickness::default(), Profile::Round)
        .unwrap();
    app.dispatch(Command::Path(PathCommand::Select(trunk)), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let initial = app.document.geometry_snapshot();
    let count = app.document.history_counts().0;
    let trunk_curve = app.document.path(trunk).unwrap();
    let source_recipe = app.document.instances().sets[0].layout.clone();
    assert!(trunk_curve.points.len() >= 2);
    let a = trunk_curve.points[0].position;
    let b = trunk_curve.points[1].position;
    let junction_pos = project_guide_world(&app, rect, (a + b) * 0.5);
    app.viewport.paths.selected = None;
    let add_branch = path_hud_button(&mut app, &ctx, "Add branch");
    click(&mut app, &ctx, add_branch);
    assert!(app.viewport.paths.branch_pick, "{}", app.ui.status);
    navigation_frame(&mut app, &ctx, vec![]);
    if drag_from_guide {
        navigation_frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(junction_pos),
                primary_event(junction_pos, true),
            ],
        );
    } else {
        click(&mut app, &ctx, junction_pos);
    }
    assert!(
        matches!(app.viewport.paths.branch_origin, Some((id, PathBranchAnchor::Segment { insert_at: 1, .. })) if id == trunk),
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.geometry_snapshot(), initial);
    let end = junction_pos - egui::vec2(0., 110.);
    if drag_from_guide {
        for i in 1..=8 {
            navigation_frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(
                    junction_pos.lerp(end, i as f32 / 8.),
                )],
            );
        }
        assert_eq!(app.viewport.paths.draft.as_ref().unwrap().points.len(), 9);
        navigation_frame(&mut app, &ctx, vec![primary_event(end, false)]);
    } else {
        click(&mut app, &ctx, end);
    }
    assert_eq!(app.document.paths().len(), 2, "{}", app.ui.status);
    assert_eq!(app.document.path(trunk).unwrap().points.len(), 3);
    assert_eq!(app.document.instances().sets.len(), 2);
    assert_eq!(app.document.instances().sets[0].layout, source_recipe);
    assert_eq!(app.document.path_junctions()[0].members.len(), 2);
    assert_eq!(app.document.history_counts().0, count + 1);
    let branch = app.document.paths()[1].id;
    assert_eq!(app.viewport.paths.draft.as_ref().unwrap().id, branch);
    if drag_from_guide {
        let points = &app.document.path(branch).unwrap().points;
        assert!(points.len() <= 3);
        assert_eq!(
            points[0].position,
            app.document.path(trunk).unwrap().points[1].position
        );
        let stem_name = format!("Section 1 · {}", app.document.path(trunk).unwrap().name);
        let picker = path_hud_button(&mut app, &ctx, "Section 2 of 2");
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(picker)]);
        click(&mut app, &ctx, picker);
        let stem_row = path_hud_button(&mut app, &ctx, &stem_name);
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(stem_row)]);
        click(&mut app, &ctx, stem_row);
        assert_eq!(app.viewport.paths.draft.as_ref().unwrap().id, trunk);
        let branch_name = format!("Section 2 · {}", app.document.path(branch).unwrap().name);
        let picker = path_hud_button(&mut app, &ctx, "Section 1 of 2");
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(picker)]);
        click(&mut app, &ctx, picker);
        let branch_row = path_hud_button(&mut app, &ctx, &branch_name);
        navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(branch_row)]);
        click(&mut app, &ctx, branch_row);
        assert_eq!(app.viewport.paths.draft.as_ref().unwrap().id, branch);
    }
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.geometry_snapshot(), initial);
}

#[test]
fn retopo_acceptance_pen_history_and_components() {
    use crate::sculpt::{Geometry, Mesh, Vec3};
    use egui::TouchPhase::{End, Move, Start};
    let mut app = App::default();
    let ctx = egui::Context::default();
    let mut mesh = Mesh::default();
    for x in [-0.405, 0.405] {
        let i = mesh.vertices.len();
        mesh.vertices.extend([
            Vec3(x - 0.4, -0.6, 0.),
            Vec3(x + 0.4, -0.6, 0.),
            Vec3(x + 0.4, 0.6, 0.),
            Vec3(x - 0.4, 0.6, 0.),
        ]);
        mesh.triangles
            .extend([[i, i + 1, i + 2], [i, i + 2, i + 3]]);
        mesh.mask.extend([0.; 4]);
    }
    app.document.replace_geometry(Geometry::new(mesh)).unwrap();
    app.camera = Default::default();
    let before = app.document.geometry_snapshot();
    app.dispatch(Command::Path(PathCommand::ActivateTopology), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    navigation_frame(&mut app, &ctx, vec![]);
    let at = |x, y| rect.center() + Vec2::new(x, y);
    let mut pen = crate::tablet::pen::PenInput::default();
    let mut drag = |app: &mut App, a: Pos2, b: Pos2, modifiers: egui::Modifiers| {
        for (phase, pos) in [(Start, a), (Move, a.lerp(b, 0.5)), (Move, b), (End, b)] {
            let mut input = egui::RawInput {
                modifiers,
                events: vec![egui::Event::Touch {
                    device_id: egui::TouchDeviceId(1),
                    id: egui::TouchId(2),
                    phase,
                    pos,
                    force: Some(0.7),
                }],
                ..Default::default()
            };
            pen.route(&mut input, |id| id == 2);
            navigation_frame_with_modifiers(app, &ctx, input.events, modifiers);
        }
    };
    let draw = egui::Modifiers::NONE;
    for y in [-60., 60.] {
        drag(&mut app, at(-174., y), at(-4., y), draw)
    }
    let lines = |app: &App| {
        app.viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .recipe
            .lines
            .clone()
    };
    let parallel = lines(&app);
    assert_eq!(parallel.len(), 2);
    drag(&mut app, at(4., 60.), at(115., 60.), draw);
    assert_eq!(lines(&app), parallel);
    drag(&mut app, at(-4., 60.), at(-174., 60.), draw);
    assert_eq!(lines(&app), parallel);
    for x in [-145., -35.] {
        drag(&mut app, at(x, -95.), at(x, 95.), draw)
    }
    let check = |app: &App| {
        app.viewport
            .paths
            .topology
            .as_ref()
            .unwrap()
            .mesh(&app.document)
            .unwrap()
    };
    assert_eq!(check(&app).quads.len(), 1);
    drag(&mut app, at(-90., -56.), at(-90., 56.), draw);
    assert_eq!(check(&app).quads.len(), 2);
    drag(
        &mut app,
        at(-145., 60.),
        at(-145., 60.),
        egui::Modifiers::ALT,
    );
    assert_eq!(check(&app).quads.len(), 1);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(check(&app).quads.len(), 2);
    assert_eq!(app.document.geometry_snapshot(), before);
    app.dispatch(Command::Path(PathCommand::GenerateTopology), &ctx);
    assert_eq!(app.document.model_count(), 2, "{}", app.ui.status);
    let project: crate::sculpt::Project =
        serde_json::from_str(&serde_json::to_string(&app.document.project()).unwrap()).unwrap();
    project.validate().unwrap();
    assert_eq!(project.mesh.quads.len(), 2);
    assert_eq!(project.submodels[0].mesh, before.mesh);
    assert!(project.submodels[0].metadata.topology_drawing.is_some());
    app.dispatch(Command::Undo, &ctx);
    assert!(app.viewport.paths.topology.as_ref().unwrap().changed());
    app.dispatch(Command::Path(PathCommand::KeepTopology), &ctx);
    assert!(app.document.topology_drawing().unwrap().is_some());
    let mut changed = app.document.project();
    changed.mesh.vertices[0].2 += 0.1;
    app.document
        .replace_project(changed, "edited.clay")
        .unwrap();
    assert!(app.document.topology_drawing().is_err());
}

#[test]
fn tube_freehand_density_is_independent_of_event_rate() {
    for steps in [8, 104] {
        let (mut app, ctx, _) = ring_setup();
        app.dispatch(Command::Path(PathCommand::Close), &ctx);
        app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
        let rect = navigation_frame(&mut app, &ctx, vec![]);
        let start = rect.center() - Vec2::new(180., 208.);
        navigation_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        for i in 1..=steps {
            let point = start + Vec2::new(0., 416. * i as f32 / steps as f32);
            navigation_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(point)]);
        }
        navigation_frame(&mut app, &ctx, vec![]);
        let raw = app.viewport.paths.draft.clone().unwrap();
        assert_eq!(raw.points.len(), if steps == 8 { 9 } else { 35 });
        let preview = app
            .viewport
            .paths
            .tube
            .as_ref()
            .unwrap()
            .preview_meshes()
            .to_vec();
        assert_eq!(preview.len(), 1);
        navigation_frame(
            &mut app,
            &ctx,
            vec![primary_event(start + Vec2::new(0., 416.), false)],
        );
        assert_eq!(app.document.paths().len(), 1, "{}", app.ui.status);
        let saved = &app.document.paths()[0];
        assert_eq!(saved.points.len(), 3);
        assert_eq!(saved.points.first(), raw.points.first());
        assert_eq!(saved.points.last(), raw.points.last());
        let placements = app.document.instance_placements().unwrap();
        let mesh = placements.meshes.values().next().unwrap();
        assert_eq!(mesh.vertices, preview[0].vertices);
        assert_eq!(mesh.triangles, preview[0].triangles);
        let project = app.document.project();
        app.dispatch(Command::Undo, &ctx);
        assert!(app.document.paths().is_empty());
        app.dispatch(Command::Redo, &ctx);
        assert!(project == app.document.project());
    }
}

#[test]
fn tube_freehand_curved_detail_preserves_the_sampled_guide() {
    use crate::sculpt::{
        Vec3,
        instances::tube::{FreehandDetail::*, prepare_freehand},
        paths::PathMode,
    };
    let app = App::default();
    let mut source = crate::viewport::paths::PathEditor::new_draft(&app.document, PathMode::Free);
    source.smoothing = 1.;
    source.target = 1;
    source.points = (0..=64)
        .map(|i| {
            let x = i as f32 / 64.;
            PathPoint {
                position: Vec3(4. * x, 0.3 * (x * std::f32::consts::TAU).sin(), 0.),
                normal: Vec3(0., 0., 1.),
            }
        })
        .collect();
    let reduce =
        |path, detail| prepare_freehand(path, 0.08, &Default::default(), detail, false, None);
    assert!(reduce(&source, Off).is_none());
    let mut counts = Vec::new();
    for (detail, error) in [(Fine, 0.0016), (Balanced, 0.004), (Fewer, 0.0096)] {
        let mut result = reduce(&source, detail).unwrap();
        assert_eq!(result.points.first(), source.points.first());
        assert_eq!(result.points.last(), source.points.last());
        counts.push(result.points.len());
        let mut raw = source.clone();
        raw.id = 1;
        result.id = 1;
        let samples = |path: &crate::sculpt::paths::SurfacePath| {
            let length = path.sample(0.01).unwrap().last().unwrap().distance;
            path.sample(length / 511.5).unwrap()
        };
        let a = samples(&raw);
        let b = samples(&result);
        assert_eq!(a.len(), b.len());
        let deviation = a
            .iter()
            .zip(b)
            .map(|(a, b)| (a.position - b.position).len())
            .fold(0.0_f32, f32::max);
        eprintln!(
            "{detail:?}: {} controls, max deviation {deviation}",
            result.points.len()
        );
        assert!(deviation <= error, "{detail:?} {deviation}");
    }
    assert!(counts[0] > counts[2] && counts[0] < 65, "{counts:?}");
}
