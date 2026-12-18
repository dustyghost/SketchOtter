//! One bounded real-control capture for opacity mode and emission colour picking.
use super::*;
#[test]
#[ignore = "requires Vulkan; clicks opacity mode and emission colour picker in full/compact layouts"]
fn opacity_controls_and_emission_picker_review() {
    use crate::{
        preferences::{Dock, Tool},
        sculpt::{
            Geometry, Kind, Material, Mesh, OpacityMode, Vec3,
            texture::{Channel, Texture},
        },
    };
    use egui::{Event, Pos2, Rect};
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_OPACITY_REVIEW")
            .or_else(|_| std::env::var("CLAY_GUIDE_PREVIEW"))
            .expect("capture directory"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let save_images = std::env::var_os("CLAY_GUIDE_SKIP_IMAGES").is_none();
    for size in [[1280, 900], [900, 700]] {
        let mut mesh = Mesh {
            vertices: vec![
                Vec3(-1., -1., 0.),
                Vec3(1., -1., 0.),
                Vec3(1., 1., 0.),
                Vec3(-1., 1., 0.),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            quads: vec![[0, 1, 2, 3]],
            mask: vec![0.; 4],
            ..Default::default()
        };
        mesh.uv = mesh.unwrap_uv(true, 0.01, &|| false).unwrap();
        mesh.uv.textures.push(
            Texture::new(
                Channel::Opacity,
                16,
                &Material {
                    opacity: 0.5,
                    ..Default::default()
                },
            )
            .unwrap(),
        );
        mesh.uv
            .textures
            .push(Texture::new(Channel::Emission, 16, &Material::default()).unwrap());
        let mut background = mesh.clone();
        background.uv.textures.clear();
        for p in &mut background.vertices {
            p.0 *= 1.25;
            p.1 *= 1.25;
            p.2 = -0.25;
        }
        background.uv = background.unwrap_uv(true, 0.01, &|| false).unwrap();
        let mut checker = Texture::new(Channel::Color, 16, &Material::default()).unwrap();
        for y in 0..16 {
            for x in 0..16 {
                let c = if (x / 4 + y / 4) % 2 == 0 { 0.15 } else { 0.85 };
                checker.pixels.set_pixel(y * 16 + x, [c, c, c, 1.]);
            }
        }
        background.uv.textures.push(checker);
        let mut geometry = Geometry::new(mesh);
        geometry.submodels.push(crate::sculpt::Submodel {
            name: "Background".into(),
            metadata: Default::default(),
            mesh: background,
            mesh_settings: Default::default(),
        });
        let mut app = App::default();
        app.document.replace_geometry(geometry).unwrap();
        app.ui.selected = app
            .document
            .brushes()
            .iter()
            .position(|b| b.kind == Kind::Paint)
            .unwrap();
        let mut brush = app.document.brushes()[app.ui.selected].clone();
        brush.material.emission = [0.25, 0.5, 0.75];
        brush.material.emission_strength = 0.75;
        app.document.update_brush(app.ui.selected, brush).unwrap();
        app.ui.narrow_panel = Some(Dock::Right);
        for panel in &mut app.ui.preferences.panels {
            panel.dock = if panel.tool == Tool::Brush {
                Dock::Right
            } else {
                Dock::Hidden
            };
            panel.open = true;
        }
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        app.dispatch(
            Command::Texture(textures::TextureCommand::Paint(Some(Channel::Opacity))),
            &ctx,
        );
        let mut capture = crate::viewport::UiCapture::new(size);
        app.viewport.initialize_renderer(&capture.state).unwrap();
        let frame = |app: &mut App, events: Vec<Event>| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(size[0] as f32, size[1] as f32),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    for command in app.ui.toolbar(ctx, &app.document, &app.camera) {
                        app.dispatch(command, ctx);
                    }
                    for command in app
                        .ui
                        .brush_panel(ctx, &app.document, "QA", 1., &app.camera)
                    {
                        app.dispatch(command, ctx);
                    }
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            )
        };
        let point = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Text(t) = &shape.shape
                        && t.galley.text() == label
                    {
                        let p = t.pos + t.galley.size() * 0.5;
                        return shape.clip_rect.contains(p).then_some(p);
                    }
                    None
                })
                .max_by(|a, b| a.x.total_cmp(&b.x))
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut out = frame(&mut app, vec![]);
        for _ in 0..4 {
            capture.render_without_readback(&ctx, out);
            out = frame(&mut app, vec![]);
        }
        for _ in 0..10 {
            if point(&out, "Cutout").is_some() {
                break;
            }
            capture.render_without_readback(&ctx, out);
            out = frame(
                &mut app,
                vec![
                    Event::PointerMoved(Pos2::new(size[0] as f32 - 100., size[1] as f32 * 0.5)),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0., -180.),
                        modifiers: Default::default(),
                    },
                ],
            );
            capture.render_without_readback(&ctx, out);
            out = frame(&mut app, vec![]);
        }
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        if save_images {
            let pixels = capture.render(&ctx, out.clone());
            capture.save(
                directory.join(format!("opacity-{}-cutout.png", size[0])),
                &pixels,
            );
        } else {
            capture.render_without_readback(&ctx, out.clone());
        }
        let pos = point(&out, "Cutout").expect("visible Cutout control");
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![]);
        let pos = point(&out, "Transparent").expect("open Transparent choice");
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![]);
        assert_eq!(
            app.document.model(0).unwrap().metadata.opacity_mode,
            OpacityMode::Transparent
        );
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        assert_eq!(app.document.mesh(), &before.mesh);
        if save_images {
            let pixels = capture.render(&ctx, out);
            capture.save(
                directory.join(format!("opacity-{}-transparent.png", size[0])),
                &pixels,
            );
        } else {
            capture.render_without_readback(&ctx, out);
        }
        app.dispatch(
            Command::Texture(textures::TextureCommand::Paint(Some(Channel::Emission))),
            &ctx,
        );
        out = frame(&mut app, vec![]);
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![]);
        capture.render_without_readback(&ctx, out);
        let mut pos = ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::new("emission_colour_button")))
            .expect("colour picker rendered")
            .center();
        for _ in 0..10 {
            if pos.y > 140. && pos.y < size[1] as f32 - 24. {
                break;
            }
            out = frame(
                &mut app,
                vec![
                    Event::PointerMoved(Pos2::new(size[0] as f32 - 100., size[1] as f32 * 0.5)),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(
                            0.,
                            if pos.y > size[1] as f32 - 24. {
                                -150.
                            } else {
                                150.
                            },
                        ),
                        modifiers: Default::default(),
                    },
                ],
            );
            capture.render_without_readback(&ctx, out);
            out = frame(&mut app, vec![]);
            capture.render_without_readback(&ctx, out);
            pos = ctx
                .data(|d| d.get_temp::<Rect>(egui::Id::new("emission_colour_button")))
                .unwrap()
                .center();
        }
        out = frame(&mut app, vec![Event::PointerMoved(pos), button(pos, true)]);
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![button(pos, false)]);
        capture.render_without_readback(&ctx, out);
        out = frame(&mut app, vec![]);
        assert!(
            egui::Popup::is_any_open(&ctx),
            "Emission colour picker must open"
        );
        if save_images {
            let pixels = capture.render(&ctx, out);
            capture.save(
                directory.join(format!("emission-{}-picker.png", size[0])),
                &pixels,
            );
        } else {
            capture.render_without_readback(&ctx, out);
        }
        for (actual, expected) in app.document.brushes()[app.ui.selected]
            .material
            .emission
            .into_iter()
            .zip([0.25, 0.5, 0.75])
        {
            assert!((actual - expected).abs() < 1e-6);
        }
        app.viewport.destroy_renderer();
    }
}

