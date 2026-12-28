//! Read-only scene images using the viewport shaders and current camera.
use super::*;
use crate::{
    camera::Camera,
    lighting::Lighting,
    sculpt::{Material, Mesh},
    viewport::Viewport,
};

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Level {
    #[default]
    Current,
    Highest,
    Number(usize),
}
impl Level {
    pub(super) fn resolve(self, current: usize, total: usize) -> usize {
        match self {
            Self::Current => current,
            Self::Highest => total,
            Self::Number(n) => n.min(total),
        }
    }
}
#[derive(Clone, PartialEq)]
pub(crate) struct Options {
    pub(super) level: Level,
    pub clay: bool,
    pub textures: bool,
    pub groups: bool,
    pub(crate) wire: bool,
    pub(crate) triangles: bool,
    pub(crate) flat: bool,
    pub(crate) faces: bool,
    size: [u32; 2],
}
impl Default for Options {
    fn default() -> Self {
        Self {
            level: Level::Current,
            clay: false,
            textures: true,
            groups: false,
            wire: false,
            triangles: false,
            flat: false,
            faces: false,
            size: [1920, 1080],
        }
    }
}
pub(super) fn group_material(mesh: &Mesh, i: usize) -> Material {
    let mut color = [0.42; 3];
    let mut best = 0.;
    for (id, g) in mesh.vertex_groups.iter().enumerate() {
        if g.visible && g.purpose.is_selection() && g.weights[i] > best {
            best = g.weights[i];
            color = Mesh::group_color(id).map(|v| 0.42 + (v - 0.42) * best);
        }
    }
    Material::from_srgb(color, 0.8, 0.)
}

#[derive(PartialEq)]
struct Frame {
    options: Options,
    camera: Camera,
    viewport: egui::Vec2,
    lighting: Lighting,
    background: [u8; 3],
}
impl Frame {
    fn new(ctx: &egui::Context, options: &Options, camera: &Camera, viewport: egui::Vec2) -> Self {
        Self {
            options: options.clone(),
            camera: *camera,
            viewport,
            lighting: Lighting::current(ctx),
            background: crate::preferences::viewport_background(ctx).to_array()[..3]
                .try_into()
                .unwrap(),
        }
    }
    fn params(&self, rect: egui::Rect, mesh: &DisplayMesh) -> Result<(Params, Preview), String> {
        let camera = Camera::from_saved_view(self.camera.saved_view(self.viewport)?, rect.size())?;
        let (right, up, view) = camera.basis();
        let mut params = Params::new(
            rect,
            right,
            up,
            view,
            camera.scale_at(rect.size(), Vec3(0., 0., 0.)),
            rect.center() + camera.pan,
            mesh.depth_extent,
        );
        params.set_perspective(camera.eye_distance(), mesh.depth_extent);
        params.lighting = self.lighting.clone();
        params.background = self.background;
        params.flat_shading = self.options.flat;
        let preview = Preview {
            show_polygroups: self.options.faces,
            backface_opacity: 1.,
            ..Default::default()
        };
        Ok((params, preview))
    }
    fn image(
        &self,
        mesh: &Arc<DisplayMesh>,
        viewport: &Viewport,
        size: [u32; 2],
    ) -> Result<Vec<u8>, String> {
        let renderer = viewport
            .renderer
            .as_ref()
            .ok_or("Scene rendering requires the GPU viewport.")?;
        let options = &self.options;
        let rect =
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32));
        let (params, preview) = self.params(rect, mesh)?;
        // The queued viewport callback uploads its own display before drawing.
        let mut gpu = renderer.gpu.lock().unwrap();
        if transparency::bounded_size(size, gpu.device.limits().max_texture_dimension_2d) != size {
            return Err("Reduce image size to fit the GPU and 8 megapixel limit.".into());
        }
        gpu.upload(mesh);
        gpu.paint(
            &params,
            size,
            options.wire,
            WireMode::Visible,
            options.triangles,
            &preview,
        );
        let target = gpu.target.as_ref().unwrap();
        let color = target
            .transparency
            .as_ref()
            .map_or(&target._color, |t| &t._color);
        readback::read_texture(&gpu.device, &gpu.queue, color)
    }
    fn save(
        &self,
        mesh: &Arc<DisplayMesh>,
        viewport: &Viewport,
        path: &str,
    ) -> Result<String, String> {
        let path = std::path::Path::new(path.trim());
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("png"))
        {
            return Err("Enter a filename ending in .png".into());
        }
        let [w, h] = self.options.size;
        let pixels = self.image(mesh, viewport, [w, h])?;
        let mut file =
            std::fs::File::create_new(path).map_err(|e| format!("Choose a new file. {e}"))?;
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(&mut file)
            .write_image(&pixels, w, h, image::ExtendedColorType::Rgba8)
            .map_err(|e| e.to_string())?;
        Ok(format!("Saved {w} × {h} to {}", path.display()))
    }
}

