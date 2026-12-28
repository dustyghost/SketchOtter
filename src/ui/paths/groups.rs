//! Presentation-only connected components of the active model's saved paths.
use crate::{
    command::{Command, PathCommand},
    document::Document,
    sculpt::paths::{PathMode, SurfacePath},
    viewport::paths::PathEditor,
};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Group<'a> {
    pub(super) members: Vec<&'a SurfacePath>,
}

impl Group<'_> {
    pub(super) fn id(&self) -> u64 {
        self.members[0].id
    }

    pub(super) fn mode(&self) -> PathMode {
        self.members[0].mode
    }

    pub(super) fn title(&self) -> String {
        format!(
            "Connected path: {} · {} sections",
            self.members[0].name,
            self.members.len()
        )
    }

    pub(super) fn section_label(index: usize, path: &SurfacePath) -> String {
        format!("Section {} · {}", index + 1, path.name)
    }
}

pub(super) struct Groups<'a> {
    pub(super) groups: Vec<Group<'a>>,
}

impl<'a> Groups<'a> {
    pub(super) fn for_active_target(document: &'a Document) -> Self {
        let target = document.active_model_id();
        let mut remaining: BTreeMap<_, _> = document
            .paths()
            .iter()
            .filter(|path| path.target == target)
            .map(|path| (path.id, path))
            .collect();

        // The document already validates a junction's model and mode. Bound
        // the presentation independently so stale or hidden paths cannot
        // accidentally pull a different target into the active inspector.
        let mut edges = BTreeMap::<u64, BTreeSet<u64>>::new();
        for junction in document.path_junctions() {
            let mut first_by_mode = [None; 2];
            for member in &junction.members {
                let Some(path) = remaining.get(&member.path) else {
                    continue;
                };
                let slot = usize::from(path.mode == PathMode::Free);
                if let Some(first) = first_by_mode[slot] {
                    edges.entry(first).or_default().insert(path.id);
                    edges.entry(path.id).or_default().insert(first);
                } else {
                    first_by_mode[slot] = Some(path.id);
                }
            }
        }

        let mut groups = Vec::new();
        while let Some((root, path)) = remaining.pop_first() {
            let mut members = vec![path];
            let mut visit = vec![root];
            while let Some(id) = visit.pop() {
                if let Some(neighbours) = edges.get(&id) {
                    for &next in neighbours {
                        if let Some(path) = remaining.remove(&next) {
                            members.push(path);
                            visit.push(next);
                        }
                    }
                }
            }
            members.sort_unstable_by_key(|path| path.id);
            groups.push(Group { members });
        }
        Self { groups }
    }

    pub(super) fn connected_to(&self, id: Option<u64>) -> Option<&Group<'a>> {
        let id = id?;
        self.groups
            .iter()
            .find(|group| group.members.len() > 1 && group.members.iter().any(|path| path.id == id))
    }
}

pub(super) fn ghost_toggle(ui: &mut egui::Ui, editor: &mut PathEditor, id: u64) {
    let mut visible = !editor.hidden_ghosts.contains(&id);
    if ui
        .checkbox(&mut visible, "")
        .on_hover_text("Show as a ghost when another path is active")
        .changed()
    {
        if visible {
            editor.hidden_ghosts.remove(&id);
        } else {
            editor.hidden_ghosts.insert(id);
        }
    }
}

/// Keep long branch networks out of the scrolling inspector.
pub(super) fn tube_sections(
    ui: &mut egui::Ui,
    group: &Group<'_>,
    editor: &mut PathEditor,
    commands: &mut Vec<Command>,
) {
    let Some(active) = editor.draft.as_ref().map(|p| p.id) else {
        return;
    };
    let Some(index) = group.members.iter().position(|p| p.id == active) else {
        return;
    };
    egui::ComboBox::from_id_salt(("tube_sections", group.id()))
        .selected_text(format!("Section {} of {}", index + 1, group.members.len()))
        .width(132.)
        .height(230.)
        .show_ui(ui, |ui| {
            ui.weak("Select a section · check to show its guide");
            for (i, path) in group.members.iter().enumerate() {
                ui.horizontal(|ui| {
                    ghost_toggle(ui, editor, path.id);
                    let selected = path.id == active;
                    if ui
                        .selectable_label(selected, Group::section_label(i, path))
                        .clicked()
                    {
                        if !selected {
                            commands.push(Command::Path(PathCommand::Select(path.id)));
                        }
                        ui.close();
                    }
                });
            }
        })
        .response
        .on_hover_text("Switch sections or show and hide their guides");
}

