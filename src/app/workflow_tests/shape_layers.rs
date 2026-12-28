//! Exercise the ordinary toolbar and docked Submodels/Brush entry points.
use super::*;
use crate::document::LayerCommand;
use crate::preferences::{Dock, Tool};

fn sidebar_frame(
    app: &mut App,
    ctx: &egui::Context,
    size: Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    ctx.style_mut(|style| style.animation_time = 0.);
    let mut commands = Vec::new();
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(ctx.input(|input| input.time) + 0.1),
            events,
            ..Default::default()
        },
        |ctx| {
            commands = app.ui.toolbar(ctx, &app.document, &app.camera);
            commands.extend(app.ui.brush_panel(ctx, &app.document, "", 1., &app.camera));
        },
    );
    // Preserve texture uploads consumed by the input walkthrough so a later
    // optional capture can render the exact same UI state with a fresh renderer.
    if std::env::var_os("CLAY_WORKFLOW_CAPTURES").is_some() {
        ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<egui::TexturesDelta>(egui::Id::new(
                "shape_workflow_textures",
            ))
            .append(output.textures_delta.clone());
        });
    }
    for command in commands {
        app.dispatch(command, ctx);
    }
    output
}

fn visible_point(output: &egui::FullOutput, label: &str) -> Option<Pos2> {
    output.shapes.iter().rev().find_map(|shape| {
        if let egui::Shape::Text(text) = &shape.shape {
            let point = text.pos + text.galley.size() * 0.5;
            (text.galley.text() == label && shape.clip_rect.contains(point)).then_some(point)
        } else {
            None
        }
    })
}

