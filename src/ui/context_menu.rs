//! Shared viewport tool chooser. Consumers supply actions; this popup never edits geometry.
use super::*;
use crate::viewport::{ComponentMode, ModelTool, SelectionSpan};

pub(crate) use crate::preferences::ViewportMenuContext;
#[derive(Default)]
pub(crate) struct ViewportMenuState {
    pub context: Option<ViewportMenuContext>,
    pub position: Option<egui::Pos2>,
    pub viewport_rect: Option<egui::Rect>,
    pub selected: usize,
    pub just_opened: bool,
    pub hold: Option<crate::preferences::HoldBinding>,
    pub suppress_visibility: bool,
    pub visibility_was_active: bool,
    pub slice_was_active: bool,
    pub components_were_active: bool,
    pub pinned: bool,
    pub restored_panel: Option<(ViewportMenuContext, [f32; 2])>,
    pub rect: Option<egui::Rect>,
    pub consumed_input: bool,
    pub commands: Vec<Command>,
}
fn consume_menu_key(input: &mut egui::InputState, key: egui::Key) -> bool {
    let pressed = input.key_pressed(key);
    input.events.retain(
        |event| !matches!(event, egui::Event::Key { key: event_key, .. } if *event_key == key),
    );
    pressed
}
pub(crate) struct ViewportMenuEntry {
    pub action: Action,
    pub label: String,
    pub selected: bool,
    pub enabled: bool,
    pub hint: String,
}

fn customization_action(action: &Action) -> Action {
    match action {
        Action::ModelTool(ModelTool::Select) => Action::ModelSelect,
        Action::ModelTool(ModelTool::Extrude) => Action::ModelExtrude,
        Action::ModelTool(ModelTool::LoopCut) => Action::ModelLoopCut,
        Action::ModelTarget(SelectionSpan::Single) => Action::ModelSelectSingle,
        Action::ModelTarget(SelectionSpan::Loop) => Action::ModelSelectLoops,
        Action::ModelTarget(SelectionSpan::Ring) => Action::ModelSelectRing,
        _ => action.clone(),
    }
}

fn menu_entry(
    ui: &mut egui::Ui,
    entry: &ViewportMenuEntry,
    keyboard_selected: bool,
    compact: bool,
    reveal: bool,
    show_active_label: bool,
) -> bool {
    let label = if show_active_label && entry.selected {
        format!("{} (active)", entry.label)
    } else {
        entry.label.clone()
    };
    let width = if compact {
        0.
    } else {
        ui.available_width().clamp(0., 230.)
    };
    let response = ui
        .add_enabled(
            entry.enabled,
            egui::Button::new(label)
                .selected(keyboard_selected)
                .min_size(egui::vec2(width, 32.)),
        )
        .on_hover_text(&entry.hint)
        .on_disabled_hover_text(&entry.hint)
        .customize(customization_action(&entry.action));
    if keyboard_selected && reveal {
        response.scroll_to_me(Some(egui::Align::Center));
    }
    response.clicked()
}

/// Visible help also works with a pen, which cannot hover a disabled button.
fn unavailable_menu_help(ui: &mut egui::Ui, entries: &[ViewportMenuEntry]) {
    let count = entries.iter().filter(|entry| !entry.enabled).count();
    if count == 0 {
        return;
    }
    ui.collapsing(format!("Unavailable actions ({count})"), |ui| {
        for entry in entries.iter().filter(|entry| !entry.enabled) {
            ui.strong(&entry.label);
            ui.label(entry.hint.split("\n\n").next().unwrap_or(&entry.hint));
        }
    });
}