// The camera, output dimensions and wire overlay never require rebuilding geometry.
#[derive(PartialEq)]
struct GeometryKey {
    revision: u64,
    level: Level,
    clay: bool,
    groups: bool,
    textures: bool,
}
#[derive(Default)]
pub(crate) struct RenderWindow {
    pub open: bool,
    pub enabled: bool,
    active: bool,
    pub(crate) options: Options,
    path: String,
    status: String,
    cached: Option<(GeometryKey, Result<Arc<DisplayMesh>, String>)>,
}
impl RenderWindow {
    pub(crate) fn toggle(&mut self, ui: &mut egui::Ui) {
        if ui
            .selectable_label(self.enabled, "Rendered view")
            .on_hover_text("Toggle between editing and viewing the whole scene")
            .clicked()
        {
            self.enabled = !self.enabled;
            self.open = false;
        }
        if self.enabled
            && ui
                .button("Render settings…")
                .on_hover_text("Adjust the rendered view or save a PNG")
                .clicked()
        {
            self.open = !self.open;
        }
    }
    pub(crate) fn transition(&mut self) -> bool {
        if self.active == self.enabled {
            return false;
        }
        self.active = self.enabled;
        if !self.active {
            self.cached = None;
            self.open = false;
        }
        true
    }
    fn geometry(&mut self, doc: &Document) -> Result<Arc<DisplayMesh>, String> {
        let o = &self.options;
        let key = GeometryKey {
            revision: doc.display_revision(),
            level: o.level,
            clay: o.clay,
            groups: o.groups,
            textures: o.textures,
        };
        if self.cached.as_ref().is_none_or(|(old, _)| *old != key) {
            self.cached = None;
            let mesh = DisplayMesh::render_scene(doc, o).and_then(|mesh| {
                if mesh.mesh.triangles.is_empty() {
                    Err("Show a model with visible faces to render.".into())
                } else {
                    Ok(Arc::new(mesh))
                }
            });
            self.cached = Some((key, mesh));
        }
        self.cached.as_ref().unwrap().1.clone()
    }
    pub(crate) fn draw(
        &mut self,
        ui: &mut egui::Ui,
        doc: &Document,
        viewport: &Viewport,
        camera: &mut Camera,
        prefs: &crate::preferences::Preferences,
        blocked: bool,
    ) {
        let (area, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::drag());
        if !area.is_positive() {
            return;
        }
        let output = egui::Vec2::from(self.options.size.map(|n| n as f32));
        let rect =
            egui::Rect::from_center_size(area.center(), output * (area.size() / output).min_elem());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0., egui::Color32::BLACK);
        if !blocked {
            if response.hovered() {
                camera.zoom_by(ui.input(|i| i.smooth_scroll_delta.y));
            }
            if response.dragged() {
                let delta = response.drag_delta();
                let modifiers = ui.input(|i| i.modifiers);
                if prefs.zoom_hold.active(modifiers) {
                    camera.zoom_drag(delta);
                } else if prefs.pan_hold.active(modifiers)
                    || response.dragged_by(egui::PointerButton::Middle)
                {
                    camera.pan += delta * (area.size().min_elem() / rect.size().min_elem());
                } else {
                    camera.orbit(delta);
                }
            }
        }
        let result = (|| -> Result<(), String> {
            let renderer = viewport
                .renderer
                .as_ref()
                .ok_or("Scene rendering requires the GPU viewport.")?;
            let geometry = self.geometry(doc)?;
            let frame = Frame::new(ui.ctx(), &self.options, camera, area.size());
            let (params, preview) = frame.params(rect, &geometry)?;
            painter.add(egui_wgpu::Callback::new_paint_callback(
                rect,
                ViewCallback {
                    #[cfg(test)]
                    revision: None,
                    gpu: renderer.gpu.clone(),
                    preview: Arc::new(Mutex::new(preview)),
                    geometry,
                    params,
                    rect,
                    wire: self.options.wire,
                    mode: WireMode::Visible,
                    triangles: self.options.triangles,
                },
            ));
            Ok(())
        })();
        if let Err(error) = result {
            painter.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                error,
                egui::FontId::proportional(14.),
                egui::Color32::WHITE,
            );
        }
    }
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        doc: &Document,
        viewport: &Viewport,
        camera: &Camera,
        view_size: egui::Vec2,
    ) {
        if !self.open {
            return;
        }
        if self.path.is_empty() {
            self.path = std::env::current_dir()
                .unwrap_or_default()
                .join("scene.png")
                .display()
                .to_string();
        }
        let mut open = true;
        egui::Window::new("Render scene")
            .open(&mut open)
            .default_width(440.)
            .default_height(260.)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.label("All visible models · Current camera and lighting");
                let previous = self.options.clone();
                let o = &mut self.options;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Subdivision");
                    ui.selectable_value(&mut o.level, Level::Current, "Current");
                    ui.selectable_value(&mut o.level, Level::Highest, "Highest");
                    let mut n = if let Level::Number(n) = o.level { n } else { 1 };
                    ui.selectable_value(&mut o.level, Level::Number(n), "Level");
                    if matches!(o.level, Level::Number(_)) {
                        ui.add(egui::DragValue::new(&mut n).range(1..=64));
                        o.level = Level::Number(n);
                        ui.weak("Up to each model’s maximum");
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled(!o.groups, egui::Checkbox::new(&mut o.clay, "Clay override"));
                    ui.add_enabled(
                        !o.groups && !o.clay,
                        egui::Checkbox::new(&mut o.textures, "Textures"),
                    );
                    ui.checkbox(&mut o.groups, "Vertex groups").on_hover_text(
                        "Show the strongest visible group weight instead of materials.",
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut o.wire, "Wireframe");
                    ui.add_enabled(o.wire, egui::Checkbox::new(&mut o.triangles, "Triangles"));
                    ui.checkbox(&mut o.faces, "Face groups");
                    ui.checkbox(&mut o.flat, "Flat shading");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Pixels");
                    ui.add(egui::DragValue::new(&mut o.size[0]).range(64..=4096));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut o.size[1]).range(64..=4096));
                    for (label, size) in [
                        ("HD", [1920, 1080]),
                        ("4K", [3840, 2160]),
                        ("Square", [2048, 2048]),
                    ] {
                        if ui.button(label).clicked() {
                            o.size = size;
                        }
                    }
                });
                if previous != *o {
                    self.status.clear();
                    ctx.request_repaint();
                }
                let frame = Frame::new(ctx, o, camera, view_size);
                ui.label("New PNG file");
                if ui
                    .add(egui::TextEdit::singleline(&mut self.path).desired_width(f32::INFINITY))
                    .changed()
                {
                    self.status.clear();
                }
                if ui.button("Save PNG").clicked() {
                    self.status = self
                        .geometry(doc)
                        .and_then(|mesh| frame.save(&mesh, viewport, &self.path))
                        .unwrap_or_else(|e| format!("Could not save. {e}"));
                }
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
            });
        self.open = open;
    }
}