fn reach_control(app: &mut App, ctx: &egui::Context, size: Vec2, label: &str) -> Pos2 {
    for _ in 0..8 {
        sidebar_frame(app, ctx, size, vec![]);
    }
    let mut output = sidebar_frame(app, ctx, size, vec![]);
    if visible_point(&output, label).is_none() {
        let x = if app.ui.narrow_panel == Some(Dock::Left) {
            90.
        } else {
            size.x - 90.
        };
        let pointer = Pos2::new(x, size.y - 80.);
        // Use the sidebar's ordinary wheel input to reach controls above or
        // below the current section, just as in the compact desktop flow.
        for delta in std::iter::once(2000.).chain(std::iter::repeat_n(-150., 18)) {
            sidebar_frame(
                app,
                ctx,
                size,
                vec![
                    egui::Event::PointerMoved(pointer),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0., delta),
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            for _ in 0..8 {
                output = sidebar_frame(app, ctx, size, vec![]);
            }
            if visible_point(&output, label).is_some() {
                break;
            }
        }
    }
    visible_point(&output, label).unwrap_or_else(|| {
        let text: Vec<_> = output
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
        panic!("Missing visible {label:?}: {text:?}");
    })
}

fn click(app: &mut App, ctx: &egui::Context, size: Vec2, label: &str) {
    let point = reach_control(app, ctx, size, label);
    for pressed in [true, false] {
        sidebar_frame(
            app,
            ctx,
            size,
            vec![
                egui::Event::PointerMoved(point),
                button(point, pressed, egui::Modifiers::NONE),
            ],
        );
    }
    // Let the released click's layout and scroll requests reach the next frames.
    for _ in 0..8 {
        sidebar_frame(app, ctx, size, vec![]);
    }
}

#[cfg(target_os = "linux")]
fn capture_sidebar(app: &mut App, ctx: &egui::Context, size: Vec2, stage: &str) {
    let Some(dir) = std::env::var_os("CLAY_WORKFLOW_CAPTURES") else {
        return;
    };
    let pixels = size * ctx.pixels_per_point();
    let mut capture =
        crate::viewport::UiCapture::new([pixels.x.round() as i32, pixels.y.round() as i32]);
    for index in 0..6 {
        let mut output = sidebar_frame(app, ctx, size, vec![]);
        if index == 0 {
            output.textures_delta = ctx
                .data(|data| {
                    data.get_temp::<egui::TexturesDelta>(egui::Id::new("shape_workflow_textures"))
                })
                .unwrap();
        }
        let rgba = capture.render(ctx, output);
        capture.save(
            std::path::PathBuf::from(&dir).join(format!(
                "{stage}-{}-{:?}.png",
                size.x,
                app.ui
                    .preferences
                    .panels
                    .iter()
                    .find(|panel| panel.tool == Tool::Submodels)
                    .unwrap()
                    .dock
            )),
            &rgba,
        );
    }
}

#[test]
fn workflow_shape_layers_source_and_brush_navigation_wide_and_compact() {
    for (size, dock) in [
        (Vec2::new(1400., 1000.), Dock::Right),
        (Vec2::new(800., 720.), Dock::Right),
        (Vec2::new(800., 720.), Dock::Left),
    ] {
        let mut app = fixture();
        let ctx = egui::Context::default();
        app.ui.preferences.compact_toolbar = true;
        app.ui.preferences.right_width = 180.;
        app.ui.preferences.left_width = 180.;
        if dock == Dock::Left {
            for panel in &mut app.ui.preferences.panels {
                panel.open = panel.tool == Tool::Submodels;
            }
        }
        let order = app.ui.preferences.sidebar_order.clone();

        app.ui
            .preferences
            .panels
            .iter_mut()
            .find(|p| p.tool == Tool::Submodels)
            .unwrap()
            .dock = dock;
        let docks: Vec<_> = app
            .ui
            .preferences
            .panels
            .iter()
            .map(|panel| (panel.tool, panel.dock))
            .collect();
        app.dispatch(
            Command::SculptLayers(LayerCommand::Create("Repairs".into())),
            &ctx,
        );
        app.dispatch(Command::SculptLayers(LayerCommand::Arm(None)), &ctx);
        let geometry = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        if size.x < 960. {
            click(&mut app, &ctx, size, "Panels");
            click(
                &mut app,
                &ctx,
                size,
                if dock == Dock::Right {
                    "Right sidebar"
                } else {
                    "Left sidebar"
                },
            );
        }
        // The compact sidebar may show these headings at different scroll
        // offsets. Check that they can all be reached by ordinary scrolling.
        for label in [
            "Sculpt Layers",
            "Submodel Layer Presets",
            "Project Layer Presets",
        ] {
            reach_control(&mut app, &ctx, size, label);
        }
        click(&mut app, &ctx, size, "Shape Snapshots");
        click(&mut app, &ctx, size, "Capture Shape");
        assert_eq!(
            app.document.shape_snapshots().next().unwrap().name,
            "Shape Snapshot"
        );
        assert_eq!(
            app.document.shape_target(),
            app.document.shape_snapshots().next().map(|s| s.id)
        );
        click(&mut app, &ctx, size, "Use Restore Shape");
        assert_eq!(
            app.document.brushes()[app.ui.selected].kind,
            crate::sculpt::Kind::RestoreShape
        );
        assert_eq!(
            app.document.native_layer_armed(),
            None,
            "Source selection must not arm a destination"
        );
        let output = sidebar_frame(&mut app, &ctx, size, vec![]);
        assert!(visible_point(&output, "1. Restore from").is_some());
        assert!(visible_point(&output, "Base sculpt").is_some());
        #[cfg(target_os = "linux")]
        capture_sidebar(&mut app, &ctx, size, "restore-brush");
        click(&mut app, &ctx, size, "Manage shapes and layers");
        let output = sidebar_frame(&mut app, &ctx, size, vec![]);
        assert!(visible_point(&output, "Capture Shape").is_some());
        assert_eq!(
            app.ui
                .preferences
                .panels
                .iter()
                .find(|p| p.tool == Tool::Submodels)
                .unwrap()
                .dock,
            dock
        );
        assert_eq!(app.ui.preferences.sidebar_order, order);
        assert_eq!(
            app.ui
                .preferences
                .panels
                .iter()
                .map(|panel| (panel.tool, panel.dock))
                .collect::<Vec<_>>(),
            docks
        );
        assert_eq!(app.document.geometry_snapshot(), geometry);
        assert_eq!(app.document.history_counts(), history);
        // The destination remains an explicit user choice through the actual layer row.
        click(&mut app, &ctx, size, "Shape Snapshots");
        click(&mut app, &ctx, size, "Sculpt Layers");
        #[cfg(target_os = "linux")]
        capture_sidebar(&mut app, &ctx, size, "before-record");
        click(&mut app, &ctx, size, "Record");
        assert_eq!(app.document.native_layer_armed(), Some(0));
        assert_eq!(app.document.geometry_snapshot(), geometry);
        assert_eq!(app.document.history_counts(), history);
        click(&mut app, &ctx, size, "Sculpt Layers");
        click(&mut app, &ctx, size, "Shape Snapshots");
        let output = sidebar_frame(&mut app, &ctx, size, vec![]);
        assert!(visible_point(&output, "Recording into Repairs").is_some());
        assert!(
            visible_point(
                &output,
                "Ready: paint in the viewport to restore toward this source."
            )
            .is_some()
        );
        #[cfg(target_os = "linux")]
        capture_sidebar(&mut app, &ctx, size, "shape-source");
    }
}

#[test]
fn workflow_shape_layers_fresh_capture_new_restore_layer_paint_and_undo() {
    use crate::document::ShapeCommand;
    use crate::sculpt::{Brush, Dab, Kind};
    let mut app = App::default();
    let ctx = egui::Context::default();
    let size = Vec2::new(1400., 1000.);
    // Start through the ordinary Submodels capture control with no live layer.
    click(&mut app, &ctx, size, "Shape Snapshots");
    click(&mut app, &ctx, size, "Capture Shape");
    let target = app.document.shape_target().unwrap();
    assert!(app.document.native_layers().is_none());
    click(&mut app, &ctx, size, "Use Restore Shape");
    assert!(app.document.restore_shape_readiness().is_ok());
    click(&mut app, &ctx, size, "Capture current shape");
    assert_eq!(app.document.shape_snapshots().count(), 2);
    assert_ne!(app.document.shape_target(), Some(target));
    assert!(app.document.native_layer_armed().is_none());
    click(&mut app, &ctx, size, "New restore layer");
    assert_eq!(app.document.native_layer_armed(), Some(0));
    assert_eq!(
        app.document.native_layers().unwrap().layers()[0].name(),
        "Restore"
    );
    assert!(app.document.restore_shape_readiness().is_ok());
    // Seed a changed surface, then paint using the actual viewport input path.
    let dab = Dab {
        center: Vec3(0., 0., 1.),
        normal: Vec3(0., 0., 1.),
        right: Vec3(1., 0., 0.),
        up: Vec3(0., 1., 0.),
        radius: 0.55,
        pressure: 1.,
        delta: Vec3::default(),
        invert: false,
    };
    for _ in 0..4 {
        assert!(app.document.apply_dab(&Brush::new(Kind::Inflate), dab));
    }
    app.document.end_stroke();
    click(&mut app, &ctx, size, "Stop recording");
    assert!(app.document.recording_layer().is_none());
    let before = app.document.mesh().vertices.clone();
    let history = app.document.history_counts().0;
    let viewport = |app: &mut App, time, events| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(1000., 800.),
                )),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
            },
        );
    };
    let start = Pos2::new(475., 400.);
    let end = Pos2::new(525., 405.);
    let viewport_time = ctx.input(|i| i.time) + 1.;
    viewport(&mut app, viewport_time, vec![]);
    viewport(
        &mut app,
        viewport_time + 0.1,
        vec![
            egui::Event::PointerMoved(start),
            button(start, true, egui::Modifiers::NONE),
        ],
    );
    viewport(
        &mut app,
        viewport_time + 0.2,
        vec![egui::Event::PointerMoved(end)],
    );
    viewport(
        &mut app,
        viewport_time + 0.3,
        vec![
            button(end, false, egui::Modifiers::NONE),
            egui::Event::PointerGone,
        ],
    );
    assert!(app.document.mesh().vertices != before, "{}", app.ui.status);
    assert_eq!(app.document.history_counts().0, history + 1);
    assert_eq!(app.document.undo_label(), Some("Base sculpt stroke"));
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.mesh().vertices, before);
    click(&mut app, &ctx, size, "Capture current shape");
    let detailed_target = app.document.shape_target().unwrap();
    // Delete through the actual layer row and re-arm via the brush control.
    click(&mut app, &ctx, size, "Manage shapes and layers");
    click(&mut app, &ctx, size, "Sculpt Layers");
    click(&mut app, &ctx, size, "Delete Layer");
    assert!(app.document.native_layers().unwrap().layers().is_empty());
    assert!(app.document.native_layer_armed().is_none());
    app.dispatch(
        Command::ShapeSnapshot(ShapeCommand::SelectTarget(detailed_target)),
        &ctx,
    );
    click(&mut app, &ctx, size, "New restore layer");
    assert!(app.document.restore_shape_readiness().is_ok());
    let base = app.document.mesh().vertices.clone();
    let viewport_time = ctx.input(|i| i.time) + 1.;
    viewport(&mut app, viewport_time, vec![]);
    viewport(
        &mut app,
        viewport_time + 0.1,
        vec![
            egui::Event::PointerMoved(start),
            button(start, true, egui::Modifiers::NONE),
        ],
    );
    viewport(
        &mut app,
        viewport_time + 0.2,
        vec![egui::Event::PointerMoved(end)],
    );
    viewport(
        &mut app,
        viewport_time + 0.3,
        vec![
            button(end, false, egui::Modifiers::NONE),
            egui::Event::PointerGone,
        ],
    );
    assert!(app.document.mesh().vertices != base, "{}", app.ui.status);
    let painted = app.document.project();
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.mesh().vertices, base);
    app.dispatch(Command::Redo, &ctx);
    assert!(app.document.project() == painted);
    let path = std::env::temp_dir().join(format!("restore-workflow-{}.clay", std::process::id()));
    let path = path.to_str().unwrap();
    assert!(app.save_to(path));
    app.document
        .replace_project(crate::persistence::load_project(path).unwrap(), path)
        .unwrap();
    assert!(app.document.project() == painted);
    assert!(app.document.native_layer_armed().is_none());
    std::fs::remove_file(path).unwrap();
    app.dispatch(
        Command::ShapeSnapshot(ShapeCommand::SelectTarget(detailed_target)),
        &ctx,
    );
    app.dispatch(Command::SculptLayers(LayerCommand::Arm(Some(0))), &ctx);
    #[cfg(target_os = "linux")]
    capture_sidebar(&mut app, &ctx, size, "two-step-restore");
}

