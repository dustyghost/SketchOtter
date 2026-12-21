//! Primitive replacement warning and inline submodel parameter controls.
mod forms;
use super::{Action, ActionResponse, UiState};
use super::{design, search};
use crate::{
    command::Command,
    document::Document,
    sculpt::{Primitive, PrimitiveKind as Kind},
};
use eframe::egui;
fn axis_control(ui: &mut egui::Ui, axis: usize, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        let color = crate::viewport::AXIS_COLORS[axis];
        ui.visuals_mut().override_text_color = Some(color);
        let widgets = &mut ui.visuals_mut().widgets;
        for style in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            style.fg_stroke.color = color;
        }
        add(ui);
    });
}
fn resolution_control(ui: &mut egui::Ui, label: &str, value: &mut u32, min: u32, max: u32) {
    ui.push_id(label, |ui| {
        ui.horizontal(|ui| {
            search::setting_response(
                ui.add_sized([105., 18.], egui::Label::new(label)),
                &format!("Primitive {}", label.to_lowercase()),
            );
            if ui.small_button("-").clicked() {
                *value = value.saturating_sub(1).max(min);
            }
            ui.add(egui::DragValue::new(value).range(min..=max).speed(1.));
            if ui.small_button("+").clicked() {
                *value = (*value + 1).min(max);
            }
        });
    });
}
fn shell_controls(ui: &mut egui::Ui, p: &mut Primitive) {
    ui.spacing_mut().slider_width = (ui.available_width() - 150.).clamp(60., 100.);
    forms::presets(ui, p);
    ui.horizontal(|ui| {
        ui.selectable_value(&mut p.bivalve, false, "Spiral");
        design::help(
            search::setting_response(
                ui.selectable_value(&mut p.bivalve, true, "Bivalve"),
                "Primitive shell",
            ),
            "Shape one clam, scallop or mussel valve with a hollow underside",
        );
    });
    if p.bivalve {
        for control in crate::sculpt::ValveControl::ALL {
            let (label, range, hint) = control.spec();
            let mut value = control.value(&p.valve);
            let mut slider = egui::Slider::new(&mut value, range)
                .text(label)
                .clamping(egui::SliderClamping::Edits);
            if control.count() {
                slider = slider.integer();
            } else {
                slider = slider.max_decimals(3);
            }
            let response = ui.add(slider);
            if response.changed() {
                control.set(&mut p.valve, value);
            }
            design::help(search::setting_response(response, "Primitive shell"), hint);
        }
        forms::growth_controls(ui, p);
        return;
    }
    use crate::sculpt::ShellControl as Shell;
    for control in Shell::ALL {
        let mut value = control.value(p);
        let slider = ui.add(
            egui::Slider::new(&mut value, control.range(p))
                .text(control.label())
                .clamping(egui::SliderClamping::Edits)
                .max_decimals(3),
        );
        if slider.changed() {
            control.set(p, value);
        }
        let hint = match control {
            Shell::Turns => "Coil length before unfurling. Lower widening for more turns",
            Shell::Widening => "Growth factor per turn. Reduce turns for faster growth",
            Shell::Distance => "Spread the turns away from the axis",
            Shell::Drop => "Raise the spire or reverse its direction below zero",
            Shell::Unfurl => "Unwind the coil into a straight horn",
            Shell::Taper => {
                "0 keeps both ends equally wide, 1 follows coil growth, above 1 narrows the tip"
            }
            Shell::Aperture => "Opening height relative to width. 1 gives a round opening",
        };
        design::help(search::setting_response(slider, "Primitive shell"), hint);
    }
    let cap = design::checkbox(ui, &mut p.filled, "Closed end");
    if cap.changed() && p.filled {
        p.growth.hollow = false;
    }
    design::help(
        search::setting_response(cap, "Primitive shell"),
        "Cap the wide mouth of the shell",
    );
    forms::growth_controls(ui, p);
    resolution_control(ui, "Per turn", &mut p.segments, 12, 256);
    resolution_control(ui, "Sides", &mut p.rings, 6, 128);
}

