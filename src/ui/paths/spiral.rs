use crate::{
    command::{Command, PathCommand},
    sculpt::paths::spiral::{Axis, MAX_DISTANCE, MAX_TURNS, MIN_RADIUS, MIN_TURNS},
    viewport::paths::SpiralDraft,
};
use eframe::egui;

pub(super) fn controls(ui: &mut egui::Ui, draft: &mut SpiralDraft, commands: &mut Vec<Command>) {
    let settings = &mut draft.settings;
    ui.heading("Spiral preview");
    ui.weak("Centred on the active model. Orbit to inspect; the scene is unchanged until Apply.");
    ui.horizontal_wrapped(|ui| {
        ui.label("Axis");
        for (axis, label) in [(Axis::X, "X"), (Axis::Y, "Y"), (Axis::Z, "Z")] {
            ui.selectable_value(&mut settings.axis, axis, label);
        }
    });
    ui.add(
        egui::DragValue::new(&mut settings.turns)
            .range(MIN_TURNS..=MAX_TURNS)
            .speed(0.025)
            .prefix("Turns "),
    );
    ui.weak("Distances in model units");
    for (label, value) in [
        ("Start radius ", &mut settings.start_radius),
        ("End radius ", &mut settings.end_radius),
    ] {
        ui.add(
            egui::DragValue::new(value)
                .range(MIN_RADIUS..=MAX_DISTANCE)
                .speed(0.01)
                .prefix(label),
        );
    }
    ui.add(
        egui::DragValue::new(&mut settings.height)
            .range(-MAX_DISTANCE..=MAX_DISTANCE)
            .speed(0.01)
            .prefix("Height "),
    )
    .on_hover_text("Height 0 makes a flat spiral. Negative height travels down the chosen axis.");
    ui.weak("Height 0 = flat; other heights make a helix.");
    crate::ui::design::checkbox(ui, &mut settings.clockwise, "Clockwise")
        .on_hover_text("Direction seen from the positive end of the chosen axis.");
    let result = settings.points(draft.centre);
    if let Err(error) = result {
        ui.colored_label(ui.visuals().warn_fg_color, error);
    }
    ui.horizontal_wrapped(|ui| {
        if crate::ui::design::workflow_action(
            ui,
            crate::ui::design::Glyph::Path,
            "Apply spiral",
            result.is_ok(),
            true,
        )
        .clicked()
        {
            commands.push(Command::Path(PathCommand::ApplySpiral));
        }
        if ui.button("Cancel").clicked() {
            commands.push(Command::Path(PathCommand::CancelSpiral));
        }
    });
}