pub(super) fn modeling_choices(
    ui: &mut egui::Ui,
    entries: &[ViewportMenuEntry],
    keyboard_index: Option<usize>,
    reveal: bool,
    modeling: &mut super::modeling::ModelingControls,
) -> Option<(usize, Action)> {
    let mut chosen = None;
    let highlighted = |i, entry: &ViewportMenuEntry| {
        keyboard_index.map_or(entry.selected, |index| entry.selected || i == index)
    };
    ui.strong("Components");
    ui.horizontal_wrapped(|ui| {
        for (i, entry) in entries.iter().take(3).enumerate() {
            if menu_entry(ui, entry, highlighted(i, entry), true, reveal, false) {
                chosen = Some((i, entry.action.clone()));
            }
        }
    });
    ui.strong("Targets");
    ui.horizontal_wrapped(|ui| {
        for (i, entry) in entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry.action, Action::ModelTarget(_)))
        {
            if menu_entry(ui, entry, highlighted(i, entry), true, reveal, false) {
                chosen = Some((i, entry.action.clone()));
            }
        }
    });
    if modeling.tool != ModelTool::CutCell
        && modeling.mode == ComponentMode::Edge
        && modeling.span == SelectionSpan::Loop
    {
        let mut enabled = modeling.loop_stop_angle.is_some();
        if search::setting_response(
            design::checkbox(ui, &mut enabled, "Stop at corners"),
            "Stop at corners",
        )
        .changed()
        {
            modeling.loop_stop_angle = enabled.then_some(45.);
        }
        if let Some(angle) = &mut modeling.loop_stop_angle {
            search::setting_response(
                ui.add(
                    egui::Slider::new(angle, 1. ..=180.)
                        .text("Turn angle")
                        .suffix("°"),
                ),
                "Turn angle",
            );
            ui.weak("Stop in both directions at the first turn of this angle or more.");
        }
    }
    if modeling.tool != ModelTool::CutCell && modeling.span == SelectionSpan::Flat {
        let angle = &mut modeling.flat_angle;
        search::setting_response(
            ui.add(
                egui::Slider::new(angle, 0. ..=180.)
                    .text("Island angle")
                    .suffix("°"),
            ),
            "Island angle",
        );
        ui.weak("Connected faces within this angle of the first face");
    }
    ui.separator();
    ui.strong("Actions");
    ui.weak("Topology");
    if modeling.mode == ComponentMode::Edge
        && entries
            .iter()
            .any(|entry| entry.action == Action::ModelTopology(crate::sculpt::TopologyEdit::Bridge))
    {
        ui.add(egui::Slider::new(&mut modeling.bridge_segments, 1..=16).text("Bridge segments"));
        ui.weak("Bridge connects two open edge chains of equal length; segments divide the gap.");
    }
    ui.horizontal_wrapped(|ui| {
        for (i, entry) in entries.iter().enumerate().filter(|(_, e)| {
            matches!(
                e.action,
                Action::ModelTopology(_) | Action::ModelDissolveLoops
            )
        }) {
            if menu_entry(ui, entry, highlighted(i, entry), true, reveal, false) {
                chosen = Some((i, entry.action.clone()));
            }
        }
    });
    ui.weak("Modeling");
    ui.horizontal_wrapped(|ui| {
        for (i, entry) in entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry.action, Action::ModelTool(_)))
        {
            if menu_entry(ui, entry, highlighted(i, entry), true, reveal, false) {
                chosen = Some((i, entry.action.clone()));
            }
        }
    });
    chosen
}

fn component_selection_choices(
    ui: &mut egui::Ui,
    entries: &[ViewportMenuEntry],
    index: usize,
    reveal: bool,
) -> Option<Action> {
    let mut action = None;
    for (section, title) in [
        (0, "Shape"),
        (1, "Operation"),
        (2, "Depth"),
        (3, "Selection history"),
        (4, "Split"),
    ] {
        if section == 2
            && !entries
                .iter()
                .any(|e| matches!(e.action, Action::ModelSelectThrough(_)))
        {
            continue;
        }
        ui.strong(title);
        ui.horizontal_wrapped(|ui| {
            for (i, e) in entries.iter().enumerate().filter(|(_, e)| match section {
                0 => matches!(
                    e.action,
                    Action::ModelRegionShape(_) | Action::ModelVertexGroup
                ),
                1 => matches!(e.action, Action::ModelRegionChange(_)),
                2 => matches!(e.action, Action::ModelSelectThrough(_)),
                3 => matches!(
                    e.action,
                    Action::ModelClearSelection
                        | Action::ModelUndoSelection
                        | Action::ModelRedoSelection
                ),
                _ => e.action == Action::SplitSelectedFaces,
            }) {
                if menu_entry(ui, e, i == index, true, reveal, true) {
                    action = Some(e.action.clone());
                }
            }
        });
    }
    action
}

/// Modifier-only chords and key-plus-modifier chords share one persisted representation.
pub(crate) fn hold_binding_editor(
    ui: &mut egui::Ui,
    label: &str,
    hold: &mut crate::preferences::HoldBinding,
) {
    ui.push_id(label, |ui| {
        ui.label(format!("{label}: {}", hold.label()));
        ui.horizontal_wrapped(|ui| {
            crate::ui::design::checkbox(ui, &mut hold.ctrl, "Ctrl");
            crate::ui::design::checkbox(ui, &mut hold.shift, "Shift");
            crate::ui::design::checkbox(ui, &mut hold.alt, "Alt");
            crate::ui::design::checkbox(ui, &mut hold.command, "Cmd");
            egui::ComboBox::from_id_salt("hold_key")
                .selected_text(hold.key.as_deref().unwrap_or("No key"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut hold.key, None, "No key");
                    for key in egui::Key::ALL
                        .iter()
                        .filter(|key| **key != egui::Key::Escape)
                    {
                        ui.selectable_value(&mut hold.key, Some(key.name().to_owned()), key.name());
                    }
                });
            if ui.button("Clear").clicked() {
                *hold = Default::default();
            }
            if ui.button("Reset").clicked() {
                *hold = if label == "Hold for selection (Mask / visibility)" {
                    crate::preferences::HoldBinding::visibility_default()
                } else {
                    Default::default()
                };
            }
        });
    });
}