#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
#[test]
#[ignore = "requires Vulkan"]
fn scene_png_selection_and_controls() {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Transform};
    let mut capture = super::ui_capture::UiCapture::new([760, 680]);
    let mut viewport = Viewport::default();
    viewport.initialize_renderer(&capture.state).unwrap();
    let mut doc = Document::default();
    let mut mesh = Primitive::for_kind(PrimitiveKind::Cube).mesh().unwrap();
    mesh.materials = vec![Material::from_srgb([1., 0., 0.], 0.6, 0.); mesh.vertices.len()];
    let mut geometry = Geometry::new(mesh);
    geometry.subdivide().unwrap();
    geometry.set_level(1).unwrap();
    doc.replace_geometry(geometry).unwrap();
    doc.duplicate_model(false).unwrap();
    doc.apply_transform(
        Transform {
            translation: Vec3(2.5, 0., 0.),
            ..Default::default()
        },
        false,
    )
    .unwrap();
    doc.end_stroke();
    let camera = Camera {
        zoom: 0.55,
        pan: egui::vec2(-155., 0.),
        ..Default::default()
    };
    let size = egui::vec2(760., 680.);
    let frame = Frame {
        options: Options::default(),
        camera,
        viewport: size,
        lighting: Default::default(),
        background: [23, 26, 31],
    };
    let before = frame
        .image(
            &Arc::new(DisplayMesh::render_scene(&doc, &frame.options).unwrap()),
            &viewport,
            [320, 180],
        )
        .unwrap();
    for x in [115, 202] {
        let p = &before[(90 * 320 + x) * 4..];
        assert!(p[0] > p[1], "missing red model at {x}");
    }
    doc.select_submodel(1 - doc.active_model_index()).unwrap();
    assert_eq!(
        before,
        frame
            .image(
                &Arc::new(DisplayMesh::render_scene(&doc, &frame.options).unwrap()),
                &viewport,
                [320, 180]
            )
            .unwrap()
    );
    let mut window = RenderWindow {
        open: true,
        ..Default::default()
    };
    let path = std::env::temp_dir().join(format!("scene-test-{}.png", std::process::id()));
    window.path = path.display().to_string();
    window.options.size = [320, 180];
    let ctx = egui::Context::default();
    ctx.style_mut(|s| s.animation_time = 0.);
    let mut run = |events: Vec<egui::Event>, label: &str| {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| window.show(ctx, &doc, &viewport, &camera, size),
        );
        let pos = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        });
        let rgba = capture.render(&ctx, out);
        if label == "capture" {
            capture.save("/tmp/scene-window.png", &rgba);
        }
        pos
    };
    run(vec![], "");
    for label in ["Wireframe", "Highest", "Save PNG"] {
        let pos = run(vec![], label).unwrap();
        for pressed in [true, false] {
            run(
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
                "",
            );
        }
    }
    run(vec![], "capture");
    assert!(window.options.wire && window.options.level == Level::Highest);
    assert_eq!(doc.mesh_settings().level(), 1);
    let saved = image::open(&path).unwrap().into_rgba8();
    assert_eq!(saved.dimensions(), (320, 180));
    assert_ne!(saved.as_raw(), &before);
    if let Some(output) = std::env::var_os("SKETCHOTTER_SCENE_QA_PNG") {
        std::fs::copy(&path, output).unwrap();
    }
    std::fs::remove_file(path).unwrap();
}

