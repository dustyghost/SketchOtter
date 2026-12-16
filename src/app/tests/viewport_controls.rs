use super::*;
use crate::preferences::{
    ViewportControl, ViewportControlIcon as Icon, ViewportControlKind as Kind,
    ViewportControlStyle as Style,
};

pub(super) fn frame(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(1000., 800.),
            )),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
            app.ui.viewport_controls_editor(ctx, &app.document);
        },
    )
}

pub(super) fn center(output: &egui::FullOutput, label: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing {label}"))
}

pub(super) fn control_rect(ctx: &egui::Context, index: usize) -> egui::Rect {
    ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("viewport_control_response", index))))
        .unwrap()
}

pub(super) fn click(app: &mut App, ctx: &egui::Context, position: Pos2) {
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

pub(super) fn settle(app: &mut App, ctx: &egui::Context) -> egui::FullOutput {
    for _ in 0..3 {
        frame(app, ctx, vec![]);
    }
    frame(app, ctx, vec![])
}

#[test]
fn viewport_controls_stay_above_the_canvas_when_background_layer_is_raised() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    for _ in 0..4 {
        settle(&mut app, &ctx);
    }
    for _ in 0..3 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(1000., 800.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                // The viewport layer can change relative order on interaction.
                // If the Areas are siblings, its fill can cover both of them.
                ctx.move_to_top(egui::LayerId::background());
            },
        );
    }
    let output = frame(&mut app, &ctx, vec![]);
    let launcher = center(&output, "Viewport controls…");
    assert_eq!(
        ctx.layer_id_at(launcher),
        Some(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("viewport_controls_launcher"),
        )),
    );
    assert_eq!(
        ctx.layer_id_at(control_rect(&ctx, 0).center()),
        Some(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new(("viewport_control", 0_usize)),
        )),
    );
    click(&mut app, &ctx, launcher);
    assert!(app.ui.viewport_controls.editor_open);
}

