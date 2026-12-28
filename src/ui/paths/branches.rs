//! Shared branch controls, used in Editable paths and the Tube sidebar.
use super::*;

pub(super) fn draft(
    ui: &mut egui::Ui,
    editor: &mut PathEditor,
    commands: &mut Vec<Command>,
) -> bool {
    if editor.branch_pick {
        ui.strong("Start a branch");
        if editor.tube_draws_on_lift() {
            ui.label("Start on the highlighted guide, then drag out and lift. You can also tap to set the start first.");
        } else {
            ui.label("Tap the highlighted guide to set the start, then place points.");
        }
    } else if editor.branch_origin.is_some() {
        ui.strong("Draw the branch");
        if editor.tube_draws_on_lift() {
            ui.label("Draw away from the marked junction and lift to add the branch.");
        } else {
            ui.label(if editor.tube.is_some() {
                "Tap away from the junction to create the branch."
            } else {
                "Place points away from the marked junction, then finish."
            });
        }
        if let Some(tube) = &mut editor.tube {
            egui::CollapsingHeader::new("New section profile and radius")
                .default_open(tube.error.is_some())
                .show(ui, |ui| tube.drawing_controls(ui, editor.draft.as_ref()));
            if let Some(error) = &tube.error {
                ui.weak(error);
            }
        }
        let ready = !editor.gesture_active()
            && editor
                .draft
                .as_ref()
                .is_some_and(|path| !path.closed && path.points.len() >= 2);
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
    editor: &mut PathEditor,
    document: &Document,
    commands: &mut Vec<Command>,
) {
    let Some(path) = editor.draft.as_ref().filter(|path| path.id != 0) else {
        return;
    };
    let ready = !editor.has_unfinished(document) && !editor.gesture_active();
    let junction = editor
        .selected
        .and_then(|point| document.junction_at(path.id, point));
    let live_tube = editor.tube.is_some() && editor.brush.is_some();
    let branch_supported = path.ring_orientation.is_none() && !path.is_stale(document.mesh());
    let can_remove = editor.selected.is_some()
        && junction.is_none()
        && path.points.len() > if path.closed { 3 } else { 2 };
    let can_insert = path.ring_orientation.is_none() && path.points.len() >= 2;
    let can_extend = path.ring_orientation.is_none() && !path.closed;
    let path_id = path.id;
    ui.horizontal_wrapped(|ui| {
        if live_tube {
            let inserting = editor.point_tool_selected(PathTool::Insert);
            if ui
                .add_enabled(
                    ready && can_insert,
                    egui::Button::selectable(inserting, "Insert point"),
                )
                .on_hover_text("Add a control point to this section without making a branch.")
                .clicked()
            {
                editor.choose_point_tool(if inserting {
                    PathTool::Move
                } else {
                    PathTool::Insert
                });
            }
            let extending = editor.point_tool_selected(PathTool::Add);
            if ui
                .add_enabled(
                    ready && can_extend,
                    egui::Button::selectable(extending, "Extend end"),
                )
                .on_hover_text("Add a point after the last point of this section.")
                .clicked()
            {
                editor.choose_point_tool(if extending {
                    PathTool::Move
                } else {
                    PathTool::Add
                });
            }
            if ui
                .add_enabled(ready && can_remove, egui::Button::new("Remove point"))
                .on_disabled_hover_text(if junction.is_some() {
                    "Detach the section at this junction before removing its point."
                } else {
                    "Select a point and keep at least two points (three for a loop)."
                })
                .clicked()
            {
                editor.remove_selected_curve_point();
            }
        } else {
            add_branch(ui, ready && branch_supported, commands);
        }
    });
    if live_tube {
        if editor.point_tool_selected(PathTool::Insert) {
            if document.tube_partners(path_id).is_empty() {
                ui.label("Tap between points on the guide. Esc cancels.");
            } else {
                ui.label("Tap between points on any linked guide. Esc cancels.");
            }
        } else if editor.point_tool_selected(PathTool::Add) {
            ui.weak("Tap beyond the end to extend this section. Esc cancels.");
        }
    }
    let (Some(point), Some(junction)) = (editor.selected, junction) else {
        return;
    };
    ui.weak(format!(
        "Shared junction · {} sections",
        junction.members.len()
    ));
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(ready, egui::Button::new("Detach this section here"))
            .clicked()
        {
            commands.push(Command::Path(PathCommand::DetachJunction(path_id, point)));
        }
        if junction
            .members
            .iter()
            .filter(|member| document.tube_radius(member.path).is_some())
            .count()
            >= 2
            && ui
                .add_enabled(ready, egui::Button::new("Preview Tube weld…"))
                .on_hover_text("Optional: preview one sculptable mesh. Connected sections are still editable until you apply the weld.")
                .clicked()
        {
            commands.push(Command::Path(PathCommand::PreviewJunctionWeld(junction.id)));
        }
    });
}

pub(super) fn add_branch(ui: &mut egui::Ui, enabled: bool, commands: &mut Vec<Command>) {
    if ui
        .add_enabled(enabled, egui::Button::new("Add branch"))
        .on_hover_text("Start a connected section with its own settings.")
        .on_disabled_hover_text(
            "Finish the edit or reproject a surface path first. Computed rings cannot be branched.",
        )
        .clicked()
    {
        commands.push(Command::Path(PathCommand::AddBranch));
    }
}