#[cfg(all(test, not(feature = "focused-retopology")))]
#[test]
fn scene_png_material_and_group_overrides() {
    use crate::sculpt::{
        Geometry, Primitive, PrimitiveKind,
        texture::{Channel, Texture},
    };
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    let color = Material::from_srgb([0.8, 0.1, 0.2], 0.7, 0.);
    mesh.uv
        .textures
        .push(Texture::new(Channel::Color, 16, &color).unwrap());
    mesh.group_visible_vertices("Plane".into());
    let mut doc = Document::default();
    doc.replace_geometry(Geometry::new(mesh)).unwrap();
    let mut options = Options::default();
    let original = DisplayMesh::render_scene(&doc, &options).unwrap();
    assert_eq!(original.texture_info.len(), 2);
    options.textures = false;
    assert_eq!(
        DisplayMesh::render_scene(&doc, &options)
            .unwrap()
            .texture_info
            .len(),
        1
    );
    options.textures = true;
    options.groups = true;
    let groups = DisplayMesh::render_scene(&doc, &options).unwrap();
    assert_eq!(groups.texture_info.len(), 1);
    assert_eq!(
        groups.mesh.material(0).base_color,
        Material::from_srgb(Mesh::group_color(0), 0.8, 0.).base_color
    );
    assert_eq!(doc.mesh().uv.textures.len(), 1);
    assert!(doc.mesh().materials.is_empty());
}