#[test]
fn viewport_controls_stay_below_dialogues_and_restore_after_close() {
    for bake in [true, false] {
        for launcher in [true, false] {
            let mut app = App::default();
            let ctx = egui::Context::default();
            #[cfg(target_os = "linux")]
            let capture = std::cell::RefCell::new(
                std::env::var("CLAY_DIALOG_CONTROLS_PREVIEW")
                    .ok()
                    .map(|directory| (directory, crate::viewport::UiCapture::new([1000, 1000]))),
            );
            ctx.style_mut(|style| style.animation_time = 0.);
            app.ui.detail_bake.open = bake;
            app.ui.uv.open = !bake;
            app.ui.preferences.viewport_controls = if launcher {
                Vec::new()
            } else {
                vec![ViewportControl {
                    kind: Kind::Action(Action::Wireframe),
                    style: Style::Text,
                    icon: Icon::Auto,
                    label: String::new(),
                    position: [0.; 2],
                    offset: [0.; 2],
                }]
            };
            let mut viewport = egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 1000.));
            // Match the production order: ordinary windows precede the viewport.
            let render = |app: &mut App, viewport, events| {
                let mut commands = Vec::new();
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1000., 1000.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        app.ui.detail_bake_window(ctx, &app.document);
                        app.ui.uv_window(ctx, &app.document, &[]);
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let output = app.ui.viewport_controls(
                                ui.ctx(),
                                viewport,
                                &app.document,
                                true,
                                None,
                            );
                            commands.extend(output.commands);
                        });
                    },
                );
                #[cfg(target_os = "linux")]
                if let Some((_, capture)) = capture.borrow_mut().as_mut() {
                    capture.render_without_readback(&ctx, output.clone());
                }
                (output, commands)
            };
            for _ in 0..4 {
                render(&mut app, viewport, vec![]);
            }
            let (output, _) = render(&mut app, viewport, vec![]);
            let window_id = egui::Id::new(if bake {
                "Bake details — map review"
            } else {
                "uv_editor"
            });
            let point = if bake {
                center(&output, "Discard bake and close")
            } else {
                ctx.memory(|m| m.area_rect(window_id)).unwrap().center()
            };
            // Deliberately put each overlay over the dialogue, including Bake's footer.
            viewport.min.x = point.x - 34.;
            viewport.max.y = point.y + 46.;
            if !launcher {
                app.ui.preferences.viewport_controls[0].offset =
                    [point.x - 10. - (viewport.left() + 24.), point.y - 10. - 24.];
            }
            for _ in 0..4 {
                render(&mut app, viewport, vec![]);
            }
            let overlay = if launcher {
                ctx.data(|d| {
                    d.get_temp::<egui::Rect>(egui::Id::new("viewport_controls_launcher_response"))
                })
                .unwrap()
            } else {
                control_rect(&ctx, 0)
            };
            assert!(
                overlay.contains(point),
                "regression must exercise overlapping controls"
            );
            assert_eq!(
                ctx.layer_id_at(point),
                Some(egui::LayerId::new(egui::Order::Middle, window_id))
            );

            #[cfg(target_os = "linux")]
            {
                let (output, _) = render(&mut app, viewport, vec![]);
                if let Some((directory, capture)) = capture.borrow_mut().as_mut() {
                    let pixels = capture.render(&ctx, output);
                    capture.save(
                        format!(
                            "{directory}/{}-{}.png",
                            if bake { "bake" } else { "uv" },
                            if launcher { "launcher" } else { "control" }
                        ),
                        &pixels,
                    );
                }
            }

            for pressed in [true, false] {
                let (_, commands) = render(
                    &mut app,
                    viewport,
                    vec![
                        egui::Event::PointerMoved(point),
                        primary_event(point, pressed),
                    ],
                );
                assert!(
                    commands.is_empty(),
                    "dialogue click reached viewport controls"
                );
                assert!(!app.ui.viewport_controls.editor_open);
            }
            if bake {
                assert!(
                    !app.ui.detail_bake.open,
                    "Discard bake and close must receive the click"
                );
            } else {
                app.ui.uv.open = false;
            }
            for _ in 0..4 {
                render(&mut app, viewport, vec![]);
            }
            let (output, _) = render(&mut app, viewport, vec![]);
            let point = center(
                &output,
                if launcher {
                    "Viewport controls…"
                } else {
                    "Toggle wireframe"
                },
            );
            assert_eq!(
                ctx.layer_id_at(point).unwrap().order,
                egui::Order::Background
            );
            let mut commands = Vec::new();
            for pressed in [true, false] {
                commands.extend(
                    render(
                        &mut app,
                        viewport,
                        vec![
                            egui::Event::PointerMoved(point),
                            primary_event(point, pressed),
                        ],
                    )
                    .1,
                );
            }
            if launcher {
                assert!(app.ui.viewport_controls.editor_open);
            } else {
                assert!(matches!(
                    commands.as_slice(),
                    [Command::Action(Action::Wireframe)]
                ));
            }
        }
    }
}

