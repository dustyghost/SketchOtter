//! Editable end shapes use the local thickness and leave the guide unchanged.
use crate::{
    command::{Command, PathCommand},
    document::Document,
    sculpt::instances::{
        MAX_TUBE_END_LENGTH, MIN_TUBE_END_LENGTH, TubeEnd, TubeEndStyle, TubeEnds,
    },
};
use eframe::egui;

pub(super) fn show(
    ui: &mut egui::Ui,
    document: &Document,
    path: u64,
    enabled: bool,
    commands: &mut Vec<Command>,
    error: Option<&(u64, String)>,
) {
    if document.path(path).is_none_or(|path| path.closed) {
        return;
    }
    let Some(original) = document.tube_ends(path) else {
        return;
    };
    let store = egui::Id::new((
        "tube_end_lengths",
        document.layer_snapshot_form_session(),
        document.active_model_id(),
        path,
    ));
    let mut draft = ui
        .ctx()
        .data(|data| data.get_temp::<(TubeEnds, TubeEnds)>(store))
        .filter(|(committed, _)| *committed == original)
        .map_or(original, |(_, draft)| draft);
    egui::CollapsingHeader::new("Tube ends")
        .id_salt(("tube_end_shape", path))
        .show(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let mut commit = end_controls(ui, "Start", &mut draft.start);
                commit |= end_controls(ui, "End", &mut draft.end);
                ui.weak("Length is relative to the radius at that end. The guide does not move.");
                if let Some((_, message)) = error.filter(|(id, _)| *id == path) {
                    ui.colored_label(ui.visuals().warn_fg_color, message);
                }
                if commit && draft != original {
                    commands.push(Command::Path(PathCommand::SetTubeEnds(path, draft)));
                    // If validation refuses the edit, show the last committed values.
                    draft = original;
                }
            });
        });
    ui.ctx()
        .data_mut(|data| data.insert_temp(store, (original, draft)));
}

fn end_controls(ui: &mut egui::Ui, name: &str, end: &mut TubeEnd) -> bool {
    let label = |style| match style {
        TubeEndStyle::Flat => "Flat",
        TubeEndStyle::Rounded => "Rounded",
        TubeEndStyle::Pointed => "Pointed",
    };
    let previous = end.style;
    let mut finish_length = false;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt(("tube_end_style", name))
            .selected_text(format!("{name}: {}", label(end.style)))
            .show_ui(ui, |ui| {
                for style in [
                    TubeEndStyle::Flat,
                    TubeEndStyle::Rounded,
                    TubeEndStyle::Pointed,
                ] {
                    ui.selectable_value(&mut end.style, style, label(style));
                }
            });
        if end.style != TubeEndStyle::Flat {
            let edit = ui.add(
                egui::DragValue::new(&mut end.length)
                    .prefix("Length ")
                    .suffix("×")
                    .speed(0.02)
                    .range(MIN_TUBE_END_LENGTH..=MAX_TUBE_END_LENGTH)
                    .update_while_editing(false),
            );
            finish_length =
                edit.drag_stopped() || edit.lost_focus() || (edit.changed() && !edit.has_focus());
        }
    });
    previous != end.style || finish_length
}