#[test]
fn workflow_shape_layers_inline_recovery_keeps_the_destination_explicit() {
    use crate::document::ShapeCommand;
    let mut app = fixture();
    let ctx = egui::Context::default();
    let size = Vec2::new(1000., 900.);
    app.dispatch(
        Command::ShapeSnapshot(ShapeCommand::Capture("Target".into())),
        &ctx,
    );
    let target = app.document.shape_target().unwrap();
    app.dispatch(
        Command::ShapeSnapshot(ShapeCommand::SelectTarget(target)),
        &ctx,
    );
    // Hiding the ordinary Brush dock must not hide the restore workflow.
    app.ui
        .preferences
        .panels
        .iter_mut()
        .find(|p| p.tool == Tool::Brush)
        .unwrap()
        .dock = Dock::Hidden;
    for _ in 0..8 {
        sidebar_frame(&mut app, &ctx, size, vec![]);
    }
    let output = sidebar_frame(&mut app, &ctx, size, vec![]);
    assert!(visible_point(&output, "1. Restore from").is_some());
    assert!(visible_point(&output, "2. Paint onto").is_some());
    click(&mut app, &ctx, size, "New restore layer");
    app.dispatch(
        Command::SculptLayers(LayerCommand::Create("Unrelated".into())),
        &ctx,
    );
    app.dispatch(Command::SculptLayers(LayerCommand::Arm(Some(0))), &ctx);
    app.dispatch(Command::SculptLayers(LayerCommand::Visible(0, false)), &ctx);
    assert_eq!(app.document.native_layer_armed(), Some(0));
    click(&mut app, &ctx, size, "Show recording layer");
    assert!(app.document.native_layers().unwrap().layers()[0].visible());
    assert_eq!(app.document.native_layer_armed(), Some(0));
    app.dispatch(Command::SculptLayers(LayerCommand::Strength(0, 0.)), &ctx);
    click(&mut app, &ctx, size, "Set recording strength to 100%");
    assert!(app.document.restore_shape_readiness().is_ok());
    assert_eq!(app.document.native_layer_armed(), Some(0));
    click(&mut app, &ctx, size, "Stop recording");
    assert!(app.document.recording_layer().is_none());
    assert!(app.document.restore_shape_readiness().is_ok());
    click(&mut app, &ctx, size, "Record on existing layer…");
    click(&mut app, &ctx, size, "Unrelated");
    assert_eq!(app.document.native_layer_armed(), Some(1));
    assert_eq!(app.document.shape_target(), Some(target));
    let mut hidden = app.document.project();
    hidden.scene.active_metadata.visible = false;
    app.document.replace_project(hidden, "hidden.clay").unwrap();
    app.dispatch(
        Command::ShapeSnapshot(ShapeCommand::SelectTarget(target)),
        &ctx,
    );
    assert!(
        app.document
            .restore_shape_readiness()
            .unwrap_err()
            .contains("submodel is hidden")
    );
    click(&mut app, &ctx, size, "Show submodel");
    assert!(app.document.active_visible());
    assert!(app.document.native_layer_armed().is_none());
    assert!(app.pending_native_layer_bake.is_none());
}