#[test]
fn viewport_launcher_stays_below_editable_paths_and_works_after_close() {
    use crate::{command::PathCommand, sculpt::paths::PathMode};

    for launcher_label in ["Cameras…", "Viewport controls…"] {
        let mut app = App::default();
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        app.ui.preferences.viewport_controls.clear();
        app.dispatch(Command::Path(PathCommand::Open), &ctx);
        let screen = egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 800.));
        let mut viewport = screen;
        let render = |app: &mut App, viewport, events| {
            let mut commands = Vec::new();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        // show_viewport draws the path window before its navigation launcher.
                        app.show_paths(ui);
                        commands.extend(
                            app.ui
                                .viewport_controls(ui.ctx(), viewport, &app.document, true, None)
                                .commands,
                        );
                    });
                },
            );
            (output, commands)
        };
        for _ in 0..4 {
            render(&mut app, viewport, vec![]);
        }
        let (output, _) = render(&mut app, viewport, vec![]);
        let path_button = "New free path";
        let point = center(&output, path_button);
        let offset = point - center(&output, launcher_label);
        viewport.min.x += offset.x;
        viewport.max.y += offset.y;
        for _ in 0..4 {
            render(&mut app, viewport, vec![]);
        }
        let (output, _) = render(&mut app, viewport, vec![]);
        assert!((center(&output, launcher_label) - point).length() < 2.);
        assert_eq!(
            ctx.layer_id_at(point),
            Some(egui::LayerId::new(
                egui::Order::Middle,
                egui::Id::new("editable_paths"),
            ))
        );
        let text_index = |label| {
            output
                .shapes
                .iter()
                .position(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == label)
                })
                .unwrap()
        };
        assert!(text_index(launcher_label) < text_index(path_button));

        for pressed in [true, false] {
            let (_, commands) = render(
                &mut app,
                viewport,
                vec![
                    egui::Event::PointerMoved(point),
                    primary_event(point, pressed),
                ],
            );
            assert!(
                commands.is_empty(),
                "Editable paths click reached the launcher"
            );
            assert!(!app.ui.viewport_controls.editor_open);
        }
        assert_eq!(
            app.viewport.paths.draft.as_ref().unwrap().mode,
            PathMode::Free,
            "Editable paths must receive the click"
        );

        app.dispatch(Command::Path(PathCommand::Close), &ctx);
        for _ in 0..4 {
            render(&mut app, viewport, vec![]);
        }
        let mut commands = Vec::new();
        for pressed in [true, false] {
            commands.extend(
                render(
                    &mut app,
                    viewport,
                    vec![
                        egui::Event::PointerMoved(point),
                        primary_event(point, pressed),
                    ],
                )
                .1,
            );
        }
        if launcher_label == "Cameras…" {
            assert!(matches!(
                commands.as_slice(),
                [Command::Action(Action::SavedCameras)]
            ));
        } else {
            assert!(app.ui.viewport_controls.editor_open);
        }
    }
}

#[test]
fn viewport_controls_drag_camera_without_editing_clay_even_after_leaving_button() {
    for kind in [Kind::Pan, Kind::Zoom, Kind::Orbit, Kind::Roll] {
        let mut app = App::default();
        let ctx = egui::Context::default();
        app.camera.zoom = 5.;
        app.ui.preferences.viewport_controls = vec![ViewportControl {
            kind: kind.clone(),
            label: "Navigation".into(),
            position: [0.5, 0.5],
            offset: [0.; 2],
            style: Style::Text,
            icon: Icon::Auto,
        }];
        let before = app.document.geometry_snapshot();
        let output = settle(&mut app, &ctx);
        let start = center(&output, "Navigation");
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(start), primary_event(start, true)],
        );
        let end = start + Vec2::new(75., -60.);
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        frame(&mut app, &ctx, vec![primary_event(end, false)]);
        match kind {
            Kind::Pan => assert_eq!(app.camera.pan, Vec2::new(75., -60.)),
            Kind::Zoom => assert!(app.camera.zoom > 5.),
            Kind::Orbit => assert!(app.camera.yaw.abs() > 0.1 && app.camera.pitch.abs() > 0.1),
            Kind::Roll => {
                assert!((app.camera.roll - 0.6).abs() < 1e-6);
                assert_eq!(app.camera.yaw, 0.);
                assert_eq!(app.camera.pitch, 0.);
            }
            _ => unreachable!(),
        }
        assert_eq!(app.document.geometry_snapshot(), before);
        assert!(!app.document.can_undo());
        assert!(app.viewport.session.gesture.is_none());
    }
}

#[test]
fn viewport_controls_toggles_reset_and_layout_drag_use_real_buttons() {
    let mut app = App::default();
    for control in &mut app.ui.preferences.viewport_controls {
        control.style = Style::Text;
    }
    let ctx = egui::Context::default();
    let output = settle(&mut app, &ctx);
    let wire = center(&output, "Toggle wireframe");
    let was_wire = app.ui.wire;
    click(&mut app, &ctx, wire);
    assert_ne!(app.ui.wire, was_wire);
    let groups = center(&settle(&mut app, &ctx), "Vertex groups");
    let was_groups = app.ui.show_polygroups;
    click(&mut app, &ctx, groups);
    assert_ne!(app.ui.show_polygroups, was_groups);
    app.camera.pan = Vec2::new(80., -25.);
    app.camera.zoom = 3.;
    app.camera.yaw = 1.;
    app.camera.roll = 0.7;
    let reset = center(&settle(&mut app, &ctx), "Reset view");
    click(&mut app, &ctx, reset);
    assert_eq!(app.camera.pan, Vec2::ZERO);
    assert_eq!(app.camera.zoom, 1.);
    assert_eq!(app.camera.yaw, 0.);
    assert_eq!(app.camera.roll, 0.);

    let before = app.ui.preferences.viewport_controls[0].position;
    app.ui.viewport_controls.arranging = true;
    let start = center(&settle(&mut app, &ctx), "Pan view");
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), primary_event(start, true)],
    );
    let end = start - Vec2::new(180., 100.);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_ne!(app.ui.preferences.viewport_controls[0].position, before);
    assert_eq!(app.camera.pan, Vec2::ZERO);
    assert!(!app.document.can_undo());
}

