//! Browsing an image never changes a model assignment or the paint destination.
use super::*;
use crate::{
    app::textures::TextureCommand as T,
    sculpt::texture::{Channel, Precision, Texture},
};

impl UiState {
    pub(crate) fn show_saved_bake_images(&mut self, document: &Document, id: u64) {
        self.uv.show_page(TexturePage::Paint);
        self.uv.select_asset(document, id);
        // Repeat across the new page’s initial sizing and collapsing animation.
        self.uv.focus_library = 8;
    }

    pub(in crate::ui) fn texture_library_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        search::mark_destination(ui, "textures");
        if self.mesh_busy || self.pending.is_some() {
            ui.disable();
        }
        let model = document.model(document.active_model_index()).unwrap();
        let assigned = model
            .mesh
            .uv
            .textures
            .iter()
            .find(|t| t.channel == Channel::Color);
        self.uv.sync_asset_context(document);
        egui::ComboBox::from_label("Assignment model")
            .selected_text(model.name)
            .show_ui(ui, |ui| {
                for i in 0..document.model_count() {
                    if ui
                        .selectable_label(
                            i == document.active_model_index(),
                            document.model(i).unwrap().name,
                        )
                        .clicked()
                    {
                        commands.push(Command::SelectSubmodel(i));
                    }
                }
            });
        ui.label(format!(
            "Assigned image: {}",
            assigned.map_or("None", |t| t.name.as_str())
        ));
        for image in model
            .mesh
            .uv
            .textures
            .iter()
            .filter(|image| image.channel != Channel::Color)
        {
            ui.label(format!(
                "Assigned {} image: {}",
                image.channel.label().to_lowercase(),
                image.name
            ));
        }
        ui.weak(match document.texture_paint {
            Some(Channel::Color) => format!(
                "Paint destination: {} / {}",
                model.name,
                assigned.map_or("Unavailable image", |t| t.name.as_str())
            ),
            Some(channel) => format!(
                "Paint destination: {} / {} image",
                model.name,
                channel.label()
            ),
            _ => format!("Paint destination: {} / vertices", model.name),
        });
        let assets = document.texture_assets();
        if self
            .uv
            .asset_selected
            .is_some_and(|id| !assets.iter().any(|t| t.id == id))
        {
            self.uv.asset_selected = assigned.map(|t| t.id);
        }
        self.uv
            .asset_previews
            .retain(|id, _| assets.iter().any(|t| t.id == *id));
        ui.strong("Project images");
        ui.weak("Select to inspect. Assign explicitly to change the model. Images are embedded in the project.");
        if assets.is_empty() {
            ui.label("No images yet. Create or import one below.");
        } else {
            let height_id = ui.make_persistent_id("texture_library_height");
            let mut height = ui
                .ctx()
                .data_mut(|d| d.get_persisted::<f32>(height_id).unwrap_or(90.));
            egui::ScrollArea::vertical()
                .id_salt("texture_library_grid")
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let columns = ((ui.available_width() / 100.).floor() as usize).clamp(2, 5);
                    let width = ((ui.available_width()
                        - (columns - 1) as f32 * ui.spacing().item_spacing.x)
                        / columns as f32)
                        .max(48.);
                    egui::Grid::new("texture_assets")
                        .num_columns(columns)
                        .show(ui, |ui| {
                            for (i, texture) in assets.iter().enumerate() {
                                let preview = self.texture_asset_preview(ui.ctx(), texture);
                                let label =
                                    if model.mesh.uv.textures.iter().any(|t| t.id == texture.id) {
                                        format!("{} · assigned", texture.name)
                                    } else {
                                        texture.name.clone()
                                    };
                                let response = design::brush_tile(
                                    ui,
                                    preview,
                                    &label,
                                    self.uv.asset_selected == Some(texture.id),
                                    width,
                                );
                                search::highlight_response(
                                    &response,
                                    &format!("texture:{}", texture.id),
                                );
                                if self.uv.focus_library > 0
                                    && self.uv.asset_selected == Some(texture.id)
                                {
                                    response.scroll_to_me(Some(egui::Align::Center));
                                }
                                if response.clicked() {
                                    self.uv.asset_selected = Some(texture.id);
                                    self.uv.asset_replace = None;
                                    self.uv.asset_delete = None;
                                }
                                if i % columns == columns - 1 {
                                    ui.end_row();
                                }
                            }
                        });
                });
            let response = ui
                .add_sized(
                    [ui.available_width(), 24.],
                    egui::Button::new("Drag to resize images")
                        .frame(false)
                        .sense(egui::Sense::drag()),
                )
                .on_hover_cursor(egui::CursorIcon::ResizeVertical);
            if response.dragged() {
                height = (height + response.drag_delta().y).clamp(80., 500.);
                ui.ctx().data_mut(|d| d.insert_persisted(height_id, height));
            }
        }
        egui::CollapsingHeader::new("Create / import image").default_open(assets.is_empty()).show(ui, |ui| {
            if self.uv.size == 0 { self.uv.size = 512; }
            if self.uv.asset_new_name.is_empty() { self.uv.asset_new_name = "Colour image".into(); }
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut self.uv.asset_new_name).desired_width(ui.available_width()).char_limit(64));
            egui::ComboBox::from_label("Dimensions").selected_text(format!("{} × {} pixels", self.uv.size, self.uv.size)).show_ui(ui, |ui| {
                for size in [256, 512, 1024, 2048, 4096] { ui.selectable_value(&mut self.uv.size, size, format!("{size} × {size}")); }
            });
            crate::ui::design::checkbox(ui,&mut self.uv.asset_transparent, "Transparent background");
            if !self.uv.asset_transparent { ui.weak("Starts with the selected Paint input preset’s colour."); }
            ui.collapsing("Precision and encoding", |ui| {
                ui.selectable_value(&mut self.uv.precision, Precision::U16, "16-bit colour · PNG");
                ui.selectable_value(&mut self.uv.precision, Precision::Float32, "32-bit float · linear Rec.709 · EXR");
                ui.weak("Float keeps HDR and negative values. Preview is display encoded; source pixels remain unchanged.");
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Create library image").clicked() { commands.push(Command::Texture(T::NewAsset(self.uv.asset_new_name.clone(), self.uv.size, self.uv.precision, self.uv.asset_transparent))); }
                if ui.button("Import PNG / JPEG / EXR…").clicked() { commands.push(Command::BrowseAsset(crate::command::AssetKind::Texture)); }
            });
            ui.weak("Create/import adds an image without changing any model. Generate UVs and assign when ready.");
        });
        let Some(texture) = self
            .uv
            .asset_selected
            .and_then(|id| document.texture_asset(id))
        else {
            return;
        };
        let id = texture.id;
        let users = document.texture_users(id);
        ui.separator();
        ui.strong(format!("Selected image: {}", texture.name));
        if let Some(baked) = &texture.baked {
            ui.weak(format!("{} · linear data · saved bake", baked.kind.label()));
            ui.label(format!("{} → {}", baked.source, baked.target));
            if let Some(orientation) = baked.normal_orientation {
                ui.label(format!("Normal orientation: {}", orientation.label()));
            }
            match baked.kind {
                crate::sculpt::texture::baked::BakedImageKind::Curvature => {
                    ui.label("Signed mean curvature · inverse model units; convex positive.");
                }
                crate::sculpt::texture::baked::BakedImageKind::Thickness => {
                    ui.label("Interior thickness · model units; transparent texels have no valid thickness.");
                }
                _ => (),
            }
            if let Some(settings) = baked.displacement {
                if settings.precision
                    == crate::sculpt::detail_bake::displacement::Precision::Integer16
                {
                    ui.label(format!(
                        "Distance = (sample − {}) × {} model units",
                        settings.encoding.midlevel, settings.encoding.scale
                    ));
                } else {
                    ui.label("Signed displacement in model units; zero is the reference surface.");
                }
            }
        } else if !texture.is_colour() {
            ui.weak(format!("{} image · linear data", texture.channel.label()));
        }
        ui.label(format!(
            "{} × {} · {}",
            texture.width,
            texture.height,
            match (texture.channel, texture.pixels.precision()) {
                (_, Precision::Float32) => "32-bit float / linear",
                (_, Precision::U16) if texture.is_colour() => "16-bit colour",
                (_, Precision::U16) => "16-bit linear data",
            }
        ));
        ui.weak(if texture.baked.is_some() {
            "Saved bake snapshot · independent of model assignments".into()
        } else if users.is_empty() {
            "Uses: unassigned — ready to assign".into()
        } else {
            format!(
                "Uses ({}): {}. Replacing pixels updates all these models.",
                users.len(),
                users.join(", ")
            )
        });
        ui.collapsing("Inspect selected image", |ui| {
            let preview = self.texture_asset_preview(ui.ctx(), texture);
            let source = egui::vec2(texture.width as f32, texture.height as f32);
            let scale = (ui.available_width().min(320.) / source.x).min(240. / source.y);
            ui.image((preview, source * scale));
            ui.weak("Image pixels only. UV layout belongs to each model, not to this asset.");
            if texture.baked.as_ref().is_some_and(|b| matches!(b.kind, crate::sculpt::texture::baked::BakedImageKind::Displacement | crate::sculpt::texture::baked::BakedImageKind::Curvature | crate::sculpt::texture::baked::BakedImageKind::Thickness)) {
                ui.weak("Scalar contrast is normalized for this preview only. Export keeps the stored numeric values.");
            }
        });
        if texture.is_paintable() {
            let assigned = model
                .mesh
                .uv
                .textures
                .iter()
                .find(|t| t.channel == texture.channel);
            let current = assigned.is_some_and(|t| t.id == id);
            let used_on_model = std::iter::once(model.mesh)
                .chain(&model.settings.lower)
                .chain(&model.settings.upper)
                .any(|mesh| mesh.uv.textures.iter().any(|t| t.id == id));
            let ready = model.mesh.uv.current(model.mesh)
                && (0..model.mesh.uv.corners.len()).any(|f| model.mesh.uv.mapped(f));
            if !ready {
                ui.label("This model needs current UVs before assignment or painting.");
                if ui.button("Generate UVs for this model").clicked() {
                    commands.push(Command::UvUnwrap(true, 0.01));
                }
            }
            if !current && assigned.is_some() {
                ui.weak("Assign replaces this model’s image use. The previous image remains in the library.");
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        ready && !current,
                        egui::Button::new("Assign selected to model"),
                    )
                    .clicked()
                {
                    commands.push(Command::Texture(T::AssignAsset(id)));
                }
                if ui
                    .add_enabled(ready && current, egui::Button::new("Paint assigned image"))
                    .clicked()
                {
                    commands.push(Command::Texture(T::Paint(Some(texture.channel))));
                }
                if ui
                    .add_enabled(used_on_model, egui::Button::new("Unassign selected image"))
                    .clicked()
                {
                    commands.push(Command::Texture(T::UnassignAsset(id)));
                }
            });
            if !current {
                ui.weak(
                "Assign this image first to make it available as this model’s paint destination.",
            );
            }
        } else {
            ui.weak("Baked maps are read-only image snapshots. Inspect, rename, duplicate or export them here; bake again to create updated maps.");
        }
        if self.uv.asset_name_id != Some(id) || self.uv.asset_name_source != texture.name {
            self.uv.asset_name_id = Some(id);
            self.uv.asset_name = texture.name.clone();
            self.uv.asset_name_source = texture.name.clone();
            self.uv.asset_export_path = if texture.pixels.precision() == Precision::Float32 {
                "selected-image.exr"
            } else {
                "selected-image.png"
            }
            .into();
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.uv.asset_name)
                    .desired_width(150.)
                    .char_limit(64),
            );
            if ui.button("Rename image").clicked() {
                commands.push(Command::Texture(T::RenameAsset(
                    id,
                    self.uv.asset_name.clone(),
                )));
            }
            if ui.button("Duplicate image").clicked() {
                commands.push(Command::Texture(T::DuplicateAsset(id)));
            }
        });
        ui.weak("Duplicate creates an unassigned independent copy; it does not change any model.");
        ui.horizontal_wrapped(|ui| {
            if texture.is_paintable() && ui.button("Replace image pixels…").clicked() {
                self.uv.asset_replace = Some(id);
            }
            if ui
                .add_enabled(users.is_empty(), egui::Button::new("Delete unused image…"))
                .on_hover_text("Unassign every model first. Deletion is undoable.")
                .clicked()
            {
                self.uv.asset_delete = Some(id);
            }
        });
        if self.uv.asset_replace == Some(id) {
            ui.label(format!("Replace ‘{}’ and {} model uses? This changes shared pixels and disconnects the external working file. Undo restores both.", texture.name, users.len()));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Choose replacement file…").clicked() {
                    commands.push(Command::BrowseAsset(
                        crate::command::AssetKind::ReplaceTexture(id),
                    ));
                    self.uv.asset_replace = None;
                }
                if ui.button("Keep current pixels").clicked() {
                    self.uv.asset_replace = None;
                }
            });
        }
        if self.uv.asset_delete == Some(id) {
            ui.label("Delete this unused image from the project? Undo restores its pixels.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Delete unused image").clicked() {
                    commands.push(Command::Texture(T::DeleteAsset(id)));
                    self.uv.asset_delete = None;
                }
                if ui.button("Keep image").clicked() {
                    self.uv.asset_delete = None;
                }
            });
        }
        ui.collapsing("Export selected image", |ui| {
            if texture.baked.is_some() {
                ui.weak("Exports the image and a companion .json file with its bake settings. Keep them together when moving the image.");
            }
            ui.add(egui::TextEdit::singleline(&mut self.uv.asset_export_path).desired_width(ui.available_width()));
            ui.weak(if texture.is_colour() {
                "PNG: 16-bit display colour. EXR: linear float. Use EXR to retain HDR/negative samples."
            } else {
                "Non-Color data. PNG is 16-bit; EXR is 32-bit float."
            });
            if ui.button("Export selected pixels").clicked() { commands.push(Command::Texture(T::ExportAsset(id, self.uv.asset_export_path.clone(), false))); }
            if let Some((pending_id, path)) = self.uv.asset_export_pending.clone() {
                ui.label(if texture.baked.is_some() {
                    format!("Replace the image and companion settings for {path}?")
                } else {
                    format!("Replace existing file {path}?")
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Overwrite export").clicked() { commands.push(Command::Texture(T::ExportAsset(pending_id, path, true))); }
                    if ui.button("Cancel export").clicked() { self.uv.asset_export_pending = None; }
                });
            }
        });
    }

    fn texture_asset_preview(&mut self, ctx: &egui::Context, texture: &Texture) -> egui::TextureId {
        let key = (texture.pixels.storage_id(), texture.upload.revision());
        if self
            .uv
            .asset_previews
            .get(&texture.id)
            .is_none_or(|(old, _)| *old != key)
        {
            let width = texture.width.min(320) as usize;
            let height = texture.height.min(320) as usize;
            let mut rgba = Vec::with_capacity(width * height * 4);
            let displacement_range = texture
                .baked
                .as_ref()
                .filter(|b| {
                    matches!(
                        b.kind,
                        crate::sculpt::texture::baked::BakedImageKind::Displacement
                            | crate::sculpt::texture::baked::BakedImageKind::Curvature
                            | crate::sculpt::texture::baked::BakedImageKind::Thickness
                    )
                })
                .map(|_| {
                    (0..texture.pixels.len() / 4).fold(
                        (f32::INFINITY, f32::NEG_INFINITY),
                        |(lo, hi), i| {
                            let pixel = texture.pixels.pixel(i);
                            if pixel[3] > 0. {
                                (lo.min(pixel[0]), hi.max(pixel[0]))
                            } else {
                                (lo, hi)
                            }
                        },
                    )
                });
            for y in 0..height {
                for x in 0..width {
                    let source = (y * texture.height as usize / height) * texture.width as usize
                        + x * texture.width as usize / width;
                    let mut p = texture.pixels.pixel(source);
                    if let Some((lo, hi)) = displacement_range {
                        let value = if hi > lo {
                            (p[0] - lo) / (hi - lo)
                        } else {
                            0.5
                        };
                        p = [value, value, value, p[3]];
                    } else if texture.baked.as_ref().is_some_and(|b| {
                        b.kind == crate::sculpt::texture::baked::BakedImageKind::AmbientOcclusion
                    }) || (texture.baked.is_none() && !texture.channel.is_colour())
                    {
                        p = [p[0], p[0], p[0], p[3]];
                    } else if texture.is_colour()
                        && texture.pixels.precision() == Precision::Float32
                    {
                        for v in &mut p[..3] {
                            *v = crate::sculpt::material::linear_to_srgb(*v);
                        }
                    }
                    rgba.extend(p.map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
                }
            }
            let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
            if let Some((old, handle)) = self.uv.asset_previews.get_mut(&texture.id) {
                handle.set(image, egui::TextureOptions::LINEAR);
                *old = key;
            } else {
                self.uv.asset_previews.insert(
                    texture.id,
                    (
                        key,
                        ctx.load_texture(
                            format!("texture-asset-{}", texture.id),
                            image,
                            egui::TextureOptions::LINEAR,
                        ),
                    ),
                );
            }
        }
        self.uv.asset_previews[&texture.id].1.id()
    }
}
