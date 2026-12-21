use super::*;
use crate::sculpt::{
    Alpha, Brush, Kind, StrokeMode,
    alpha::{Asset, Stencil},
};
fn asset() -> Asset {
    Asset {
        name: "Test alpha".into(),
        category: "Tests".into(),
        image: Alpha::Image {
            width: 2,
            height: 2,
            pixels: vec![0., 1., 0., 1.].into(),
        },
    }
}
#[test]
fn alpha_import_preview_is_private_cancellable_and_blocks_viewport_edits() {
    let dir = std::env::temp_dir().join(format!("clay-alpha-app-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("alpha.png");
    crate::persistence::save_alpha(path.to_str().unwrap(), &asset().image).unwrap();
    let mut app = App::default();
    let ctx = egui::Context::default();
    let before = app.document.project();
    let history = app.document.history_counts();
    app.ui.alpha_path = path.to_string_lossy().into();
    app.dispatch(Command::Action(Action::LoadAlpha), &ctx);
    app.dispatch(
        Command::AcceptProjectFile(crate::command::FileAcceptance::Choose),
        &ctx,
    );
    assert!(app.ui.alphas.draft.is_some());
    assert!(app.document.project() == before);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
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
            rect.center() + Vec2::new(40., 0.),
        )],
    );
    navigation_frame(&mut app, &ctx, vec![primary_event(rect.center(), false)]);
    assert!(app.document.project() == before);
    assert_eq!(app.document.history_counts(), history);
    // Modal Escape discards the draft, and has no persistent side effects.
    let _ = ctx.run(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        },
        |ctx| {
            assert!(app.ui.alpha_popup(ctx).is_none());
        },
    );
    assert!(app.ui.alphas.draft.is_none());
    assert!(!app.document.is_dirty());
    app.dispatch(Command::SaveAlpha(None, asset()), &ctx);
    app.dispatch(Command::UseAlpha(0, 0), &ctx);
    app.dispatch(Command::UseAlpha(0, 1), &ctx);
    assert_eq!(app.document.brushes()[0].alpha, asset().image);
    assert_eq!(app.document.brushes()[1].alpha, asset().image);
    app.ui.alphas.export_path = path.to_string_lossy().into();
    let original = std::fs::read(&path).unwrap();
    app.dispatch(Command::ExportAlpha(0, false), &ctx);
    assert!(app.ui.alphas.overwrite.is_some());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn alpha_stencil_stamp_escape_and_attachment_escape_leave_geometry_untouched() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.dispatch(Command::SetStencil(Some(Stencil::new(asset()))), &ctx);
    let mut brush = Brush::new(Kind::Standard);
    brush.stroke_mode = StrokeMode::DragRect;
    app.document.update_brush(0, brush).unwrap();
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    let center = rect.center();
    app.document.mark_saved("test.clay");
    let before = app.document.project();
    let history = app.document.history_counts();
    let escape = || egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    navigation_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(center),
            primary_event(center, true),
        ],
    );
    navigation_frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(center + Vec2::new(80., 0.))],
    );
    navigation_frame(&mut app, &ctx, vec![escape()]);
    navigation_frame(
        &mut app,
        &ctx,
        vec![primary_event(center + Vec2::new(80., 0.), false)],
    );
    assert!(app.document.project() == before);
    assert_eq!(app.document.history_counts(), history);
    assert!(!app.document.is_dirty());
    app.dispatch(Command::AttachStencil, &ctx);
    navigation_frame(&mut app, &ctx, vec![escape()]);
    assert!(!app.viewport.session.attach_stencil);
    assert!(app.document.project() == before);
    for action in [
        Action::ToggleStencil,
        Action::AttachStencil,
        Action::RemoveStencil,
    ] {
        assert!(app.ui.action_enabled(&action, &app.document));
        assert!(Action::ALL.contains(&action));
    }
    app.execute_action(Action::ToggleStencil, &ctx);
    assert!(!app.document.stencil().unwrap().enabled);
    app.execute_action(Action::RemoveStencil, &ctx);
    assert!(app.document.stencil().is_none());
    assert!(!app.ui.action_enabled(&Action::AttachStencil, &app.document));
}

#[test]
fn stencil_controls_move_resize_rotate_cancel_without_sculpting() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.dispatch(Command::SetStencil(Some(Stencil::new(asset()))), &ctx);
    let rect = navigation_frame(&mut app, &ctx, vec![]);
    navigation_frame(&mut app, &ctx, vec![]);
    let unit = rect.width().min(rect.height());
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let drag = |app: &mut App, start: Pos2, end: Pos2, cancel: bool| {
        navigation_frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        navigation_frame(app, &ctx, vec![egui::Event::PointerMoved(end)]);
        if cancel {
            navigation_frame(
                app,
                &ctx,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
            );
        }
        navigation_frame(
            app,
            &ctx,
            vec![primary_event(end, false), egui::Event::PointerGone],
        );
    };
    let move_handle = rect.center() + Vec2::new(0., -unit * 0.25 - 19.);
    app.document.mark_saved("stencil-controls.clay");
    drag(
        &mut app,
        move_handle,
        move_handle + Vec2::new(35., 25.),
        true,
    );
    assert_eq!(app.document.stencil().unwrap().position, [0.; 2]);
    assert!(!app.document.is_dirty());
    drag(
        &mut app,
        move_handle,
        move_handle + Vec2::new(35., 25.),
        false,
    );
    let stencil = app.document.stencil().unwrap();
    assert!((stencil.position[0] - 35. / unit).abs() < 1e-5);
    assert!((stencil.position[1] + 25. / unit).abs() < 1e-5);
    let center = rect.center() + Vec2::new(35., 25.);
    let corner = center + Vec2::splat(unit * 0.25);
    drag(&mut app, corner, center + (corner - center) * 1.3, false);
    assert!((app.document.stencil().unwrap().size[0] - 0.65).abs() < 1e-5);
    assert!((app.document.stencil().unwrap().size[1] - 0.65).abs() < 1e-5);
    let radius = unit * 0.325 + 49.;
    drag(
        &mut app,
        center - Vec2::new(0., radius),
        center - Vec2::new(radius, 0.),
        false,
    );
    assert!((app.document.stencil().unwrap().rotation - 90.).abs() < 1e-4);
    assert!(app.document.geometry_snapshot() == before);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
