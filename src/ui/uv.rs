use super::*;
mod interaction;
mod library;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod tests;
mod texture_set;
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TexturePage {
    #[default]
    Uv,
    Paint,
    Bake,
    Export,
}
#[derive(Default)]
pub(crate) struct UvControls {
    pub asset_selected: Option<u64>,
    pub(crate) focus_library: u8,
    pub asset_export_pending: Option<(u64, String)>,
    pub(crate) asset_export_path: String,
    asset_model: Option<(usize, u64)>,
    asset_assignment: Option<(usize, u64, Option<u64>)>,
    asset_name: String,
    asset_name_id: Option<u64>,
    asset_name_source: String,
    asset_new_name: String,
    asset_transparent: bool,
    asset_delete: Option<u64>,
    asset_replace: Option<u64>,
    asset_previews: std::collections::HashMap<u64, ((usize, u64), egui::TextureHandle)>,
    islands: Vec<Vec<usize>>,
    expanded: bool,
    status_at_expand: String,
    tool: interaction::Tool,
    radius: f32,
    drag: Option<interaction::Drag>,
    report: crate::sculpt::uv::Report,
    stretch: bool,
    pub page: TexturePage,
    pub(crate) texture_set_busy: bool,
    pub(crate) texture_set_notice: String,
    pub(crate) texture_set_path: String,
    pub channel: crate::sculpt::texture::Channel,
    pub image_path: String,
    pub export_overwrite: Option<String>,
    pub reload_conflict: bool,
    pub exchange_busy: bool,
    pub operation: String,
    pub operation_progress: Option<f32>,
    pub completed: bool,
    pub retry: Option<crate::app::textures::TextureCommand>,
    pub initial: crate::app::textures::TextureStart,
    pub bake_override: bool,
    pub working_format: crate::app::textures::WorkingFormat,
    pub working_path: String,
    bake_replace: Option<crate::sculpt::texture::Channel>,
    image_preview: Option<((u64, u64, u32, bool), egui::TextureHandle)>,
    geometry_hash: Option<u64>,
    size: u32,
    precision: crate::sculpt::texture::Precision,
    pub(super) export_path: String,
    pub open: bool,
    pub checker: bool,
    pub exposure: f32,
    pub selected: Vec<usize>,
    padding: f32,
    offset: [f32; 2],
    scale: f32,
    angle: f32,
    revision: Option<u64>,
}
impl UvControls {
    pub(crate) fn show_page(&mut self, page: TexturePage) {
        self.open = true;
        self.page = page;
        self.drag = None;
        if matches!(page, TexturePage::Bake | TexturePage::Export) {
            self.expanded = false;
        }
    }

    pub(crate) fn show_images(&mut self, images: bool) {
        self.show_page(if images {
            TexturePage::Paint
        } else {
            TexturePage::Uv
        });
    }

