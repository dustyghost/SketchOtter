//! User-owned menus, shelves and key bindings share the same action catalog.
use super::*;
use crate::preferences::{Appearance, CustomItem, CustomMenu, Placement, StarterWorkspace};

#[derive(Default)]
pub(crate) struct Customization {
    selected_menu: Option<u64>,
    search: String,
    key_search: String,
    chosen: Option<Action>,
    workspace_name: String,
    layout_reset_confirmation: bool,
    keys_reset_confirmation: bool,
    recovery_workspace: Option<String>,
    feedback: String,
    binding_conflict: Option<Action>,
    pub popup_menu: Option<u64>,
    pub popup_position: Option<egui::Pos2>,
    pub popup_blocks_viewport: bool,
}
#[derive(Clone)]
enum Request {
    Add(Action),
    AddViewport(Action),
    Bind(Action),
    NewPanel(Placement),
    EditMenu(u64),
    Workspaces,
    RemoveItem(u64, usize),
    DeleteMenu(u64),
    DockMenu(u64, Placement, [f32; 2]),
}
fn request_id() -> egui::Id {
    egui::Id::new("customize_button_request")
}
/// Attach to source buttons without coupling their normal behavior to the editor.
pub(super) trait ActionResponse {
    fn customize(self, action: Action) -> Self;
    fn customize_in(self, action: Action, placement: Placement) -> Self;
    fn custom_item(self, action: Option<Action>, menu: u64, index: usize) -> Self;
}
impl ActionResponse for egui::Response {
    fn customize(self, action: Action) -> Self {
        self.customize_in(action, Placement::Menu)
    }
    fn customize_in(self, action: Action, placement: Placement) -> Self {
        super::search::highlight_response(&self, &format!("action:{action:?}"));
        self.context_menu(|ui| {
            if placement != Placement::Menu {
                sidebar_options(ui, placement);
                ui.separator();
            }
            action_options(ui, &action);
        });
        self
    }
    fn custom_item(self, action: Option<Action>, menu: u64, index: usize) -> Self {
        self.context_menu(|ui| {
            if ui.button("Remove item from this menu").clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(request_id(), Request::RemoveItem(menu, index)));
                ui.close();
            }
            if ui.button("Edit this menu…").clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(request_id(), Request::EditMenu(menu)));
                ui.close();
            }
            if let Some(action) = &action {
                ui.separator();
                action_options(ui, action);
            }
        });
        self
    }
}
pub(super) fn action_options(ui: &mut egui::Ui, action: &Action) {
    if ui.button("Add to viewport").clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(request_id(), Request::AddViewport(action.clone())));
        ui.close();
    }
    if ui.button("Add to custom menu / shelf…").clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(request_id(), Request::Add(action.clone())));
        ui.close();
    }
    if ui.button("Assign shortcut…").clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(request_id(), Request::Bind(action.clone())));
        ui.close();
    }
}