pub(super) fn section_switcher(
    ui: &mut egui::Ui,
    group: &Group<'_>,
    editor: &mut PathEditor,
    document: &Document,
    commands: &mut Vec<Command>,
) {
    let header = ui.strong(group.title());
    let active = editor.draft.as_ref().map(|path| path.id);
    ui.weak(
        if active.is_some_and(|id| !document.tube_partners(id).is_empty()) {
            "Settings affect this section and its mirrors."
        } else {
            "Settings apply only to the selected section."
        },
    );
    let can_switch = !editor.dirty(document) || editor.brush.is_some();
    let active_key = egui::Id::new((
        "current_connected_section",
        document.layer_snapshot_form_session(),
        document.active_model_id(),
        group.id(),
    ));
    let revealed = ui.ctx().data(|data| data.get_temp::<u64>(active_key));
    let mut switched = false;
    let mut rows = |ui: &mut egui::Ui| {
        ui.indent(group.id(), |ui| {
            for (index, path) in group.members.iter().enumerate() {
                ui.push_id(path.id, |ui| {
                    ui.horizontal(|ui| {
                        ghost_toggle(ui, editor, path.id);
                        let selected = active == Some(path.id);
                        let label = Group::section_label(index, path);
                        let response = ui
                            .add_enabled(
                                can_switch || selected,
                                egui::Button::selectable(selected, &label).wrap(),
                            )
                            .on_hover_text(&label)
                            .on_disabled_hover_text(if selected {
                                "The inspector is editing this section"
                            } else {
                                "Save or discard your draft before switching sections"
                            });
                        if group.members.len() > 4 && selected && revealed != active {
                            response.scroll_to_me(Some(egui::Align::Center));
                            if let Some(id) = active {
                                ui.ctx().data_mut(|data| data.insert_temp(active_key, id));
                            }
                        }
                        if !selected && response.clicked() {
                            switched = true;
                            commands.push(Command::Path(PathCommand::Select(path.id)));
                        }
                    });
                });
            }
        });
    };
    if group.members.len() > 4 {
        egui::ScrollArea::vertical()
            .id_salt(("connected_path_switcher", group.id()))
            .max_height(152.)
            .show(ui, rows);
    } else {
        rows(ui);
    }
    if switched {
        // Keep the group available when the settings below it change height.
        header.scroll_to_me_animation(Some(egui::Align::Min), egui::style::ScrollAnimation::none());
    }
    ui.separator();
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Vec3,
        paths::{PathBranchAnchor, PathPoint},
    };

    #[test]
    fn path_branch_groups_follow_saved_connections_not_coincident_points() {
        let mut document = Document::default();
        let make = |x, y| PathPoint {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        };
        let points = vec![make(0., 0.), make(1., 0.)];
        let root = document
            .create_path("Stem".into(), PathMode::Free, points.clone(), false, 0.)
            .unwrap();
        let coincident = document
            .create_path("Unlinked".into(), PathMode::Free, points, false, 0.)
            .unwrap();
        let mut draft = PathEditor::new_draft(&document, PathMode::Free);
        draft.points = vec![make(0., 0.), make(0., 1.)];
        let (first, _) = document
            .create_path_branch(root, PathBranchAnchor::Point(0), draft.clone())
            .unwrap();
        draft.points = vec![make(0., 1.), make(1., 1.)];
        let (second, _) = document
            .create_path_branch(first, PathBranchAnchor::Point(1), draft)
            .unwrap();

        let members = |doc: &Document, id| {
            Groups::for_active_target(doc)
                .connected_to(Some(id))
                .map(|group| group.members.iter().map(|path| path.id).collect::<Vec<_>>())
        };
        assert_eq!(members(&document, second), Some(vec![root, first, second]));
        assert_eq!(members(&document, coincident), None);
        let mut reopened = Document::default();
        reopened
            .replace_project(document.project(), "reopened.clay")
            .unwrap();
        assert_eq!(members(&reopened, root), Some(vec![root, first, second]));
        document.detach_path_junction(second, 0).unwrap();
        assert_eq!(members(&document, root), Some(vec![root, first]));
        assert_eq!(members(&document, second), None);
        document.undo();
        assert_eq!(members(&document, second), Some(vec![root, first, second]));
    }
}
