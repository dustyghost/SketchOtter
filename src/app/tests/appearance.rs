use super::*;
use crate::{
    preferences::BuiltinMenu,
    sculpt::{
        Geometry, Kind, Material, Primitive, PrimitiveKind,
        texture::{Channel, Precision},
    },
};

struct AppearanceHarness {
    app: App,
    ctx: egui::Context,
    size: [i32; 2],
    output: egui::FullOutput,
    #[cfg(target_os = "linux")]
    capture: Option<crate::viewport::UiCapture>,
    #[cfg(target_os = "linux")]
    pixels: Vec<u8>,
    time: f64,
    alpha: bool,
}
impl AppearanceHarness {
    fn new(size: [i32; 2], _capture: bool) -> Self {
        let mut app = App::default();
        app.document
            .replace_geometry(Geometry::new(
                Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap(),
            ))
            .unwrap();
        let ctx = egui::Context::default();
        ctx.style_mut(|s| s.animation_time = 0.);
        Self {
            app,
            ctx,
            size,
            output: Default::default(),
            #[cfg(target_os = "linux")]
            capture: _capture.then(|| crate::viewport::UiCapture::new(size)),
            #[cfg(target_os = "linux")]
            pixels: vec![],
            time: 0.,
            alpha: false,
        }
    }
    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.1;
        let mut commands = Vec::new();
        self.output = self.ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(self.size[0] as f32, self.size[1] as f32),
                )),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ctx| {
                commands.extend(
                    self.app
                        .ui
                        .toolbar(ctx, &self.app.document, &self.app.camera),
                );
                if self.alpha {
                    commands.extend(self.app.ui.brush_panel(
                        ctx,
                        &self.app.document,
                        "Review",
                        1.,
                        &self.app.camera,
                    ));
                }
                commands.extend(self.app.ui.uv_window(ctx, &self.app.document, &[]));
                self.app
                    .ui
                    .search_dialog(ctx, &self.app.document, &mut commands);
                egui::CentralPanel::default().show(ctx, |_ui| {});
            },
        );
        #[cfg(target_os = "linux")]
        if let Some(capture) = &mut self.capture {
            self.pixels = capture.render(&self.ctx, self.output.clone());
        }
        for command in commands {
            self.app.dispatch(command, &self.ctx);
        }
    }
    fn point(&self, label: &str) -> Option<Pos2> {
        self.output
            .shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    let p = t.pos + t.galley.size() * 0.5;
                    (s.clip_rect.shrink(2.).contains(p) && self.ctx.content_rect().contains(p))
                        .then_some(p)
                }
                _ => None,
            })
    }
    fn scroll(&mut self, delta: f32) {
        self.frame(vec![
            egui::Event::PointerMoved(Pos2::new(42., 350.)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0., delta),
                modifiers: Default::default(),
            },
        ]);
        self.frame(vec![]);
    }
    fn reach(&mut self, label: &str) -> Pos2 {
        self.frame(vec![]);
        if let Some(p) = self.point(label) {
            return p;
        }
        self.scroll(10000.);
        for _ in 0..80 {
            if let Some(p) = self.point(label) {
                return p;
            }
            self.scroll(-100.);
        }
        let labels: Vec<_> = self
            .output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if s.clip_rect.contains(t.pos) => Some(t.galley.text()),
                _ => None,
            })
            .collect();
        panic!("Unreachable control {label}: {labels:?}");
    }
    fn click(&mut self, label: &str) {
        let mut p = self.reach(label);
        // Let wheel easing settle before aiming at a control in a restored panel.
        for _ in 0..12 {
            self.frame(vec![]);
            let next = self.point(label).unwrap_or_else(|| self.reach(label));
            let settled = p.distance(next) < 0.1;
            p = next;
            if settled {
                break;
            }
        }
        self.frame(vec![egui::Event::PointerMoved(p), primary_event(p, true)]);
        self.frame(vec![primary_event(p, false)]);
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn open(&mut self, action: Action) {
        self.app.dispatch(Command::Action(action), &self.ctx);
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn save(&self, _name: &str) {
        #[cfg(target_os = "linux")]
        if let Some(capture) = &self.capture {
            let directory = std::path::PathBuf::from(
                std::env::var("CLAY_APPEARANCE_REVIEW")
                    .unwrap_or_else(|_| "/tmp/clay-appearance-review".into()),
            );
            std::fs::create_dir_all(&directory).unwrap();
            capture.save(
                directory.join(format!("{_name}-{}x{}.png", self.size[0], self.size[1])),
                &self.pixels,
            );
        }
    }
}

fn texture_workflow(size: [i32; 2], capture: bool) {
    let mut h = AppearanceHarness::new(size, capture);
    h.open(Action::OpenTextures);
    assert_ne!(
        h.app.document.brushes()[h.app.ui.selected].kind,
        Kind::Paint
    );
    h.click("Create library image");
    let first = h.app.ui.uv.asset_selected.unwrap();
    assert!(h.app.document.mesh().uv.textures.is_empty());
    assert!(h.app.document.texture_asset(first).is_some());
    h.click("Create / import image"); // reclaim space after the first creation
    h.reach("Selected image: Colour image");
    h.save("texture-created");
    h.click("Generate UVs for this model");
    finish_mesh_job(&mut h.app);
    h.frame(vec![]);
    assert!(h.app.document.mesh().uv.current(h.app.document.mesh()));
    h.click("Assign selected to model");
    assert_eq!(h.app.document.mesh().uv.textures[0].id, first);
    h.click("Duplicate image");
    let second = h.app.ui.uv.asset_selected.unwrap();
    assert_ne!(first, second);
    assert_eq!(
        h.app.document.mesh().uv.textures[0].id,
        first,
        "duplicating does not reassign"
    );
    h.click("Assign selected to model");
    assert_eq!(h.app.document.mesh().uv.textures[0].id, second);
    h.click("Unassign selected image");
    assert!(h.app.document.mesh().uv.textures.is_empty());
    assert!(h.app.document.texture_asset(second).is_some());
    h.click("Delete unused image…");
    h.click("Delete unused image");
    assert!(h.app.document.texture_asset(second).is_none());
    h.app.dispatch(Command::Undo, &h.ctx);
    assert!(h.app.document.texture_asset(second).is_some());
    h.app.ui.uv.asset_selected = Some(first);
    h.frame(vec![]);
    h.click("Assign selected to model");
    h.app.document.duplicate_model(false).unwrap();
    h.frame(vec![]);
    assert_eq!(h.app.document.texture_users(first).len(), 2);
    h.reach("Replace image pixels…");
    h.click("Replace image pixels…");
    h.reach("Choose replacement file…");
    h.save("texture-shared-replace");
    h.click("Keep current pixels");
    let before = h.app.document.geometry_snapshot();
    h.click("Colour image copy");
    assert_eq!(
        h.app.document.geometry_snapshot(),
        before,
        "browsing never assigns"
    );
    assert_eq!(h.app.ui.uv.asset_selected, Some(second));
    h.click("Export selected image");
    let export = std::env::temp_dir().join(format!(
        "clay-library-export-{}.png",
        crate::sculpt::texture::Texture::new_id()
    ));
    h.click("selected-image.png");
    h.frame(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            },
        },
        egui::Event::Text(export.to_string_lossy().into()),
    ]);
    h.click("Export selected pixels");
    let exported = crate::persistence::texture::load(export.to_str().unwrap(), Channel::Color)
        .unwrap_or_else(|error| panic!("Export selected image: {error}; {}", h.app.ui.status));
    assert_eq!(
        exported.pixels,
        h.app.document.texture_asset(second).unwrap().pixels
    );
    std::fs::remove_file(export).unwrap();
    assert_eq!(
        h.app.document.mesh().uv.textures[0].id,
        first,
        "export addresses the selected asset without reassigning it"
    );
    h.app.ui.uv.asset_selected = Some(first);
    h.frame(vec![]);
    h.click("Paint assigned image");
    assert_eq!(h.app.document.texture_paint, Some(Channel::Color));
    assert_eq!(
        h.app.document.brushes()[h.app.ui.selected].kind,
        Kind::Paint
    );
    assert!(!h.app.ui.uv.open);
}