impl UiState {
    pub(crate) fn submodel_confirmation_open(&self) -> bool {
        self.primitive_warning.is_some()
            || self.delete_warning.is_some()
            || self.surface_edit_warning.is_some()
    }
    pub(crate) fn submodel_confirmation(
        &mut self,
        ctx: &egui::Context,
    ) -> (Vec<Command>, Option<egui::Rect>) {
        let mut commands = Vec::new();
        if self.surface_edit_warning.is_some() {
            return self.surface_edit_confirmation(ctx);
        }
        if let Some((_, name)) = &self.delete_warning {
            let response = egui::Modal::new(egui::Id::new("delete_submodel")).show(ctx, |ui| {
                ui.heading(format!("Delete “{name}”?"));
                ui.label("This removes its geometry, masks and subdivision levels. Undo restores the submodel.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() { commands.push(Command::ConfirmDeleteSubmodel(false)); }
                    if ui.button("Confirm delete").clicked() { commands.push(Command::ConfirmDeleteSubmodel(true)); }
                });
            });
            if response.should_close() && commands.is_empty() {
                commands.push(Command::ConfirmDeleteSubmodel(false));
            }
            return (commands, Some(response.response.rect));
        }
        if let Some((_, name)) = &self.primitive_warning {
            let response=egui::Modal::new(egui::Id::new("replace_with_primitive")).show(ctx,|ui| {
                ui.set_max_width(380.);
                ui.heading(if self.modeling_primitive.is_some() {"Start a new modeling mesh?"} else {"Replace submodel with a primitive?"});
                ui.label(format!("The current sculpted geometry, masks and subdivision levels of '{name}' will be replaced."));
                if let Some((primitive,_)) = &mut self.modeling_primitive {
                    ui.label("This replaces the active submodel with an editable cube and disables its temporary Thickness. Other submodels stay intact. Undo restores the previous model in one step.");
                    for (axis,label) in ["X spans","Y spans","Z spans"].into_iter().enumerate() { resolution_control(ui,label,&mut primitive.divisions[axis],1,16); }
                    ui.weak("3 spans per axis is a useful starting point for face extrusion and loops.");
                } else {
                    ui.label("The new shape stays parametric until you convert it to a sculpting mesh. Undo can restore the previous model.");
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() { commands.push(Command::CancelPrimitive); }
                    if ui.button(if self.modeling_primitive.is_some() {"Replace and start modeling"} else {"Replace with primitive"}).clicked() { commands.push(Command::ConfirmPrimitive); }
                });
            });
            if response.should_close() && commands.is_empty() {
                commands.push(Command::CancelPrimitive);
            }
            return (commands, Some(response.response.rect));
        }
        (commands, None)
    }
    pub(crate) fn primitive_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let Some(current) = document.primitive() else {
            if search::requested_section(ui.ctx(), "primitive_dimensions").is_some() {
                ui.label("Create or select a parametric primitive to adjust its dimensions. Converted sculpt meshes no longer have primitive dimensions.");
            }
            return;
        };
        let mut params = current.clone();
        let forced = self
            .primitive_controls_requested
            .then_some(true)
            .or_else(|| search::requested_section(ui.ctx(), "primitive_dimensions"));
        let response = egui::CollapsingHeader::new(format!("Primitive · {}", current.kind.label()))
            .id_salt(("primitive_controls", document.active_model_index()))
            .default_open(true).open(forced).show(ui, |ui| {
                    ui.label("Drag shape handles in the viewport, or use these precise controls. Convert when ready to sculpt.");
                    let mut kind=params.kind;
                    egui::ComboBox::from_id_salt("primitive_shape").height(470.).selected_text(kind.label()).show_ui(ui,|ui| {
                        for option in Kind::ALL {ui.selectable_value(&mut kind,option,option.label());}
                    });
                    if kind!=params.kind { let mut replacement=Primitive::for_kind(kind);replacement.center=params.center;replacement.basis=params.basis;params=replacement; }
                    ui.separator();
                    if matches!(kind,Kind::Cube|Kind::Plane|Kind::Grid|Kind::Shell|Kind::Spiral|Kind::UvSphere|Kind::Icosphere) {
                        axis_control(ui, 0, |ui| { search::setting_response(ui.add(egui::Slider::new(&mut params.size.0,0.05..=10.).text("Width")), "Primitive width"); });
                        axis_control(ui, 1, |ui| { search::setting_response(ui.add(egui::Slider::new(&mut params.size.1,0.05..=10.).text("Height")), "Primitive height"); });
                        if !matches!(kind,Kind::Plane|Kind::Grid) {axis_control(ui, 2, |ui| { search::setting_response(ui.add(egui::Slider::new(&mut params.size.2,0.05..=10.).text("Depth")), "Primitive depth"); });}
                    }
                    match kind {
                        Kind::Cube=>{
                            for (axis,label) in ["X spans","Y spans","Z spans"].into_iter().enumerate() {axis_control(ui, axis, |ui| { resolution_control(ui,label,&mut params.divisions[axis],1,128); });}
                            ui.weak("Each face has spans + 1 vertices along its axes. Edges and corners are shared.");
                        }
                        Kind::Plane|Kind::Grid=>{
                            axis_control(ui, 0, |ui| { resolution_control(ui,"X spans",&mut params.divisions[0],1,128); });
                            axis_control(ui, 1, |ui| { resolution_control(ui,"Y spans",&mut params.divisions[1],1,128); });
                        }
                        Kind::UvSphere=>{
                            resolution_control(ui,"Segments",&mut params.segments,3,256);
                            resolution_control(ui,"Rings",&mut params.rings,2,128);
                        }
                        Kind::Icosphere=>{resolution_control(ui,"Subdivisions",&mut params.subdivisions,1,6);}
                        Kind::Circle=>{
                            search::setting_response(ui.add(egui::Slider::new(&mut params.radius,0.05..=10.).text("Radius")), "Primitive radius");
                            resolution_control(ui,"Vertices",&mut params.segments,3,256);
                            search::setting_response(design::checkbox(ui, &mut params.filled,"Fill circle"), "Primitive fill and caps");
                        }
                        Kind::Cylinder|Kind::Cone=>{
                            search::setting_response(ui.add(egui::Slider::new(&mut params.radius,0.05..=10.).text(if kind==Kind::Cone {"Base radius"} else {"Radius"})), "Primitive radius");
                            if kind==Kind::Cone {search::setting_response(ui.add(egui::Slider::new(&mut params.top_radius,0. ..=10.).text("Top radius")), "Primitive top radius");}
                            axis_control(ui, 1, |ui| { search::setting_response(ui.add(egui::Slider::new(&mut params.size.1,0.05..=10.).text("Height")), "Primitive height"); });
                            resolution_control(ui,"Sides",&mut params.segments,3,256);
                            axis_control(ui, 1, |ui| { resolution_control(ui,"Height spans",&mut params.divisions[1],1,128); });
                            search::setting_response(design::checkbox(ui, &mut params.filled,"Cap ends"), "Primitive fill and caps");
                        }
                        Kind::Shell=>shell_controls(ui, &mut params),
                        Kind::Spiral=>forms::spiral_controls(ui,&mut params),
                        Kind::Torus=>{
                            search::setting_response(ui.add(egui::Slider::new(&mut params.radius,0.05..=10.).text("Major radius")), "Primitive radius");
                            params.tube_radius=params.tube_radius.min(params.radius-0.01);
                            search::setting_response(ui.add(egui::Slider::new(&mut params.tube_radius,0.01..=(params.radius-0.01).min(5.)).text("Tube radius")), "Primitive radius");
                            resolution_control(ui,"Major segments",&mut params.segments,3,256);
                            resolution_control(ui,"Tube segments",&mut params.rings,3,128);
                        }
                    }

                    ui.separator();
                    search::setting_response(design::checkbox(ui, &mut params.triangulated,"Triangle topology"), "Primitive fill and caps");
                    design::checkbox(ui, &mut self.wire,"Show wireframe");
                    ui.label(format!("{} vertices · {} triangles",document.mesh().vertices.len(),document.mesh().triangles.len()));
                    if params!=*current {commands.push(Command::UpdatePrimitive(params.clone()));}
                    if ui.add_enabled(!document.mesh().triangles.is_empty(),egui::Button::new("Convert to sculpting mesh")).customize(Action::ConvertPrimitive).clicked() {commands.push(Command::ConvertPrimitive);}
                    ui.weak("Conversion keeps this surface and removes its editable recipe. Undo restores the recipe.");
        });
        if forced.is_some() {
            response.header_response.scroll_to_me(None);
        }
        self.primitive_controls_requested = false;
    }
}