fn tube_alpha_silhouette_import_uses_transparency_then_opaque_grayscale() {
    use crate::command::{AssetKind, PathCommand};
    let dir = std::env::temp_dir().join(format!("clay-tube-silhouette-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let transparent = dir.join("black shape.png");
    let opaque = dir.join("grayscale shape.png");
    image::RgbaImage::from_fn(4, 4, |x, y| {
        if x == 1 || (y == 2 && x == 2) {
            image::Rgba([0, 0, 0, 255])
        } else {
            image::Rgba([220, 0, 0, 0])
        }
    })
    .save(&transparent)
    .unwrap();
    image::GrayImage::from_fn(4, 4, |x, y| {
        image::Luma([if x == 1 || (y == 2 && x == 2) { 255 } else { 0 }])
    })
    .save(&opaque)
    .unwrap();

    let mut app = App::default();
    let ctx = egui::Context::default();
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let before = app.document.history_counts();
    app.ui.alpha_path = transparent.to_string_lossy().into();
    app.dispatch(Command::BrowseAsset(AssetKind::TubeSilhouette(None)), &ctx);
    assert!(app.ui.file_picker.is_some(), "{}", app.ui.status);
    app.dispatch(
        Command::AcceptProjectFile(crate::command::FileAcceptance::Choose),
        &ctx,
    );
    assert!(app.ui.file_picker.is_none(), "{}", app.ui.status);
    let selected = &app.viewport.paths.tube.as_ref().unwrap().profile;
    assert_eq!(selected.label(), "black shape");
    let source = selected.asset().unwrap();
    assert_eq!(app.document.history_counts(), before);

    let grayscale = crate::persistence::load_tube_silhouette(opaque.to_str().unwrap()).unwrap();
    let label =
        crate::sculpt::instances::tube::alpha_source("grayscale shape", &grayscale).unwrap();
    assert_eq!(label.asset().unwrap().mesh, source.mesh);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn tube_alpha_library_modal_and_selection_do_not_change_brush_alpha() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            instances::{Thickness, tube},
            paths::{PathMode, PathPoint},
        },
        viewport::paths::PathEditor,
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    let brush_alphas: Vec<_> = app
        .document
        .brushes()
        .iter()
        .map(|b| b.alpha.clone())
        .collect();
    let original_selection = app.ui.alphas.selected;
    let mut path = PathEditor::new_draft(&app.document, PathMode::Free);
    path.points = [Vec3(-0.5, 0., 0.), Vec3(0.5, 0., 0.)]
        .into_iter()
        .map(|position| PathPoint {
            position,
            normal: Vec3(0., 0., 1.),
        })
        .collect();
    let (id, _) = app
        .document
        .apply_tube(path, 0.035, Thickness::default(), tube::Profile::Round)
        .unwrap();
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    assert_eq!(app.viewport.paths.draft.as_ref().map(|p| p.id), Some(id));
    let before = app.document.history_counts();

    app.viewport
        .paths
        .tube
        .as_mut()
        .unwrap()
        .browse_alpha_library = Some(id);
    app.commit_path_gesture(&ctx);
    assert!(app.ui.alphas.tube_picker_open());
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.history_counts(), before);
    let mut result = None;
    for events in [
        vec![],
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    ] {
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                result = app.ui.tube_alpha_popup(ctx, &app.document);
            },
        );
        assert!(result.is_none());
    }
    assert!(!app.ui.alphas.tube_picker_open());
    assert_eq!(app.document.tube_profile(id), Some(tube::Profile::Round));
    let example = Alpha::Image {
        width: 3,
        height: 3,
        pixels: vec![1., 0., 0., 1., 0., 0., 1., 1., 1.].into(),
    };
    let profile = tube::alpha_source("Example library alpha", &example).unwrap();
    app.dispatch(Command::ChooseTubeAlpha(Some(id), profile), &ctx);
    assert_eq!(
        app.document.tube_profile_label(id),
        Some("Example library alpha"),
        "{}",
        app.ui.status
    );
    assert_eq!(app.document.history_counts(), (before.0 + 1, 0));
    assert_eq!(app.ui.alphas.selected, original_selection);
    assert_eq!(
        app.document
            .brushes()
            .iter()
            .map(|b| b.alpha.clone())
            .collect::<Vec<_>>(),
        brush_alphas
    );
}