pub(super) fn sidebar_options(ui: &mut egui::Ui, placement: Placement) {
    if ui.button("New collapsible menu here…").clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(request_id(), Request::NewPanel(placement)));
        ui.close();
    }
    if ui.button("Workspaces and colours…").clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(request_id(), Request::Workspaces));
        ui.close();
    }
}
fn custom_dock_options(ui: &mut egui::Ui, menu: &CustomMenu) {
    use super::menus::Move;
    let pos = ui.cursor().min;
    if let Some(change) = super::menus::placement(
        ui,
        menu.placement == Placement::Floating,
        menu.placement != Placement::Menu,
    ) {
        let placement = match change {
            Move::Pin => Placement::Floating,
            Move::Return => Placement::Menu,
            Move::Dock(Dock::Left) => Placement::LeftPanel,
            Move::Dock(_) => Placement::RightPanel,
        };
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                request_id(),
                Request::DockMenu(menu.id, placement, [pos.x, pos.y]),
            )
        });
        if ui
            .stack()
            .iter()
            .any(|s| s.info.kind == Some(egui::UiKind::Menu))
        {
            ui.close_kind(egui::UiKind::Menu);
        }
    }
}
pub(super) fn menu_options(ui: &mut egui::Ui, menu: &CustomMenu) {
    if !matches!(menu.placement, Placement::LeftPanel | Placement::RightPanel) {
        custom_dock_options(ui, menu);
        ui.separator();
    }
    if ui.button("Edit this menu…").clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(request_id(), Request::EditMenu(menu.id)));
        ui.close();
    }
    if ui.button("Delete this custom menu").clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(request_id(), Request::DeleteMenu(menu.id)));
        ui.close();
    }
    ui.separator();
    sidebar_options(ui, menu.placement);
}
pub(super) fn sidebar_context(response: egui::Response, placement: Placement) {
    response.context_menu(|ui| sidebar_options(ui, placement));
}
impl UiState {
    pub fn action_label(&self, action: &Action, document: &Document) -> String {
        match action {
            Action::SelectObjectBrush(id) => id
                .and_then(|id| document.instances().brushes.iter().find(|b| b.id == id))
                .map_or_else(
                    || {
                        if id.is_none() {
                            "Ship greebles".into()
                        } else {
                            "Unavailable object brush".into()
                        }
                    },
                    |b| format!("Object brush: {}", b.name),
                ),
            Action::SelectBrush(id) => document
                .brushes()
                .iter()
                .find(|b| b.identity() == *id)
                .map_or_else(
                    || "Unavailable brush".into(),
                    |b| format!("Brush: {}", b.name),
                ),
            Action::ShowPanel(tool) => format!("Show {}", tool.label()),
            Action::OpenMenu(id) => self
                .preferences
                .menus
                .iter()
                .find(|m| m.id == *id)
                .map_or_else(|| "Unavailable menu".into(), |m| format!("Open {}", m.name)),
            Action::ModelPreset(id) => self
                .preferences
                .modeling_presets
                .iter()
                .find(|p| p.id == *id)
                .map_or_else(
                    || "Unavailable modeling preset".into(),
                    |p| format!("Modeling: {}", p.name),
                ),
            Action::NewBrush(name) => format!("Add {name} brush"),
            _ => action.label().into(),
        }
    }
    pub(super) fn action_catalog(&self, document: &Document) -> Vec<Action> {
        let mut actions = Action::ALL.to_vec();
        actions.extend(
            self.preferences
                .modeling_presets
                .iter()
                .map(|p| Action::ModelPreset(p.id)),
        );
        actions.extend(
            document
                .brushes()
                .iter()
                .map(|b| Action::SelectBrush(b.identity())),
        );
        actions.extend(Kind::ALL.iter().map(|k| Action::NewBrush(format!("{k:?}"))));
        actions.push(Action::NewBrush("Alpha Drag".into()));
        actions.push(Action::NewBrush("Object".into()));
        actions.extend(Tool::ALL.into_iter().map(Action::ShowPanel));
        actions.extend(
            self.preferences
                .menus
                .iter()
                .map(|m| Action::OpenMenu(m.id)),
        );
        // Keep stale bindings visible so they can be cleared after switching projects/layouts.
        for (action, _) in &self.preferences.bindings {
            if !actions.contains(action) {
                actions.push(action.clone());
            }
        }
        actions
    }
    pub fn action_unavailable(&self, action: &Action, document: &Document) -> Option<&'static str> {
        crate::app::policy::EditorPolicy::new(self, document)
            .action(action)
            .err()
    }
    pub fn action_enabled(&self, action: &Action, document: &Document) -> bool {
        self.action_unavailable(action, document).is_none()
    }
    pub(super) fn cancel_shortcut_assignment(&mut self) {
        self.capturing = None;
        self.customization.binding_conflict = None;
    }
    pub(crate) fn begin_shortcut_assignment(
        &mut self,
        action: Action,
        document: &Document,
        ctx: &egui::Context,
    ) {
        // Key settings is rendered later in this frame. Only keys pressed after
        // entering capture belong to the binding, not Enter/Space used to open it.
        ctx.input_mut(|input| {
            input
                .events
                .retain(|event| !matches!(event, egui::Event::Key { .. } | egui::Event::Text(_)));
        });
        self.layout_open = false;
        self.viewport_controls.editor_open = false;
        self.settings_open = true;
        self.customization.key_search = self.action_label(&action, document);
        self.customization.binding_conflict = None;
        self.capturing = Some(action);
    }
    pub(crate) fn begin_add_to_menu(&mut self, action: Action, document: &Document) {
        self.settings_open = false;
        self.capturing = None;
        self.viewport_controls.editor_open = false;
        self.layout_open = true;
        self.customization.search = self.action_label(&action, document);
        self.customization.chosen = Some(action);
    }
    pub(crate) fn workspace_label(&self) -> &str {
        if let Some(saved) = self
            .preferences
            .active_workspace
            .and_then(|i| self.preferences.workspaces.get(i))
        {
            saved.display_name()
        } else if self.preferences.paint_workspace_backup.is_some() {
            "Paint focus"
        } else if self.preferences.default_workspace.is_some() {
            "Custom"
        } else {
            "Default"
        }
    }
    pub(super) fn action_selected(
        &self,
        action: &Action,
        document: &Document,
        ctx: &egui::Context,
    ) -> bool {
        let active = self.brush_index_for_context(document, ctx);
        let brush = active.map(|index| &document.brushes()[index]);
        match action {
            Action::SavedCameras => self.cameras.open,
            Action::ToggleStencil => document.stencil().is_some_and(|s| s.enabled),
            Action::SelectBrush(id) => self
                .highlighted_brush_index(document, ctx)
                .is_some_and(|index| document.brushes()[index].identity() == *id),
            Action::ModelTool(tool) => self.modeling.active && self.modeling.tool == *tool,
            Action::ModelTarget(span) => self.modeling.active && self.modeling.span == *span,
            Action::ModelAxis(axis) => self.modeling.active && self.modeling.axis == *axis,
            Action::ModelInteraction(mode) => {
                self.modeling.active && self.modeling.interaction == *mode
            }
            Action::ModelProtectMask => self.modeling.protect_mask,
            Action::ModelSmoothPreview => self.modeling.smooth_preview,
            Action::ModelTapRepeat => self.modeling.tap_repeat,
            Action::ModelPreset(id) => self.modeling.active && self.modeling.preset == Some(*id),
            Action::PenModeling => self.modeling.active,
            Action::ModelSelectSingle => {
                self.modeling.active
                    && self.modeling.tool == crate::viewport::ModelTool::Select
                    && self.modeling.span == crate::viewport::SelectionSpan::Single
            }
            Action::ModelSelectLoops => {
                self.modeling.active
                    && self.modeling.tool == crate::viewport::ModelTool::Select
                    && self.modeling.span == crate::viewport::SelectionSpan::Loop
            }
            Action::ModelSelectRing => {
                self.modeling.active
                    && self.modeling.tool == crate::viewport::ModelTool::Select
                    && self.modeling.span == crate::viewport::SelectionSpan::Ring
            }

            Action::ModelFaces => {
                self.modeling.active && self.modeling.mode == crate::viewport::ComponentMode::Face
            }
            Action::ModelEdges => {
                self.modeling.active && self.modeling.mode == crate::viewport::ComponentMode::Edge
            }
            Action::ModelVertices => {
                self.modeling.active && self.modeling.mode == crate::viewport::ComponentMode::Vertex
            }
            Action::ModelSelect => {
                self.modeling.active && self.modeling.tool == crate::viewport::ModelTool::Select
            }
            Action::ModelExtrude => {
                self.modeling.active && self.modeling.tool == crate::viewport::ModelTool::Extrude
            }
            Action::ModelLoopCut => {
                self.modeling.active && self.modeling.tool == crate::viewport::ModelTool::LoopCut
            }
            Action::ModelReplace => {
                self.modeling.active
                    && self.modeling.change == crate::viewport::SelectionChange::Replace
            }
            Action::ModelAdd => {
                self.modeling.active
                    && self.modeling.change == crate::viewport::SelectionChange::Add
            }
            Action::ModelRemove => {
                self.modeling.active
                    && self.modeling.change == crate::viewport::SelectionChange::Remove
            }
            Action::ModelJoin => self.modeling.active && self.modeling.join,

            Action::SelectEdges => self.edges.selecting,
            Action::Wireframe => {
                if self.render_scene.enabled {
                    self.render_scene.options.wire
                } else {
                    self.wire
                }
            }
            Action::Symmetry => document.symmetry().enabled,
            Action::Guides => self.show_symmetry_guides,
            Action::TogglePathGuides => self.guide_paths,
            Action::TogglePathOnlyStrokes => self.path_starts_only,
            Action::PolygroupColors => {
                if self.render_scene.enabled {
                    self.render_scene.options.faces
                } else {
                    self.show_polygroups
                }
            }
            Action::Backfaces => self.show_backfaces,
            Action::FlatShading => {
                if self.render_scene.enabled {
                    self.render_scene.options.flat
                } else {
                    self.flat_shading
                }
            }
            Action::ArrangeReferences => self.arrange_references,
            Action::ShowReferences => self.references_visible,
            Action::WireTriangles => {
                if self.render_scene.enabled {
                    self.render_scene.options.triangles
                } else {
                    self.wire_triangles
                }
            }
            Action::SelectVisibilityLine => matches!(
                self.selection_tool,
                Some(crate::viewport::SelectionTool::Visibility(
                    crate::preferences::VisibilitySettings {
                        shape: crate::preferences::VisibilityShape::Line,
                        ..
                    }
                ))
            ),
            Action::SelectVisibilityPath => matches!(
                self.selection_tool,
                Some(crate::viewport::SelectionTool::Visibility(
                    crate::preferences::VisibilitySettings {
                        shape: crate::preferences::VisibilityShape::Path,
                        ..
                    }
                ))
            ),
            Action::VisibilityHide => self.preferences.visibility_selection.hide,
            Action::VisibilityIsolate => !self.preferences.visibility_selection.hide,
            Action::FlipVisibilitySide => self.preferences.visibility_selection.flip,
            Action::SelectRectangle => {
                self.selection_tool == Some(crate::viewport::SelectionTool::Rectangle)
            }
            Action::SelectLasso => {
                self.selection_tool == Some(crate::viewport::SelectionTool::Lasso)
            }
            Action::MaskLasso => {
                self.selection_tool == Some(crate::viewport::SelectionTool::MaskLasso)
            }
            Action::MaskLine => matches!(
                self.selection_tool,
                Some(crate::viewport::SelectionTool::MaskLine { .. })
            ),
            Action::FlipMaskLine => matches!(
                self.selection_tool,
                Some(crate::viewport::SelectionTool::MaskLine { flip: true, .. })
            ),
            Action::Slice => self.slice_active,
            Action::SliceGroups => self.slice_options.mode == crate::sculpt::SliceMode::Polygroups,
            Action::SliceTrim => self.slice_options.mode == crate::sculpt::SliceMode::Trim,
            Action::SliceSeparate => self.slice_options.mode == crate::sculpt::SliceMode::Separate,
            Action::SliceLine => !self.slice_path_mode,
            Action::SlicePath => self.slice_path_mode,
            Action::SliceCap => self.slice_options.cap,
            Action::SliceFlip => self.slice_options.flip,
            Action::Sculpt => self.transform_mode == crate::viewport::TransformMode::Sculpt,
            Action::Transform => self.transform_mode == crate::viewport::TransformMode::World,
            Action::UniversalTransform => {
                self.transform_mode == crate::viewport::TransformMode::World
                    && self.transform_operation == crate::viewport::TransformOperation::Universal
            }
            Action::LineTransform => {
                self.transform_mode == crate::viewport::TransformMode::ActionLine
            }
            Action::Move
            | Action::Scale
            | Action::Rotate
            | Action::PlaceLine
            | Action::DeformationFrame
            | Action::PlacePivot => {
                self.transform_mode != crate::viewport::TransformMode::Sculpt
                    && Action::from(self.transform_operation) == *action
            }
            Action::RespectMask => self.respect_transform_mask,
            Action::BrushAdd => brush.is_some_and(|b| !b.subtract),
            Action::BrushSubtract => brush.is_some_and(|b| b.subtract),
            Action::StrokeStabilisation => brush.is_some_and(|b| b.stabilize),
            _ => false,
        }
    }
    fn custom_item_widget(
        &mut self,
        ui: &mut egui::Ui,
        menu: &CustomMenu,
        index: usize,
        document: &Document,
        commands: &mut Vec<Command>,
        vertical: bool,
    ) {
        let item = &menu.items[index];
        if let Some(action) = &item.action {
            self.action_widget(ui, item, document, commands, vertical)
                .custom_item(Some(action.clone()), menu.id, index);
        } else {
            let response = ui.separator();
            ui.interact(
                response.rect.expand(3.),
                response.id.with("edit_separator"),
                egui::Sense::click(),
            )
            .custom_item(None, menu.id, index);
        }
    }

    /// The same controls serve shelves and individually positioned viewport widgets.
    pub(super) fn action_widget(
        &mut self,
        ui: &mut egui::Ui,
        item: &CustomItem,
        document: &Document,
        commands: &mut Vec<Command>,
        close_menu: bool,
    ) -> egui::Response {
        let action = item.action.as_ref().expect("action widget");
        if super::brush_controls::is_control(action) {
            let response = self.brush_control(ui, action, &item.label, document, commands);
            super::search::highlight_response(&response, &format!("action:{action:?}"));
            return response;
        }
        let label = if item.label.trim().is_empty() {
            self.action_label(action, document)
        } else {
            item.label.clone()
        };
        let shortcut = self
            .preferences
            .shortcut(action)
            .map_or(String::new(), |s| s.label());
        let button = egui::Button::new(label)
            .wrap()
            .selected(self.action_selected(action, document, ui.ctx()))
            .shortcut_text(shortcut);
        let available = self.action_enabled(action, document);
        let response = ui.add_enabled(available, button);
        let response = if available {
            response
        } else {
            ui.interact(
                response.rect,
                response.id.with("edit_disabled_item"),
                egui::Sense::click(),
            )
        };
        let response = self.edge_help(response, action, document);
        let response = if let Some(reason) = self.action_unavailable(action, document) {
            if response.has_focus() {
                ui.weak(reason);
            }
            response
                .on_hover_text(reason)
                .on_disabled_hover_text(reason)
        } else {
            response
        };
        super::search::highlight_response(&response, &format!("action:{action:?}"));
        if response.clicked() && available {
            commands.push(Command::Action(action.clone()));
            if close_menu {
                ui.close();
            }
        }
        response
    }
    fn custom_items(
        &mut self,
        ui: &mut egui::Ui,
        menu: &CustomMenu,
        document: &Document,
        commands: &mut Vec<Command>,
        vertical: bool,
    ) {
        // Live controls have different natural widths. A grid shares each column's
        // width across rows, leaving large gaps and forcing narrow sidebars wider
        // than their painted bounds. Pack these groups independently instead.
        if !vertical
            && menu.items.iter().any(|i| {
                i.action
                    .as_ref()
                    .is_some_and(super::brush_controls::is_control)
            })
        {
            let available_width = ui.available_width();
            let max_columns = if matches!(menu.placement, Placement::Top | Placement::Bottom) {
                usize::MAX
            } else {
                menu.columns.max(1)
            };
            ui.horizontal_wrapped(|ui| {
                let mut columns = 0;
                let mut used_width = 0.;
                for index in 0..menu.items.len() {
                    let item = &menu.items[index];
                    let width = item
                        .action
                        .as_ref()
                        .map_or(12., |action| {
                            self.brush_control_width(ui, action, &item.label, document)
                        })
                        .min(available_width);
                    if columns > 0
                        && (columns == max_columns || used_width + width > available_width)
                    {
                        ui.end_row();
                        ui.set_row_height(32.);
                        columns = 0;
                        used_width = 0.;
                    }
                    let response = ui.allocate_ui_with_layout(
                        egui::vec2(width, 32.),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.push_id(("custom_control", menu.id, index), |ui| {
                                self.custom_item_widget(ui, menu, index, document, commands, false);
                            });
                        },
                    );
                    columns += 1;
                    used_width += response.response.rect.width() + ui.spacing().item_spacing.x;
                }
            });
            return;
        }
        let columns = if vertical {
            1
        } else {
            menu.columns
                .min((ui.available_width() / 140.).floor().max(1.) as usize)
        };
        let cell_width = ((ui.available_width() - 8. * columns.saturating_sub(1) as f32)
            / columns as f32)
            .max(80.);
        egui::Grid::new(("custom_items", menu.id))
            .num_columns(columns)
            .show(ui, |ui| {
                let mut column = 0;
                for (index, item) in menu.items.iter().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.set_max_width(cell_width);
                        self.custom_item_widget(ui, menu, index, document, commands, vertical);
                    });
                    column += 1;
                    if column == columns || item.action.is_none() {
                        ui.end_row();
                        column = 0;
                    }
                }
                if menu.items.is_empty() {
                    ui.weak("Add buttons in Customize workspace");
                }
            });
    }
    pub fn custom_menu_bar(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        for menu in self.preferences.menus.clone() {
            if menu.placement == Placement::Menu {
                ui.push_id(menu.id, |ui| {
                    let response = ui.menu_button(&menu.name, |ui| {
                        custom_dock_options(ui, &menu);
                        ui.separator();
                        super::menus::menu_body(
                            ui,
                            ("custom_dropdown", menu.id),
                            180.,
                            false,
                            |ui| {
                                self.custom_items(ui, &menu, document, commands, true);
                            },
                        );
                    });
                    // The context menu needs a different popup ID from the primary menu.
                    egui::Popup::context_menu(&response.response)
                        .id(response.response.id.with("custom_menu_options"))
                        .show(|ui| menu_options(ui, &menu));
                });
            }
        }
    }
    pub fn custom_surfaces(&mut self, ctx: &egui::Context, document: &Document) -> Vec<Command> {
        let mut commands = self.custom_fixed_surfaces(ctx, document);
        commands.extend(self.custom_shortcut_surface(ctx, document));
        commands
    }

    fn custom_fixed_surfaces(&mut self, ctx: &egui::Context, document: &Document) -> Vec<Command> {
        let mut commands = Vec::new();
        // Edge shelves are laid out before built-in side panels and the central viewport.
        for (dock_index, placement) in [
            Placement::Top,
            Placement::Bottom,
            Placement::Left,
            Placement::Right,
        ]
        .into_iter()
        .enumerate()
        {
            let menus: Vec<_> = self
                .preferences
                .menus
                .iter()
                .filter(|m| m.placement == placement)
                .cloned()
                .collect();
            if menus.is_empty() {
                continue;
            }
            let id = egui::Id::new(("custom_dock", format!("{placement:?}")));
            let size = self.preferences.shelf_sizes[dock_index];
            let height_limit = (ctx.available_rect().height() * 0.36).clamp(44., 800.);
            let width_limit = (ctx.available_rect().width() * 0.36).clamp(100., 800.);
            let fit_controls = matches!(placement, Placement::Top | Placement::Bottom)
                && menus.iter().any(|menu| {
                    menu.items.iter().any(|item| {
                        item.action
                            .as_ref()
                            .is_some_and(super::brush_controls::is_control)
                    })
                });
            let mut contents = |ui: &mut egui::Ui| {
                if fit_controls {
                    egui::ScrollArea::vertical()
                        .max_height(height_limit)
                        .min_scrolled_height(32.)
                        .show(ui, |ui| {
                            for menu in &menus {
                                self.custom_section(ui, menu, document, &mut commands);
                            }
                        });
                    return;
                }
                let height = ui.available_height();
                egui::ScrollArea::both().max_height(height).show(ui, |ui| {
                    for menu in &menus {
                        self.custom_section(ui, menu, document, &mut commands);
                    }
                });
            };
            let response = match placement {
                Placement::Top if fit_controls => egui::TopBottomPanel::top(id)
                    .resizable(false)
                    .show(ctx, &mut contents),
                Placement::Bottom if fit_controls => egui::TopBottomPanel::bottom(id)
                    .resizable(false)
                    .show(ctx, &mut contents),
                Placement::Top => egui::TopBottomPanel::top(id)
                    .resizable(true)
                    .default_height(size)
                    .height_range(24. ..=height_limit)
                    .show(ctx, &mut contents),
                Placement::Bottom => egui::TopBottomPanel::bottom(id)
                    .resizable(true)
                    .default_height(size)
                    .height_range(24. ..=height_limit)
                    .show(ctx, &mut contents),
                Placement::Left => egui::SidePanel::left(id)
                    .default_width(size)
                    .width_range(100. ..=width_limit)
                    .show(ctx, &mut contents),
                Placement::Right => egui::SidePanel::right(id)
                    .default_width(size)
                    .width_range(100. ..=width_limit)
                    .show(ctx, &mut contents),
                _ => unreachable!(),
            };
            // egui saves the constrained size in PanelState, too. Rebuild
            // from preferences when more space becomes available again.
            let horizontal = matches!(placement, Placement::Top | Placement::Bottom);
            let limit = if horizontal {
                height_limit
            } else {
                width_limit
            };
            // Both SidePanel and TopBottomPanel use this egui resize handle.
            let resizing = ctx
                .read_response(id.with("__resize"))
                .is_some_and(|r| r.dragged());
            if !fit_controls && size > limit && !resizing {
                ctx.data_mut(|data| data.remove::<egui::containers::panel::PanelState>(id));
            } else if !fit_controls && resizing {
                self.preferences.shelf_sizes[dock_index] = if horizontal {
                    response.response.rect.height()
                } else {
                    response.response.rect.width()
                };
            }
        }

        for menu in self.preferences.menus.clone() {
            if menu.placement != Placement::Floating {
                continue;
            }
            let mut open = true;
            let response = super::menus::floating(
                ctx,
                &menu.name,
                egui::Id::new(("custom_float", menu.id)),
                menu.position,
                &mut open,
            )
            .show(ctx, |ui| {
                custom_dock_options(ui, &menu);
                ui.separator();
                super::menus::menu_body(ui, ("custom_pinned", menu.id), 160., false, |ui| {
                    self.custom_items(ui, &menu, document, &mut commands, false);
                });
            });
            if let Some(response) = &response {
                self.search_placement_drag(
                    SidebarSection::Custom(menu.id),
                    response.response.dragged(),
                );
            }
            if let Some(current) = self.preferences.menus.iter_mut().find(|m| m.id == menu.id) {
                if let Some(response) = response {
                    current.position = [response.response.rect.min.x, response.response.rect.min.y];
                }
                if !open {
                    current.placement = Placement::Menu;
                }
            }
        }
        commands
    }

    pub(crate) fn custom_shortcut_surface(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        self.customization.popup_blocks_viewport = self.customization.popup_menu.is_some();
        // Dismiss only the topmost popup. Consume Escape before the editor sees
        // it: otherwise closing a shelf also cancels the tool behind it.
        if self.customization.popup_blocks_viewport
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if egui::Popup::is_any_open(ctx) {
                egui::Popup::close_all(ctx);
            } else {
                self.customization.popup_menu = None;
            }
        }
        if let Some(menu) = self
            .customization
            .popup_menu
            .and_then(|id| self.preferences.menus.iter().find(|m| m.id == id))
            .cloned()
        {
            let mut open = true;
            let before = commands.len();
            let position = self
                .customization
                .popup_position
                .unwrap_or(ctx.content_rect().center());
            let response = super::menus::floating(
                ctx,
                &menu.name,
                egui::Id::new(("custom_shortcut_popup", menu.id)),
                [position.x, position.y],
                &mut open,
            )
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                custom_dock_options(ui, &menu);
                ui.separator();
                super::menus::menu_body(ui, ("shortcut", menu.id), 145., false, |ui| {
                    self.custom_items(ui, &menu, document, &mut commands, true)
                });
            });
            if let Some(window) = &response {
                self.customization.popup_position = Some(window.response.rect.min);
            }
            let chose_action = commands[before..]
                .iter()
                .any(|c| !matches!(c, Command::UpdateBrush(..)));
            // Use the press, since a pen tap or a drag starting outside may not
            // produce a click on release. Keep nested popups interactive.
            let outside = !egui::Popup::is_any_open(ctx)
                && response
                    .is_some_and(|window| super::menus::pressed_outside(ctx, window.response.rect));
            if !open || chose_action || outside {
                self.customization.popup_menu = None;
            }
        }
        commands
    }
    pub fn settings(&mut self, ctx: &egui::Context, document: &Document) {
        self.mesh_capacity_settings(ctx);
        if let Some(request) = ctx.data_mut(|d| {
            let request = d.get_temp::<Request>(request_id());
            d.remove::<Request>(request_id());
            request
        }) {
            match request {
                Request::AddViewport(action) => {
                    self.add_viewport_control(crate::preferences::ViewportControlKind::Action(
                        action,
                    ));
                }
                Request::RemoveItem(id, index) => {
                    if let Some(menu) = self.preferences.menus.iter_mut().find(|m| m.id == id)
                        && index < menu.items.len()
                    {
                        menu.items.remove(index);
                    }
                }
                Request::DeleteMenu(id) => self.delete_custom_menu(id),
                Request::DockMenu(id, placement, position) => {
                    if !self.preferences.menus.iter().any(|m| m.id == id) {
                        return;
                    }
                    self.set_zen_mode(false);
                    self.customization.popup_menu = None;
                    match placement {
                        Placement::LeftPanel => self.narrow_panel = Some(Dock::Left),
                        Placement::RightPanel => self.narrow_panel = Some(Dock::Right),
                        _ => {}
                    }
                    if let Some(menu) = self.preferences.menus.iter_mut().find(|m| m.id == id) {
                        if placement == Placement::Floating {
                            menu.position = position;
                        }
                        menu.placement = placement;
                        menu.collapsible = true;
                        menu.expanded = true;
                    }
                    self.preferences
                        .sidebar_order
                        .retain(|s| *s != SidebarSection::Custom(id));
                    self.preferences
                        .sidebar_order
                        .insert(0, SidebarSection::Custom(id));
                }
                Request::NewPanel(placement) => {
                    let id = self.preferences.add_menu();
                    let menu = self
                        .preferences
                        .menus
                        .iter_mut()
                        .find(|m| m.id == id)
                        .unwrap();
                    menu.placement = placement;
                    menu.columns = 1;
                    self.customization.selected_menu = Some(id);
                    self.customization.chosen = None;
                    self.customization.search.clear();
                    self.layout_open = true;
                }
                Request::EditMenu(id) => {
                    self.customization.selected_menu = Some(id);
                    self.layout_open = true;
                }
                Request::Workspaces => {
                    self.layout_open = true;
                }

                Request::Add(action) => self.begin_add_to_menu(action, document),
                Request::Bind(action) => self.begin_shortcut_assignment(action, document, ctx),
            }
        }
        if !self.settings_open {
            self.capturing = None;
        }
        if let Some(action) = self.capturing.clone() {
            let event = ctx.input(|i| {
                i.events
                    .iter()
                    .filter(|e| matches!(e, egui::Event::Key { repeat: false, .. }))
                    .find_map(Shortcut::from_event)
            });
            if let Some(shortcut) = event {
                if shortcut.key == "Escape" {
                    self.capturing = None;
                } else {
                    match self.preferences.bind(action.clone(), shortcut.clone()) {
                        Ok(()) => {
                            self.settings_message =
                                format!("Updated {}", self.action_label(&action, document));
                            self.capturing = None;
                            self.customization.binding_conflict = None;
                        }
                        Err(error) => {
                            self.customization.binding_conflict = self
                                .preferences
                                .bindings
                                .iter()
                                .find(|(other, binding)| {
                                    *other != action && binding.as_ref() == Some(&shortcut)
                                })
                                .map(|(other, _)| other.clone());
                            self.settings_message = error;
                        }
                    }
                }
                ctx.input_mut(|i| {
                    i.events
                        .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)))
                });
            }
        }
        let mut open = self.settings_open;
        egui::Window::new("Key settings").open(&mut open).default_size([540., 700.]).default_pos([350., 80.]).max_width((ctx.content_rect().width() - 32.).max(260.)).max_height((ctx.content_rect().height()-100.).max(160.)).vscroll(true).show(ctx, |ui| {
            super::search::mark_destination(ui, "keys");
            ui.label("Click a binding and press the new keys. Escape cancels.");
            ui.label("1–0 and Shift+1–0 are separate bindings. Changes save automatically.");
            ui.label("Shortcuts are shared across every workspace. Layout resets keep them unchanged.");
            ui.label("Shortcuts pause during text entry and settings editing.");
            self.touch_settings(ui, document);
            ui.add(egui::TextEdit::singleline(&mut self.customization.key_search).hint_text("Search actions, brushes and menus"));
            if let Some(action) = &self.capturing { ui.strong(format!("Press keys for {}…", self.action_label(action, document))); }
            ui.label(&self.settings_message);
            if let Some(conflict) = self.customization.binding_conflict.clone()
                && ui.button(format!("Find binding: {}", self.action_label(&conflict, document))).clicked() {
                self.customization.key_search = self.action_label(&conflict, document);
                self.capturing = None;
                self.customization.binding_conflict = None;
            }
            egui::ScrollArea::vertical().id_salt("key_rows").max_height(350.).show(ui, |ui| {
                egui::Grid::new("bindings").max_col_width(240.).striped(true).show(ui, |ui| {
                    for action in self.action_catalog(document) {
                        let label = self.action_label(&action, document);
                        if !label.to_lowercase().contains(&self.customization.key_search.to_lowercase()) { continue; }
                        ui.label(label);
                            let binding = if self.capturing.as_ref() == Some(&action) { "Press keys…".into() }
                                else { self.preferences.shortcut(&action).map_or("Unbound".into(), |b| b.label()) };
                            if ui.button(binding).clicked() { self.capturing = Some(action.clone()); self.settings_message.clear(); }
                            if ui.small_button("Clear").clicked() { self.preferences.clear_binding(&action); if self.capturing.as_ref() == Some(&action) { self.capturing = None; } }
                        ui.end_row();
                    }
                });
            });
            ui.separator();
            for (label, hold) in [("Hold to smooth", &mut self.preferences.smooth), ("Hold to reverse", &mut self.preferences.reverse), ("Hold to zoom while dragging", &mut self.preferences.zoom_hold), ("Hold to pan off the model", &mut self.preferences.pan_hold)] {
                egui::ComboBox::from_label(label).selected_text(format!("{hold:?}")).show_ui(ui, |ui| {
                    for value in Hold::ALL { ui.selectable_value(hold, value, format!("{value:?}")); }
                });
            }
            super::context_menu::hold_binding_editor(ui, "Dedicated mask hold (optional)", &mut self.preferences.mask_hold);
            for conflict in self.mask_binding_conflicts() { ui.colored_label(ui.visuals().warn_fg_color, conflict); }
            ui.weak("Alt reverses masking and visibility without changing the saved operation. The shared selection hold follows the Mask / visibility menu and wins overlapping holds. Right/middle drag and wheel remain available.");
            super::context_menu::hold_binding_editor(ui, "Hold for selection (Mask / visibility)", &mut self.preferences.visibility_hold);
            if self.preferences.visibility_hold.enabled() {
                let h = &self.preferences.visibility_hold;
                for (label, hold) in [("Smooth", self.preferences.smooth), ("Reverse", self.preferences.reverse), ("Zoom", self.preferences.zoom_hold), ("Pan", self.preferences.pan_hold)] {
                    let overlaps = match hold { Hold::Ctrl => h.ctrl || h.command, Hold::Shift => h.shift, Hold::Alt => h.alt, Hold::Disabled => false };
                    if overlaps { ui.weak(format!("Selection overrides {label} while its full chord is held.")); }
                }
                if h.ctrl || h.command { ui.weak("Selection overrides Ctrl/Cmd component-selection subtraction while its full chord is held."); }
                for (action,binding) in &self.preferences.bindings {
                    if let Some(binding) = binding && self.preferences.visibility_hold.key.as_ref() == Some(&binding.key) { ui.colored_label(ui.visuals().warn_fg_color, format!("Selection hold shares a key with {}. Clear or change one binding.", action.label())); }
                }
            }
            ui.weak("Temporary selection takes priority over tool modifiers. Middle/right-button navigation remains available. Zoom takes priority over pan with shared modifiers. Pan starts off the model; on the model, brush modifiers apply. Choose Mask or Visibility in the Mask / visibility menu; the hold uses that mode and its remembered shape.");
            if ui.button("Reset keys to defaults…").clicked() {
                self.customization.keys_reset_confirmation = true;
            }
            if self.customization.keys_reset_confirmation {
                ui.group(|ui| {
                    ui.label("Reset all keyboard bindings and held modifiers across every workspace? Layouts and saved workspaces stay unchanged.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Reset shared keys").clicked() {
                            let defaults = Preferences::default();
                            self.preferences.visibility_hold = defaults.visibility_hold;
                            self.preferences.mask_hold = defaults.mask_hold;
                            self.preferences.reset_key_bindings();
                            self.preferences.smooth = defaults.smooth;
                            self.preferences.reverse = defaults.reverse;
                            self.preferences.zoom_hold = defaults.zoom_hold;
                            self.preferences.pan_hold = defaults.pan_hold;
                            self.capturing = None;
                            self.settings_message = "Shared shortcuts reset. Workspace layouts are unchanged.".into();
                            self.customization.keys_reset_confirmation = false;
                        }
                        if ui.button("Keep my keys").clicked() { self.customization.keys_reset_confirmation = false; }
                    });
                });
            }
        });
        self.settings_open = open;
        let mut open = self.layout_open;
        egui::Window::new("Customize workspace").open(&mut open)
            .default_size([760., 750.]).default_pos([300., 80.])
            .max_width((ctx.content_rect().width() - 32.).max(260.))
            .max_height((ctx.content_rect().height()-64.).max(160.)).vscroll(true).show(ctx, |ui| {
            super::search::mark_destination(ui, "workspace");
            ui.heading(format!("Workspace: {}", self.workspace_label()));
            ui.label("Arrange panels, favourite tools and navigation here. Changes save automatically.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Shortcuts…").clicked() { self.settings_open = true; }
                if ui.button("Configure viewport controls…").clicked() { self.viewport_controls.editor_open = true; }
                if ui.button("Find Roll view…").clicked() {
                    self.reveal_viewport_control(crate::preferences::ViewportControlKind::Roll);
                }
            });
            self.workspace_editor(ui);
            ui.separator();
            self.workspace_recovery(ui);
            if !self.customization.feedback.is_empty() { ui.weak(&self.customization.feedback); }
            ui.separator();
            super::search::mark_destination(ui, "setting:Custom menus and shelves");
            ui.heading("Custom menus and shelves");
            ui.weak("Choose a destination, search for a brush or action, then Add. Right-click shortcuts remain available on existing controls.");
            self.custom_editor(ui, document);
            ui.separator();
            egui::CollapsingHeader::new("Built-in panels and toolbar")
                .open(super::search::requested_section(ui.ctx(), "workspace_panels"))
                .show(ui, |ui| {
                super::search::mark_destination(ui, "setting:Panel placement");
                ui.weak("Choose Left, Right, Floating or Hidden. Expand a panel to reveal its controls.");
                design::checkbox(ui, &mut self.preferences.compact_toolbar, "Compact toolbar (keep Project, Search and Workspace)");
                for index in 0..self.preferences.panels.len() {
                    ui.push_id(index, |ui| { ui.horizontal_wrapped(|ui| {
                        let panel = &mut self.preferences.panels[index];
                        ui.label(panel.tool.label());
                        egui::ComboBox::from_id_salt("dock").selected_text(format!("{:?}", panel.dock)).show_ui(ui, |ui| {
                            for dock in Dock::ALL { ui.selectable_value(&mut panel.dock, dock, format!("{dock:?}")); }
                        });
                        design::checkbox(ui, &mut panel.open, "Expanded");
                    }); });
                }
                self.sidebar_order_editor(ui);
                let left_changed = ui.add(egui::Slider::new(&mut self.preferences.left_width,180. ..=600.).text("Left width")).changed();
                let right_changed = ui.add(egui::Slider::new(&mut self.preferences.right_width,180. ..=600.).text("Right width")).changed();
                if left_changed || right_changed { reset_panel_memory(ctx); }
            });
            ui.separator();
        });
        self.layout_open = open && !self.viewport_controls.editor_open && !self.settings_open;
        super::design::appearance(ctx, &self.preferences.appearance);
    }
    fn custom_editor(&mut self, ui: &mut egui::Ui, document: &Document) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ New menu / shelf").clicked() {
                self.customization.selected_menu = Some(self.preferences.add_menu());
            }
            let mut reorder = None;
            for (index, menu) in self.preferences.menus.iter().enumerate() {
                if ui
                    .selectable_label(
                        self.customization.selected_menu == Some(menu.id),
                        &menu.name,
                    )
                    .clicked()
                {
                    self.customization.selected_menu = Some(menu.id);
                }
                if self.customization.selected_menu == Some(menu.id)
                    && index > 0
                    && ui
                        .small_button("←")
                        .on_hover_text("Move before previous menu / shelf")
                        .clicked()
                {
                    reorder = Some((index, index - 1));
                }
            }
            if let Some((a, b)) = reorder {
                self.preferences.menus.swap(a, b);
            }
        });
        if self.customization.selected_menu.is_none() {
            self.customization.selected_menu = self.preferences.menus.first().map(|m| m.id);
        }
        let Some(index) = self
            .preferences
            .menus
            .iter()
            .position(|m| Some(m.id) == self.customization.selected_menu)
        else {
            ui.weak("Create a menu or shelf, then choose buttons from the action catalog below.");
            return;
        };
        let mut menu = self.preferences.menus[index].clone();
        let mut delete = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut menu.name)
                    .desired_width(150.)
                    .hint_text("Menu name"),
            );
            egui::ComboBox::from_id_salt("custom_placement")
                .selected_text(menu.placement.label())
                .show_ui(ui, |ui| {
                    for placement in Placement::ALL {
                        ui.selectable_value(&mut menu.placement, placement, placement.label());
                    }
                });
            ui.add(
                egui::DragValue::new(&mut menu.columns)
                    .range(1..=8)
                    .prefix("Columns: "),
            );
            delete = ui.button("Delete menu").clicked();
        });
        ui.weak(format!(
            "Adding to {} · {}",
            menu.name,
            menu.placement.label()
        ));
        design::checkbox(ui, &mut menu.collapsible, "Collapsible section");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.customization.search)
                    .desired_width(200.)
                    .hint_text("Search available actions"),
            );
            if ui.button("+ Separator").clicked() {
                menu.items.push(CustomItem {
                    action: None,
                    label: String::new(),
                });
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("action_catalog")
            .max_height(140.)
            .show(ui, |ui| {
                for action in self.action_catalog(document) {
                    let label = self.action_label(&action, document);
                    if !label
                        .to_lowercase()
                        .contains(&self.customization.search.to_lowercase())
                    {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        let response = ui.selectable_label(
                            self.customization.chosen.as_ref() == Some(&action),
                            label,
                        );
                        if response.clicked() {
                            self.customization.chosen = Some(action.clone());
                        }
                        if ui.small_button("Add").clicked() {
                            self.customization.feedback = format!(
                                "Added {} to {} ({})",
                                self.action_label(&action, document),
                                menu.name,
                                menu.placement.label()
                            );
                            menu.items.push(CustomItem::action(action));
                        }
                    });
                }
            });
        if let Some(action) = &self.customization.chosen
            && ui
                .button(format!(
                    "Add selected: {}",
                    self.action_label(action, document)
                ))
                .clicked()
        {
            self.customization.feedback = format!(
                "Added {} to {} ({})",
                self.action_label(action, document),
                menu.name,
                menu.placement.label()
            );
            menu.items.push(CustomItem::action(action.clone()));
        }
        ui.label("Menu contents · drag the grip or use arrows to reorder · optional custom labels");
        let mut reorder = None;
        let mut remove = None;
        let count = menu.items.len();
        egui::ScrollArea::vertical()
            .id_salt("custom_contents")
            .max_height(230.)
            .show(ui, |ui| {
                for (i, item) in menu.items.iter_mut().enumerate() {
                    let row = ui
                        .push_id((menu.id, i), |ui| {
                            ui.horizontal(|ui| {
                                let grip =
                                    ui.add(egui::Label::new("::").sense(egui::Sense::drag()));
                                grip.dnd_set_drag_payload((menu.id, i));
                                ui.label(
                                    item.action.as_ref().map_or("— Separator —".into(), |a| {
                                        self.action_label(a, document)
                                    }),
                                );
                                if item.action.is_some() {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut item.label)
                                            .desired_width(110.)
                                            .hint_text("Custom label"),
                                    );
                                }
                                if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() {
                                    reorder = Some((i, i - 1));
                                }
                                if ui
                                    .add_enabled(i + 1 < count, egui::Button::new("Down"))
                                    .clicked()
                                {
                                    reorder = Some((i, i + 1));
                                }
                                if ui
                                    .small_button("×")
                                    .on_hover_text("Remove button")
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                            })
                        })
                        .inner
                        .response;
                    if let Some(payload) = row.dnd_release_payload::<(u64, usize)>()
                        && payload.0 == menu.id
                        && payload.1 < count
                    {
                        reorder = Some((payload.1, i));
                    }
                }
            });
        if let Some(i) = remove {
            menu.items.remove(i);
            self.customization.feedback = format!(
                "Removed the copy from {}. The original tool is still available.",
                menu.name
            );
        } else if let Some((a, b)) = reorder {
            let item = menu.items.remove(a);
            menu.items.insert(b, item);
            self.customization.feedback =
                format!("Moved item to position {} in {}", b + 1, menu.name);
        }
        if delete {
            self.delete_custom_menu(menu.id);
        } else {
            self.preferences.menus[index] = menu;
        }
    }
}
fn reset_panel_memory(ctx: &egui::Context) {
    ctx.memory_mut(|m| {
        m.reset_areas();
        for placement in [
            Placement::Top,
            Placement::Bottom,
            Placement::Left,
            Placement::Right,
        ] {
            m.data
                .remove::<egui::containers::panel::PanelState>(egui::Id::new((
                    "custom_dock",
                    format!("{placement:?}"),
                )));
        }
        for id in ["tools_left", "tools_right"] {
            m.data
                .remove::<egui::containers::panel::PanelState>(egui::Id::new(id));
        }
    });
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;

impl UiState {
    pub(super) fn custom_section(
        &mut self,
        ui: &mut egui::Ui,
        menu: &CustomMenu,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        let response = if menu.collapsible {
            let header = design::section_header(ui, &menu.name)
                .id_salt(("custom_section", menu.id))
                .open(Some(menu.expanded))
                .show(ui, |ui| {
                    if matches!(menu.placement, Placement::LeftPanel | Placement::RightPanel) {
                        custom_dock_options(ui, menu);
                    }
                    self.custom_items(ui, menu, document, commands, false)
                });
            if header.header_response.clicked()
                && let Some(current) = self.preferences.menus.iter_mut().find(|m| m.id == menu.id)
            {
                current.expanded = !menu.expanded;
            }
            header.header_response
        } else {
            let response = ui.add(
                egui::Label::new(egui::RichText::new(&menu.name).strong())
                    .sense(egui::Sense::click()),
            );
            if matches!(menu.placement, Placement::LeftPanel | Placement::RightPanel) {
                custom_dock_options(ui, menu);
            }
            self.custom_items(ui, menu, document, commands, false);
            response
        };
        if matches!(menu.placement, Placement::LeftPanel | Placement::RightPanel) {
            self.section_context(response, SidebarSection::Custom(menu.id));
        } else {
            response.context_menu(|ui| menu_options(ui, menu));
        }
    }
    fn delete_custom_menu(&mut self, id: u64) {
        self.preferences.menus.retain(|m| m.id != id);
        self.preferences
            .sidebar_order
            .retain(|s| *s != SidebarSection::Custom(id));
        if self.customization.selected_menu == Some(id) {
            self.customization.selected_menu = None;
        }
        if self.customization.popup_menu == Some(id) {
            self.customization.popup_menu = None;
        }
        // Bindings are global: another workspace can still contain this menu.
    }
    fn activate_workspace(&mut self, ctx: &egui::Context, index: usize) {
        self.select_workspace(ctx, Some(index));
    }

    fn select_workspace(&mut self, ctx: &egui::Context, index: Option<usize>) {
        let layout_open = self.layout_open;
        self.finish_search_reveal(ctx, false);
        self.layout_open = layout_open;
        if let Some(index) = index {
            self.preferences.switch_workspace(index);
        } else {
            self.preferences.switch_to_default();
        }
        self.workspace_changed(ctx);
    }

    fn workspace_changed(&mut self, ctx: &egui::Context) {
        self.viewport_menu = super::context_menu::ViewportMenuState {
            viewport_rect: self.viewport_menu.viewport_rect,
            ..Default::default()
        };
        self.narrow_panel = None;
        egui::Popup::close_all(ctx);
        self.customization.selected_menu = None;
        self.customization.popup_menu = None;
        reset_panel_memory(ctx);
        super::design::appearance(ctx, &self.preferences.appearance);
    }
    pub(super) fn workspace_selector(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("active_workspace")
            .width(190.)
            // Leave room for named layouts below the four built-in choices.
            .height((ui.ctx().content_rect().height() - 100.).clamp(96., 420.))
            .truncate()
            .selected_text(format!("Workspace: {}", self.workspace_label()))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(self.workspace_label() == "Default", "Default")
                    .clicked()
                {
                    self.select_workspace(ui.ctx(), None);
                }
                let mut selected = None;
                for starter in StarterWorkspace::ALL {
                    if ui
                        .selectable_label(self.workspace_label() == starter.name(), starter.name())
                        .clicked()
                    {
                        selected = Some(self.preferences.starter_index(starter));
                    }
                }
                for (index, workspace) in self.preferences.workspaces.iter().enumerate() {
                    if workspace.is_reset_backup()
                        || StarterWorkspace::ALL
                            .iter()
                            .any(|s| s.name() == workspace.name)
                    {
                        continue;
                    }
                    if ui
                        .selectable_label(
                            self.preferences.active_workspace == Some(index),
                            workspace.display_name(),
                        )
                        .clicked()
                    {
                        selected = Some(index);
                    }
                }
                if let Some(index) = selected {
                    self.activate_workspace(ui.ctx(), index);
                }
                ui.separator();
                if ui.button("Save / manage workspaces…").clicked() {
                    self.layout_open = true;
                    ui.close();
                }
            });
    }
    fn workspace_recovery(&mut self, ui: &mut egui::Ui) {
        super::search::mark_destination(ui, "setting:Recover workspace");
        ui.label("Recover your layout");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Restore hidden panels").clicked() {
                self.finish_search_reveal(ui.ctx(), false);
                let count = self.preferences.restore_hidden_panels();
                self.customization.feedback =
                    format!("Restored {count} hidden panels and shelves to the sidebars.");
            }
            if ui.button("Recover floating panels").clicked() {
                self.finish_search_reveal(ui.ctx(), false);
                let count = self
                    .preferences
                    .recover_floating_panels(ui.ctx().content_rect());
                reset_panel_memory(ui.ctx());
                self.customization.feedback =
                    format!("Recovered {count} floating panels inside this window.");
            }
            if ui.button("Start a default workspace…").clicked() {
                self.customization.layout_reset_confirmation = true;
            }
        });
        ui.weak("Restore reveals hidden panels. Recover brings floating title bars back on screen. Neither changes shortcuts or panel contents.");
        if self.customization.layout_reset_confirmation {
            ui.group(|ui| {
                ui.label("Start with the default panel layout, shelves, viewport controls and colours? Find your previous layout in Manage saved workspaces. Shortcuts and other saved workspaces stay unchanged.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Use default layout").clicked() {
                        self.finish_search_reveal(ui.ctx(), false);
                        let name = self.preferences.start_default_workspace();
                        self.customization.feedback = format!("Default layout ready. Return to {name} at any time.");
                        self.customization.recovery_workspace = Some(name);
                        self.customization.layout_reset_confirmation = false;
                        self.workspace_changed(ui.ctx());
                    }
                    if ui.button("Keep this layout").clicked() {
                        self.customization.layout_reset_confirmation = false;
                    }
                });
            });
        }
        if let Some(name) = self.customization.recovery_workspace.clone()
            && let Some(index) = self
                .preferences
                .workspaces
                .iter()
                .position(|w| w.name == name)
            && ui.button(format!("Return to {name}")).clicked()
        {
            self.activate_workspace(ui.ctx(), index);
            self.customization.recovery_workspace = None;
            self.customization.feedback = format!("Restored workspace: {name}");
        }
    }

    fn workspace_editor(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            self.workspace_selector(ui);
            ui.add(
                egui::TextEdit::singleline(&mut self.customization.workspace_name)
                    .desired_width(160.)
                    .hint_text("New workspace name"),
            );
            let name = self.customization.workspace_name.trim();
            let valid = !name.is_empty()
                && name.len() <= 128
                && !self.preferences.workspaces.iter().any(|w| w.name == name);
            if ui
                .add_enabled(valid, egui::Button::new("Save as workspace"))
                .on_hover_text("Use a unique workspace name")
                .clicked()
            {
                self.finish_search_reveal(ui.ctx(), false);
                if self
                    .preferences
                    .save_workspace_as(&self.customization.workspace_name)
                    .is_ok()
                {
                    self.customization.workspace_name.clear();
                }
            }
        });
        ui.weak("Default and named workspaces automatically remember menus, pinned menu positions, sidebar order, panel sizes, collapsed sections and colours. Keys are shared across workspaces.");
        egui::CollapsingHeader::new("Workspace colours and style")
            .open(super::search::requested_section(
                ui.ctx(),
                "workspace_appearance",
            ))
            .show(ui, |ui| {
                super::search::mark_destination(ui, "setting:Workspace appearance");
                let appearance = &mut self.preferences.appearance;
                ui.horizontal(|ui| {
                    ui.label("Presets:");
                    for (name,preset) in [("Dark",Appearance::default()),("Light",Appearance::light()),("Warm",Appearance::warm())] {
                        let palette=Appearance{viewport:appearance.viewport,spacing:appearance.spacing,rounding:appearance.rounding,..preset};
                        if ui.selectable_label(*appearance==palette,name).clicked(){*appearance=palette;}
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (name, colour) in [
                        ("Panels", &mut appearance.panels),
                        ("Buttons", &mut appearance.buttons),
                        ("Accent", &mut appearance.accent),
                        ("Text", &mut appearance.text),
                    ] {
                        let picker=ui.color_edit_button_srgb(colour);
                        picker.labelled_by(ui.label(name).id);
                    }
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    let label = ui.label("Viewport background");
                    let picker = ui
                        .color_edit_button_srgb(&mut appearance.viewport)
                        .labelled_by(label.id);
                    super::search::setting_response(picker, "Viewport background")
                        .on_hover_text("Choose a solid background colour for this workspace");
                    let default = Appearance::default().viewport;
                    if ui
                        .add_enabled(
                            appearance.viewport != default,
                            egui::Button::new("Reset background colour"),
                        )
                        .on_hover_text("Restore the default viewport colour without changing the rest of the workspace")
                        .clicked()
                    {
                        appearance.viewport = default;
                    }
                });
                ui.weak("Only changes the viewport backdrop, not model material or exports.");
                ui.separator();
                ui.add(egui::Slider::new(&mut appearance.spacing, 2..=16).text("Control spacing"));
                ui.add(egui::Slider::new(&mut appearance.rounding, 0..=16).text("Corner rounding"));
            });
        egui::CollapsingHeader::new("Manage saved workspaces")
            .open(super::search::requested_section(
                ui.ctx(),
                "workspace_saved",
            ))
            .show(ui, |ui| {
                super::search::mark_destination(ui, "setting:Saved workspaces");
                ui.weak("Automatic layout backups are kept here. Switch to one and use Save as workspace to add a named copy to the selector.");
                let mut remove = None;
                for (index, workspace) in self.preferences.workspaces.clone().iter().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let response = ui.label(&workspace.name);
                            super::search::highlight_response(
                                &response,
                                &format!("workspace:{index}:{}", workspace.name),
                            );
                            if ui.button("Switch").clicked() {
                                self.activate_workspace(ui.ctx(), index);
                            }
                            if ui.button("Delete workspace").clicked() {
                                remove = Some(index);
                            }
                        });
                    });
                }
                if let Some(index) = remove {
                    self.finish_search_reveal(ui.ctx(), false);
                    self.preferences.delete_workspace(index);
                }
            });
    }
}
