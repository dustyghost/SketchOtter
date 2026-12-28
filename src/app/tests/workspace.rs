//! End-to-end checks for the first sculpt workspace and compact project access.
use super::*;

fn frame(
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

fn text_point(output: &egui::FullOutput, label: &str) -> Pos2 {
    fn find(shape: &egui::Shape, clip: egui::Rect, label: &str) -> Option<Pos2> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                let point = text.pos + text.galley.size() * 0.5;
                clip.contains(point).then_some(point)
            }
            egui::Shape::Vec(shapes) => shapes
                .iter()
                .rev()
                .find_map(|shape| find(shape, clip, label)),
            _ => None,
        }
    }
    output
        .shapes
        .iter()
        .rev()
        .find_map(|shape| find(&shape.shape, shape.clip_rect, label))
        .unwrap_or_else(|| panic!("Missing visible control: {label}"))
}

fn pointer(pos: Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

fn escape(app: &mut App, ctx: &egui::Context, size: Vec2) {
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            size,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    frame(app, ctx, size, vec![]);
}

#[test]
fn compact_workspace_keeps_project_search_and_undo_reachable() {
    for (size, compact, scale) in [
        (Vec2::new(1280., 900.), false, 1.),
        (Vec2::new(800., 720.), true, 1.),
        (Vec2::new(640., 480.), true, 1.),
        // Same logical area at higher pixel density, plus a smaller logical
        // viewport equivalent to scaling a fixed-size physical window.
        (Vec2::new(800., 720.), true, 1.5),
        (Vec2::new(640., 480.), true, 1.5),
    ] {
        eprintln!("Workspace case: logical {size:?}, compact {compact}, pixels per point {scale}");
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        ctx.style_mut(|style| style.animation_time = 0.);
        let mut app = App::default();
        app.ui.preferences.compact_toolbar = compact;
        for _ in 0..4 {
            frame(&mut app, &ctx, size, vec![]);
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        for label in ["Project", "Save", "Undo", "Redo", "Search…", "Zen mode"] {
            let point = text_point(&output, label);
            assert!(
                egui::Rect::from_min_size(Pos2::ZERO, size).contains(point),
                "{label} is outside the window"
            );
        }
        text_point(
            &output,
            if compact {
                "Workspace: Default"
            } else {
                "Workspace…"
            },
        );
        let point = text_point(&output, "Project");
        for pressed in [true, false] {
            frame(&mut app, &ctx, size, pointer(point, pressed));
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        for label in ["New sphere", "Open…", "Save as…", "Import", "Export"] {
            text_point(&output, label);
        }
        assert!(
            !app.document.is_dirty(),
            "Browsing controls must not modify the sculpt"
        );
        escape(&mut app, &ctx, size);
        assert!(!egui::Popup::is_any_open(&ctx));
        assert!(app.ui.file_picker.is_none());
        let output = frame(&mut app, &ctx, size, vec![]);
        let search = text_point(&output, "Search…");
        assert!((search.y - text_point(&output, "Project").y).abs() <= 12.);
        for pressed in [true, false] {
            frame(&mut app, &ctx, size, pointer(search, pressed));
        }
        assert!(!app.ui.search_open(), "clicking focuses the header field");
        frame(
            &mut app,
            &ctx,
            size,
            vec![egui::Event::Text("viewport background".into())],
        );
        assert!(
            app.ui.search_open(),
            "Search opens at {size:?}, scale {scale}"
        );
        // egui performs an initial invisible sizing pass for a newly opened modal.
        for _ in 0..3 {
            frame(&mut app, &ctx, size, vec![]);
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        text_point(&output, "Close");
        text_point(&output, "viewport background");
        text_point(&output, "Viewport background");
        escape(&mut app, &ctx, size);
        assert!(!app.ui.search_open());
    }
}

#[test]
fn short_workspace_keeps_two_toolbar_rows_and_one_help_strip() {
    for (size, scale) in [
        (Vec2::new(640., 480.), 1.),
        (Vec2::new(640., 480.), 1.5),
        (Vec2::new(800., 480.), 1.),
    ] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        ctx.style_mut(|style| style.animation_time = 0.);
        let mut app = App::default();
        for _ in 0..4 {
            frame(&mut app, &ctx, size, vec![]);
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        let first = text_point(&output, "Project");
        let second = text_point(&output, "Undo");
        for label in [
            "Save",
            "Search…",
            "Workspace: Default",
            "Panels",
            "Zen mode",
        ] {
            assert!(
                (text_point(&output, label).y - first.y).abs() <= 12.,
                "{label} must stay in the first row"
            );
        }
        for label in ["Redo", "Modeling", "View", "More tools"] {
            assert!(
                (text_point(&output, label).y - second.y).abs() <= 12.,
                "{label} must stay in the second row"
            );
        }
        let clay = app.ui.viewport_menu.viewport_rect.unwrap();
        assert!(
            clay.top() < 112. && clay.height() > 330.,
            "idle chrome must leave room for sculpting at {scale}×: {clay:?}"
        );
        for pressed in [true, false] {
            frame(&mut app, &ctx, size, pointer(first, pressed));
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        text_point(&output, "sculpt.clay · Not saved");
        escape(&mut app, &ctx, size);
        let output = frame(&mut app, &ctx, size, vec![]);
        let more = text_point(&output, "More tools");
        for pressed in [true, false] {
            frame(&mut app, &ctx, size, pointer(more, pressed));
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        for label in [
            "Symmetry",
            "Edit",
            "Settings",
            "Tool controls",
            "Rendered view",
        ] {
            text_point(&output, label);
        }
        escape(&mut app, &ctx, size);
        let output = frame(&mut app, &ctx, size, vec![]);
        let help = text_point(&output, "Help");
        for pressed in [true, false] {
            frame(&mut app, &ctx, size, pointer(help, pressed));
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        text_point(
            &output,
            "Drag to apply the sculpting brush along the surface.",
        );
        escape(&mut app, &ctx, size);

        app.ui.status = "Repair could not seal this opening.".into();
        let output = frame(&mut app, &ctx, size, vec![]);
        text_point(&output, "Repair could not seal this opening.");
        assert!(
            !app.document.is_dirty(),
            "browsing must not touch the scene"
        );
    }
}

#[test]
fn compact_workspace_keeps_a_search_button_when_the_header_field_would_not_fit() {
    let size = Vec2::new(520., 480.);
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    let mut app = App::default();
    for _ in 0..4 {
        frame(&mut app, &ctx, size, vec![]);
    }
    let rect = ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("icon_button", "Search SketchOtter"))))
        .expect("very narrow header has a search button");
    for pressed in [true, false] {
        frame(&mut app, &ctx, size, pointer(rect.center(), pressed));
    }
    assert!(app.ui.search_open());
}

#[test]
fn compact_workspaces_identify_actual_panels_and_keep_the_open_tube_inspector() {
    use crate::{
        command::PathCommand,
        preferences::{Dock, Tool},
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    let size = Vec2::new(800., 720.);
    let settle = |app: &mut App| {
        for _ in 0..3 {
            frame(app, &ctx, size, vec![]);
        }
        frame(app, &ctx, size, vec![])
    };
    let click = |app: &mut App, position| {
        for pressed in [true, false] {
            frame(app, &ctx, size, pointer(position, pressed));
        }
    };
    let move_brush = |app: &mut App, dock: Dock| {
        app.ui
            .preferences
            .panels
            .iter_mut()
            .find(|panel| panel.tool == Tool::Brush)
            .unwrap()
            .dock = dock;
    };
    for panel in &mut app.ui.preferences.panels {
        panel.dock = match panel.tool {
            Tool::Brush => Dock::Left,
            Tool::Submodels => Dock::Right,
            _ => Dock::Hidden,
        };
    }

    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let output = settle(&mut app);
    assert_eq!(app.ui.narrow_panel, Some(Dock::Left));
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    assert!(text_point(&output, "Tube settings").x < viewport.left());

    // A deliberate workspace re-dock preserves visibility without reactivating Tube.
    move_brush(&mut app, Dock::Right);
    let output = settle(&mut app);
    assert_eq!(app.ui.narrow_panel, Some(Dock::Right));
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    assert!(text_point(&output, "Tube settings").x > viewport.right());

    click(&mut app, text_point(&output, "Panels"));
    let menu = settle(&mut app);
    let right = text_point(&menu, "Right sidebar");
    let contents = text_point(&menu, "Brush settings · Submodels");
    assert!(contents.y > right.y);
    click(&mut app, text_point(&menu, "Hide panels"));
    assert_eq!(app.ui.narrow_panel, None);

    // Explicitly hiding the side wins over a later change in placement.
    move_brush(&mut app, Dock::Left);
    let output = settle(&mut app);
    assert_eq!(app.ui.narrow_panel, None);
    click(&mut app, text_point(&output, "Panels"));
    let menu = settle(&mut app);
    click(&mut app, text_point(&menu, "Left sidebar"));
    let output = settle(&mut app);
    assert_eq!(app.ui.narrow_panel, Some(Dock::Left));
    let viewport = app.ui.viewport_menu.viewport_rect.unwrap();
    assert!(text_point(&output, "Tube settings").x < viewport.left());
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "interactive workspace captures; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn discoverable_workspace_offscreen_review() {
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    for (dimensions, compact, name) in [
        ([1280, 900], false, "workspace-standard"),
        ([800, 720], true, "workspace-compact"),
        ([640, 480], true, "workspace-small"),
    ] {
        let size = Vec2::new(dimensions[0] as f32, dimensions[1] as f32);
        let mut capture = crate::viewport::UiCapture::new(dimensions);
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        let mut app = App::default();
        app.ui.preferences.compact_toolbar = compact;
        app.camera.zoom = 0.6;
        app.viewport.initialize_renderer(&capture.state).unwrap();
        let mut output = frame(&mut app, &ctx, size, vec![]);
        for _ in 0..2 {
            capture.render(&ctx, output);
            output = frame(&mut app, &ctx, size, vec![]);
        }
        let rgba = capture.render(&ctx, output.clone());
        capture.save(directory.join(format!("{name}.png")), &rgba);
        let point = text_point(&output, "Project");
        for pressed in [true, false] {
            let output = frame(&mut app, &ctx, size, pointer(point, pressed));
            capture.render(&ctx, output);
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        let rgba = capture.render(&ctx, output);
        capture.save(directory.join(format!("{name}-project.png")), &rgba);
        // Escape dismisses Project even when its popup covers the viewport centre.
        escape(&mut app, &ctx, size);
        assert!(!egui::Popup::is_any_open(&ctx));
        assert!(app.ui.file_picker.is_none());
        let output = frame(&mut app, &ctx, size, vec![]);
        capture.render(&ctx, output);
        let point = app.ui.viewport_menu.viewport_rect.unwrap().center();
        if !compact {
            let before = app.document.geometry_snapshot();
            let start = point - Vec2::new(30., 0.);
            let output = frame(&mut app, &ctx, size, pointer(start, true));
            capture.render(&ctx, output);
            for step in 1..=12 {
                let output = frame(
                    &mut app,
                    &ctx,
                    size,
                    vec![egui::Event::PointerMoved(
                        start + Vec2::new(step as f32 * 5., 0.),
                    )],
                );
                capture.render(&ctx, output);
            }
            let output = frame(
                &mut app,
                &ctx,
                size,
                pointer(start + Vec2::new(60., 0.), false),
            );
            capture.render(&ctx, output);
            assert_ne!(
                app.document.geometry_snapshot(),
                before,
                "The first sculpt gesture should change the sphere"
            );
            let sculpt = app.document.geometry_snapshot();
            let output = frame(&mut app, &ctx, size, vec![]);
            let undo = text_point(&output, "Undo");
            capture.render(&ctx, output);
            for pressed in [true, false] {
                let output = frame(&mut app, &ctx, size, pointer(undo, pressed));
                capture.render(&ctx, output);
            }
            assert_eq!(app.document.geometry_snapshot(), before);
            app.dispatch(Command::Action(Action::Redo), &ctx);
            assert_eq!(app.document.geometry_snapshot(), sculpt);
            let path = directory.join("workspace-first-sculpt.clay");
            app.ui.path = path.to_string_lossy().into_owned();
            let output = frame(&mut app, &ctx, size, vec![]);
            let save = text_point(&output, "Save");
            capture.render(&ctx, output);
            for pressed in [true, false] {
                let output = frame(&mut app, &ctx, size, pointer(save, pressed));
                capture.render(&ctx, output);
            }
            assert!(app.ui.file_picker.is_some());
            app.dispatch(
                Command::AcceptProjectFile(crate::command::FileAcceptance::ConfirmOverwrite),
                &ctx,
            );
            assert!(path.exists());
            app.dispatch(Command::Action(Action::New), &ctx);
            app.ui.path = path.to_string_lossy().into_owned();
            app.dispatch(Command::Action(Action::Open), &ctx);
            app.dispatch(
                Command::AcceptProjectFile(crate::command::FileAcceptance::Choose),
                &ctx,
            );
            assert_eq!(app.document.geometry_snapshot(), sculpt);
            let output = frame(&mut app, &ctx, size, vec![]);
            let rgba = capture.render(&ctx, output);
            capture.save(directory.join("workspace-first-sculpt-reopened.png"), &rgba);
        }
        if compact {
            let output = frame(&mut app, &ctx, size, vec![]);
            let search = text_point(&output, "Search…");
            capture.render(&ctx, output);
            for pressed in [true, false] {
                let output = frame(&mut app, &ctx, size, pointer(search, pressed));
                capture.render(&ctx, output);
            }
            let output = frame(&mut app, &ctx, size, vec![egui::Event::Text("cut".into())]);
            capture.render(&ctx, output);
            assert!(app.ui.search_open(), "Typing opens Search at {size:?}");
            for _ in 0..3 {
                let output = frame(&mut app, &ctx, size, vec![]);
                capture.render(&ctx, output);
            }
            let output = frame(&mut app, &ctx, size, vec![]);
            let rgba = capture.render(&ctx, output.clone());
            capture.save(directory.join(format!("{name}-search-cut.png")), &rgba);
            let close = text_point(&output, "Close");
            for pressed in [true, false] {
                let output = frame(&mut app, &ctx, size, pointer(close, pressed));
                capture.render(&ctx, output);
            }
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        let zen = text_point(&output, "Zen mode");
        capture.render(&ctx, output);
        for pressed in [true, false] {
            let output = frame(&mut app, &ctx, size, pointer(zen, pressed));
            capture.render(&ctx, output);
        }
        let output = frame(&mut app, &ctx, size, vec![]);
        assert!(app.ui.zen_mode);
        text_point(&output, "Exit Zen mode");
        text_point(&output, "Search…");
        let rgba = capture.render(&ctx, output);
        capture.save(directory.join(format!("{name}-zen.png")), &rgba);
        app.viewport.destroy_renderer();
    }
}

#[test]
fn workspace_interface_restored_quick_panel_docks_at_desktop_scales() {
    use crate::preferences::{Appearance, BuiltinMenu, Dock};
    use crate::ui::context_menu::ViewportMenuContext;
    for (scale, appearance) in [
        (1., Appearance::default()),
        (1.5, Appearance::light()),
        (2., Appearance::warm()),
    ] {
        let mut app = App::default();
        let ctx = egui::Context::default();
        let history = app.document.history_counts();
        app.ui.preferences.appearance = appearance;
        app.ui.preferences.quick_panel = Some((ViewportMenuContext::Modeling, [1800., 1000.]));
        #[cfg(target_os = "linux")]
        let mut capture = std::env::var_os("CLAY_WORKFLOW_CAPTURES").map(|dir| {
            let capture = crate::viewport::UiCapture::new([640, 480]);
            app.viewport.initialize_renderer(&capture.state).unwrap();
            (capture, std::path::PathBuf::from(dir))
        });
        let run = &mut |app: &mut App, events, save: bool| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(640., 480.) / scale,
                )),
                events,
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let output = ctx.run(input, |ctx| app.workspace_ui(ctx));
            assert_eq!(output.pixels_per_point, scale);
            #[cfg(target_os = "linux")]
            if let Some((capture, dir)) = &mut capture {
                let rgba = capture.render(&ctx, output);
                if save {
                    capture.save(dir.join(format!("workspace-{}.png", scale * 100.)), &rgba);
                }
            }
            #[cfg(not(target_os = "linux"))]
            let _ = save;
        };
        for step in 0..6 {
            run(&mut app, vec![], step == 5);
        }
        assert!(app.ui.viewport_menu.pinned);
        let dock = ctx
            .data(|d| {
                d.get_temp::<egui::Rect>(egui::Id::new(("icon_button", "Make collapsible on left")))
            })
            .unwrap();
        assert!(ctx.content_rect().contains_rect(dock), "{scale} {dock:?}");
        for pressed in [true, false] {
            run(&mut app, pointer(dock.center(), pressed), false);
        }
        assert_eq!(app.ui.preferences.quick_panel, None);
        assert!(
            app.ui
                .preferences
                .menu_sections
                .iter()
                .any(|s| s.menu == BuiltinMenu::Modeling && s.dock == Dock::Left && s.open)
        );
        assert_eq!(app.document.history_counts(), history);
    }
}

#[test]
fn workspace_interface_zen_and_modal_dismissal_preserve_the_saved_pin() {
    use crate::ui::context_menu::ViewportMenuContext as Menu;
    let mut app = App::default();
    let ctx = egui::Context::default();
    let size = Vec2::new(900., 720.);
    app.ui.preferences.quick_panel = Some((Menu::Modeling, [20., 30.]));
    for _ in 0..3 {
        frame(&mut app, &ctx, size, vec![]);
    }
    let saved = app.ui.preferences.quick_panel;
    app.ui.set_zen_mode(true);
    app.open_quick_menu(&ctx, Action::TransformMenu);
    assert_eq!(app.ui.viewport_menu.context, Some(Menu::Transform));
    escape(&mut app, &ctx, size);
    assert_eq!(app.ui.preferences.quick_panel, saved);
    app.ui.set_zen_mode(false);
    frame(&mut app, &ctx, size, vec![]);
    assert_eq!(app.ui.viewport_menu.context, Some(Menu::Modeling));
    app.ui.about_open = true;
    frame(&mut app, &ctx, size, vec![]);
    assert!(app.ui.viewport_menu.rect.is_none());
    escape(&mut app, &ctx, size);
    assert_eq!(app.ui.preferences.quick_panel, saved);
}

#[test]
fn workspace_interface_escape_closes_the_popup_before_the_surface_preview() {
    let (mut app, ctx) = setup_projection();
    let size = Vec2::new(1440., 1000.);
    app.dispatch(Command::OpenProjection, &ctx);
    for _ in 0..3 {
        frame(&mut app, &ctx, size, vec![]);
    }
    let output = frame(&mut app, &ctx, size, vec![]);
    let pos = text_point(&output, "Tool controls");
    for pressed in [true, false] {
        frame(&mut app, &ctx, size, pointer(pos, pressed));
    }
    assert!(egui::Popup::is_any_open(&ctx));
    escape(&mut app, &ctx, size);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(app.ui.projection.open);
    escape(&mut app, &ctx, size);
    assert!(!app.ui.projection.open);
}

#[test]
fn workspace_interface_short_display_does_not_overwrite_shelf_height() {
    let ctx = egui::Context::default();
    let mut app = App::default();
    app.ui.preferences.menus[0].placement = crate::preferences::Placement::Top;
    app.ui.preferences.menus[0].items.clear();
    app.ui.preferences.shelf_sizes[0] = 610.;
    for _ in 0..3 {
        frame(&mut app, &ctx, Vec2::new(1100., 480.), vec![]);
    }
    assert_eq!(app.ui.preferences.shelf_sizes[0], 610.);
    assert!(app.ui.viewport_menu.viewport_rect.unwrap().height() > 40.);
}

#[test]
fn quick_menu_resizes_without_dismissal_or_editing() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    let size = Vec2::new(1200., 900.);
    frame(&mut app, &ctx, size, vec![]);
    app.open_quick_menu(&ctx, Action::TransformMenu);
    app.ui.viewport_menu.position = Some(Pos2::new(70., 70.));
    let history = app.document.history_counts();
    for pinned in [false, true] {
        app.ui.viewport_menu.pinned = pinned;
        for _ in 0..4 {
            frame(&mut app, &ctx, size, vec![]);
        }
        let before = app.ui.viewport_menu.rect.unwrap();
        let start = before.right_bottom() - Vec2::splat(3.);
        let delta = if pinned {
            Vec2::new(-70., -100.)
        } else {
            Vec2::new(120., 100.)
        };
        let end = start + delta;
        for events in [
            pointer(start, true),
            vec![egui::Event::PointerMoved(end)],
            pointer(end, false),
            vec![],
            vec![],
        ] {
            frame(&mut app, &ctx, size, events);
        }
        let after = app.ui.viewport_menu.rect.unwrap();
        assert!(
            (after.size() - before.size() - delta).length() < 16.,
            "{before:?} -> {after:?}"
        );
        assert!(app.ui.viewport_menu.context.is_some());
        assert_eq!(app.ui.viewport_menu.pinned, pinned);
        assert_eq!(app.document.history_counts(), history);
    }
}