#[test]
fn workflow_shape_layers_short_window_reaches_restore_recovery() {
    use crate::document::ShapeCommand;
    for scale in [1., 1.5] {
        let size = Vec2::new(640., 480.) / scale;
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let mut app = fixture();
        app.ui.preferences.compact_toolbar = true;
        for panel in &mut app.ui.preferences.panels {
            panel.dock = Dock::Hidden;
        }
        app.dispatch(
            Command::ShapeSnapshot(ShapeCommand::Capture("Target".into())),
            &ctx,
        );
        let target = app.document.shape_target().unwrap();
        app.dispatch(
            Command::ShapeSnapshot(ShapeCommand::SelectTarget(target)),
            &ctx,
        );
        app.dispatch(
            Command::SculptLayers(LayerCommand::Create("Repair".into())),
            &ctx,
        );
        app.dispatch(Command::SculptLayers(LayerCommand::Visible(0, false)), &ctx);
        app.dispatch(Command::SculptLayers(LayerCommand::Strength(0, 0.)), &ctx);
        for _ in 0..8 {
            sidebar_frame(&mut app, &ctx, size, vec![]);
        }
        #[cfg(target_os = "linux")]
        capture_sidebar(&mut app, &ctx, size, "short-recovery");
        for label in [
            "Show recording layer",
            "Set recording strength to 100%",
            "Manage shapes and layers",
        ] {
            let mut point = None;
            for _ in 0..16 {
                let output = sidebar_frame(&mut app, &ctx, size, vec![]);
                point = visible_point(&output, label)
                    .filter(|p| egui::Rect::from_min_size(Pos2::ZERO, size).contains(*p));
                if point.is_some() {
                    break;
                }
                sidebar_frame(
                    &mut app,
                    &ctx,
                    size,
                    vec![
                        egui::Event::PointerMoved(Pos2::new(size.x - 100., size.y - 45.)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: Vec2::new(0., -100.),
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
            let point = point.unwrap_or_else(|| panic!("Unreachable {label} at scale {scale}"));
            #[cfg(target_os = "linux")]
            let point = if label == "Manage shapes and layers" {
                capture_sidebar(&mut app, &ctx, size, "short-recovered");
                let output = sidebar_frame(&mut app, &ctx, size, vec![]);
                visible_point(&output, label).expect("Manage remains visible after capture")
            } else {
                point
            };
            for pressed in [true, false] {
                sidebar_frame(
                    &mut app,
                    &ctx,
                    size,
                    vec![
                        egui::Event::PointerMoved(point),
                        button(point, pressed, egui::Modifiers::NONE),
                    ],
                );
            }
            for _ in 0..8 {
                sidebar_frame(&mut app, &ctx, size, vec![]);
            }
            if label == "Show recording layer" {
                assert!(app.document.native_layers().unwrap().layers()[0].visible());
            }
            if label == "Set recording strength to 100%" {
                assert_eq!(
                    app.document.native_layers().unwrap().layers()[0].strength(),
                    1.
                );
            }
        }
        assert_eq!(app.document.shape_target(), Some(target));
        assert_eq!(app.document.recording_layer(), Some(0));
        let submodels = app
            .ui
            .preferences
            .panels
            .iter()
            .find(|p| p.tool == Tool::Submodels)
            .unwrap();
        assert!(submodels.open);
        assert_eq!(
            app.ui
                .preferences
                .panels
                .iter()
                .find(|p| p.tool == Tool::Submodels)
                .unwrap()
                .dock,
            Dock::Floating
        );
        #[cfg(target_os = "linux")]
        capture_sidebar(&mut app, &ctx, size, "short-managed");
        let output = sidebar_frame(&mut app, &ctx, size, vec![]);
        assert!(visible_point(&output, "Shape Snapshots").is_some());
        assert!(visible_point(&output, "Capture Shape").is_some());
    }
}