    pub(crate) fn close_expanded(&mut self) {
        if self.expanded {
            self.open = false;
            self.expanded = false;
            self.drag = None;
        }
    }
    pub(super) fn set_channel(&mut self, channel: crate::sculpt::texture::Channel) {
        if self.channel != channel {
            self.channel = channel;
            if channel == crate::sculpt::texture::Channel::Emission {
                self.precision = crate::sculpt::texture::Precision::Float32;
            }
            self.reload_conflict = false;
            self.bake_replace = None;
            self.export_overwrite = None;
            self.completed = false;
            self.export_path = "texture.png".into();
        }
    }
    fn sync_asset_context(&mut self, document: &Document) {
        let model = document.model(document.active_model_index()).unwrap();
        let assigned = model
            .mesh
            .uv
            .textures
            .iter()
            .find(|t| t.channel == crate::sculpt::texture::Channel::Color);
        let model_key = (document.active_model_index(), model.metadata.model_id);
        let assignment_key = (model_key.0, model_key.1, assigned.map(|t| t.id));
        if self.asset_assignment != Some(assignment_key) {
            self.asset_assignment = Some(assignment_key);
            self.reload_conflict = false;
            self.bake_replace = None;
            self.export_overwrite = None;
        }
        if self.asset_model != Some(model_key) {
            if self.asset_model.is_some() || self.asset_selected.is_none() {
                self.asset_selected = assigned.map(|t| t.id);
            }
            self.asset_model = Some(model_key);
            self.asset_replace = None;
            self.asset_delete = None;
        }
    }
    pub(crate) fn select_asset(&mut self, document: &Document, id: u64) {
        self.asset_selected = Some(id);
        self.asset_model = Some((
            document.active_model_index(),
            document
                .model(document.active_model_index())
                .unwrap()
                .metadata
                .model_id,
        ));
        self.asset_replace = None;
        self.asset_delete = None;
    }
}
impl UiState {
    pub(crate) fn uv_window(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        model_faces: &[usize],
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.uv.open {
            return commands;
        }
        self.uv.sync_asset_context(document);
        if self.uv.revision.is_none() {
            self.uv.padding = 0.01;
            self.uv.export_path = "texture.png".into();
        }
        let mesh = document.mesh();
        let uv = &mesh.uv;
        let current = uv.current(mesh);
        if self.uv.revision != Some(document.display_revision()) {
            self.uv.drag = None;
            self.uv.selected.retain(|&f| uv.mapped(f));
            self.uv.revision = Some(document.display_revision());
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            for p in &mesh.vertices {
                [p.0.to_bits(), p.1.to_bits(), p.2.to_bits()].hash(&mut hash);
            }
            mesh.triangles.hash(&mut hash);
            current.hash(&mut hash);
            uv.removed.hash(&mut hash);
            for q in uv.corners.iter().flatten() {
                q.map(f32::to_bits).hash(&mut hash);
            }
            let hash = hash.finish();
            if self.uv.geometry_hash != Some(hash) {
                self.uv.islands = if current { uv.islands() } else { Vec::new() };
                self.uv.report = uv.inspect(mesh);
                self.uv.geometry_hash = Some(hash);
            }
        }
        if self.uv.expanded && matches!(self.uv.page, TexturePage::Uv | TexturePage::Paint) {
            self.uv_workspace(ctx, document, model_faces, &mut commands);
            return commands;
        }
        let mut open = true;
        design::workflow_window(ctx, "Textures workspace", 480.)
            .id(egui::Id::new("uv_editor"))
            .open(&mut open)
            .default_pos(egui::pos2(20., 110.))
            .default_height(800.)
            .max_height((ctx.content_rect().height() - 140.).max(200.))
            .show(ctx, |ui| {
                self.uv_contents(ui, document, model_faces, &mut commands)
            });
        if !open {
            self.uv.drag = None;
        }
        self.uv.open = open;
        commands
    }
    fn uv_contents(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        model_faces: &[usize],
        commands: &mut Vec<Command>,
    ) {
        let short = ui.ctx().content_rect().height() < 360.;
        if !short {
            self.uv_header(ui, document, commands);
            ui.separator();
        }
        let page = self.uv.page;
        egui::ScrollArea::vertical()
            .id_salt(("texture_page", page as u8))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if short {
                    self.uv_header(ui, document, commands);
                    ui.separator();
                }
                match page {
                    TexturePage::Uv => {
                        ui.add_enabled_ui(!self.mesh_busy && self.pending.is_none(), |ui| {
                            self.uv_layout(ui, document, model_faces, commands);
                        });
                    }
                    TexturePage::Paint => {
                        ui.add_enabled_ui(!self.mesh_busy && self.pending.is_none(), |ui| {
                            self.texture_controls(ui, document, commands);
                            ui.separator();
                            ui.strong("Assigned image / UV preview");
                            self.uv_layout(ui, document, model_faces, commands);
                        });
                    }
                    TexturePage::Bake => self.bake_map_contents(ui, document, commands, false),
                    TexturePage::Export => {
                        self.texture_export_controls(ui, document, commands);
                    }
                }
            });
    }

    fn uv_header(&mut self, ui: &mut egui::Ui, document: &Document, commands: &mut Vec<Command>) {
        ui.horizontal_wrapped(|ui| {
            for (page, label) in [
                (TexturePage::Uv, "UVs"),
                (TexturePage::Paint, "Paint & images"),
                (TexturePage::Bake, "Bake maps"),
                (TexturePage::Export, "Export"),
            ] {
                if ui.selectable_label(self.uv.page == page, label).clicked()
                    && page != self.uv.page
                {
                    if page == TexturePage::Bake {
                        commands.push(Command::Action(Action::OpenBakeMaps));
                    } else if page == TexturePage::Export {
                        self.open_texture_set_export(document);
                    } else {
                        self.uv.show_page(page);
                    }
                }
            }
            if matches!(self.uv.page, TexturePage::Uv | TexturePage::Paint)
                && ui
                    .button(if self.uv.expanded {
                        "Restore window"
                    } else {
                        "Expand editor"
                    })
                    .clicked()
            {
                self.uv.expanded = !self.uv.expanded;
                self.uv.status_at_expand = self.status.clone();
                self.uv.drag = None;
            }
        });
        ui.weak(format!(
            "Active model: {}",
            document.model(document.active_model_index()).unwrap().name
        ));
    }

    fn uv_workspace(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        model_faces: &[usize],
        commands: &mut Vec<Command>,
    ) {
        let bounds = ctx.content_rect();
        let id = egui::Id::new("uv_workspace");
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(bounds.min)
            .movable(false)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_min_size(bounds.size());
                ui.set_max_size(bounds.size());
                ui.set_clip_rect(bounds);
                ui.painter().rect_filled(bounds, 0., Color32::from_gray(18));
                let sidebar_width = (bounds.width() * 0.42)
                    .clamp(200., 300.)
                    .min(bounds.width() * 0.70);
                let split = bounds.right() - sidebar_width;
                let sidebar = egui::Rect::from_min_max(egui::pos2(split, bounds.top()), bounds.max);
                ui.painter()
                    .rect_filled(sidebar, 0., ui.visuals().panel_fill);
                let mut controls = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("uv_sidebar")
                        .max_rect(sidebar.shrink(12.)),
                );
                controls.set_clip_rect(sidebar);
                // Keep exit available even when high scaling wraps every selector.
                if bounds.height() >= 600. {
                    controls.horizontal_wrapped(|ui| self.appearance_strip(ui, document, commands));
                    controls.separator();
                    controls.heading("UVs and textures");
                    self.uv_header(&mut controls, document, commands);
                }
                if controls.button("Close editor").clicked() {
                    self.uv.open = false;
                    self.uv.drag = None;
                }
                if self.mesh_busy && controls.button("Cancel operation").clicked() {
                    commands.push(Command::CancelMeshJob);
                }
                controls.separator();
                egui::ScrollArea::vertical()
                    .id_salt("uv_sidebar_scroll")
                    .auto_shrink([false, false])
                    .show(&mut controls, |ui| {
                        ui.set_max_width(sidebar_width - 24.);
                        if bounds.height() < 600. {
                            self.uv_header(ui, document, commands);
                            ui.horizontal_wrapped(|ui| {
                                self.appearance_strip(ui, document, commands)
                            });
                            ui.separator();
                        }
                        if self.mesh_busy || self.pending.is_some() {
                            ui.disable();
                        }
                        if self.uv.page == TexturePage::Paint {
                            self.texture_controls(ui, document, commands);
                        }
                        self.uv_unwrap_controls(ui, document, commands);
                        ui.add_enabled_ui(document.mesh().uv.current(document.mesh()), |ui| {
                            self.uv_view_controls(ui, document, model_faces, commands);
                            if self.uv.page != TexturePage::Paint {
                                self.uv_transform_controls(ui, document, commands);
                            }
                        });
                        if !self.status.is_empty() && self.status != self.uv.status_at_expand {
                            ui.separator();
                            ui.label(&self.status);
                        }
                    });
                let viewport =
                    egui::Rect::from_min_max(bounds.min, egui::pos2(split, bounds.bottom()));
                let mut canvas = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("uv_workspace_canvas")
                        .max_rect(viewport),
                );
                canvas.set_clip_rect(viewport);
                canvas.add_enabled_ui(
                    !self.mesh_busy
                        && self.pending.is_none()
                        && document.mesh().uv.current(document.mesh()),
                    |ui| {
                        self.uv_canvas(ui, document, commands, Some(viewport));
                    },
                );
            });
    }
    fn texture_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        if ui.button("Export model textures…").clicked() {
            self.open_texture_set_export(document);
        }
        ui.weak("Export the active model’s assigned maps. Selecting a library image does not change these sources.");
        ui.separator();

        let uv = &document.mesh().uv;

        use crate::app::textures::TextureCommand as T;
        use crate::app::textures::{TextureStart, WorkingFormat};
        use crate::sculpt::texture::{Channel, Precision};
        let ready = uv.current(document.mesh()) && (0..uv.corners.len()).any(|f| uv.mapped(f));
        let paint_level = document.mesh_settings().level();
        let uv_level = document.mesh_settings().texture_uv_level(document.mesh());
        let capture_ready = uv_level.is_some();
        let capture_uv = uv_level
            .filter(|&level| level < paint_level)
            .map_or(uv, |level| &document.mesh_settings().lower[level - 1].uv);
        if !capture_ready {
            ui.label("Start texture painting: this model needs current UVs.");
            if ui.button("Generate UVs for painting").clicked() {
                commands.push(Command::UvUnwrap(true, 0.01));
            }
            ui.weak("Then choose a starting image and Create & paint on model.");
        } else if !ready {
            ui.label(format!(
                "Capture can use the UV layout from level {} without changing your vertex paint.",
                uv_level.unwrap()
            ));
            ui.weak(
                "Create from the model surface or capture below to make an assigned paint image.",
            );
        }
        if self.uv.exchange_busy {
            ui.label(&self.uv.operation);
            if let Some(progress) = self.uv.operation_progress {
                ui.add(egui::ProgressBar::new(progress).show_percentage());
            } else {
                ui.spinner();
            }
            if ui.button("Cancel texture operation").clicked() {
                commands.push(Command::Texture(T::Cancel));
            }
        } else if let Some(retry) = self.uv.retry.clone() {
            ui.colored_label(ui.visuals().warn_fg_color, &self.uv.operation);
            if ui.button("Retry texture operation").clicked() {
                commands.push(Command::Texture(retry));
            }
        }
        ui.separator();
        ui.strong("Paint an image on this model");
        if self.uv.size == 0 {
            self.uv.size = 512;
        }
        let mut channel = self.uv.channel;
        ui.add_enabled_ui(!self.uv.exchange_busy, |ui| {
            egui::ComboBox::from_id_salt("active_texture_channel")
                .selected_text(format!("{} image", channel.label()))
                .show_ui(ui, |ui| {
                    for option in Channel::ALL {
                        ui.selectable_value(
                            &mut channel,
                            option,
                            format!("{} image", option.label()),
                        );
                    }
                });
        });
        self.uv.set_channel(channel);
        self.opacity_rendering_controls(ui, document, commands);
        ui.weak(match channel {
            Channel::Color => "Paint colour into this image without changing material settings.",
            Channel::Roughness => "0 is smooth and glossy; 1 is rough and matte. Paint changes image pixels, not the material slider.",
            Channel::Metallic => "0 is non-metal; 1 is metal. Paint changes image pixels, not the material slider.",
            Channel::Emission => "Emitted light colour. Use float EXR for HDR emission.",
            Channel::Opacity if document.model(document.active_model_index()).unwrap().metadata.opacity_mode.is_cutout() =>
                "Cutout hides values below 0.5. Choose Transparent above to see a gradient. Brush opacity sets the value painted into the image.",
            Channel::Opacity => "Transparent blends image values: 0 is invisible, 0.5 is partial, 1 is opaque. Brush strength controls paint coverage separately.",
        });
        let has_image = uv.textures.iter().any(|t| t.channel == self.uv.channel);
        if !has_image {
            ui.weak("No image assigned for this map. Start an image below, or copy the model’s existing vertex values. Geometry baking is on the Bake maps tab.");
        }
        egui::CollapsingHeader::new("Create from model surface")
            .id_salt(("new_texture", has_image))
            .open(search::requested_section(ui.ctx(), "texture_resolution"))
            .default_open(!has_image)
            .show(ui, |ui| {
                ui.label("Create an image and assign it to the active model");
                let start_label = |start| match (channel, start) {
                    (Channel::Color, TextureStart::Surface) => {
                        "Use existing surface / vertex colour"
                    }
                    (Channel::Color, TextureStart::Solid) => "Solid brush colour",
                    (_, TextureStart::Surface) => "Use existing surface / vertex values",
                    (_, TextureStart::Solid) => "Solid brush value",
                    (Channel::Opacity, TextureStart::Transparent) => "Blank (use surface opacity)",
                    (_, TextureStart::Transparent) => "Blank transparent",
                };
                egui::ComboBox::from_id_salt("texture_start")
                    .selected_text(start_label(self.uv.initial))
                    .show_ui(ui, |ui| {
                        for start in [
                            TextureStart::Surface,
                            TextureStart::Transparent,
                            TextureStart::Solid,
                        ] {
                            ui.selectable_value(&mut self.uv.initial, start, start_label(start));
                        }
                    });
                let can_create = (ready
                    || (capture_ready && self.uv.initial == TextureStart::Surface))
                    && !self.uv.exchange_busy
                    && !capture_uv
                        .textures
                        .iter()
                        .any(|t| t.channel == self.uv.channel);
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("texture_resolution")
                        .selected_text(format!("{} × {}", self.uv.size, self.uv.size))
                        .show_ui(ui, |ui| {
                            for size in [256, 512, 1024, 2048, 4096] {
                                ui.selectable_value(&mut self.uv.size, size, size.to_string());
                            }
                        });
                    use crate::sculpt::texture::Precision;
                    egui::ComboBox::from_id_salt("texture_precision")
                        .selected_text(if self.uv.precision == Precision::U16 {
                            "16-bit integer"
                        } else {
                            "32-bit float"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.uv.precision,
                                Precision::U16,
                                "16-bit integer",
                            );
                            ui.selectable_value(
                                &mut self.uv.precision,
                                Precision::Float32,
                                "32-bit float",
                            );
                        });
                    if ui
                        .add_enabled(can_create, egui::Button::new("Create and assign image"))
                        .clicked()
                    {
                        commands.push(Command::Texture(T::Start(
                            self.uv.channel,
                            self.uv.size,
                            self.uv.precision,
                            self.uv.initial,
                            false,
                        )));
                    }
                    if ui
                        .add_enabled(can_create, egui::Button::new("Create & paint on model"))
                        .clicked()
                    {
                        commands.push(Command::Texture(T::CreateAndPaint(
                            self.uv.channel,
                            self.uv.size,
                            self.uv.precision,
                        )));
                    }
                });
            });
        ui.separator();
        let capture_title = match channel {
            Channel::Color => "Copy vertex colour to image",
            Channel::Roughness => "Copy vertex roughness to image",
            Channel::Metallic => "Copy vertex metallic to image",
            Channel::Emission => "Copy vertex emission to image",
            Channel::Opacity => "Copy vertex opacity to image",
        };
        let capture_label = match channel {
            Channel::Color => "Capture vertex colour",
            Channel::Roughness => "Capture vertex roughness",
            Channel::Metallic => "Capture vertex metallic",
            Channel::Emission => "Capture vertex emission",
            Channel::Opacity => "Capture vertex opacity",
        };
        let replace_label = match channel {
            Channel::Color => "Replace colour image",
            Channel::Roughness => "Replace roughness image",
            Channel::Metallic => "Replace metallic image",
            Channel::Emission => "Replace emission image",
            Channel::Opacity => "Replace opacity image",
        };
        egui::CollapsingHeader::new(capture_title).id_salt(("vertex_capture", channel.index(), has_image)).default_open(!has_image).show(ui, |ui| {
            ui.label(format!("Paint source: active subdivision level {paint_level}"));
            if let Some(level) = uv_level {
                ui.label(format!("UV layout: level {level}"));
                if level < paint_level { ui.weak("Uses the existing lower-level layout; no separate unwrap is needed."); }
            } else {
                ui.label("Generate UVs on this model or a lower subdivision level to capture paint.");
            }
            if paint_level < document.mesh_settings().levels() {
                ui.weak("For finer vertex paint, switch to its higher subdivision level before capturing.");
            }
            crate::ui::design::checkbox(ui,&mut self.uv.bake_override, "Override image size and precision");
            ui.weak(if self.uv.bake_override {
                "Capture uses the size and precision in Create from model surface."
            } else {
                "Capture keeps the current image’s size and precision. A new image uses Create from model surface settings."
            });
            let capture = || Command::Texture(T::Capture(channel, self.uv.size, self.uv.precision));
            let old = capture_uv.textures.iter().find(|texture| texture.channel == channel);
            if ui.add_enabled(capture_ready && !self.uv.exchange_busy, egui::Button::new(capture_label))
                .on_disabled_hover_text(if self.uv.exchange_busy { "Wait for or cancel the current texture operation." } else { "Generate UVs on this model or a lower subdivision level first." }).clicked() {
                if old.is_some() {
                    self.uv.bake_replace = Some(channel);
                } else {
                    commands.push(capture());
                }
            }
            ui.weak("Copies only existing vertex values, not geometric detail or lighting. The result becomes an assigned paint image.");
            if self.uv.bake_replace == Some(channel) {
                ui.label(format!("Replace the {} image with captured vertex values? One Undo restores it.", channel.label().to_lowercase()));
                let (width, height, precision) = old.filter(|_| !self.uv.bake_override)
                    .map_or((self.uv.size, self.uv.size, self.uv.precision), |texture| (texture.width, texture.height, texture.pixels.precision()));
                let describe = |width, height, precision| format!("{width} × {height}, {}", if precision == Precision::Float32 { "32-bit float" } else { "16-bit integer" });
                let before = old.map_or("new image".into(), |texture| describe(texture.width, texture.height, texture.pixels.precision()));
                ui.label(format!("{}: {before} → {}", channel.label(), describe(width, height, precision)));
                if let Some(texture) = old {
                    let users = (0..document.model_count()).filter(|&index| document.model(index).is_some_and(|model| model.mesh.uv.textures.iter().any(|image| image.id == texture.id))).count();
                    if users > 1 { ui.colored_label(ui.visuals().warn_fg_color, format!("Updates {users} linked models")); }
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!self.uv.exchange_busy, egui::Button::new(replace_label)).clicked() {
                        commands.push(capture());
                        self.uv.bake_replace = None;
                    }
                    if ui.button("Cancel capture").clicked() { self.uv.bake_replace = None; }
                });
            }
        });
        egui::CollapsingHeader::new("Copy image to vertex paint")
            .id_salt(("image_to_vertices", channel.index()))
            .default_open(capture_uv.textures.iter().any(|image| image.channel == channel))
            .show(ui, |ui| {
                let image = capture_uv.textures.iter().find(|image| image.channel == channel);
                ui.label(format!("Vertex destination: active subdivision level {paint_level}"));
                if let Some(image) = image { ui.label(format!("Source: {} — {}", channel.label(), image.name)); }
                ui.weak("Samples this image into vertex paint. The image stays in the library; its overlay is removed from levels sharing this layout. Undo restores both.");
                ui.weak("More vertices retain finer image detail. Joined vertices blend samples at UV seams. Other material channels stay unchanged.");
                if ui.add_enabled(capture_ready && image.is_some() && !self.uv.exchange_busy, egui::Button::new("Apply image to vertices"))
                    .on_disabled_hover_text(if self.uv.exchange_busy { "Wait for or cancel the current texture operation." } else { "Assign a paint image for this channel and provide mapped UVs first." }).clicked() {
                    commands.push(Command::Texture(T::ApplyToVertices(channel)));
                }
            });
        if let Some(texture) = uv.textures.iter().find(|t| t.channel == self.uv.channel) {
            if self.uv.export_path == "texture.png"
                && texture.pixels.precision() == crate::sculpt::texture::Precision::Float32
            {
                self.uv.export_path = "texture.exr".into();
            }

            ui.label(format!(
                "{} · {} × {} · {}",
                texture.name,
                texture.width,
                texture.height,
                match (channel, texture.pixels.precision()) {
                    (Channel::Color, Precision::Float32) => "32-bit float colour",
                    (Channel::Color, Precision::U16) => "16-bit integer colour",
                    (_, Precision::Float32) => "32-bit float · linear data",
                    (_, Precision::U16) => "16-bit integer · linear data",
                }
            ));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(
                        document.texture_paint == Some(self.uv.channel),
                        "Paint on model",
                    )
                    .clicked()
                {
                    commands.push(Command::Texture(T::Paint(Some(self.uv.channel))));
                }
                if ui.button("Paint vertices").clicked() {
                    commands.push(Command::Texture(T::Paint(None)));
                }
                if ui.button("Make independent").clicked() {
                    commands.push(Command::Texture(T::Copy(self.uv.channel)));
                }
                if ui.button("Unassign from model").clicked() {
                    commands.push(Command::Texture(T::Remove(self.uv.channel)));
                }
            });
            ui.label("Unassign keeps the pixels in the library. Make independent copies this model’s image; shared models keep the original. Overlapping UVs share pixels.");
            ui.weak("Paint on model returns to the 3D view. Strokes there update this image; this canvas previews the texture.");
            ui.horizontal_wrapped(|ui| {
                ui.label("PNG / EXR export");
                ui.add(egui::TextEdit::singleline(&mut self.uv.export_path).desired_width(150.));
                if ui.button("Export image").clicked() {
                    commands.push(Command::Texture(T::Export(
                        self.uv.channel,
                        self.uv.export_path.clone(),
                        false,
                    )));
                }
            });
            if let Some(path) = self.uv.export_overwrite.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Replace {path}?"));
                    if ui.button("Replace image").clicked() {
                        commands.push(Command::Texture(T::Export(self.uv.channel, path, true)));
                    }
                    if ui.button("Keep existing file").clicked() {
                        self.uv.export_overwrite = None;
                    }
                });
            }
            egui::CollapsingHeader::new("External painting").open(search::requested_section(ui.ctx(), "external_paint")).show(ui, |ui| {
            ui.label(format!("Assigned image: {}", texture.name));
            if !channel.is_colour() {
                ui.weak("Export this map as PNG or EXR. Edit it as Non-Color data, then link the file and reload its saved pixels. Layered colour documents are not used for scalar maps.");
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!self.uv.exchange_busy, egui::Button::new("Choose PNG / EXR working file…")).clicked() {
                        commands.push(Command::BrowseAsset(crate::command::AssetKind::PaintWorking));
                    }
                    if ui.add_enabled(texture.exchange.is_some() && !self.uv.exchange_busy, egui::Button::new("Reload external image")).clicked() {
                        commands.push(Command::Texture(T::Reload(channel, false)));
                    }
                });
                if let Some(exchange) = &texture.exchange {
                    ui.label(format!("Working file: {}", exchange.path));
                }
                if self.uv.reload_conflict {
                    ui.colored_label(ui.visuals().warn_fg_color, "Local paint changed after linking.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Replace local paint").clicked() {
                            commands.push(Command::Texture(T::Reload(channel, true)));
                        }
                        if ui.button("Keep local paint").clicked() {
                            self.uv.reload_conflict = false;
                        }
                    });
                }
                return;
            }
            let users = document.texture_users(texture.id);
            ui.weak(format!("Reload updates {} shared model uses: {}", users.len(), users.join(", ")));
            egui::ComboBox::from_id_salt("paint_working_format")
                .selected_text(match self.uv.working_format { WorkingFormat::Auto => "Automatic working format", WorkingFormat::Psd => "PSD", WorkingFormat::Xcf => "XCF (GIMP)" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.uv.working_format, WorkingFormat::Auto, "Automatic working format");
                    ui.selectable_value(&mut self.uv.working_format, WorkingFormat::Psd, "PSD");
                    ui.selectable_value(&mut self.uv.working_format, WorkingFormat::Xcf, "XCF (GIMP)");
                });
            ui.weak("Automatic uses XCF for float textures in GIMP; otherwise PSD. PNG and EXR export are separate from working format.");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !self.uv.exchange_busy,
                        egui::Button::new(if texture.exchange.is_some() { "Open working document" } else { "Edit in external paint app" }),
                    )
                    .clicked()
                {
                    commands.push(Command::Texture(T::EditExternal(self.uv.channel)));
                }
                if ui
                    .add_enabled(
                        texture.exchange.is_some() && !self.uv.exchange_busy,
                        egui::Button::new("Reload external image"),
                    )
                    .clicked()
                {
                    commands.push(Command::Texture(T::Reload(self.uv.channel, false)));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!self.uv.exchange_busy, egui::Button::new("New snapshot")).clicked() {
                    commands.push(Command::Texture(T::NewSnapshot(self.uv.channel)));
                }
                if ui.add_enabled(!self.uv.exchange_busy, egui::Button::new("Choose working file…")).clicked() {
                    commands.push(Command::BrowseAsset(crate::command::AssetKind::PaintWorking));
                }
            });
            if self.uv.reload_conflict {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Local paint changed after export. Reload would replace it.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Replace local paint").clicked() {
                        commands.push(Command::Texture(T::Reload(self.uv.channel, true)));
                    }
                    if ui.button("Keep local paint").clicked() {
                        self.uv.reload_conflict = false;
                    }
                });
            }
            if let Some(exchange) = &texture.exchange {
                if let Some(path) = &exchange.layered_path {
                    ui.label(format!("Working document: {path}"));
                    ui.label("Save back to this file, then Reload here. For PSD in GIMP use Export; for XCF use Save. Keep the UV guide name and separate layer; it is excluded even when visible.");
                } else {
                    ui.label(format!("Exchange image: {}", exchange.path));
                    ui.label("Export back to this PNG or EXR before Reload. Use Edit in external paint app again to create a layered copy with a UV guide.");
                }
            }
            ui.label("Layered reload uses GIMP 3 with Python. Reloaded pixels are embedded in the project; the editable working document stays at its linked path.");
            if texture.pixels.precision() == crate::sculpt::texture::Precision::Float32 {
                ui.weak("32-bit float: use XCF with GIMP or float PSD with a compatible editor. EXR also retains float precision and can be relinked for reload.");
            }
        ui.horizontal(|ui| {
            ui.label("External paint app");
            ui.add(
                egui::TextEdit::singleline(&mut self.preferences.external_paint_app)
                    .desired_width(130.)
                    .hint_text("gimp"),
            );
        });
        ui.collapsing("Layered reader settings", |ui| {
            ui.label("GIMP 3 reader executable");
            ui.add(
                egui::TextEdit::singleline(&mut self.preferences.gimp_path)
                    .desired_width(130.)
                    .hint_text("gimp"),
            );
        });
            });
            if self.uv.completed {
                ui.label(format!(
                    "{} image ready. One Undo restores the previous image.",
                    channel.label()
                ));
                ui.weak(
                    "Continue with Paint on model, inspect the image here, or Export image above.",
                );
            }
        }
        ui.separator();
        let focus = self.uv.focus_library > 0;
        let response = egui::CollapsingHeader::new("Project image library")
            .default_open(true)
            .open(focus.then_some(true))
            .show(ui, |ui| {
                self.texture_library_controls(ui, document, commands);
            });
        if focus {
            response
                .header_response
                .scroll_to_me(Some(egui::Align::Min));
            self.uv.focus_library = self.uv.focus_library.saturating_sub(1);
        }
    }

    fn uv_unwrap_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let mesh = document.mesh();
        let uv = &mesh.uv;
        let current = uv.current(mesh);

        if self.uv.page != TexturePage::Paint {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Automatic unwrap").clicked() {
                    commands.push(Command::UvUnwrap(true, self.uv.padding));
                }
                if ui.button("Unwrap marked seams").clicked() {
                    commands.push(Command::UvUnwrap(false, self.uv.padding));
                }
                if ui.button("Mark selected edges").clicked() {
                    commands.push(Command::UvSeams(true));
                }
                if ui.button("Clear selected seams").clicked() {
                    commands.push(Command::UvSeams(false));
                }
            });
            ui.label("Select edges in Modeling to define seams. Unwrap runs in the background and can be cancelled.");
        }
        if !current {
            ui.colored_label(ui.visuals().warn_fg_color,if uv.corners.is_empty(){"Generate UVs to begin, or import a UV-mapped OBJ."}else{"Topology changed: these UVs are inactive. Undo the topology edit or unwrap again."});
        }
    }
    fn uv_layout(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        model_faces: &[usize],
        commands: &mut Vec<Command>,
    ) {
        self.uv_unwrap_controls(ui, document, commands);
        ui.add_enabled_ui(document.mesh().uv.current(document.mesh()), |ui| {
            self.uv_view_controls(ui, document, model_faces, commands);
            self.uv_canvas(ui, document, commands, None);
            if self.uv.page != TexturePage::Paint {
                self.uv_transform_controls(ui, document, commands);
            }
        });
    }
    fn uv_view_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        model_faces: &[usize],
        commands: &mut Vec<Command>,
    ) {
        if self.uv.expanded {
            ui.label("Preview exposure (EV)");
        }
        let exposure = egui::Slider::new(&mut self.uv.exposure, -12. ..=12.);
        ui.add(if self.uv.expanded {
            exposure
        } else {
            exposure.text("Preview exposure (EV)")
        })
        .on_hover_text(
            "View adjustment only; exported pixels are unchanged. Useful for HDR EXR images.",
        );
        let mesh = document.mesh();
        let uv = &mesh.uv;

        if self.uv.page != TexturePage::Paint {
            ui.horizontal_wrapped(|ui| {
                crate::ui::design::checkbox(ui,&mut self.uv.checker, "3D checker");
                crate::ui::design::checkbox(ui,&mut self.uv.stretch, "UV stretch");
                ui.add(
                    egui::DragValue::new(&mut self.uv.padding)
                        .range(0.001..=0.1)
                        .speed(0.001)
                        .prefix("Padding "),
                );
                if ui.button("Auto arrange all").clicked() {
                    commands.push(Command::UvPack(self.uv.padding));
                }
                if ui.add_enabled(!self.uv.selected.is_empty(),egui::Button::new("Arrange selected"))
                    .on_hover_text("Straighten and pack selected islands around the others. Masked islands stay fixed.").clicked() {
                    commands.push(Command::UvPackSelected(self.uv.selected.clone(),self.uv.padding));
                }
                if ui.button("Select all").clicked() {
                    self.uv.selected = (0..uv.corners.len()).filter(|&f| uv.mapped(f)).collect();
                    commands.push(Command::UvSelect(self.uv.selected.clone()));
                }
                if ui.button("From 3D selection").clicked() {
                    let polygons = crate::sculpt::uv::polygon_triangles(mesh);
                    let selected: std::collections::BTreeSet<_> = model_faces
                        .iter()
                        .filter_map(|&f| polygons.get(f))
                        .flatten()
                        .copied()
                        .collect();
                    self.uv.selected = self
                        .uv
                        .islands
                        .iter()
                        .filter(|fs| fs.iter().any(|f| selected.contains(f)))
                        .flatten()
                        .copied()
                        .collect();
                }
            });
        }
        if self.uv.page != TexturePage::Paint {
            self.uv_tools(ui, commands);
        }
    }
    fn uv_canvas(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
        viewport: Option<egui::Rect>,
    ) {
        let ctx = ui.ctx().clone();
        let mesh = document.mesh();
        let uv = &mesh.uv;
        let current = uv.current(mesh);
        let (rect, response) = if let Some(viewport) = viewport {
            let size = (viewport.width().min(viewport.height()) - 32.).max(1.);
            let rect = egui::Rect::from_center_size(viewport.center(), Vec2::splat(size));
            (rect, ui.allocate_rect(rect, Sense::click_and_drag()))
        } else {
            let size = ui.available_width().clamp(
                180.,
                if self.uv.page == TexturePage::Paint {
                    320.
                } else {
                    500.
                },
            );
            ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag())
        };
        let size = rect.width();
        let consumed = if self.uv.page != TexturePage::Paint && current {
            self.uv_interaction(ui, &response, uv, commands)
        } else {
            false
        };
        let uv = self.uv.drag.as_ref().map_or(uv, |d| &d.preview);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0., Color32::from_gray(24));
        let map = |q: [f32; 2]| egui::pos2(rect.left() + q[0] * size, rect.bottom() - q[1] * size);
        for y in 0..16 {
            for x in 0..16 {
                if (x + y) % 2 == 0 {
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            map([x as f32 / 16., (y + 1) as f32 / 16.]),
                            map([(x + 1) as f32 / 16., y as f32 / 16.]),
                        ),
                        0.,
                        Color32::from_gray(38),
                    );
                }
            }
        }
        if let Some(texture) = uv.textures.iter().find(|t| t.channel == self.uv.channel) {
            let id = (
                texture.id,
                document.display_revision(),
                self.uv.exposure.to_bits(),
                self.uv.expanded,
            );
            if self
                .uv
                .image_preview
                .as_ref()
                .is_none_or(|(old, _)| *old != id)
            {
                // Bound display memory independently of the source image resolution.
                let limit = if self.uv.expanded { 1024 } else { 512 };
                let width = texture.width.min(limit) as usize;
                let height = texture.height.min(limit) as usize;
                let mut rgba = Vec::with_capacity(width * height * 4);
                for y in 0..height {
                    for x in 0..width {
                        let source = (y * texture.height as usize / height)
                            * texture.width as usize
                            + x * texture.width as usize / width;
                        let mut p = texture.pixels.pixel(source);
                        if texture.channel == crate::sculpt::texture::Channel::Color
                            && texture.pixels.precision()
                                == crate::sculpt::texture::Precision::Float32
                        {
                            for v in &mut p[..3] {
                                *v = crate::sculpt::material::linear_to_srgb(
                                    *v * self.uv.exposure.exp2(),
                                );
                            }
                        }
                        if texture.channel != crate::sculpt::texture::Channel::Color {
                            p = [p[0], p[0], p[0], p[3]];
                        }
                        rgba.extend(p.map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
                    }
                }
                self.uv.image_preview = Some((
                    id,
                    ctx.load_texture(
                        "uv_texture_image",
                        egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba),
                        egui::TextureOptions::LINEAR,
                    ),
                ));
            }
            if let Some((_, image)) = &self.uv.image_preview {
                painter.image(
                    image.id(),
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
        } else {
            self.uv.image_preview = None;
        }
        let mut selection = vec![false; uv.corners.len()];
        for &f in &self.uv.selected {
            if let Some(selected) = selection.get_mut(f) {
                *selected = true;
            }
        }
        let mask_shape = painter.add(egui::Shape::Noop);
        let mut overlay = egui::Mesh::default();
        for (f, t) in uv
            .corners
            .iter()
            .enumerate()
            .filter(|(f, _)| current && uv.mapped(*f))
        {
            let color = if selection[f] {
                Color32::from_rgb(255, 185, 70)
            } else if crate::sculpt::uv::area(*t).abs() < 1e-10 {
                Color32::RED
            } else if self.uv.stretch {
                let amount = ((self.uv.report.stretch[f] - 1.) / 3.).clamp(0., 1.);
                Color32::from_rgb((amount * 255.) as u8, ((1. - amount) * 180.) as u8, 90)
            } else {
                Color32::from_rgb(115, 185, 215)
            };
            if self.uv.page != TexturePage::Paint && (0..3).any(|c| uv.mask(f, c) > 0.) {
                let first = overlay.vertices.len() as u32;
                for (c, &q) in t.iter().enumerate() {
                    overlay.colored_vertex(
                        map(q),
                        Color32::from_rgba_unmultiplied(170, 75, 220, (uv.mask(f, c) * 180.) as u8),
                    );
                }
                overlay.add_triangle(first, first + 1, first + 2);
            }
            for c in 0..3 {
                painter.line_segment([map(t[c]), map(t[(c + 1) % 3])], (1., color));
            }
        }
        if !overlay.indices.is_empty() {
            painter.set(mask_shape, egui::Shape::mesh(overlay));
        }
        if self.uv.page != TexturePage::Paint {
            self.uv_paint_handles(ui, &response, uv);
        }
        if self.uv.page != TexturePage::Paint
            && !consumed
            && !self.uv.tool.is_mask()
            && response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            let q = [(p.x - rect.left()) / size, (rect.bottom() - p.y) / size];
            let face = uv.corners.iter().enumerate().position(|(f, t)| {
                if !uv.mapped(f) {
                    return false;
                }
                let a = crate::sculpt::uv::area(*t);
                if a.abs() < 1e-12 {
                    return false;
                }
                let weights = [
                    crate::sculpt::uv::area([q, t[1], t[2]]) / a,
                    crate::sculpt::uv::area([t[0], q, t[2]]) / a,
                    crate::sculpt::uv::area([t[0], t[1], q]) / a,
                ];
                weights.iter().all(|v| *v >= -1e-5)
            });
            if !ui.input(|i| i.modifiers.shift) {
                self.uv.selected.clear();
            }
            if let Some(f) = face
                && let Some(island) = self.uv.islands.iter().find(|fs| fs.contains(&f))
            {
                self.uv.selected.extend(island.iter().copied());
                self.uv.selected.sort_unstable();
                self.uv.selected.dedup();
            }
            commands.push(Command::UvSelect(self.uv.selected.clone()));
        }
    }
    fn uv_transform_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let uv = &document.mesh().uv;
        if self.uv.page != TexturePage::Paint {
            ui.label(
                "Click an island; Shift-click adds. Drag the handle to transform · Esc cancels.",
            );
            ui.horizontal_wrapped(|ui| {
                for k in 0..2 {
                    ui.add(
                        egui::DragValue::new(&mut self.uv.offset[k])
                            .speed(0.01)
                            .prefix(if k == 0 { "U " } else { "V " }),
                    );
                }
                if self.uv.scale == 0. {
                    self.uv.scale = 1.;
                }
                ui.add(
                    egui::DragValue::new(&mut self.uv.scale)
                        .range(0.001..=100.)
                        .speed(0.01)
                        .prefix("Scale "),
                );
                ui.add(
                    egui::DragValue::new(&mut self.uv.angle)
                        .speed(1.)
                        .prefix("Rotate ° "),
                );
                if ui.button("Apply transform").clicked() {
                    commands.push(Command::UvTransform(
                        self.uv.selected.clone(),
                        self.uv.offset,
                        self.uv.scale,
                        self.uv.angle.to_radians(),
                    ));
                    self.uv.offset = [0.; 2];
                    self.uv.scale = 1.;
                    self.uv.angle = 0.;
                }
            });
            ui.label(format!(
                "{} degenerate triangles · {} overlapping pairs · {} outside 0–1{}",
                self.uv.report.degenerate,
                self.uv.report.overlaps,
                self.uv.report.outside,
                if self.uv.report.complete {
                    ""
                } else {
                    " · overlap check reached its limit"
                }
            ));
            ui.label(format!(
                "{} islands · {} seams · UV changes are undoable",
                self.uv.islands.len(),
                uv.seams.len()
            ));
        }
    }
}
