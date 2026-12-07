//! Shared branch controls, used in Editable paths and the Tube sidebar.
use super::*;

pub(super) fn draft(ui: &mut egui::Ui, editor: &PathEditor, commands: &mut Vec<Command>) -> bool {
    if editor.branch_pick {
        ui.strong("Place a junction");
        ui.label("Tap a point or a segment on the selected path.");
    } else if editor.branch_origin.is_some() {
        ui.strong("Draw the branch");
        ui.label("The first point is attached. Draw or add points away from it.");
        let ready = !editor.gesture_active()
            && editor
                .draft
                .as_ref()
                .is_some_and(|p| !p.closed && p.points.len() >= 2);
        if ui
            .add_enabled(ready, egui::Button::new("Finish branch"))
            .clicked()
        {
            commands.push(Command::Path(PathCommand::Save));
        }
    } else {
        return false;
    }
    if ui.button("Cancel branch").clicked() {
        commands.push(Command::Path(PathCommand::CancelBranch));
    }
    true
}

pub(super) fn selected(
    ui: &mut egui::Ui,
    editor: &PathEditor,
    document: &Document,
    commands: &mut Vec<Command>,
) {
    let Some(path) = editor.draft.as_ref().filter(|p| p.id != 0) else {
        return;
    };
    let ready = !editor.has_unfinished(document) && !editor.gesture_active();
    let label = if editor.selected.is_some() {
        "Branch from point"
    } else {
        "Add branch…"
    };
    if ui
        .add_enabled(ready, egui::Button::new(label))
        .on_hover_text("Draw a separately editable path attached to a shared junction.")
        .clicked()
    {
        commands.push(Command::Path(PathCommand::AddBranch));
    }
    let Some(point) = editor.selected else { return };
    let Some(junction) = document.junction_at(path.id, point) else {
        return;
    };
    ui.weak(format!(
        "Junction · {} linked paths",
        junction.members.len()
    ));
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(ready, egui::Button::new("Detach this point"))
            .clicked()
        {
            commands.push(Command::Path(PathCommand::DetachJunction(path.id, point)));
        }
        if junction
            .members
            .iter()
            .filter(|member| document.tube_radius(member.path).is_some())
            .count()
            >= 2
            && ui
                .add_enabled(ready, egui::Button::new("Preview Tube weld…"))
                .clicked()
        {
            commands.push(Command::Path(PathCommand::PreviewJunctionWeld(junction.id)));
        }
    });
}
