//! Explicit export recipes; choosing an output never changes paint targets.
use super::*;
use crate::{
    app::textures::TextureCommand,
    persistence::texture_set::{Component, Format, Output, Resolution, Source},
    sculpt::texture::Channel,
};

impl UiState {
    pub(crate) fn open_texture_set_export(&mut self, document: &Document) {
        self.uv.texture_set_open = true;
        // Offer a useful first export while preserving customized recipes.
        if self.preferences.texture_set_preset == Default::default() {
            self.preferences.texture_set_preset.outputs = document
                .mesh()
                .uv
                .textures
                .iter()
                .map(assigned_output)
                .collect();
        }
    }

    pub(crate) fn texture_set_window(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.uv.texture_set_open {
            return commands;
        }
        let mut open = true;
        egui::Window::new("Export model textures")
            .id(egui::Id::new("texture_set_export"))
            .open(&mut open)
            .default_width(520.)
            .max_height((ctx.content_rect().height() - 48.).max(200.))
            .vscroll(true)
            .show(ctx, |ui| {
                self.texture_set_controls(ui, document, &mut commands)
            });
        self.uv.texture_set_open = open;
        commands
    }

    pub(in crate::ui) fn texture_set_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let model = document.model(document.active_model_index()).unwrap();
        let busy = self.uv.texture_set_busy;
        ui.heading(format!("Textures for {}", model.name));
        ui.weak("Exports images assigned to this model. Selecting a library thumbnail does not change these sources.");
        ui.strong("Choose maps");
        {
            let preset = &mut self.preferences.texture_set_preset;
            ui.add_enabled_ui(!busy, |ui| {
                for channel in Channel::ALL {
                    let image = model.mesh.uv.textures.iter().find(|t| t.channel == channel);
                    let mut included = preset
                        .outputs
                        .iter()
                        .any(|o| o.source == Source::Image { channel });
                    let label = match image {
                        Some(t) => format!(
                            "{} — {} · {} × {}",
                            channel.label(),
                            t.name,
                            t.width,
                            t.height
                        ),
                        None => format!("{} — no assigned image", channel.label()),
                    };
                    if ui
                        .add_enabled(
                            included || (image.is_some() && preset.outputs.len() < 8),
                            egui::Checkbox::new(&mut included, label),
                        )
                        .changed()
                    {
                        if included {
                            if let Some(t) = image {
                                if preset.outputs.len() < 8 {
                                    preset.outputs.push(assigned_output(t));
                                }
                            }
                        } else {
                            preset
                                .outputs
                                .retain(|o| o.source != Source::Image { channel });
                        }
                    }
                }
                if ui.button("Include all assigned maps").clicked() {
                    for t in &model.mesh.uv.textures {
                        if preset.outputs.len() < 8
                            && !preset
                                .outputs
                                .iter()
                                .any(|o| o.source == Source::Image { channel: t.channel })
                        {
                            preset.outputs.push(assigned_output(t));
                        }
                    }
                }
            });
        }
        if model.mesh.uv.textures.is_empty() {
            ui.label("No assigned images. Assign an image in the Texture library, or capture the model surface before exporting.");
        }
        let destination_ready = self.texture_export_destination(ui, false, commands);
        ui.separator();
        ui.strong("Files to export");
        let plan = self
            .preferences
            .texture_set_preset
            .plan(model.name, &model.mesh.uv.textures);
        match &plan {
            Ok(files) => {
                for file in files {
                    ui.label(format!(
                        "{} · {} × {}",
                        file.file, file.dimensions[0], file.dimensions[1]
                    ));
                    ui.weak(file.encoding);
                }
            }
            Err(error) => {
                ui.label(error);
            }
        }
        let can_export = !busy && plan.is_ok() && destination_ready;
        if ui
            .add_enabled(can_export, egui::Button::new("Export model textures"))
            .on_disabled_hover_text(if busy {
                "Wait for this export or cancel it."
            } else {
                "Choose maps and a new destination folder. Resolve any output errors above."
            })
            .clicked()
        {
            commands.push(Command::Texture(TextureCommand::ExportSet(
                self.uv.texture_set_path.trim().to_owned(),
            )));
        }
        if busy {
            ui.spinner();
            ui.label("Exporting model textures…");
            if ui.button("Cancel texture-set export").clicked() {
                commands.push(Command::Texture(TextureCommand::CancelExportSet));
            }
        }
        if !self.uv.texture_set_notice.is_empty() {
            ui.label(&self.uv.texture_set_notice);
        }
        ui.separator();
        ui.add_enabled_ui(!busy, |ui| {
            ui.collapsing("Advanced output settings", |ui| {
                ui.weak("Customize filenames, format, size or packed channels. This recipe is kept in your preferences.");
                let preset = &mut self.preferences.texture_set_preset;
                let mut remove = None;
                ui.label("Filename pattern (without extension)");
                ui.text_edit_singleline(&mut preset.filename).on_hover_text("Use {model} and {map}. For example, {model}_{map}.");
                for (index, output) in preset.outputs.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.collapsing(format!("{} · {}", output.name, match output.source { Source::Image { channel } => channel.label(), Source::Packed { .. } => "Packed RGBA" }), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Map name");
                            ui.add(egui::TextEdit::singleline(&mut output.name).desired_width(105.));
                            if ui.button("Remove output").clicked() {
                                remove = Some(index);
                            }
                        });
                        let kind = match output.source {
                            Source::Image { channel } => channel.label(),
                            Source::Packed { .. } => "Packed data (RGBA)",
                        };
                        ui.label("Source");
                        egui::ComboBox::from_id_salt("export_map_kind")
                            .selected_text(kind)
                            .show_ui(ui, |ui| {
                                for channel in Channel::ALL {
                                    ui.selectable_value(&mut output.source, Source::Image{channel}, channel.label());
                                }
                                if ui.selectable_label(matches!(output.source, Source::Packed{..}), "Packed data (RGBA)").clicked()
                                    && !matches!(output.source, Source::Packed{..}) {
                                    output.source = Source::Packed { rgba: [
                                        Component::Roughness, Component::Metallic,
                                        Component::Constant { value: 0. }, Component::Constant { value: 1. },
                                    ]};
                                }
                            });
                        ui.label("File format");
                        egui::ComboBox::from_id_salt("export_map_format")
                            .selected_text(match output.format { Format::Png16 => "PNG · 16-bit", Format::Exr32 => "EXR · 32-bit float" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut output.format, Format::Png16, "PNG · 16-bit");
                                ui.selectable_value(&mut output.format, Format::Exr32, "EXR · 32-bit float");
                            });
                        ui.label("Size");
                        egui::ComboBox::from_id_salt("export_resolution")
                            .selected_text(match output.resolution {
                                Resolution::Native => "Native resolution",
                                Resolution::Fixed { .. } => "Custom resolution",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut output.resolution, Resolution::Native, "Native resolution");
                                if ui.selectable_label(matches!(output.resolution, Resolution::Fixed { .. }), "Custom resolution").clicked()
                                    && output.resolution == Resolution::Native
                                {
                                    output.resolution = Resolution::Fixed { width: 1024, height: 1024 };
                                }
                            });
                        if let Resolution::Fixed { width, height } = &mut output.resolution {
                            ui.horizontal_wrapped(|ui| {
                                ui.add(egui::DragValue::new(width).range(16..=4096).prefix("Width "));
                                ui.add(egui::DragValue::new(height).range(16..=4096).prefix("Height "));
                            });
                            ui.weak("Area filter down; bilinear up. Detail maps keep the original bake resolution.");
                        }
                        if let Source::Packed { rgba } = &mut output.source {
                            for (c, component) in ["R", "G", "B", "A"].into_iter().zip(rgba) {
                                ui.horizontal(|ui| {
                                    ui.label(c);
                                    egui::ComboBox::from_id_salt(("export_pack_input", c))
                                        .selected_text(match component {
                                            Component::Roughness => "Roughness",
                                            Component::Metallic => "Metallic",
                                            Component::Constant { .. } => "Constant",
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(component, Component::Roughness, "Roughness");
                                            ui.selectable_value(component, Component::Metallic, "Metallic");
                                            if ui.selectable_label(matches!(component, Component::Constant { .. }), "Constant").clicked() {
                                                *component = Component::Constant { value: 1. };
                                            }
                                        });
                                    if let Component::Constant { value } = component {
                                        ui.add(egui::DragValue::new(value).range(0. ..=1.).speed(0.01));
                                    }
                                });
                            }
                            ui.weak("Packed inputs use their red data directly, without combining paint coverage.");
                        }
                        });
                    });
                }
                if let Some(index) = remove {
                    preset.outputs.remove(index);
                }
                if ui.add_enabled(preset.outputs.len() < 8, egui::Button::new("Add export output")).clicked() {
                    preset.outputs.push(Output {
                        name: format!("map_{}", preset.outputs.len() + 1),
                        source: Source::Image { channel: Channel::Color },
                        format: Format::Png16,
                        resolution: Resolution::Native,
                    });
                }
                if ui.button("Reset recipe to assigned maps").clicked() {
                    preset.filename = "{model}_{map}".into();
                    preset.outputs = model.mesh.uv.textures.iter().map(assigned_output).collect();
                }
            });
        });
    }
}

fn assigned_output(texture: &crate::sculpt::texture::Texture) -> Output {
    Output {
        name: match texture.channel {
            Channel::Color => "base_colour",
            Channel::Roughness => "roughness",
            Channel::Metallic => "metallic",
        }
        .into(),
        source: Source::Image {
            channel: texture.channel,
        },
        format: if texture.pixels.precision() == crate::sculpt::texture::Precision::Float32 {
            Format::Exr32
        } else {
            Format::Png16
        },
        resolution: Resolution::Native,
    }
}