impl UiState {
    pub(super) fn modeling_function_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
        popup: bool,
    ) {
        let entries = self.viewport_menu_entries(ViewportMenuContext::Modeling, document);
        unavailable_menu_help(ui, &entries);
        if let Some((_, action)) = modeling_choices(ui, &entries, None, false, &mut self.modeling) {
            let function = !keeps_menu_open(&action);
            commands.push(Command::Action(action));
            if popup && function {
                ui.close_kind(egui::UiKind::Menu);
            }
        }
        self.modeling_general_options(ui);
        let mut option_commands = Vec::new();
        self.modeling_tool_options(ui, document, &mut option_commands);
        if popup
            && option_commands
                .iter()
                .any(|command| matches!(command, Command::ModelApply))
        {
            ui.close_kind(egui::UiKind::Menu);
        }
        commands.extend(option_commands);
    }

    pub(crate) fn viewport_menu_entries(
        &self,
        context: ViewportMenuContext,
        document: &Document,
    ) -> Vec<ViewportMenuEntry> {
        let mut entries = match context {
            ViewportMenuContext::Modeling => {
                let mut entries: Vec<_> = [
                    (ComponentMode::Face, Action::ModelFaces, "Face"),
                    (ComponentMode::Edge, Action::ModelEdges, "Edge"),
                    (ComponentMode::Vertex, Action::ModelVertices, "Vertex"),
                ]
                .into_iter()
                .map(|(mode, action, label)| ViewportMenuEntry {
                    enabled: self.action_enabled(&action, document),
                    action,
                    label: label.into(),
                    selected: self.modeling.mode == mode,
                    hint: "Switch component mode and convert the current selection, without editing geometry.".into(),
                })
                .collect();
                entries.extend(SelectionSpan::ALL.into_iter()
                    .filter(|span| self.modeling.tool != ModelTool::CutCell && span.available(self.modeling.mode))
                    .map(|span| {
                            let action = Action::ModelTarget(span);
                        ViewportMenuEntry {
                            enabled: self.action_enabled(&action, document),
                            action,
                            label: span.label().into(),
                            selected: self.modeling.span == span,
                            hint: if span == SelectionSpan::Flat {
                                "Select the connected coplanar face island. With Face Bevel, bevel its outer perimeter. Keeps the current tool and selection."
                            } else if span == SelectionSpan::Border {
                                "Select connected open edges on the mesh (each has one adjacent face). This is not the outline of the current selection."
                            } else {
                                "Choose what the next Modeling gesture targets. Keeps the current tool and selection."
                            }.into(),
                        }
                    }));
                if self.modeling.mode == ComponentMode::Edge {
                    let action = Action::ModelDissolveLoops;
                    entries.push(ViewportMenuEntry {
                        enabled: self.action_enabled(&action, document),
                        label: action.label().into(), action, selected: false,
                        hint: "Remove complete interior quad loops and merge the surrounding faces. Applies immediately as one Undo/Redo step.".into(),
                    });
                }
                entries.extend(
                    crate::sculpt::TopologyEdit::ALL
                        .into_iter()
                        .filter(|edit| {
                            use crate::sculpt::TopologyEdit as T;
                            (edit == &T::CreateFace && self.modeling.mode == ComponentMode::Edge) || self.modeling.mode
                                == match edit {
                                    T::DeleteFaces | T::FlipFaces | T::DissolveFaces => ComponentMode::Face,
                                    T::Connect | T::Weld | T::CreateFace | T::DeleteVertices => ComponentMode::Vertex,
                                    _ => ComponentMode::Edge,
                                }
                        })
                        .map(|edit| {
                            let action = Action::ModelTopology(edit);
                            ViewportMenuEntry {
                                enabled: self.action_enabled(&action, document),
                                action,
                                label: edit.label().into(),
                                selected: false,
                                hint: if edit == crate::sculpt::TopologyEdit::DeleteVertices {
                                    "Remove selected vertices and every attached face. Applies immediately as one Undo/Redo step."
                                } else if edit == crate::sculpt::TopologyEdit::CreateFace {
                                    "Fill three or four selected vertices, or the endpoints of selected edges. Applies immediately as one Undo/Redo step."
                                } else if edit == crate::sculpt::TopologyEdit::DeleteLoop {
                                    "Remove the faces touching the selected complete edge loops, opening a gap. Applies immediately as one Undo/Redo step."
                                } else {
                                    "Applies immediately to the selection as one Undo/Redo step."
                                }.into(),
                            }
                        }),
                );
                entries.extend([
                ModelTool::Select,
                ModelTool::Move,
                ModelTool::Rotate,
                ModelTool::Scale,
                ModelTool::Extrude,
                ModelTool::Fuse,
                ModelTool::CutCell,
                ModelTool::Inset,
                ModelTool::Bevel,
                ModelTool::LoopCut,
                ModelTool::Slide,
                ModelTool::EdgeExtrude,
                ModelTool::EdgeSplit,
                ModelTool::EdgeCollapse,
                ModelTool::PointExtrude,
                ModelTool::PointSplit,
                ModelTool::EdgeChamfer,
                ModelTool::EdgeBevel,
                ModelTool::VertexChamfer,
                ModelTool::VertexBevel,
                ModelTool::FaceChamfer,
                ModelTool::FacePoint,
                ModelTool::FaceSplit,
                ModelTool::Delete,
                ModelTool::SurfaceSlide,
            ]
            .into_iter()
            .filter(|tool| {
                tool.supports_mode(self.modeling.mode)
            })
            .map(|tool| {
                let action = Action::ModelTool(tool);
                let enabled = self.action_enabled(&action, document);
                ViewportMenuEntry {
                    action,
                    label: tool.label().into(),
                    selected: self.modeling.tool == tool,
                    enabled,
                    hint: if !enabled {
                        "Convert the primitive and select a visible editable model.".into()
                    } else if self.modeling.count == 0 && tool != ModelTool::Select {
                        "Choose this function, then select or target components in the viewport."
                            .into()
                    } else {
                        "Keeps the current component selection. No edit until you use the tool."
                            .into()
                    },
                }
            })
            );
                entries
            }
            ViewportMenuContext::Components => self.component_selection_entries(document),
            ViewportMenuContext::Visibility => {
                use crate::preferences::VisibilityShape;
                let settings = self.preferences.visibility_selection;
                [
                    (Action::TemporaryVisibilityRectangle, "Rectangle", settings.shape == VisibilityShape::Rectangle),
                    (Action::TemporaryVisibilityLasso, "Lasso", settings.shape == VisibilityShape::Lasso),
                    (Action::SelectVisibilityLine, "Line", settings.shape == VisibilityShape::Line),
                    (Action::SelectVisibilityPath, "Closed path", settings.shape == VisibilityShape::Path),
                    (Action::VisibilityVertexGroup, "Vertex Group", self.preferences.visibility_vertex_group),
                    (Action::VisibilityHide, "Hide selected region", settings.hide),
                    (Action::VisibilityIsolate, "Isolate selected region", !settings.hide),
                    (Action::FlipVisibilitySide, "Flip side / region", settings.flip),
                ].into_iter().filter(|(action, _, _)| !self.preferences.visibility_vertex_group
                    || *action != Action::FlipVisibilitySide).map(|(action,label,selected)| ViewportMenuEntry {
                    selected: selected && (!matches!(action, Action::TemporaryVisibilityRectangle
                        | Action::TemporaryVisibilityLasso | Action::SelectVisibilityLine | Action::SelectVisibilityPath)
                        || !self.preferences.visibility_vertex_group),
                    enabled: document.primitive().is_none() && document.active_visible(),
                    hint: action.help().unwrap_or("Remembered for the next hold. Red faces preview the result; no geometry is cut.").into(),
                    action, label: label.into(),
                }).collect()
            }
            ViewportMenuContext::Slice => {
                use crate::sculpt::SliceMode;
                let mut choices = vec![
                    (Action::SliceLine, "Line", !self.slice_path_mode),
                    (Action::SlicePath, "Path", self.slice_path_mode),
                    (
                        Action::SliceGroups,
                        "Vertex groups",
                        self.slice_options.mode == SliceMode::Polygroups,
                    ),
                    (
                        Action::SliceTrim,
                        "Trim",
                        self.slice_options.mode == SliceMode::Trim,
                    ),
                    (
                        Action::SliceSeparate,
                        "Separate",
                        self.slice_options.mode == SliceMode::Separate,
                    ),
                ];
                if self.slice_options.mode != SliceMode::Polygroups {
                    choices.push((Action::SliceCap, "Cap cuts", self.slice_options.cap));
                }
                if self.slice_options.mode == SliceMode::Trim {
                    choices.push((Action::SliceFlip, "Flip kept side", self.slice_options.flip));
                }
                choices.into_iter().map(|(action, label, selected)| ViewportMenuEntry {
                    enabled: self.action_enabled(&action, document), action,
                    label: label.into(), selected,
                    hint: "Change the next cut; stay in Slice. No geometry changes until you draw and apply a cut.".into(),
                }).collect()
            }
            ViewportMenuContext::Mask => self.temporary_mask_menu_entries(document),
            ViewportMenuContext::Transform => self.transform_menu_entries(document),
        };
        let split = match context {
            ViewportMenuContext::Mask => Some(Action::SplitMasked),
            ViewportMenuContext::Visibility => Some(Action::SplitHidden),
            ViewportMenuContext::Components => Some(Action::SplitSelectedFaces),
            _ => None,
        };
        if let Some(action) = split {
            let entry = ViewportMenuEntry {
                label: action.label().into(),
                hint: action.help().unwrap().into(),
                enabled: self.action_enabled(&action, document),
                action,
                selected: false,
            };
            // Keep the region operation near the shape choices, not below a
            // potentially long list of saved Mask brush presets.
            let index = if context == ViewportMenuContext::Components {
                entries.len()
            } else {
                5.min(entries.len())
            };
            entries.insert(index, entry);
        }
        for entry in &mut entries {
            if let Some(reason) = self.action_unavailable(&entry.action, document) {
                entry.enabled = false;
                entry.hint = format!("{reason}.\n\n{}", entry.hint);
            }
            if let Some(shortcut) = self.preferences.shortcut(&entry.action) {
                entry
                    .hint
                    .push_str(&format!("\nShortcut: {}", shortcut.label()));
            }
        }
        entries
    }

    fn component_selection_entries(&self, document: &Document) -> Vec<ViewportMenuEntry> {
        use crate::viewport::{RegionShape, SelectionChange};
        let mut choices = Vec::new();
        for shape in RegionShape::ALL {
            choices.push((
                Action::ModelRegionShape(shape),
                shape.label().into(),
                !self.preferences.component_vertex_group
                    && self.preferences.component_region_shape == shape,
            ));
        }
        choices.push((
            Action::ModelVertexGroup,
            "Vertex Group".into(),
            self.preferences.component_vertex_group,
        ));
        choices.extend([
            (
                Action::ModelRegionChange(SelectionChange::Replace),
                "Replace".into(),
                self.preferences.component_region_change == SelectionChange::Replace,
            ),
            (
                Action::ModelRegionChange(SelectionChange::Add),
                "Add".into(),
                self.preferences.component_region_change == SelectionChange::Add,
            ),
            (
                Action::ModelRegionChange(SelectionChange::Remove),
                "Remove".into(),
                self.preferences.component_region_change == SelectionChange::Remove,
            ),
            (
                Action::ModelSelectThrough(false),
                "Visible only".into(),
                !self.preferences.component_select_through,
            ),
            (
                Action::ModelSelectThrough(true),
                "Through mesh".into(),
                self.preferences.component_select_through,
            ),
            (Action::ModelClearSelection, "Clear selection".into(), false),
            (
                Action::ModelUndoSelection,
                "Undo selection change".into(),
                false,
            ),
            (
                Action::ModelRedoSelection,
                "Redo selection change".into(),
                false,
            ),
        ]);
        choices.into_iter().filter(|(action, _, _)| !self.preferences.component_vertex_group
            || !matches!(action, Action::ModelSelectThrough(_))).map(|(action,label,selected)| ViewportMenuEntry {
            enabled: self.modeling.active && self.action_enabled(&action, document),
            hint: action.help().unwrap_or("Select vertices, edge midpoints or face centres. Hidden and protected geometry stays excluded.").into(),
            action, label, selected,
        }).collect()
    }

    pub(super) fn selection_split_action(&self) -> Action {
        match self.preferences.selection_mode {
            crate::preferences::SelectionMode::Visibility => Action::SplitHidden,
            crate::preferences::SelectionMode::Components if self.modeling.active => {
                Action::SplitSelectedFaces
            }
            _ => Action::SplitMasked,
        }
    }

    fn transform_menu_entries(&self, document: &Document) -> Vec<ViewportMenuEntry> {
        use crate::viewport::{ModelAxis, ModelInteraction, TransformMode, TransformOperation};
        let mut choices = Vec::new();
        if self.modeling.active {
            for tool in [ModelTool::Move, ModelTool::Rotate, ModelTool::Scale] {
                choices.push((
                    Action::ModelTool(tool),
                    tool.label().to_owned(),
                    self.modeling.tool == tool,
                ));
            }
            for mode in [
                ModelInteraction::Free,
                ModelInteraction::Gizmo,
                ModelInteraction::Axis,
            ] {
                choices.push((
                    Action::ModelInteraction(mode),
                    mode.label().to_owned(),
                    self.modeling.interaction == mode,
                ));
            }
            if self.modeling.interaction == ModelInteraction::Axis {
                for axis in ModelAxis::ALL {
                    if axis != ModelAxis::Uniform || self.modeling.tool == ModelTool::Scale {
                        let action = Action::ModelAxis(axis);
                        choices.push((
                            action.clone(),
                            action.label().to_owned(),
                            self.modeling.axis == axis,
                        ));
                    }
                }
            }
        } else {
            for operation in [
                TransformOperation::Move,
                TransformOperation::Rotate,
                TransformOperation::Scale,
                TransformOperation::Universal,
                TransformOperation::Cage,
            ] {
                choices.push((
                    operation.into(),
                    operation.label().to_owned(),
                    self.transform_mode != TransformMode::Sculpt
                        && self.transform_operation == operation,
                ));
            }
            for (space, action) in [
                (
                    crate::viewport::TransformSpace::World,
                    Action::TransformWorldSpace,
                ),
                (
                    crate::viewport::TransformSpace::Screen,
                    Action::TransformScreenSpace,
                ),
            ] {
                choices.push((
                    action.clone(),
                    action.label().to_owned(),
                    self.transform_space == space,
                ));
            }
            for (mode, label) in [
                (TransformMode::World, "World axes"),
                (TransformMode::ActionLine, "Action Line"),
            ] {
                choices.push((mode.into(), label.to_owned(), self.transform_mode == mode));
            }
            for action in [
                Action::PlacePivot,
                Action::PlaceLine,
                Action::ResetPivot,
                Action::RespectMask,
            ] {
                choices.push((
                    action.clone(),
                    action.label().to_owned(),
                    matches!(action, Action::RespectMask) && self.respect_transform_mask,
                ));
            }
        }
        choices
            .into_iter()
            .map(|(action, label, selected)| ViewportMenuEntry {
                enabled: self.action_enabled(&action, document),
                action,
                label,
                selected,
                hint: "Choose transform options. Geometry changes only when you use the tool."
                    .into(),
            })
            .collect()
    }

    pub(crate) fn viewport_menu_popup(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
    ) -> (Option<Action>, bool) {
        // Only import a changed snapshot. Opening a shortcut must not jump back
        // to yesterday's pointer or inherit a hold from another workspace.
        if !self.zen_mode && self.viewport_menu.restored_panel != self.preferences.quick_panel {
            let state = &mut self.viewport_menu;
            state.restored_panel = self.preferences.quick_panel;
            state.context = state.restored_panel.map(|p| p.0);
            state.position = state.restored_panel.map(|p| p.1.into());
            state.pinned = state.context.is_some();
            state.hold = None;
            state.selected = 0;
            state.just_opened = true;
        }
        let Some(context) = self.viewport_menu.context else {
            self.viewport_menu.consumed_input = false;
            return (None, false);
        };
        self.viewport_menu.consumed_input = false;
        let just_opened = std::mem::take(&mut self.viewport_menu.just_opened);
        let entries = self.viewport_menu_entries(context, document);
        if egui::Popup::is_any_open(ctx) && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            egui::Popup::close_all(ctx);
            ctx.input_mut(|i| consume_menu_key(i, egui::Key::Escape));
            self.viewport_menu.consumed_input = true;
            return (None, false);
        }
        let cancelled = ctx.input(|i| {
            (!i.focused && !self.viewport_menu.pinned)
                || i.key_pressed(egui::Key::Escape)
                || (!self.viewport_menu.pinned
                    && self
                        .viewport_menu
                        .hold
                        .as_ref()
                        .is_some_and(|hold| !hold.active(i)))
        });
        if cancelled {
            ctx.input_mut(|i| {
                consume_menu_key(i, egui::Key::Escape);
            });
            self.viewport_menu.context = None;
            self.viewport_menu.pinned = false;
            self.viewport_menu.restored_panel = None;
            if !self.zen_mode {
                self.preferences.quick_panel = None;
            }
            self.viewport_menu.consumed_input = true;
            return (None, true);
        }
        let mut action = None;
        let count = entries.len();
        let mut index = self.viewport_menu.selected.min(count.saturating_sub(1));
        let mut navigated = false;
        let editing_value = ctx.wants_keyboard_input()
            || (self.viewport_menu.pinned
                && !ctx
                    .pointer_hover_pos()
                    .is_some_and(|p| self.viewport_menu.rect.is_some_and(|r| r.contains(p))));
        ctx.input_mut(|i| {
            if count > 0 && !editing_value {
                if consume_menu_key(i, egui::Key::ArrowDown) {
                    index = (index + 1) % count;
                    navigated = true;
                }
                if consume_menu_key(i, egui::Key::ArrowUp) {
                    index = (index + count - 1) % count;
                    navigated = true;
                }
                if consume_menu_key(i, egui::Key::Enter) && entries[index].enabled {
                    action = Some(entries[index].action.clone());
                }
            }
        });
        self.viewport_menu.selected = index;
        let pos = self
            .viewport_menu
            .position
            .unwrap_or(ctx.content_rect().center());
        let position = if just_opened && !self.viewport_menu.pinned {
            egui::pos2(
                pos.x
                    .min(ctx.content_rect().right() - 280.)
                    .max(ctx.content_rect().left()),
                pos.y
                    .min(
                        ctx.content_rect().bottom()
                            - if context == ViewportMenuContext::Components {
                                (ctx.content_rect().height() - 90.).min(620.)
                            } else {
                                420.
                            },
                    )
                    .max(ctx.content_rect().top()),
            )
        } else {
            pos
        };
        let mut open = true;
        let mut dock_to = None;
        let response = egui::Window::new(match context {
            ViewportMenuContext::Modeling => "Modeling functions",
            ViewportMenuContext::Components => "Select / mask / visibility / slice",
            ViewportMenuContext::Visibility => "Select / mask / visibility / slice",
            ViewportMenuContext::Mask => "Select / mask / visibility / slice",
            ViewportMenuContext::Transform => "Transform options",
            ViewportMenuContext::Slice => "Select / mask / visibility / slice",
        })
        .id(egui::Id::new("viewport_tool_menu"))
        .open(&mut open)
        .current_pos(position)
        .resizable(true)
        .min_size([210., 130.])
        .collapsible(false)
        .default_width(280.)
        .max_width((ctx.content_rect().width() - 32.).max(120.))
        // Q, Z and E share the same resize state. Whichever opens first
        // must leave room for Z's depth choices until the artist resizes it.
        .default_height(560.)
        .max_height((ctx.content_rect().height() - 64.).max(120.))
        .vscroll(false)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            use super::menus::Move;
            ui.horizontal(|ui| {
                match super::menus::placement(
                    ui,
                    self.viewport_menu.pinned,
                    self.viewport_menu.pinned,
                ) {
                    Some(Move::Pin) => self.viewport_menu.pinned = true,
                    Some(Move::Return) => self.viewport_menu.pinned = false,
                    Some(Move::Dock(dock)) => dock_to = Some(dock),
                    None => {}
                }
                ui.weak(if self.viewport_menu.pinned {
                    "Pinned"
                } else {
                    "Quick menu"
                });
            });
            let tiny = ctx.content_rect().height() < 360. || ui.available_height() < 220.;
            let help = "Up/Down choose · Enter apply · Escape close";
            if !tiny {
                ui.weak(help);
            }
            // Keep the pin reachable while the long tool/options list scrolls.
            // Q, Z and E share a window, but must not inherit each other's
            // scroll position. A newly opened chooser starts with its tabs.
            let reserved = if tiny { 110. } else { 145. };
            super::menus::menu_body(ui, context as u8, reserved, just_opened, |ui| {
                let guidance = |ui: &mut egui::Ui| {
                    if let Some(entry) = entries.get(index) {
                        ui.label(format!("{}: {}", entry.label, entry.hint));
                    }
                    unavailable_menu_help(ui, &entries);
                };
                if tiny {
                    ui.collapsing("Command help", |ui| {
                        ui.weak(help);
                        guidance(ui);
                    });
                } else {
                    guidance(ui);
                }
                if matches!(
                    context,
                    ViewportMenuContext::Components
                        | ViewportMenuContext::Mask
                        | ViewportMenuContext::Visibility
                        | ViewportMenuContext::Slice
                ) {
                    if matches!(
                        context,
                        ViewportMenuContext::Mask | ViewportMenuContext::Visibility
                    ) {
                        ui.horizontal_wrapped(|ui| {
                            for (operation, label, hint) in [
                                (
                                    Action::InvertMask,
                                    "Invert mask",
                                    "Swap masked and unmasked areas, preserving soft mask values.",
                                ),
                                (
                                    Action::ClearMask,
                                    "Clear mask",
                                    "Remove the active model's mask.",
                                ),
                                (
                                    Action::InvertVisibility,
                                    "Invert visibility",
                                    "Swap visible and hidden faces on the active model.",
                                ),
                                (
                                    Action::ShowAllFaces,
                                    "Show all",
                                    "Clear visibility hiding: show all faces of the active model.",
                                ),
                            ] {
                                let unavailable = self.action_unavailable(&operation, document);
                                if ui
                                    .add_enabled(unavailable.is_none(), egui::Button::new(label))
                                    .on_hover_text(hint)
                                    .on_disabled_hover_text(unavailable.unwrap_or_default())
                                    .customize(operation.clone())
                                    .clicked()
                                {
                                    action = Some(operation);
                                }
                            }
                        });
                        ui.separator();
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (choice, label) in [
                            (ViewportMenuContext::Components, "Select"),
                            (ViewportMenuContext::Mask, "Mask"),
                            (ViewportMenuContext::Visibility, "Visibility"),
                            (ViewportMenuContext::Slice, "Slice"),
                        ] {
                            if choice == ViewportMenuContext::Components && !self.modeling.active {
                                continue;
                            }
                            if ui.selectable_label(context == choice, label).clicked() {
                                self.preferences.selection_mode = match choice {
                                    ViewportMenuContext::Components => {
                                        crate::preferences::SelectionMode::Components
                                    }
                                    ViewportMenuContext::Mask => {
                                        crate::preferences::SelectionMode::Mask
                                    }
                                    ViewportMenuContext::Slice => {
                                        crate::preferences::SelectionMode::Slice
                                    }
                                    _ => crate::preferences::SelectionMode::Visibility,
                                };
                                self.viewport_menu.context = Some(choice);
                                self.viewport_menu.selected = 0;
                            }
                        }
                    });
                    let hold = &self.preferences.visibility_hold;
                    if hold.enabled() {
                        ui.weak(if context == ViewportMenuContext::Slice {
                            format!(
                                "Hold {} to slice · Release the hold to restore your tool",
                                hold.label()
                            )
                        } else {
                            format!("Hold {} to use selected tab · Alt reverses", hold.label())
                        });
                    } else {
                        ui.weak("Assign Hold for selection in Key settings · Alt reverses");
                    }
                    ui.separator();
                } else if context == ViewportMenuContext::Transform {
                    ui.strong(if self.modeling.active {
                        "Selected components"
                    } else {
                        "Active object"
                    });
                }
                if context == ViewportMenuContext::Modeling {
                    if let Some((i, chosen)) =
                        modeling_choices(ui, &entries, Some(index), navigated, &mut self.modeling)
                    {
                        self.viewport_menu.selected = i;
                        action = Some(chosen);
                    }
                    self.modeling_general_options(ui);
                    let mut commands = Vec::new();
                    self.modeling_tool_options(ui, document, &mut commands);
                    self.viewport_menu.commands.extend(commands);
                } else if context == ViewportMenuContext::Components {
                    ui.label(format!("Active component: {:?}", self.modeling.mode));
                    if let Some(chosen) =
                        component_selection_choices(ui, &entries, index, navigated)
                    {
                        action = Some(chosen);
                    }
                } else if matches!(
                    context,
                    ViewportMenuContext::Mask | ViewportMenuContext::Visibility
                ) {
                    let is_shape = |entry: &ViewportMenuEntry| {
                        matches!(
                            entry.action,
                            Action::TemporaryMaskBrush
                                | Action::TemporaryMaskRectangle
                                | Action::TemporaryMaskLasso
                                | Action::TemporaryMaskLine
                                | Action::MaskVertexGroup
                                | Action::TemporaryVisibilityRectangle
                                | Action::TemporaryVisibilityLasso
                                | Action::SelectVisibilityLine
                                | Action::SelectVisibilityPath
                                | Action::VisibilityVertexGroup
                        )
                    };
                    ui.strong("Shape");
                    ui.horizontal_wrapped(|ui| {
                        for (i, entry) in entries.iter().enumerate().filter(|(_, e)| is_shape(e)) {
                            if menu_entry(ui, entry, i == index, true, navigated, true) {
                                action = Some(entry.action.clone());
                            }
                        }
                    });
                    for (i, entry) in entries.iter().enumerate().filter(|(_, e)| !is_shape(e)) {
                        if menu_entry(ui, entry, i == index, false, navigated, true) {
                            action = Some(entry.action.clone());
                        }
                    }
                } else {
                    for (i, entry) in entries.iter().enumerate() {
                        if menu_entry(ui, entry, i == index, false, navigated, true) {
                            action = Some(entry.action.clone());
                        }
                    }
                }
            });
        });
        if let Some(response) = &response {
            // Compact viewport launchers share the foreground layer. Keep this
            // chooser above them so its header/pin remains reachable.
            ctx.move_to_top(response.response.layer_id);
            self.viewport_menu.position = Some(response.response.rect.min);
            self.viewport_menu.rect = Some(response.response.rect);
        }
        if let Some(dock) = dock_to {
            let menu = match context {
                ViewportMenuContext::Modeling | ViewportMenuContext::Components => {
                    BuiltinMenu::Modeling
                }
                ViewportMenuContext::Transform => BuiltinMenu::Transform,
                ViewportMenuContext::Mask => BuiltinMenu::Mask,
                ViewportMenuContext::Visibility => BuiltinMenu::Visibility,
                ViewportMenuContext::Slice => BuiltinMenu::Slice,
            };
            self.set_zen_mode(false);
            self.preferences.dock_menu(menu, dock);
            self.narrow_panel = Some(dock);
            open = false;
        }
        let outside = !egui::Popup::is_any_open(ctx)
            && !just_opened
            && !self.viewport_menu.pinned
            && response.is_some_and(|r| super::menus::pressed_outside(ctx, r.response.rect));
        let selection_option = action.as_ref().is_some_and(keeps_menu_open);
        self.viewport_menu.consumed_input =
            action.is_some() || !open || !self.viewport_menu.commands.is_empty();
        let applied = self
            .viewport_menu
            .commands
            .iter()
            .any(|c| matches!(c, Command::ModelApply));
        let closed = !open
            || outside
            || ((applied || (action.is_some() && !selection_option)) && !self.viewport_menu.pinned);
        if closed {
            self.viewport_menu.context = None;
            self.viewport_menu.pinned = false;
        }
        if !self.zen_mode {
            self.preferences.quick_panel = if self.viewport_menu.pinned {
                self.viewport_menu
                    .context
                    .zip(self.viewport_menu.position.map(|p| [p.x, p.y]))
            } else {
                None
            };
            self.viewport_menu.restored_panel = self.preferences.quick_panel;
        }
        (action, closed)
    }
}

