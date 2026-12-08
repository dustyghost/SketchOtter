use super::*;
use crate::reference::{PlanePlacement, PlaneView};
impl UiState {
    pub(super) fn reference_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        if !document.references().is_empty() {
            self.selected_reference = self.selected_reference.min(document.references().len() - 1);
            let index = self.selected_reference;
            let image = &document.references()[index];
            ui.horizontal_wrapped(|ui| {
                ui.strong(&image.name);
                if ui
                    .add(design::button(ui, Glyph::Delete, "Remove image"))
                    .on_hover_text("Remove this image from the project. The original file stays on disk. Hidden and locked images can also be removed.")
                    .clicked()
                {
                    commands.push(Command::RemoveReference(index));
                }
            });
            ui.separator();
        }
        ui.label("Choose a PNG/JPEG image, or enter its path:");
        ui.add(
            egui::TextEdit::singleline(&mut self.reference_path)
                .hint_text("/path/to/reference.png"),
        );
        if ui
            .add_enabled(
                self.action_enabled(&Action::AddReference, document),
                design::button(ui, Glyph::Open, "Add image…"),
            )
            .customize(Action::AddReference)
            .clicked()
        {
            commands.push(Command::Action(Action::AddReference));
            ui.close_kind(egui::UiKind::Menu);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !document.references().is_empty(),
                    egui::Button::new(if self.arrange_references {
                        "Done arranging"
                    } else {
                        "Arrange images"
                    })
                    .selected(self.arrange_references),
                )
                .customize(Action::ArrangeReferences)
                .clicked()
            {
                commands.push(Command::Action(Action::ArrangeReferences));
                ui.close_kind(egui::UiKind::Menu);
            }
            if design::checkbox(ui, &mut self.references_visible, "Show references")
                .customize(Action::ShowReferences)
                .changed()
                && !self.references_visible
            {
                commands.push(Command::ArrangeReferences(false));
            }
        });
        ui.small("Screen-pinned images stay on screen. Scene planes sit behind the model and follow the view.");
        if document.references().is_empty() {
            return;
        }
        self.selected_reference = self.selected_reference.min(document.references().len() - 1);
        egui::ScrollArea::vertical()
            .id_salt("reference_list")
            .max_height(140.)
            .show(ui, |ui| {
                for (index, image) in document.references().iter().enumerate() {
                    ui.horizontal(|ui| {
                        let mut placement = image.placement;
                        design::checkbox(ui, &mut placement.visible, "")
                            .on_hover_text("Show image");
                        let response = ui.selectable_value(
                            &mut self.selected_reference,
                            index,
                            format!(
                                "{} · {} · {}{}",
                                index + 1,
                                image.name,
                                placement.plane.map_or("Screen-pinned", |p| p.view.label()),
                                if placement.locked { " (locked)" } else { "" }
                            ),
                        );
                        search::highlight_response(
                            &response,
                            &format!("reference:{index}:{}", image.name),
                        );
                        if placement != image.placement {
                            commands.push(Command::PlaceReference(index, placement));
                        }
                    });
                }
            });
        let index = self.selected_reference;
        let image = &document.references()[index];
        let mut placement = image.placement;
        design::checkbox(ui, &mut placement.locked, "Lock placement");
        ui.add(
            egui::Slider::new(&mut placement.opacity, 0.05..=1.)
                .text("Opacity")
                .custom_formatter(|v, _| format!("{:.0}%", v * 100.)),
        );
        ui.add_enabled_ui(!placement.locked, |ui| {
            let mut alignment = placement.plane.map(|p| p.view);
            ui.small("Placement");
            egui::ComboBox::from_id_salt("reference_placement")
                .selected_text(alignment.map_or("Screen-pinned", PlaneView::label))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut alignment, None, "Screen-pinned");
                    for view in PlaneView::ALL {
                        ui.selectable_value(&mut alignment, Some(view), view.label());
                    }
                });
            placement.plane = alignment.map(|view| {
                let mut plane = placement
                    .plane
                    .unwrap_or_else(|| PlanePlacement::new(view, image.pixels.size));
                plane.view = view;
                plane
            });
            if let Some(plane) = &mut placement.plane {
                plane_transform_controls(ui, plane, image.pixels.size);
            } else {
                ui.add(
                    egui::Slider::new(&mut placement.width, 0.05..=0.9)
                        .text("Size")
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.)),
                );
                if ui.button("Center image").clicked() {
                    placement.center = [0.5, 0.5];
                    placement.visible = true;
                }
            }
        });
        if let Some(plane) = &mut placement.plane {
            ui.horizontal_wrapped(|ui| {
                design::checkbox(ui, &mut plane.perspective, "Show in perspective");
                design::checkbox(ui, &mut plane.extend_visibility, "Widen view range")
                    .on_hover_text(
                        "Keep this image visible at wider angles, but never from its back.",
                    );
            });
        }
        if placement != image.placement {
            commands.push(Command::PlaceReference(index, placement));
        }
        ui.small("Saved inside the project. Reference edits are separate from sculpt Undo/Redo.");
    }
}

fn plane_transform_controls(ui: &mut egui::Ui, plane: &mut PlanePlacement, pixels: [usize; 2]) {
    ui.small("Fixed to the scene origin, not to the active model.");
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::DragValue::new(&mut plane.offset[0])
                .prefix("Across ")
                .speed(0.01)
                .range(-1e8..=1e8),
        );
        ui.add(
            egui::DragValue::new(&mut plane.offset[1])
                .prefix("Up ")
                .speed(0.01)
                .range(-1e8..=1e8),
        );
        ui.add(
            egui::DragValue::new(&mut plane.depth)
                .prefix("Depth ")
                .speed(0.01)
                .range(-1e8..=1e8),
        )
        .on_hover_text(
            "Positive is toward the named viewing side. The model is still drawn in front.",
        );
        ui.add(
            egui::DragValue::new(&mut plane.degrees)
                .prefix("Angle ")
                .suffix("°")
                .speed(0.5)
                .range(-360. ..=360.),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::DragValue::new(&mut plane.size[0])
                .prefix("Width ")
                .speed(0.01)
                .range(0.000001..=1e8),
        );
        if plane.lock_aspect {
            ui.label(format!("Height {:.4}", plane.size(pixels)[1]));
        } else {
            ui.add(
                egui::DragValue::new(&mut plane.size[1])
                    .prefix("Height ")
                    .speed(0.01)
                    .range(0.000001..=1e8),
            );
        }
        let size = plane.size(pixels);
        if design::checkbox(ui, &mut plane.lock_aspect, "Lock aspect ratio").changed()
            && !plane.lock_aspect
        {
            plane.size = size.map(|v| v.clamp(0.000001, 1e8));
        }
    });
    ui.horizontal_wrapped(|ui| {
        design::checkbox(ui, &mut plane.flip_x, "Flip horizontally");
        design::checkbox(ui, &mut plane.flip_y, "Flip vertically");
        if ui.button("Centre on scene origin").clicked() {
            plane.offset = [0.; 2];
            plane.depth = 0.;
        }
    });
}
