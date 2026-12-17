use super::*;
use crate::sculpt::Brush;
impl UiState {
    pub(super) fn paint_controls(
        &mut self,
        ui: &mut egui::Ui,
        brush: &mut Brush,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        use crate::{
            app::textures::TextureCommand as T,
            sculpt::{
                PaintChannels, PaintMode, StrokeMode,
                texture::{Channel, Precision},
            },
            viewport::InspectionMode,
        };
        let paint_target = document.texture_paint;
        let mesh = document.mesh();
        let texture = paint_target.and_then(|channel| {
            mesh.uv
                .textures
                .iter()
                .find(|texture| texture.channel == channel)
        });
        self.appearance_brush = Some(brush.identity());
        ui.weak(if paint_target.is_some() {
            "Brush values affect future strokes. Paint or Fill edits the selected image, not the model’s material settings."
        } else {
            "Paint or Fill edits vertex values. Assign in Materials changes the model’s material."
        });
        ui.horizontal_wrapped(|ui| {
            for (label, action) in [
                ("Materials…", Action::OpenMaterials),
                ("Colours…", Action::OpenColours),
                ("Textures…", Action::OpenTextures),
            ] {
                if ui.button(label).customize(action.clone()).clicked() {
                    commands.push(Command::Action(action));
                }
            }
        });
        if self.preferences.paint_workspace_backup.is_none()
            && ui.button("Focus Paint workspace").on_hover_text("Keep one paint sidebar and give the model more screen space. Restore your layout from the top toolbar.").clicked()
        {
            self.finish_search_reveal(ui.ctx(), false);
            self.preferences.focus_paint_workspace();
        }

        egui::ComboBox::from_label("Model")
            .selected_text(document.model(document.active_model_index()).unwrap().name)
            .show_ui(ui, |ui| {
                for index in 0..document.model_count() {
                    if ui
                        .selectable_label(
                            index == document.active_model_index(),
                            document.model(index).unwrap().name,
                        )
                        .clicked()
                    {
                        commands.push(Command::SelectSubmodel(index));
                    }
                }
            });
        let image_label = |t: &crate::sculpt::texture::Texture| {
            if t.channel == Channel::Color {
                format!("Image: {}", t.name)
            } else {
                format!("{} image · {}", t.channel.label(), t.name)
            }
        };
        let response = egui::ComboBox::from_label("Target")
            .selected_text(texture.map_or("Vertices".into(), image_label))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(paint_target.is_none(), "Vertices")
                    .clicked()
                {
                    commands.push(Command::Texture(T::Paint(None)));
                }
                for texture in &mesh.uv.textures {
                    if ui
                        .add_enabled(
                            mesh.uv.current(mesh),
                            egui::Button::new(image_label(texture))
                                .selected(paint_target == Some(texture.channel)),
                        )
                        .on_disabled_hover_text(
                            "Generate current UVs using Set up texture painting first",
                        )
                        .clicked()
                    {
                        commands.push(Command::Texture(T::Paint(Some(texture.channel))));
                    }
                }
            });
        search::setting_response(response.response, "Paint target");
        if !mesh.uv.textures.is_empty() && !mesh.uv.current(mesh) {
            ui.label("Image painting is unavailable: generate current UVs with Set up texture painting below.");
        }
        if let Some(texture) = texture {
            if let Err(error) = texture.validate_paint_brush(brush) {
                ui.colored_label(Color32::YELLOW, error);
            }
            let precision = match texture.pixels.precision() {
                Precision::U16 => "16-bit integer",
                Precision::Float32 => "32-bit float",
            };
            ui.weak(format!(
                "{} × {} · {precision}",
                texture.width, texture.height
            ));
            let users = (0..document.model_count())
                .filter(|index| {
                    document
                        .model(*index)
                        .unwrap()
                        .mesh
                        .uv
                        .textures
                        .iter()
                        .any(|image| image.id == texture.id)
                })
                .count();
            if users > 1 {
                ui.label(format!("Shared image: strokes update {users} models"));
            }
        } else {
            ui.weak("Vertex materials · saved with this model");
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Set up texture painting…").clicked() {
                self.uv.open = true;
                self.uv.show_images(true);
                self.uv.set_channel(paint_target.unwrap_or_default());
            }
            if ui
                .button("UV / image view")
                .on_hover_text("Open the linked UV and image workspace alongside the model")
                .clicked()
            {
                self.uv.open = true;
                self.uv.show_images(!mesh.uv.textures.is_empty());
                self.uv.set_channel(paint_target.unwrap_or_default());
            }
        });
        let inspection_label = |mode| match mode {
            InspectionMode::Lit => "Lit material",
            InspectionMode::Color => "Unlit colour",
            InspectionMode::Roughness => "Roughness (grayscale)",
            InspectionMode::Metallic => "Metallic (grayscale)",
            InspectionMode::UvChecker => "UV checker",
        };
        let response = egui::ComboBox::from_label("Inspect")
            .selected_text(inspection_label(self.preferences.paint_inspection))
            .show_ui(ui, |ui| {
                for mode in [
                    InspectionMode::Lit,
                    InspectionMode::Color,
                    InspectionMode::Roughness,
                    InspectionMode::Metallic,
                    InspectionMode::UvChecker,
                ] {
                    ui.selectable_value(
                        &mut self.preferences.paint_inspection,
                        mode,
                        inspection_label(mode),
                    );
                }
            });
        search::setting_response(response.response, "Paint inspection");
        if matches!(paint_target, Some(Channel::Roughness | Channel::Metallic)) {
            ui.weak("Use Lit material and orbit under the studio lights to compare highlights. Unlit colour does not show roughness or metalness.");
        }
        if paint_target.is_none() {
            let response = egui::ComboBox::from_label("Paint channels")
                .selected_text(brush.paint_channels.label())
                .show_ui(ui, |ui| {
                    for channel in PaintChannels::ALL {
                        ui.selectable_value(&mut brush.paint_channels, channel, channel.label());
                    }
                });
            search::setting_response(response.response, "Paint channels");
        }
        let colour = matches!(paint_target, Some(Channel::Color))
            || (paint_target.is_none()
                && matches!(
                    brush.paint_channels,
                    PaintChannels::Material | PaintChannels::Color
                ));
        let roughness = matches!(paint_target, Some(Channel::Roughness))
            || (paint_target.is_none()
                && matches!(
                    brush.paint_channels,
                    PaintChannels::Material | PaintChannels::Roughness
                ));
        let metallic = matches!(paint_target, Some(Channel::Metallic))
            || (paint_target.is_none()
                && matches!(
                    brush.paint_channels,
                    PaintChannels::Material | PaintChannels::Metallic
                ));
        let mut material = brush.material.clone();
        let mut changed = false;
        if colour {
            ui.label("Colour applies to future strokes only");
        }
        if roughness {
            changed |= search::setting_response(
                ui.add(
                    egui::Slider::new(&mut material.roughness, 0. ..=1.).text("Brush roughness"),
                ),
                "Brush roughness",
            )
            .on_hover_text("0 = smooth, tight highlight; 1 = rough, broad highlight")
            .changed();
        }
        if metallic {
            changed |= search::setting_response(
                ui.add(egui::Slider::new(&mut material.metallic, 0. ..=1.).text("Brush metallic")),
                "Brush metallic",
            )
            .on_hover_text("0 = non-metal; 1 = metal")
            .changed();
        }
        if paint_target == Some(Channel::Emission) {
            ui.label("Emission: scene-linear RGB and intensity (float EXR retains HDR)");
            for c in 0..3 {
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut material.emission[c])
                            .prefix(["R ", "G ", "B "][c])
                            .range(0. ..=1.),
                    )
                    .changed();
            }
            changed |= ui
                .add(
                    egui::DragValue::new(&mut material.emission_strength)
                        .prefix("Emission strength ")
                        .range(0. ..=100.),
                )
                .changed();
        }
        if paint_target == Some(Channel::Opacity) {
            changed |= ui
                .add(egui::Slider::new(&mut material.opacity, 0. ..=1.).text("Brush opacity"))
                .changed();
            ui.weak("Viewport cutout: samples below 0.5 are hidden. Image paint coverage controls blending, independently of this value.");
        }
        if changed {
            brush.material = material.unlinked();
            if colour {
                brush.texture_colour = None;
            }
        }
        if texture.is_some_and(|t| {
            t.channel == Channel::Color && t.pixels.precision() == Precision::Float32
        }) {
            egui::CollapsingHeader::new("HDR colour values")
                .open(search::requested_section(ui.ctx(), "paint_hdr"))
                .show(ui, |ui| {
                    search::mark_destination(ui, "setting:HDR colour values");
                    let mut values = brush.texture_colour.unwrap_or(brush.material.base_color);
                    let mut edited = false;
                    ui.label("Linear RGB (float)");
                    ui.horizontal(|ui| {
                        for (label, value) in ["R: ", "G: ", "B: "].into_iter().zip(&mut values) {
                            edited |= ui
                                .add(
                                    egui::DragValue::new(value)
                                        .prefix(label)
                                        .speed(0.01)
                                        .max_decimals(4),
                                )
                                .changed();
                        }
                    });
                    if edited {
                        brush.texture_colour = Some(values);
                    }
                });
        }
        if colour {
            self.materials
                .colour_input(ui, brush, &mut self.preferences.materials);
        } else {
            self.materials.sample_control(
                ui,
                if roughness {
                    "Sample roughness"
                } else {
                    "Sample metallic"
                },
            );
        }
        let label = |mode| match mode {
            PaintMode::Stroke => "Regular stroke",
            PaintMode::Airbrush => "Airbrush",
            PaintMode::Spray => "Spray dots",
        };
        let response = egui::ComboBox::from_label("Application")
            .selected_text(label(brush.paint_effect.mode))
            .show_ui(ui, |ui| {
                for mode in [PaintMode::Stroke, PaintMode::Airbrush, PaintMode::Spray] {
                    ui.selectable_value(&mut brush.paint_effect.mode, mode, label(mode));
                }
            });
        search::setting_response(response.response, "Paint application");
        if brush.paint_effect.mode == PaintMode::Stroke
            && ["Flow per second", "Dot density", "Dot size"]
                .iter()
                .any(|name| search::is_requested(ui.ctx(), &format!("setting:{name}")))
        {
            ui.label("Choose Airbrush for continuous flow, or Spray dots for dot density and size. Use Freehand for continuous painting.");
        }
        if search::is_requested(ui.ctx(), "setting:HDR colour values")
            && !texture.is_some_and(|texture| {
                texture.channel == Channel::Color
                    && texture.pixels.precision() == Precision::Float32
            })
        {
            ui.label("HDR colour values are available when the target is a 32-bit float colour image. Set up texture painting to choose one.");
        }
        if brush.paint_effect.mode != PaintMode::Stroke {
            let continuous = brush.effective_stroke_mode() == StrokeMode::Freehand;
            search::setting_response(
                ui.add_enabled(
                    continuous,
                    egui::Slider::new(&mut brush.paint_effect.flow, 0.01..=1.)
                        .text("Flow / second"),
                ),
                "Flow per second",
            )
            .on_hover_text("Continuous buildup while holding the pen down in Freehand");
            if !continuous {
                ui.weak("Choose the Freehand path for continuous flow.");
            }
            if brush.paint_effect.mode == PaintMode::Spray {
                search::setting_response(
                    ui.add(
                        egui::Slider::new(&mut brush.paint_effect.density, 0.02..=1.)
                            .text("Dot density"),
                    ),
                    "Dot density",
                );
                let mut percent = brush.paint_effect.dot_size * 100.;
                if search::setting_response(
                    ui.add(
                        egui::Slider::new(&mut percent, 0.5..=20.)
                            .suffix("% of radius")
                            .text("Dot size"),
                    ),
                    "Dot size",
                )
                .changed()
                {
                    brush.paint_effect.dot_size = percent / 100.;
                }
            }
        }
        ui.separator();
    }
}