#[test]
fn viewport_controls_support_brush_values_and_block_navigation_behind_editor() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    app.ui.preferences.viewport_controls = vec![ViewportControl {
        kind: Kind::Action(Action::BrushStrength),
        label: String::new(),
        position: [0.5, 0.5],
        offset: [0.; 2],
        style: Style::Text,
        icon: Icon::Auto,
    }];
    let output = settle(&mut app, &ctx);
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.text() == "Strength")));
    app.ui.viewport_controls.editor_open = true;
    let before = app.camera;
    let position = Pos2::new(850., 700.);
    frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(position),
            primary_event(position, true),
        ],
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(position + Vec2::new(40., 40.))],
    );
    frame(&mut app, &ctx, vec![primary_event(position, false)]);
    assert_eq!(app.camera.pan, before.pan);
    assert_eq!(app.camera.yaw, before.yaw);
    assert!(!app.document.can_undo());
}

#[test]
fn viewport_controls_editor_adds_places_and_removes_controls() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    // Exercise the workspace after closing the editor, without its fade-out covering clicks.
    ctx.style_mut(|style| style.animation_time = 0.);
    app.ui.preferences.viewport_controls.clear();
    let launcher = center(&settle(&mut app, &ctx), "Viewport controls…");
    click(&mut app, &ctx, launcher);
    assert!(app.ui.viewport_controls.editor_open);
    let add = center(&settle(&mut app, &ctx), "Add");
    click(&mut app, &ctx, add);
    assert_eq!(app.ui.preferences.viewport_controls.len(), 1);
    assert_eq!(app.ui.preferences.viewport_controls[0].kind, Kind::Pan);
    let place = center(&settle(&mut app, &ctx), "Place controls");
    click(&mut app, &ctx, place);
    assert!(!app.ui.viewport_controls.editor_open);
    assert!(app.ui.viewport_controls.arranging);
    let done = center(&settle(&mut app, &ctx), "Done placing controls");
    click(&mut app, &ctx, done);
    assert!(!app.ui.viewport_controls.arranging);

    settle(&mut app, &ctx);
    let pan = control_rect(&ctx, 0).center();
    for pressed in [true, false] {
        frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(pan),
                egui::Event::PointerButton {
                    pos: pan,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    let remove = center(&settle(&mut app, &ctx), "Remove from viewport");
    click(&mut app, &ctx, remove);
    assert!(app.ui.preferences.viewport_controls.is_empty());
    assert!(!app.document.can_undo());
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "manual viewport control visual review; requires Vulkan"]
fn viewport_controls_offscreen_preview() {
    for (name, size) in [
        ("normal", [1440, 1000]),
        ("editor", [1440, 1000]),
        ("small", [1024, 768]),
        ("horizontal", [1024, 768]),
        ("labelled", [1440, 1000]),
    ] {
        let mut capture = crate::viewport::UiCapture::new(size);
        let ctx = egui::Context::default();
        let mut app = App::default();
        app.viewport.initialize_renderer(&capture.state).unwrap();
        app.ui.viewport_controls.editor_open = name == "editor";
        if name == "horizontal" {
            app.ui.align_viewport_controls(&ctx, false);
        }
        if name == "labelled" {
            for control in &mut app.ui.preferences.viewport_controls {
                control.style = Style::IconAndText;
            }
            app.ui.align_viewport_controls(&ctx, true);
        }
        let mut rgba = Vec::new();
        for _ in 0..4 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(size[0] as f32, size[1] as f32),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    app.ui.toolbar(ctx, &app.document, &app.camera);
                    app.ui.custom_surfaces(ctx, &app.document);
                    app.ui
                        .brush_panel(ctx, &app.document, "Visual review", 1., &app.camera);
                    app.ui.viewport_controls_editor(ctx, &app.document);
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
            rgba = capture.render(&ctx, output);
        }
        if let Ok(path) = std::env::var("CLAY_VIEWPORT_CONTROLS_PREVIEW") {
            capture.save(format!("{path}-{name}.png"), &rgba);
        }
    }
}

