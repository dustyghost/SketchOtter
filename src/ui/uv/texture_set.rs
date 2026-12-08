//! Explicit export recipes; choosing an output never changes paint targets.
use super::*;
use crate::{
    app::textures::TextureCommand,
    persistence::texture_set::{Component, Format, Output, Resolution, Source},
    sculpt::texture::Channel,
};

impl UiState {
    pub(super) fn texture_set_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        egui::CollapsingHeader::new("Export texture set").default_open(true).show(ui, |ui| {
            let model = document.model(document.active_model_index()).unwrap();
            ui.label(format!("Active model: {}", model.name));
            ui.weak("Exports assigned images and linear channel packs. This recipe is kept in your preferences.");
            let preset = &mut self.preferences.texture_set_preset;
            let mut remove = None;
            let mut plan = None;
            ui.add_enabled_ui(!self.uv.texture_set_busy, |ui| {
                ui.label("Filename pattern (without extension)");
                ui.text_edit_singleline(&mut preset.filename).on_hover_text("Use {model} and {map}. For example, {model}_{map}.");
                for (index, output) in preset.outputs.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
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
                        egui::ComboBox::from_id_salt("export_map_format")
                            .selected_text(match output.format { Format::Png16 => "PNG · 16-bit", Format::Exr32 => "EXR · 32-bit float" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut output.format, Format::Png16, "PNG · 16-bit");
                                ui.selectable_value(&mut output.format, Format::Exr32, "EXR · 32-bit float");
                            });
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
                        ui.separator();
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
                if ui.button("Reset export recipe").clicked() {
                    *preset = Default::default();
                }
                ui.label("New output folder");
                ui.text_edit_singleline(&mut self.uv.texture_set_path);
                plan = Some(preset.plan(model.name, &model.mesh.uv.textures));
            });
            if let Some(plan) = plan {
                match plan {
                    Ok(files) => {
                        for file in files {
                            ui.label(format!("{} · {} × {}", file.file, file.dimensions[0], file.dimensions[1]));
                            ui.weak(file.encoding);
                        }
                        if ui.add_enabled(!self.uv.texture_set_path.trim().is_empty(), egui::Button::new("Export this texture set")).clicked() {
                            commands.push(Command::Texture(TextureCommand::ExportSet(self.uv.texture_set_path.trim().to_owned())));
                        }
                    }
                    Err(error) => { ui.label(error); }
                }
            }
            if self.uv.texture_set_busy {
                ui.spinner();
                if ui.button("Cancel texture-set export").clicked() {
                    commands.push(Command::Texture(TextureCommand::CancelExportSet));
                }
            }
            if !self.uv.texture_set_notice.is_empty() {
                ui.label(&self.uv.texture_set_notice);
            }
        });
    }
}