#[test]
fn appearance_texture_controls_normal_and_compact() {
    for size in [[1200, 900], [720, 600]] {
        texture_workflow(size, false);
    }
}

#[test]
fn appearance_material_controls_without_selecting_paint() {
    let mut h = AppearanceHarness::new([900, 700], false);
    let sculpt = h.app.ui.selected;
    let index = h.app.ui.paint_input_index(&h.app.document).unwrap();
    h.open(Action::OpenMaterials);
    h.click("Copper");
    assert_eq!(h.app.ui.selected, sculpt);
    assert!(h.app.document.mesh().materials.is_empty());
    assert_eq!(
        h.app.document.brushes()[index].material.primary_asset(),
        Some(5)
    );
    h.click("Assign material to model");
    assert!(
        h.app
            .document
            .mesh()
            .materials
            .iter()
            .all(|m| *m == Material::examples()[4].1.with_link(5))
    );
    h.app.dispatch(Command::Undo, &h.ctx);
    assert!(h.app.document.mesh().materials.is_empty());
    h.app.ui.preferences.pinned_menus.clear();
    h.open(Action::OpenColours);
    h.click("+ Colour");
    h.click("Add colour");
    assert_eq!(h.app.ui.selected, sculpt);
    assert!(h.app.document.mesh().materials.is_empty());
    assert_eq!(
        h.app.document.brushes()[index].material.primary_asset(),
        Some(5)
    );
    h.click("Paint with these inputs");
    assert_eq!(h.app.ui.selected, index);
    assert!(
        h.app
            .ui
            .preferences
            .pinned_menus
            .iter()
            .any(|p| p.menu == BuiltinMenu::Colours)
    );
}

#[test]
fn appearance_actions_preserve_docked_layout_and_preset_inputs() {
    let mut h = AppearanceHarness::new([900, 700], false);
    h.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::Materials, crate::preferences::Dock::Right);
    h.app
        .ui
        .preferences
        .menu_sections
        .iter_mut()
        .find(|s| s.menu == BuiltinMenu::Materials)
        .unwrap()
        .open = false;
    h.open(Action::OpenMaterials);
    assert!(h.app.ui.preferences.pinned_menus.is_empty());
    assert!(
        h.app
            .ui
            .preferences
            .menu_sections
            .iter()
            .any(|s| s.menu == BuiltinMenu::Materials && s.open)
    );
    let original = h.app.ui.paint_input_index(&h.app.document).unwrap();
    let mut custom = crate::sculpt::Brush::new(Kind::Paint);
    custom.name = "HDR detail".into();
    custom.texture_colour = Some([4., -1., 0.5]);
    let index = h.app.document.append_brush(custom.clone()).unwrap();
    h.app.ui.select_brush(index, &h.app.document);
    h.app.ui.select_brush(0, &h.app.document);
    assert_eq!(h.app.ui.paint_input_index(&h.app.document), Some(index));
    h.app
        .texture_command(crate::app::textures::TextureCommand::Paint(None))
        .unwrap();
    assert_eq!(h.app.ui.selected, index);
    assert_eq!(
        h.app.document.brushes()[index].texture_colour,
        custom.texture_colour
    );
    assert_eq!(h.app.document.brushes()[index].material, custom.material);
    assert_ne!(index, original);
}