#[test]
#[ignore = "manual private-project capture; requires CLAY_OPACITY_PROJECT and Vulkan"]
fn opacity_saved_project_manual_review() {
    use crate::sculpt::OpacityMode;
    let source = std::env::var("CLAY_OPACITY_PROJECT").expect("saved project copy");
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_OPACITY_REVIEW").expect("private capture directory"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let mut app = App::default();
    app.document
        .replace_project(crate::persistence::load_project(&source).unwrap(), &source)
        .unwrap();
    eprintln!(
        "saved format {}, models {}, active vertices {}, initial opacity mode {:?}",
        app.document.project().version,
        app.document.model_count(),
        app.document.mesh().vertices.len(),
        app.document
            .model(app.document.active_model_index())
            .unwrap()
            .metadata
            .opacity_mode
    );
    let size = [900, 800];
    let mut capture = crate::viewport::UiCapture::new(size);
    app.viewport.initialize_renderer(&capture.state).unwrap();
    let ctx = egui::Context::default();
    let original = app.document.mesh().clone();
    for mode in [OpacityMode::Cutout, OpacityMode::Transparent] {
        let index = app.document.active_model_index();
        let model = app.document.model(index).unwrap();
        let mut metadata = model.metadata.clone();
        metadata.opacity_mode = mode;
        app.document
            .set_model_metadata(index, model.name.into(), metadata)
            .unwrap();
        for frame in 0..3 {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(size[0] as f32, size[1] as f32),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_viewport(ui));
                },
            );
            let pixels = capture.render(&ctx, out);
            if frame == 0 {
                app.dispatch(Command::ResetView, &ctx);
            }
            if frame == 2 {
                capture.save(
                    directory.join(format!("saved-{}.png", mode.label().to_lowercase())),
                    &pixels,
                );
            }
        }
        assert_eq!(
            app.document.mesh(),
            &original,
            "mode must not alter saved paint"
        );
    }
    app.viewport.destroy_renderer();
    crate::persistence::save_project(
        directory.join("opacity-review-copy.clay").to_str().unwrap(),
        &app.document.project(),
    )
    .unwrap();
}