#[test]
fn viewport_controls_icons_drag_toggle_and_open_live_values() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    settle(&mut app, &ctx);
    let pan = control_rect(&ctx, 0).center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pan), primary_event(pan, true)],
    );
    let end = pan + Vec2::new(-60., 30.);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert_eq!(app.camera.pan, Vec2::new(-60., 30.));
    let was_wire = app.ui.wire;
    click(&mut app, &ctx, control_rect(&ctx, 5).center());
    assert_ne!(app.ui.wire, was_wire);
    assert!(!app.document.can_undo());

    app.ui.preferences.viewport_controls[0].kind = Kind::Action(Action::BrushStrength);
    settle(&mut app, &ctx);
    click(&mut app, &ctx, control_rect(&ctx, 0).center());
    let output = settle(&mut app, &ctx);
    center(&output, "Strength");
    let before = app.document.brushes()[0].strength;
    let value = center(&output, &format!("{:.0}%", before * 100.));
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(value), primary_event(value, true)],
    );
    let end = value + Vec2::new(35., 0.);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
    frame(&mut app, &ctx, vec![primary_event(end, false)]);
    assert!(app.document.brushes()[0].strength > before);
}

#[test]
fn viewport_controls_alignment_keeps_even_gaps_after_resize_and_style_changes() {
    let mut app = App::default();
    let ctx = egui::Context::default();
    // This checks an explicit vertical arrangement, which stays authoritative
    // even when the untouched starter layout would adapt to a short viewport.
    app.ui.align_viewport_controls(&ctx, true);
    for size in [Vec2::new(1000., 800.), Vec2::new(650., 550.)] {
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
        }
        for i in 1..app.ui.preferences.viewport_controls.len() {
            let previous = control_rect(&ctx, i - 1);
            let next = control_rect(&ctx, i);
            assert!((previous.right() - next.right()).abs() < 1.);
            assert!((next.top() - previous.bottom() - 8.).abs() < 1.);
        }
    }
    // The editor can change styles and align before widgets have new measurements.
    for control in &mut app.ui.preferences.viewport_controls {
        control.style = Style::IconAndText;
    }
    app.ui.align_viewport_controls(&ctx, false);
    settle(&mut app, &ctx);
    for i in 1..app.ui.preferences.viewport_controls.len() {
        let previous = control_rect(&ctx, i - 1);
        let next = control_rect(&ctx, i);
        assert!((previous.bottom() - next.bottom()).abs() < 1.);
        assert!(
            (next.left() - previous.right() - 8.).abs() < 1.,
            "{previous:?}, {next:?}"
        );
    }
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "manual screen-space roll visual review; requires Vulkan"]
fn roll_view_offscreen_preview() {
    let mut capture = crate::viewport::UiCapture::new([1000, 800]);
    let ctx = egui::Context::default();
    let mut app = App::default();
    app.viewport.initialize_renderer(&capture.state).unwrap();
    let mut primitive = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Cube);
    primitive.size = crate::sculpt::Vec3(1.4, 0.6, 0.7);
    app.document
        .replace_geometry(crate::sculpt::Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    app.camera.yaw = 0.4;
    app.camera.pitch = 0.25;
    app.ui.preferences.viewport_controls = vec![ViewportControl {
        kind: Kind::Roll,
        label: String::new(),
        position: [0.15, 0.85],
        offset: [0.; 2],
        style: Style::IconAndText,
        icon: Icon::Auto,
    }];
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let mut start = Pos2::ZERO;
    let mut initial = Vec::new();
    for step in 0..6 {
        let end = start + Vec2::new(100., 0.);
        let events = match step {
            2 => vec![egui::Event::PointerMoved(start), primary_event(start, true)],
            3 => vec![egui::Event::PointerMoved(end)],
            4 => vec![primary_event(end, false)],
            _ => vec![],
        };
        let output = frame(&mut app, &ctx, events);
        let rgba = capture.render(&ctx, output);
        if step == 1 {
            start = control_rect(&ctx, 0).center();
            capture.save("/tmp/clay-roll-before.png", &rgba);
            initial = rgba.clone();
        }
        if step == 5 {
            capture.save("/tmp/clay-roll-after.png", &rgba);
            assert_ne!(rgba, initial);
        }
    }
    assert!((app.camera.roll - 0.8).abs() < 1e-6);
    assert_eq!(app.camera.yaw, 0.4);
    assert_eq!(app.camera.pitch, 0.25);
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "manual screen-relative orbit visual review; requires Vulkan"]
fn screen_orbit_offscreen_preview() {
    let mut capture = crate::viewport::UiCapture::new([1000, 800]);
    let ctx = egui::Context::default();
    let mut app = App::default();
    app.viewport.initialize_renderer(&capture.state).unwrap();
    let mut primitive = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Cube);
    primitive.size = crate::sculpt::Vec3(1.4, 0.6, 0.7);
    let mut mesh = primitive.mesh().unwrap();
    for p in &mut mesh.vertices {
        if p.0 > 0. && p.1 > 0. {
            p.1 += 0.4;
            p.2 += 0.15;
        }
    }
    app.document
        .replace_geometry(crate::sculpt::Geometry::new(mesh))
        .unwrap();
    app.ui.preferences.viewport_controls = vec![ViewportControl {
        kind: Kind::Orbit,
        label: String::new(),
        position: [0.15, 0.85],
        offset: [0.; 2],
        style: Style::IconAndText,
        icon: Icon::Auto,
    }];
    let before = app.document.geometry_snapshot();
    let history = app.document.history_counts();
    let dirty = app.document.is_dirty();
    let prefix = std::env::var("CLAY_ORBIT_PREVIEW").unwrap_or_else(|_| "/tmp/clay-orbit".into());
    for (name, pitch, roll) in [
        ("tilted", 1.1, 0.),
        ("rolled", 0.7, 0.8),
        ("inverted", std::f32::consts::PI, 0.),
        ("pole", std::f32::consts::FRAC_PI_2, 0.3),
    ] {
        for (direction, delta) in [
            ("horizontal", Vec2::new(60., 0.)),
            ("vertical", Vec2::new(0., 60.)),
            ("diagonal", Vec2::new(45., 45.)),
        ] {
            app.camera = crate::camera::Camera {
                yaw: 0.4,
                pitch,
                roll,
                ..Default::default()
            };
            for _ in 0..3 {
                let output = frame(&mut app, &ctx, vec![]);
                capture.render(&ctx, output);
            }
            let output = frame(&mut app, &ctx, vec![]);
            let rgba = capture.render(&ctx, output);
            capture.save(format!("{prefix}-{name}-{direction}-before.png"), &rgba);
            let start = control_rect(&ctx, 0).center();
            frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(start), primary_event(start, true)],
            );
            for step in 1..=6 {
                frame(
                    &mut app,
                    &ctx,
                    vec![egui::Event::PointerMoved(
                        start + delta * (step as f32 / 6.),
                    )],
                );
            }
            frame(&mut app, &ctx, vec![primary_event(start + delta, false)]);
            let output = frame(&mut app, &ctx, vec![]);
            let rgba = capture.render(&ctx, output);
            capture.save(format!("{prefix}-{name}-{direction}-after.png"), &rgba);
        }
    }
    assert_eq!(app.document.geometry_snapshot(), before);
    assert_eq!(app.document.history_counts(), history);
    assert_eq!(app.document.is_dirty(), dirty);
}

