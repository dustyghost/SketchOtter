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

fn click(app: &mut App, ctx: &egui::Context, size: Vec2, label: &str) {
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
    let point = visible_point(&output, label).unwrap_or_else(|| {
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
    });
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
    let mut capture = crate::viewport::UiCapture::new([size.x as i32, size.y as i32]);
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
        if dock == Dock::Left {
            sidebar_frame(
                &mut app,
                &ctx,
                size,
                vec![
                    egui::Event::PointerMoved(Pos2::new(90., size.y - 80.)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0., -200.),
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            for _ in 0..8 {
                sidebar_frame(&mut app, &ctx, size, vec![]);
            }
        }
        let output = sidebar_frame(&mut app, &ctx, size, vec![]);
        let y = |label| visible_point(&output, label).unwrap().y;
        assert!(y("Sculpt Layers") < y("Shape Snapshots"));
        assert!(y("Shape Snapshots") < y("Layer Snapshots"));
        click(&mut app, &ctx, size, "Shape Snapshots");
        click(&mut app, &ctx, size, "Shape name");
        sidebar_frame(
            &mut app,
            &ctx,
            size,
            vec![egui::Event::Text("Before edits".into())],
        );
        click(&mut app, &ctx, size, "Capture Shape");
        assert_eq!(
            app.document.shape_snapshots().next().unwrap().name,
            "Before edits"
        );
        assert_eq!(
            app.document.shape_target(),
            None,
            "Capture must not select a source"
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
        assert!(visible_point(&output, "Restore source: Before edits").is_some());
        assert!(
            visible_point(
                &output,
                "Choose Record on a visible Sculpt Layer before using Restore Shape."
            )
            .is_some()
        );
        #[cfg(target_os = "linux")]
        capture_sidebar(&mut app, &ctx, size, "restore-brush");
        click(&mut app, &ctx, size, "Show Shape Snapshots");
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
        click(&mut app, &ctx, size, "Record");
        assert_eq!(app.document.native_layer_armed(), Some(0));
        assert_eq!(app.document.geometry_snapshot(), geometry);
        assert_eq!(app.document.history_counts(), history);
        click(&mut app, &ctx, size, "Sculpt Layers");
        click(&mut app, &ctx, size, "Shape Snapshots");
        let output = sidebar_frame(&mut app, &ctx, size, vec![]);
        assert!(visible_point(&output, "Record destination: Repairs").is_some());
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