fn keeps_menu_open(action: &Action) -> bool {
    matches!(
        action,
        Action::ModelSelectThrough(_)
            | Action::ModelRegionChange(_)
            | Action::TemporaryMaskVisibleOnly(_)
            | Action::ModelClearSelection
            | Action::ModelUndoSelection
            | Action::ModelRedoSelection
            | Action::ModelFaces
            | Action::ModelEdges
            | Action::ModelVertices
            | Action::ModelTarget(_)
            | Action::ModelSelectSingle
            | Action::ModelSelectLoops
            | Action::ModelSelectRing
            | Action::ModelInteraction(_)
            | Action::ModelAxis(_)
            | Action::Transform
            | Action::LineTransform
            | Action::RespectMask
            | Action::InvertMask
            | Action::ClearMask
            | Action::InvertVisibility
            | Action::ShowAllFaces
    )
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod availability_tests {
    use super::*;

    #[test]
    fn quick_menu_uses_the_same_job_reason_as_search_and_shortcuts() {
        let state = UiState {
            mesh_busy: true,
            ..Default::default()
        };
        let document = Document::default();
        for context in [
            ViewportMenuContext::Modeling,
            ViewportMenuContext::Visibility,
            ViewportMenuContext::Mask,
        ] {
            let entries = state.viewport_menu_entries(context, &document);
            assert!(!entries.is_empty());
            for entry in entries {
                assert!(!entry.enabled);
                let reason = state.action_unavailable(&entry.action, &document).unwrap();
                assert!(entry.hint.starts_with(reason));
            }
        }
    }

    #[test]
    fn quick_menu_describes_the_configured_binding() {
        let mut state = UiState::default();
        let document = Document::default();
        let binding = crate::preferences::Shortcut::new(egui::Key::F7, egui::Modifiers::NONE);
        state
            .preferences
            .bind(Action::ModelFaces, binding.clone())
            .unwrap();
        let entries = state.viewport_menu_entries(ViewportMenuContext::Modeling, &document);
        let entry = entries
            .iter()
            .find(|entry| entry.action == Action::ModelFaces)
            .unwrap();
        assert!(entry.hint.contains(&binding.label()));
    }
}