#[test]
fn screen_orbit_entry_points_agree_without_document_edits() {
    use crate::camera::Camera;
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Vec3};
    for perspective in [false, true] {
        for entry in [
            "empty",
            "border",
            "secondary",
            "gizmo",
            "control",
            "touch",
            "path",
            "modeling",
        ] {
            let mut app = App::default();
            let ctx = egui::Context::default();
            let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
            primitive.size = Vec3(1.4, 0.6, 0.7);
            primitive.center = Vec3(0.1, -0.1, 0.05);
            let mut geometry = Geometry::new(primitive.mesh().unwrap());
            primitive.center = Vec3(0.8, 0.2, -0.2);
            primitive.size = Vec3(0.3, 0.4, 0.3);
            geometry.submodels.push(crate::sculpt::Submodel {
                name: "Offset part".into(),
                metadata: Default::default(),
                mesh: primitive.mesh().unwrap(),
                mesh_settings: Default::default(),
            });
            app.document.replace_geometry(geometry).unwrap();
            app.ui.preferences.touch.drag_speed = 1.25;
            app.camera = Camera {
                yaw: 0.4,
                pitch: 1.1,
                roll: 0.7,
                perspective,
                pan: Vec2::new(20., -30.),
                zoom: 0.7,
                ..Default::default()
            };
            app.ui.preferences.viewport_controls = vec![ViewportControl {
                kind: Kind::Orbit,
                label: String::new(),
                position: [0.15, 0.85],
                offset: [0.; 2],
                style: Style::IconAndText,
                icon: Icon::Auto,
            }];
            if entry == "path" {
                app.dispatch(
                    Command::Path(crate::command::PathCommand::New(
                        crate::sculpt::paths::PathMode::Surface,
                    )),
                    &ctx,
                );
            }
            if entry == "modeling" {
                app.dispatch(Command::ModelingMode(true), &ctx);
            }
            settle(&mut app, &ctx);
            let rect = app.ui.viewport_menu.viewport_rect.unwrap();
            let start = match entry {
                "gizmo" => Pos2::new(rect.right() - 79., rect.top() + 79.),
                "control" => control_rect(&ctx, 0).center(),
                "border" | "modeling" => Pos2::new(rect.left() + 10., rect.center().y),
                "empty" => rect.min + Vec2::splat(40.),
                _ => rect.center(),
            };
            let before = app.document.geometry_snapshot();
            let history = app.document.history_counts();
            let dirty = app.document.is_dirty();
            let original = app.camera;
            let mut expected = original;
            let touch = |pos: Pos2, phase| egui::Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(1),
                phase,
                pos,
                force: None,
            };
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                pressed,
                button: if entry == "secondary" || entry == "path" {
                    egui::PointerButton::Secondary
                } else {
                    egui::PointerButton::Primary
                },
                modifiers: egui::Modifiers::NONE,
            };
            let events = if entry == "touch" {
                vec![touch(start, egui::TouchPhase::Start)]
            } else {
                vec![egui::Event::PointerMoved(start), button(start, true)]
            };
            frame(&mut app, &ctx, events);
            let mut end = start;
            for delta in [Vec2::new(20., 0.), Vec2::new(0., 20.), Vec2::new(-15., 15.)] {
                end += delta;
                let events = if entry == "touch" {
                    vec![touch(end, egui::TouchPhase::Move)]
                } else {
                    vec![egui::Event::PointerMoved(end)]
                };
                frame(&mut app, &ctx, events);
                expected.orbit(delta * if entry == "touch" { 1.25 } else { 1. });
                let a = app.camera.basis();
                let b = expected.basis();
                for (a, b) in [(a.0, b.0), (a.1, b.1), (a.2, b.2)] {
                    assert!(
                        (a - b).len() < 2e-6,
                        "{entry}, perspective={perspective}: {a:?} != {b:?}"
                    );
                }
            }
            frame(
                &mut app,
                &ctx,
                if entry == "touch" {
                    vec![touch(end, egui::TouchPhase::End)]
                } else {
                    vec![button(end, false)]
                },
            );
            assert_eq!(app.camera.pan, original.pan);
            assert_eq!(app.camera.zoom, original.zoom);
            assert_eq!(app.camera.eye_distance(), original.eye_distance());
            assert_eq!(app.document.geometry_snapshot(), before, "{entry}");
            assert_eq!(app.document.history_counts(), history, "{entry}");
            assert_eq!(app.document.is_dirty(), dirty, "{entry}");
        }
    }
}