#[test]
fn appearance_import_replace_float_and_export_bind_image_identity() {
    let mut h = AppearanceHarness::new([900, 700], false);
    let directory = std::env::temp_dir().join(format!(
        "clay-appearance-{}",
        crate::sculpt::texture::Texture::new_id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("source.exr");
    let mut image = crate::sculpt::texture::Texture::new_with_precision(
        Channel::Color,
        16,
        &Material::default(),
        Precision::Float32,
    )
    .unwrap();
    image.pixels.set_pixel(0, [4., -1., 0.25, 0.5]);
    crate::persistence::texture::save(&path, &image).unwrap();
    h.app
        .import_asset(
            crate::command::AssetKind::Texture,
            path.to_string_lossy().into(),
        )
        .unwrap();
    let id = h.app.ui.uv.asset_selected.unwrap();
    assert!(h.app.document.mesh().uv.textures.is_empty());
    let before = h.app.document.texture_asset(id).unwrap().clone();
    image.pixels.set_pixel(0, [8., -2., 0.5, 1.]);
    crate::persistence::texture::save(&path, &image).unwrap();
    h.app
        .import_asset(
            crate::command::AssetKind::ReplaceTexture(id),
            path.to_string_lossy().into(),
        )
        .unwrap();
    assert_eq!(
        h.app.document.texture_asset(id).unwrap().pixels,
        image.pixels
    );
    h.app.dispatch(Command::Undo, &h.ctx);
    assert_eq!(h.app.document.texture_asset(id), Some(&before));
    let project_path = directory.join("library.clay");
    crate::persistence::save_project(project_path.to_str().unwrap(), &h.app.document.project())
        .unwrap();
    let saved = crate::persistence::load_project(project_path.to_str().unwrap()).unwrap();
    assert_eq!(saved.scene.texture_library[0], before);
    std::fs::remove_dir_all(directory).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "manual appearance workflow captures with actual controls; requires Vulkan"]
fn appearance_workflow_offscreen_review() {
    for size in [[1200, 900], [720, 600]] {
        texture_workflow(size, true);
    }
    let mut comparison = AppearanceHarness::new([1200, 900], true);
    for panel in &mut comparison.app.ui.preferences.panels {
        panel.dock = if panel.tool == crate::preferences::Tool::Alpha {
            crate::preferences::Dock::Right
        } else {
            crate::preferences::Dock::Hidden
        };
    }
    comparison.alpha = true;
    comparison.open(Action::OpenTextures);
    comparison.click("Create library image");
    comparison.click("Create / import image");
    comparison.save("textures-beside-alphas");
    for size in [[1200, 900], [720, 600]] {
        let mut h = AppearanceHarness::new(size, true);
        h.open(Action::OpenMaterials);
        h.click("Copper");
        h.save("materials");
        h.click("Assign material to model");
        h.click("Edit shared project material");
        h.reach("Shared colour");
        h.save("shared-material");
        h.app.ui.preferences.pinned_menus.clear();
        h.open(Action::OpenColours);
        h.save("colours");
    }
}

fn colour_pair_workflow(size: [i32; 2], capture: bool) {
    let mut h = AppearanceHarness::new(size, capture);
    h.app.ui.preferences.compact_toolbar = true;
    h.alpha = true;
    // This workflow checks an always-visible custom appearance panel. The fresh
    // workspace keeps Tool controls in the menu bar until the artist docks it.
    let controls = h
        .app
        .ui
        .preferences
        .menus
        .iter_mut()
        .find(|menu| {
            menu.items
                .iter()
                .any(|item| item.action == Some(Action::AppearanceControls))
        })
        .unwrap();
    controls.placement = crate::preferences::Placement::LeftPanel;
    controls.expanded = true;
    h.app.ui.narrow_panel = Some(crate::preferences::Dock::Left);
    for panel in &mut h.app.ui.preferences.panels {
        panel.dock = crate::preferences::Dock::Hidden;
    }
    let sculpt = h.app.ui.selected;
    let input = h.app.ui.paint_input_index(&h.app.document).unwrap();
    h.open(Action::OpenMaterials);
    h.click("Copper");
    let copper = h.app.document.brushes()[input].material.clone();
    let geometry = h.app.document.geometry_snapshot();
    h.app.ui.preferences.pinned_menus.clear();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(
        h.point("Material: Copper").is_some(),
        "selected material stays visible in the custom Tool controls panel with a compact toolbar"
    );
    assert!(h.point("Primary").is_some());
    assert!(h.point("Secondary").is_some());
    h.save("appearance-strip");
    h.open(Action::OpenColours);
    h.click("Secondary");
    h.click("Default colour");
    assert_eq!(h.app.document.brushes()[input].material, copper);
    assert_eq!(
        h.app.document.brushes()[input].secondary_colour,
        Material::default().base_color
    );
    // The palette picker targets the highlighted secondary slot too.
    h.click("+ Colour");
    let title = h.reach("Add palette colour");
    let p = title + Vec2::new(0., 140.);
    h.frame(vec![egui::Event::PointerMoved(p), primary_event(p, true)]);
    h.frame(vec![primary_event(p, false)]);
    h.click("Add colour");
    let secondary = h.app.document.brushes()[input].secondary_colour;
    assert_ne!(secondary, Material::default().base_color);
    assert_eq!(h.app.document.brushes()[input].material, copper);
    h.save("primary-secondary-colours");
    h.click("Swap colours");
    assert_eq!(
        h.app.document.brushes()[input].material.base_color,
        secondary
    );
    assert_eq!(
        h.app.document.brushes()[input].secondary_colour,
        copper.base_color
    );
    h.click("Reset colours");
    let brush = &h.app.document.brushes()[input];
    assert_eq!(brush.material.base_color, Material::default().base_color);
    assert_eq!(brush.secondary_colour, [1.; 3]);
    assert_eq!(brush.material.roughness, copper.roughness);
    assert_eq!(h.app.document.geometry_snapshot(), geometry);
    h.app.ui.preferences.pinned_menus.clear();
    h.open(Action::OpenMaterials);
    h.click("Default clay");
    assert_eq!(
        h.app.document.brushes()[input].material,
        Material::default().with_link(Material::DEFAULT_PRESET_ID)
    );
    h.app.ui.preferences.pinned_menus.clear();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.point("Material: Default clay").is_some());
    assert_eq!(h.app.ui.selected, sculpt);
    assert_eq!(h.app.document.mesh(), &geometry.mesh);
    h.save("appearance-defaults");
    h.open(Action::OpenColours);
    h.click("Secondary");
    h.click("Sample colour");
    h.app
        .sample_surface_material(Material::from_srgb([0.9, 0.1, 0.3], 0.1, 1.))
        .unwrap();
    assert_eq!(
        h.app.document.brushes()[input].material,
        Material::default().with_link(Material::DEFAULT_PRESET_ID)
    );
    assert_eq!(
        h.app.document.brushes()[input].secondary_colour,
        Material::from_srgb([0.9, 0.1, 0.3], 0.1, 1.).base_color
    );
    let brush = h.app.document.brushes()[input].clone();
    let saved = crate::persistence::json_bytes(&h.app.document.project()).unwrap();
    h.app
        .document
        .replace_project(serde_json::from_slice(&saved).unwrap(), "colour-pair.clay")
        .unwrap();
    assert!(h.app.document.brushes()[input] == brush);
    h.app.ui.preferences.pinned_menus.clear();
    h.open(Action::OpenUv);
    h.click("Expand editor");
    assert!(h.point("Restore window").is_some());
    h.save("appearance-expanded-uv");
    h.click("Swap colours");
    assert_eq!(
        h.app.document.brushes()[input].material.base_color,
        brush.secondary_colour
    );
    h.click("Restore window");
    h.save("appearance-restored-uv");
    h.click("Expand editor");
    h.click("Material: Default clay");
    assert!(!h.app.ui.uv.open);
    h.save("appearance-uv-material-selection");
    h.click("Default clay");
    h.save("appearance-uv-material-default");
    assert_eq!(
        h.app.document.brushes()[input].material,
        Material::default().with_link(Material::DEFAULT_PRESET_ID)
    );
}

#[test]
fn appearance_colour_pair_controls_and_defaults() {
    for size in [[1200, 900], [720, 600]] {
        colour_pair_workflow(size, false);
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "manual persistent material and colour-pair layout review; requires Vulkan"]
fn appearance_colour_pair_offscreen_review() {
    for size in [[1200, 900], [720, 600]] {
        colour_pair_workflow(size, true);
    }
}

#[test]
fn appearance_colour_pair_legacy_hdr_and_validation() {
    let mut h = AppearanceHarness::new([900, 700], false);
    let input = h.app.ui.paint_input_index(&h.app.document).unwrap();
    let mut brush = h.app.document.brushes()[input].clone();
    brush.material = Material::examples()[4].1.clone();
    brush.texture_colour = Some([3., -1., 0.5]);
    let mut legacy = serde_json::to_value(&brush).unwrap();
    legacy.as_object_mut().unwrap().remove("secondary_colour");
    legacy
        .as_object_mut()
        .unwrap()
        .remove("secondary_texture_colour");
    let restored: crate::sculpt::Brush = serde_json::from_value(legacy).unwrap();
    assert_eq!(restored.material, brush.material);
    assert_eq!(restored.texture_colour, brush.texture_colour);
    assert_eq!(restored.secondary_colour, [1.; 3]);
    brush.secondary_colour = [0.1, 0.2, 0.3];
    // Equal HDR values must survive a swap even if the bounded colours differ.
    brush.secondary_texture_colour = brush.texture_colour;
    h.app.document.update_brush(input, brush.clone()).unwrap();
    h.app
        .dispatch(Command::Action(Action::SwapPaintColours), &h.ctx);
    assert_eq!(
        h.app.document.brushes()[input].texture_colour,
        brush.texture_colour
    );
    assert_eq!(
        h.app.document.brushes()[input].material.base_color,
        brush.secondary_colour
    );
    h.app
        .dispatch(Command::Action(Action::SwapPaintColours), &h.ctx);
    assert_eq!(h.app.document.brushes()[input].material, brush.material);
    assert_eq!(
        h.app.document.brushes()[input].secondary_colour,
        brush.secondary_colour
    );
    let mut invalid = brush.clone();
    invalid.secondary_colour[0] = f32::NAN;
    assert!(crate::sculpt::validate_brush(&invalid).is_err());
    invalid.secondary_colour = [1.; 3];
    invalid.secondary_texture_colour = Some([f32::INFINITY; 3]);
    assert!(crate::sculpt::validate_brush(&invalid).is_err());
    h.app
        .dispatch(Command::Action(Action::ResetPaintColours), &h.ctx);
    assert_eq!(h.app.document.brushes()[input].texture_colour, None);
    assert_eq!(
        h.app.document.brushes()[input].secondary_texture_colour,
        None
    );
    h.app
        .dispatch(Command::Action(Action::DefaultPaintMaterial), &h.ctx);
    assert_eq!(
        h.app.document.brushes()[input].material,
        Material::default().with_link(Material::DEFAULT_PRESET_ID)
    );
}

fn default_material_workflow(size: [i32; 2], capture: bool) {
    let mut h = AppearanceHarness::new(size, capture);
    h.app.ui.preferences.compact_toolbar = true;
    h.alpha = true;
    for panel in &mut h.app.ui.preferences.panels {
        panel.dock = crate::preferences::Dock::Hidden;
    }
    let input = h.app.ui.paint_input_index(&h.app.document).unwrap();
    let mesh = h.app.document.mesh().clone();
    h.open(Action::OpenMaterials);
    h.click("Default clay");
    let id = Material::DEFAULT_PRESET_ID;
    assert_eq!(
        h.app.document.brushes()[input].material.primary_asset(),
        Some(id)
    );
    h.save("materials");
    h.click("Edit shared project material");
    h.click("Copy material");
    let copy_id = h.app.document.brushes()[input]
        .material
        .primary_asset()
        .unwrap();
    assert_ne!(copy_id, id);
    let mut copy = h
        .app
        .document
        .materials()
        .iter()
        .find(|a| a.id == copy_id)
        .unwrap()
        .clone();
    assert_eq!(copy.name, "Default clay copy");
    copy.material.roughness = 0.9;
    h.app.dispatch(Command::SaveMaterial(copy), &h.ctx);
    h.frame(vec![]);
    h.reach("Shared colour");
    h.save("default-material-copy");
    assert_eq!(
        h.app
            .document
            .materials()
            .iter()
            .find(|a| a.id == id)
            .unwrap()
            .material,
        Material::default()
    );
    h.click("Reset material");
    assert_eq!(
        h.app.document.brushes()[input].material,
        Material::default().with_link(copy_id)
    );
    h.click("Default clay");
    let mut original = h
        .app
        .document
        .materials()
        .iter()
        .find(|a| a.id == id)
        .unwrap()
        .clone();
    original.material.roughness = 0.8;
    h.app
        .dispatch(Command::SaveMaterial(original.clone()), &h.ctx);
    h.app
        .dispatch(Command::Action(Action::DefaultPaintMaterial), &h.ctx);
    assert_eq!(
        h.app.document.brushes()[input].material,
        original.material.with_link(id)
    );
    h.click("Reset material");
    assert_eq!(
        h.app.document.brushes()[input].material,
        Material::default().with_link(id)
    );
    assert_eq!(h.app.document.mesh(), &mesh);
    h.app.ui.preferences.pinned_menus.clear();
    h.open(Action::OpenColours);
    h.save("colours");
}

#[test]
fn appearance_default_material_uses_regular_copy_edit_and_reset() {
    default_material_workflow([720, 600], false);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "manual regular default material review; requires Vulkan"]
fn appearance_default_material_offscreen_review() {
    for size in [[1200, 900], [720, 600]] {
        default_material_workflow(size, true);
    }
}

#[test]
fn colour_swap_preserves_selected_material_through_editor_history_and_reload() {
    let mut h = AppearanceHarness::new([900, 700], false);
    h.open(Action::OpenMaterials);
    h.click("Copper");
    let input = h.app.ui.paint_input_index(&h.app.document).unwrap();
    let original = h.app.document.brushes()[input].material.clone();
    let asset = h
        .app
        .document
        .materials()
        .iter()
        .find(|a| a.id == 5)
        .unwrap()
        .clone();
    h.app
        .dispatch(Command::Action(Action::SwapPaintColours), &h.ctx);
    h.frame(vec![]);
    h.frame(vec![]);
    h.click("Edit shared project material");
    let swapped = h.app.document.brushes()[input].material.clone();
    assert_eq!(swapped.primary_asset(), Some(5));
    assert_eq!(swapped.base_color, [1.; 3]);
    assert!(h.point("Selected material: Copper").is_some());
    assert_eq!(
        h.app.document.materials().iter().find(|a| a.id == 5),
        Some(&asset)
    );
    h.app
        .dispatch(Command::AssignModelMaterial(swapped.clone()), &h.ctx);
    let mut edited = asset.clone();
    edited.material.roughness = 0.8;
    edited.material.base_color = [0.1, 0.2, 0.3];
    h.app
        .dispatch(Command::SaveMaterial(edited.clone()), &h.ctx);
    h.frame(vec![]);
    let brush = &h.app.document.brushes()[input];
    assert_eq!(brush.material.primary_asset(), Some(5));
    assert_eq!(brush.material.base_color, [1.; 3]);
    assert_eq!(brush.material.roughness, 0.8);
    assert!(
        h.app
            .document
            .mesh()
            .materials
            .iter()
            .all(|m| m.base_color == [1.; 3] && m.roughness == 0.8)
    );
    h.app.dispatch(Command::Undo, &h.ctx);
    h.frame(vec![]);
    assert_eq!(h.app.document.brushes()[input].material.base_color, [1.; 3]);
    assert_eq!(
        h.app.document.brushes()[input].material.roughness,
        original.roughness
    );
    let saved = crate::persistence::json_bytes(&h.app.document.project()).unwrap();
    h.app
        .document
        .replace_project(
            serde_json::from_slice(&saved).unwrap(),
            "colour-override.clay",
        )
        .unwrap();
    h.frame(vec![]);
    assert_eq!(h.app.document.brushes()[input].material, swapped);
    h.app
        .dispatch(Command::Action(Action::SwapPaintColours), &h.ctx);
    h.frame(vec![]);
    assert_eq!(
        h.app.document.brushes()[input].material.primary_asset(),
        Some(5)
    );
    assert_eq!(
        h.app.document.brushes()[input].material.unlinked(),
        original.unlinked()
    );
}

#[test]
fn bake_maps_visible_entries_open_setup_in_full_and_compact_workspaces() {
    let mut full = AppearanceHarness::new([1400, 900], false);
    full.click("Textures");
    full.click("Bake maps…");
    assert!(full.app.ui.detail_bake.open);
    assert!(full.app.ui.detail_bake.source.is_none());

    let mut compact = AppearanceHarness::new([700, 555], false);
    compact.open(Action::OpenUv);
    compact.click("Bake maps");
    assert!(compact.app.ui.detail_bake.open);
    assert!(compact.app.ui.detail_bake.source.is_none());
    compact.app.ui.detail_bake.open = false;
    compact.app.ui.uv.open = false;
    compact.open(Action::Search);
    compact.frame(vec![egui::Event::Text("bake maps".into())]);
    assert!(compact.point("Bake maps…").is_some());
    compact.click("Run");
    assert!(compact.app.ui.detail_bake.open);
    assert!(!compact.app.ui.search_open());
}

#[test]
fn texture_workspace_tabs_keep_model_and_image_destinations_unchanged() {
    use crate::ui::uv::TexturePage;
    for size in [[1400, 900], [700, 555]] {
        let mut h =
            AppearanceHarness::new(size, std::env::var_os("CLAY_APPEARANCE_REVIEW").is_some());
        let before = h.app.document.geometry_snapshot();
        let history = h.app.document.history_counts();
        h.open(Action::OpenUv);
        h.save("workspace-uv");
        assert_eq!(h.app.ui.uv.page, TexturePage::Uv);
        h.click("Paint & images");
        assert_eq!(h.app.ui.uv.page, TexturePage::Paint);
        h.save("workspace-paint");
        assert!(
            h.point("Start texture painting: this model needs current UVs.")
                .is_some()
        );
        h.click("Bake maps");
        assert_eq!(h.app.ui.uv.page, TexturePage::Bake);
        h.save("workspace-bake");
        assert!(h.point("Open UV layout…").is_some());
        h.click("Export");
        assert_eq!(h.app.ui.uv.page, TexturePage::Export);
        h.save("workspace-export");
        assert!(h.point("Export textures for Model").is_some());
        h.click("Bake maps…");
        assert_eq!(h.app.ui.uv.page, TexturePage::Bake);
        assert_eq!(h.app.document.geometry_snapshot(), before);
        assert_eq!(h.app.document.history_counts(), history);
        assert!(h.app.document.texture_paint.is_none());
    }
}

#[test]
fn texture_workspace_export_prepares_scalar_sources_and_keeps_custom_recipe() {
    use crate::{
        persistence::texture_set::{Preset, Source},
        ui::uv::TexturePage,
    };
    let mut h = AppearanceHarness::new([700, 555], false);
    let mut mesh = crate::sculpt::texture::tests::sheets();
    mesh.uv.textures[0].channel = Channel::Roughness;
    h.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    let before = h.app.document.geometry_snapshot();
    let history = h.app.document.history_counts();
    h.open(Action::OpenUv);
    h.click("Export");
    assert_eq!(h.app.ui.uv.page, TexturePage::Export);
    assert_eq!(h.app.ui.preferences.texture_set_preset.outputs.len(), 1);
    assert_eq!(
        h.app.ui.preferences.texture_set_preset.outputs[0].source,
        Source::Image {
            channel: Channel::Roughness
        }
    );
    h.app.ui.preferences.texture_set_preset.filename = "custom_{map}".into();
    let custom = h.app.ui.preferences.texture_set_preset.clone();
    h.click("UVs");
    h.click("Export");
    assert_eq!(h.app.ui.preferences.texture_set_preset, custom);
    assert_ne!(custom, Preset::default());
    assert_eq!(h.app.document.geometry_snapshot(), before);
    assert_eq!(h.app.document.history_counts(), history);
}

#[test]
fn texture_workspace_bake_to_export_and_output_edit_are_reachable() {
    use crate::{
        document::ProjectionSource,
        sculpt::detail_bake::tests::plane,
        ui::{detail_bake::BakeCommand, uv::TexturePage},
    };
    for size in [[1400, 900], [700, 555]] {
        let mut h =
            AppearanceHarness::new(size, std::env::var_os("CLAY_APPEARANCE_REVIEW").is_some());
        h.app
            .document
            .replace_geometry(Geometry::new(plane(0.)))
            .unwrap();
        h.app.document.preserve_projection_reference().unwrap();
        let before = h.app.document.geometry_snapshot();
        let history = h.app.document.history_counts();
        h.open(Action::OpenBakeMaps);
        assert!(h.app.ui.detail_bake.source.is_none());
        h.click("Choose a detailed source");
        let source_name = h.app.document.model(1).unwrap().name.to_owned();
        h.click(&source_name);
        assert_eq!(
            h.app.ui.detail_bake.source,
            Some(ProjectionSource::Submodel(1))
        );
        h.app.ui.detail_bake.options.capture.size = 16;
        h.click("Bake detail preview");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while h.app.ui.detail_bake.busy {
            h.app.poll_detail_bake(&h.ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(h.app.ui.detail_bake.candidate.is_some());
        h.frame(vec![]);
        h.click("Continue to Export…");
        assert_eq!(h.app.ui.uv.page, TexturePage::Export);
        h.save("workspace-reviewed-bake-export");
        assert!(
            h.app
                .ui
                .texture_export
                .recipe
                .as_ref()
                .unwrap()
                .maps
                .iter()
                .any(|m| m.enabled
                    && matches!(m.source, crate::persistence::map_export::Source::Current(_)))
        );
        let directory = std::env::temp_dir().join(format!(
            "sketchotter-workspace-{}",
            crate::sculpt::texture::Texture::new_id()
        ));
        h.app.ui.uv.texture_set_path = directory.display().to_string();
        h.click("Export selected maps");
        assert!(h.app.ui.texture_export.busy, "{}", h.app.ui.status);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while h.app.ui.texture_export.busy {
            h.app.poll_map_export(&h.ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(
            directory.join("textures.json").is_file(),
            "{}",
            h.app.ui.status
        );
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(directory.join("textures.json")).unwrap())
                .unwrap();
        assert_eq!(
            manifest["outputs"].as_array().unwrap().len(),
            2,
            "normal and height export without paint images"
        );
        assert!(h.app.ui.detail_bake.candidate.is_some());
        assert_eq!(h.app.document.geometry_snapshot(), before);
        assert_eq!(h.app.document.history_counts(), history);
        h.app.detail_bake_command(BakeCommand::Cancel).unwrap();
        assert!(h.app.ui.detail_bake.candidate.is_none());
        std::fs::remove_dir_all(directory).unwrap();
    }
}

#[test]
fn baked_library_controls_add_inspect_and_export_in_full_and_compact_windows() {
    use crate::{
        document::ProjectionSource,
        sculpt::detail_bake::tests::plane,
        ui::{detail_bake::BakeCommand, uv::TexturePage},
    };
    for size in [[1400, 900], [700, 555]] {
        let mut h =
            AppearanceHarness::new(size, std::env::var_os("CLAY_APPEARANCE_REVIEW").is_some());
        h.app
            .document
            .replace_geometry(Geometry::new(plane(0.)))
            .unwrap();
        h.app.document.preserve_projection_reference().unwrap();
        let before = h.app.document.geometry_snapshot();
        let history = h.app.document.history_counts();
        h.open(Action::OpenBakeMaps);
        h.app.ui.detail_bake.source = Some(ProjectionSource::Submodel(1));
        h.app.ui.detail_bake.options.capture.size = 16;
        h.app.ui.detail_bake.options.ambient.enabled = true;
        h.app.detail_bake_command(BakeCommand::Preview).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while h.app.ui.detail_bake.busy {
            h.app.poll_detail_bake(&h.ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        h.frame(vec![]);
        h.reach("Add baked maps to library");
        h.save("baked-library-add");
        // Check discovery on Export as well as Bake, then add from Export.
        h.click("Export");
        h.click("Add baked maps to library");
        assert_eq!(h.app.document.texture_assets().len(), 3);
        assert_eq!(h.app.document.history_counts().0, history.0 + 1);
        assert_eq!(h.app.document.mesh(), &before.mesh);
        assert!(h.app.document.mesh().uv.textures.is_empty());
        assert!(h.app.document.texture_paint.is_none());
        assert_eq!(h.app.ui.uv.page, TexturePage::Paint);
        assert!(h.app.ui.detail_bake.candidate.is_some());
        for _ in 0..12 {
            h.frame(vec![]);
        }
        assert!(
            h.point("Model — Normal").is_some(),
            "newly saved image is visible without manual scrolling"
        );
        h.save("baked-library-project-images");
        let selected = h.app.ui.uv.asset_selected.unwrap();
        assert!(
            h.app
                .document
                .texture_asset(selected)
                .unwrap()
                .baked
                .is_some()
        );
        h.click("Inspect selected image");
        h.reach("Image pixels only. UV layout belongs to each model, not to this asset.");
        h.save("baked-library-inspect-normal");
        h.click("Export selected image");
        let path = std::env::temp_dir().join(format!(
            "sketchotter-baked-library-ui-{}.png",
            crate::sculpt::texture::Texture::new_id()
        ));
        h.app.ui.uv.asset_export_path = path.display().to_string();
        h.click("Export selected pixels");
        assert!(path.is_file(), "{}", h.app.ui.status);
        assert!(crate::persistence::baked_image::metadata_path(&path).is_file());
        assert_eq!(h.app.document.mesh(), &before.mesh);
        assert_eq!(h.app.document.history_counts().0, history.0 + 1);
        std::fs::remove_file(crate::persistence::baked_image::metadata_path(&path)).unwrap();
        std::fs::remove_file(path).unwrap();
        for (label, suffix) in [
            ("Model — Displacement", "exr"),
            ("Model — Ambient occlusion", "png"),
        ] {
            h.click(label);
            let id = h.app.ui.uv.asset_selected.unwrap();
            assert_eq!(h.app.document.texture_asset(id).unwrap().name, label);
            h.reach("Image pixels only. UV layout belongs to each model, not to this asset.");
            h.save(if suffix == "exr" {
                "baked-library-inspect-displacement"
            } else {
                "baked-library-inspect-ao"
            });
            let path = std::env::temp_dir().join(format!(
                "sketchotter-baked-library-ui-{}.{}",
                crate::sculpt::texture::Texture::new_id(),
                suffix
            ));
            h.app.ui.uv.asset_export_path = path.display().to_string();
            h.click("Export selected pixels");
            assert!(path.is_file(), "{}", h.app.ui.status);
            assert!(crate::persistence::baked_image::metadata_path(&path).is_file());
            std::fs::remove_file(crate::persistence::baked_image::metadata_path(&path)).unwrap();
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn texture_bundle_mixed_sources_precision_repair_and_renderer_task() {
    use crate::{
        document::ProjectionSource,
        persistence::{
            map_conventions::ExportTarget,
            map_export::{OutputFormat, Role, Source},
        },
        sculpt::{
            detail_bake::tests::plane,
            texture::{
                Texture,
                baked::{BakedImageKind, Selection},
            },
        },
        ui::detail_bake::BakeCommand,
    };
    for size in [[1400, 900], [700, 555]] {
        let mut h =
            AppearanceHarness::new(size, std::env::var_os("CLAY_APPEARANCE_REVIEW").is_some());
        let mut mesh = plane(0.);
        for channel in Channel::ALL {
            mesh.uv.textures.push(
                Texture::new_with_precision(
                    channel,
                    16,
                    &Material::default(),
                    if channel == Channel::Roughness {
                        Precision::Float32
                    } else {
                        Precision::U16
                    },
                )
                .unwrap(),
            );
        }
        h.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        h.app.document.preserve_projection_reference().unwrap();
        h.open(Action::OpenBakeMaps);
        h.app.ui.detail_bake.source = Some(ProjectionSource::Submodel(1));
        h.app.ui.detail_bake.options.capture.size = 16;
        h.app.ui.detail_bake.options.ambient.enabled = true;
        h.app.ui.detail_bake.options.ambient.resolution = 16;
        h.app.ui.detail_bake.options.masks.curvature = true;
        h.app.ui.detail_bake.options.masks.resolution = 16;
        h.app.detail_bake_command(BakeCommand::Preview).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while h.app.ui.detail_bake.busy {
            h.app.poll_detail_bake(&h.ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(
            h.app.ui.detail_bake.candidate.is_some(),
            "{}",
            h.app.ui.status
        );
        h.app
            .detail_bake_command(BakeCommand::AddToLibrary(Selection::default()))
            .unwrap();
        let normal = h
            .app
            .document
            .texture_assets()
            .iter()
            .find(|t| {
                t.baked
                    .as_ref()
                    .is_some_and(|b| b.kind == BakedImageKind::Normal)
            })
            .unwrap()
            .id;
        h.click("Export");
        {
            let r = h.app.ui.texture_export.recipe.as_mut().unwrap();
            r.surface_size = 16;
            for row in &mut r.maps {
                if row.role == Role::Bake(BakedImageKind::Normal) {
                    row.source = Source::Saved(normal);
                    row.enabled = true;
                }
                if row.role == Role::Paint(Channel::Roughness) {
                    row.format = OutputFormat::Png16;
                }
            }
        }
        let before = h.app.document.geometry_snapshot();
        let history = h.app.document.history_counts();
        h.frame(vec![]);
        h.click("Use EXR");
        assert_eq!(
            h.app
                .ui
                .texture_export
                .recipe
                .as_ref()
                .unwrap()
                .maps
                .iter()
                .find(|m| m.role == Role::Paint(Channel::Roughness))
                .unwrap()
                .format,
            OutputFormat::Exr32
        );
        h.reach("Add baked maps to library");
        assert!(
            h.point("Ambient occlusion").is_some(),
            "saved AO choice stays readable"
        );
        h.save("bundle-saved-chooser");
        h.reach("Choose maps and sources");
        h.save("bundle-checklist");
        h.click("Separate maps");
        h.click("glTF metallic / roughness");
        assert_eq!(
            h.app.ui.texture_export.recipe.as_ref().unwrap().target,
            ExportTarget::Gltf
        );
        let path = std::env::temp_dir().join(format!("sketchotter-mixed-ui-{}", Texture::new_id()));
        h.app.ui.uv.texture_set_path = path.display().to_string();
        h.reach("Export selected maps");
        h.save("bundle-file-plan");
        h.click("Export selected maps");
        assert!(h.app.ui.texture_export.busy, "{}", h.app.ui.status);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while h.app.ui.texture_export.busy {
            h.app.poll_map_export(&h.ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let manifest: serde_json::Value = serde_json::from_slice(
            &std::fs::read(path.join("textures.json")).expect(&h.app.ui.status),
        )
        .unwrap();
        let outputs = manifest["outputs"].as_array().unwrap();
        assert!(
            outputs
                .iter()
                .any(|o| o["file"].as_str().is_some_and(|p| p.contains("orm")))
        );
        for output in outputs {
            assert!(path.join(output["file"].as_str().unwrap()).is_file());
        }
        assert_eq!(h.app.document.geometry_snapshot(), before);
        assert_eq!(h.app.document.history_counts(), history);
        std::fs::remove_dir_all(path).unwrap();
    }
}
