//! Shared controls for drop-down menus and persistent movable menu windows.
use super::*;

/// Placement controls stay outside this scroll area, so a long menu never
/// hides its pin or dock actions. Callers reserve space for their own chrome.
pub(super) fn menu_body(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    reserved_height: f32,
    reset_scroll: bool,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let dropdown = ui
        .stack()
        .iter()
        .any(|entry| entry.info.kind == Some(egui::UiKind::Menu));
    let height = if dropdown {
        (ui.ctx().content_rect().height() - reserved_height).max(40.)
    } else {
        ui.available_height().max(32.)
    };
    let width = (ui.ctx().content_rect().width() - 32.).max(120.);
    let id = ui.make_persistent_id(id);
    // A toolbar popup starts at its natural size. Once dragged, keep its
    // preferred body size separate from the screen-constrained dimensions.
    let preferred = dropdown
        .then(|| ui.data(|d| d.get_temp::<egui::Vec2>(id)))
        .flatten();
    let limit = egui::vec2(width, height);
    if let Some(size) = preferred {
        ui.set_width(size.x.min(width));
    } else {
        ui.set_max_width(ui.available_width().min(width));
    }
    // Let nested swatch grids wrap to their panel. Only pan sideways
    // when the display cannot fit a standard menu.
    let mut scroll = egui::ScrollArea::vertical()
        .hscroll(ui.available_width() < 260.)
        .auto_shrink(dropdown && preferred.is_none())
        .id_salt(id)
        .max_width(width)
        .min_scrolled_height(preferred.map_or(32., |s| s.y.min(height)))
        .max_height(preferred.map_or(height, |s| s.y.min(height)));
    if reset_scroll {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    let body = scroll.show(ui, contents);
    if dropdown {
        let width = ui.min_rect().width().max(24.);
        let (row, _) = ui.allocate_exact_size(egui::vec2(width, 16.), egui::Sense::hover());
        let grip =
            egui::Rect::from_min_max(row.right_top() - egui::vec2(24., 0.), row.right_bottom());
        let response = ui
            .interact(grip, id.with("grip"), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeNwSe)
            .on_hover_text("Drag to resize menu");
        let stroke = ui.style().interact(&response).fg_stroke;
        for offset in [5., 10., 15.] {
            let end = grip.right_bottom();
            ui.painter().line_segment(
                [end - egui::vec2(offset, 0.), end - egui::vec2(0., offset)],
                stroke,
            );
        }
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let size = (pointer - body.inner_rect.min
                + egui::vec2(
                    grip.width() / 2.,
                    -grip.height() / 2. - ui.spacing().item_spacing.y,
                ))
            .max(egui::vec2(80., 64.))
            .min(limit);
            ui.data_mut(|d| d.insert_temp(id, size));
        }
    }
}

/// The outer part of an egui window edge also starts a resize drag.
pub(super) fn pressed_outside(ctx: &egui::Context, rect: egui::Rect) -> bool {
    let bounds = rect.expand(ctx.style().interaction.resize_grab_radius_side);
    ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|pos| !bounds.contains(pos))
    })
}

/// Placement is a request. The owner changes its saved layout after painting the row.
#[derive(Clone, Copy)]
pub(super) enum Move {
    Pin,
    Return,
    Dock(Dock),
}

pub(super) fn placement(ui: &mut egui::Ui, pinned: bool, can_return: bool) -> Option<Move> {
    let mut choice = None;
    ui.horizontal(|ui| {
        if (!pinned || can_return) && menu_pin(ui, pinned).clicked() {
            choice = Some(if pinned { Move::Return } else { Move::Pin });
        }
        for (glyph, label, dock) in [
            (Glyph::DockLeft, "Make collapsible on left", Dock::Left),
            (Glyph::DockRight, "Make collapsible on right", Dock::Right),
        ] {
            if design::icon_button(ui, glyph, label).clicked() {
                choice = Some(Move::Dock(dock));
            }
        }
        if can_return
            && !pinned
            && design::icon_button(ui, Glyph::Undo, "Return to toolbar menu").clicked()
        {
            choice = Some(Move::Return);
        }
    });
    choice
}

pub(super) fn floating<'a>(
    ctx: &egui::Context,
    title: &str,
    id: egui::Id,
    position: [f32; 2],
    open: &'a mut bool,
) -> egui::Window<'a> {
    let area = ctx.content_rect();
    let width = (area.width() - 32.).clamp(120., 320.);
    egui::Window::new(title.to_owned())
        .id(id)
        .current_pos(position)
        .open(open)
        .resizable(true)
        .min_size([180., 110.])
        .default_width(width)
        .max_width((area.width() - 32.).max(120.))
        .max_height((area.height() - 72.).max(80.))
        .collapsible(false)
}

pub(super) fn menu_pin(ui: &mut egui::Ui, pinned: bool) -> egui::Response {
    let (glyph, label) = if pinned {
        (Glyph::Unpin, "Unpin menu")
    } else {
        (Glyph::Pin, "Pin menu open")
    };
    design::icon_button(ui, glyph, label)
}

impl UiState {
    pub(super) fn project_identity<'a>(
        &'a self,
        document: &'a Document,
    ) -> (&'a str, &'static str, &'a str) {
        let project_path = if document.has_saved_path() {
            document.current_path()
        } else {
            &self.path
        };
        let project_name = std::path::Path::new(project_path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Untitled project");
        let save_state = if !document.has_saved_path() {
            "Not saved"
        } else if document.is_dirty() {
            "Modified"
        } else {
            "Saved"
        };
        (project_name, save_state, project_path)
    }

    /// File operations stay reachable even when the rest of the toolbar is compact.
    pub(super) fn project_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        design::menu(ui, Glyph::Open, "Project", false, false, |ui| {
            menu_body(ui, "project_body", 88., false, |ui| {
                self.project_menu_contents(ui, document, commands)
            });
        });
    }

    pub(super) fn project_menu_contents(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        search::mark_destination(ui, "project");
        if Self::short_workspace(ui.ctx()) {
            let (project_name, save_state, project_path) = self.project_identity(document);
            ui.label(format!("{project_name} · {save_state}"))
                .on_hover_text(project_path);
            ui.separator();
        }
        for (glyph, label, action) in [
            (Glyph::New, "New sphere", Action::New),
            (Glyph::Open, "Open…", Action::Open),
            (Glyph::Save, "Save", Action::Save),
            (Glyph::Save, "Save as…", Action::SaveAs),
        ] {
            if self.toolbar_action(ui, glyph, label, action, document, commands) {
                ui.close();
            }
        }
        ui.separator();
        ui.menu_button("Import", |ui| {
            if self.toolbar_action(
                ui,
                Glyph::Open,
                "OBJ…",
                Action::ImportObj,
                document,
                commands,
            ) {
                ui.close_kind(egui::UiKind::Menu);
            }
        });
        ui.menu_button("Export", |ui| {
            if ui.button("Render scene…").clicked() {
                self.render_scene.enabled = true;
                self.render_scene.open = true;
                ui.close_kind(egui::UiKind::Menu);
            }
            if self.toolbar_action(ui, Glyph::Export, "OBJ", Action::Export, document, commands) {
                ui.close_kind(egui::UiKind::Menu);
            }
            for (format, label) in [
                (
                    crate::persistence::material_export::ExportFormat::OpenUsd,
                    "OpenUSD…",
                ),
                (
                    crate::persistence::material_export::ExportFormat::Fbx,
                    "FBX…",
                ),
                (
                    crate::persistence::material_export::ExportFormat::Ply,
                    "PLY…",
                ),
                (
                    crate::persistence::material_export::ExportFormat::Blender,
                    "Blender…",
                ),
            ] {
                if design::help(
                    ui.add_enabled(!self.export_busy, egui::Button::new(label)),
                    format.description(),
                )
                .clicked()
                {
                    commands.push(Command::BrowseExport(format));
                    ui.close_kind(egui::UiKind::Menu);
                }
            }
        });
        ui.separator();
        ui.weak("Project path");
        ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(260.));
    }

    pub(super) fn toolbar_action(
        &self,
        ui: &mut egui::Ui,
        glyph: Glyph,
        label: &str,
        action: Action,
        document: &Document,
        commands: &mut Vec<Command>,
    ) -> bool {
        let available = crate::app::policy::EditorPolicy::new(self, document).action(&action);
        let mut button = design::button(ui, glyph, label);
        let shortcut = self
            .preferences
            .shortcut(&action)
            .map(|shortcut| shortcut.label());
        if ui.layout().main_dir().is_vertical()
            && let Some(shortcut) = &shortcut
        {
            button = button.shortcut_text(shortcut);
        }
        let help = available.err().map_or_else(
            || match action {
                Action::Undo if self.modifier_history.is_some() => {
                    "Undo a deformation preview edit".into()
                }
                Action::Redo if self.modifier_history.is_some() => {
                    "Redo a deformation preview edit".into()
                }
                Action::Undo => document
                    .undo_label()
                    .unwrap_or("Undo the previous change")
                    .to_owned(),
                Action::Redo => document
                    .redo_label()
                    .unwrap_or("Redo the previous change")
                    .to_owned(),
                _ => self.action_label(&action, document),
            },
            str::to_owned,
        );
        let help = shortcut.map_or_else(|| help.clone(), |shortcut| format!("{help} · {shortcut}"));
        let response =
            design::help(ui.add_enabled(available.is_ok(), button), help).customize(action.clone());
        let clicked = response.clicked();
        if clicked {
            commands.push(Command::Action(action));
        }
        clicked
    }

    pub(super) fn builtin_menu(
        &mut self,
        ui: &mut egui::Ui,
        menu: BuiltinMenu,
        document: &Document,
        camera: &crate::camera::Camera,
        commands: &mut Vec<Command>,
    ) {
        let glyph = match menu {
            BuiltinMenu::Materials | BuiltinMenu::Colours | BuiltinMenu::Textures => Glyph::Layers,
            BuiltinMenu::Brushes => Glyph::Plus,
            BuiltinMenu::Transform => Glyph::Transform,
            BuiltinMenu::Slice => Glyph::Slice,
            BuiltinMenu::Primitive => Glyph::Primitive,
            BuiltinMenu::Edit => Glyph::Edit,
            BuiltinMenu::Settings => Glyph::Settings,
            BuiltinMenu::Symmetry => Glyph::Symmetry,
            BuiltinMenu::Visibility | BuiltinMenu::Submodels => Glyph::Layers,
            BuiltinMenu::Mesh => Glyph::Mesh,
            BuiltinMenu::Modeling => Glyph::Edit,
            BuiltinMenu::Wireframe => Glyph::Wire,
            BuiltinMenu::Mask => Glyph::Mask,
            BuiltinMenu::View => Glyph::Camera,
            BuiltinMenu::References => Glyph::View,
        };
        let label = menu.label();
        if self
            .preferences
            .menu_sections
            .iter()
            .any(|s| s.menu == menu)
        {
            let response = ui.add(design::button(ui, glyph, label).selected(true))
                .on_hover_text("Docked as a collapsible section. Click to expand; right-click for layout options.");
            if response.clicked()
                && let Some(section) = self
                    .preferences
                    .menu_sections
                    .iter_mut()
                    .find(|s| s.menu == menu)
            {
                section.open = true;
                self.narrow_panel = Some(section.dock);
            }
            self.section_context(response, SidebarSection::Builtin(menu));
            return;
        }
        if self.preferences.pinned_menus.iter().any(|p| p.menu == menu) {
            if ui
                .add(design::button(ui, glyph, label).selected(true))
                .on_hover_text("Pinned open. Click to unpin and return to a drop-down menu.")
                .clicked()
            {
                self.preferences.pinned_menus.retain(|p| p.menu != menu);
            }
            return;
        }
        let clicked = design::menu(
            ui,
            glyph,
            label,
            (menu == BuiltinMenu::Symmetry && document.symmetry().enabled)
                || (menu == BuiltinMenu::Modeling && self.modeling.active),
            matches!(
                menu,
                BuiltinMenu::Modeling | BuiltinMenu::Brushes | BuiltinMenu::Primitive
            ),
            |ui| {
                ui.set_min_width(280.);
                self.menu_placement_controls(ui, menu, false);
                ui.separator();
                menu_body(ui, ("builtin_dropdown", menu), 180., false, |ui| {
                    self.builtin_menu_contents(menu, ui, document, camera, commands)
                });
            },
        );
        if clicked && !self.mesh_busy {
            if menu == BuiltinMenu::Transform
                && self.transform_mode == crate::viewport::TransformMode::Sculpt
            {
                commands.push(Command::TransformMode(
                    crate::viewport::TransformMode::World,
                ));
            }
            if menu == BuiltinMenu::Slice && !self.slice_active && document.primitive().is_none() {
                commands.push(Command::SliceTool(true));
            }
        }
    }

    pub(super) fn menu_placement_controls(
        &mut self,
        ui: &mut egui::Ui,
        menu: BuiltinMenu,
        pinned: bool,
    ) -> bool {
        let docked = self
            .preferences
            .menu_sections
            .iter()
            .any(|s| s.menu == menu);
        let pos = ui.cursor().min;
        let Some(change) = placement(ui, pinned, pinned || docked) else {
            return false;
        };
        match change {
            Move::Pin => self.preferences.pin_menu(menu, [pos.x, pos.y]),
            Move::Return => self.preferences.undock_menu(menu),
            Move::Dock(dock) => {
                self.preferences.dock_menu(menu, dock);
                self.narrow_panel = Some(dock);
            }
        }
        if ui
            .stack()
            .iter()
            .any(|s| s.info.kind == Some(egui::UiKind::Menu))
        {
            ui.close_kind(egui::UiKind::Menu);
        }
        pinned && matches!(change, Move::Return)
    }

    pub(super) fn place_tool(&mut self, ui: &egui::Ui, tool: Tool, dock: Dock) {
        if let Some(panel) = self.preferences.panels.iter_mut().find(|p| p.tool == tool) {
            panel.dock = dock;
            panel.open = true;
            if dock == Dock::Floating {
                let p = ui.min_rect().min;
                panel.position = [p.x, p.y];
            } else {
                self.narrow_panel = Some(dock);
            }
        }
    }

    pub(super) fn pinned_menus(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        camera: &crate::camera::Camera,
        commands: &mut Vec<Command>,
    ) {
        self.pinned_menu_rects.clear();
        for pinned in self.preferences.pinned_menus.clone() {
            let mut open = true;
            let mut unpin = false;
            let enabled = self.pending.is_none()
                && !self.submodel_confirmation_open()
                && !self.icon_capture_open()
                && !self.recovery_open
                && !self.about_open
                && !self.settings_open
                && !self.mesh_capacity_open
                && !self.layout_open;
            let response = floating(
                ctx,
                pinned.menu.label(),
                egui::Id::new(("pinned_menu", pinned.menu)),
                pinned.position,
                &mut open,
            )
            .enabled(enabled)
            .default_height(if pinned.menu == BuiltinMenu::Materials {
                700.
            } else {
                340.
            })
            .show(ctx, |ui| {
                // Placement controls must stay reachable when the menu body scrolls.
                unpin = self.menu_placement_controls(ui, pinned.menu, true);
                ui.separator();
                menu_body(ui, ("pinned_menu_body", pinned.menu), 160., false, |ui| {
                    self.builtin_menu_contents(pinned.menu, ui, document, camera, commands);
                });
            });
            if let Some(response) = response {
                self.search_placement_drag(
                    SidebarSection::Builtin(pinned.menu),
                    response.response.dragged(),
                );
                // Include the closing frame so its click cannot edit the model underneath.
                self.pinned_menu_rects.push(response.response.rect);
                if let Some(current) = self
                    .preferences
                    .pinned_menus
                    .iter_mut()
                    .find(|p| p.menu == pinned.menu)
                {
                    let position = response.response.rect.min;
                    current.position = [position.x, position.y];
                }
            }
            if !open || unpin {
                self.preferences
                    .pinned_menus
                    .retain(|p| p.menu != pinned.menu);
            }
        }
    }

    pub(crate) fn pointer_over_pinned_menu(&self, ctx: &egui::Context) -> bool {
        ctx.pointer_hover_pos()
            .is_some_and(|pos| self.pinned_menu_rects.iter().any(|rect| rect.contains(pos)))
    }

    pub(super) fn builtin_menu_contents(
        &mut self,
        menu: BuiltinMenu,
        ui: &mut egui::Ui,
        document: &Document,
        camera: &crate::camera::Camera,
        commands: &mut Vec<Command>,
    ) {
        search::mark_destination(ui, &format!("menu:{menu:?}"));
        let popup = ui
            .stack()
            .iter()
            .any(|stack| stack.info.kind == Some(egui::UiKind::Menu));
        match menu {
            BuiltinMenu::Materials | BuiltinMenu::Colours => {
                self.appearance_controls(ui, document, commands, menu == BuiltinMenu::Colours)
            }
            BuiltinMenu::Textures => {
                if ui.button("Export model textures…").clicked() {
                    self.open_texture_set_export(document);
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                ui.separator();
                ui.weak("Browse project images independently of the active model. Assign an image explicitly before painting.");
                if ui
                    .button("Open texture library")
                    .customize(Action::OpenTextures)
                    .clicked()
                {
                    commands.push(Command::Action(Action::OpenTextures));
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                if self.bake_maps_entry(ui, document, commands) && popup {
                    ui.close_kind(egui::UiKind::Menu);
                }
                ui.separator();
                self.texture_library_controls(ui, document, commands);
            }
            BuiltinMenu::Modeling => self.modeling_function_menu(ui, document, commands, popup),
            BuiltinMenu::References => self.reference_controls(ui, document, commands),
            BuiltinMenu::Brushes => {
                let object = Action::NewBrush("Object".into());
                if ui
                    .button("Object brush")
                    .customize(object.clone())
                    .clicked()
                {
                    commands.push(Command::Action(object));
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                let saved = ui.collapsing("Saved object brushes", |ui| {
                    if !self.instances.saved_brushes_listed {
                        commands.push(Command::Instances(
                            crate::command::InstanceCommand::ListPersonalBrushes,
                        ));
                    }
                    if self.instances.personal_brushes.is_empty() {
                        ui.weak("No saved object brushes.");
                    }
                    for name in &self.instances.personal_brushes {
                        if ui.button(name).clicked() {
                            let command = document
                                .instances()
                                .brushes
                                .iter()
                                .find(|b| b.name == *name)
                                .map_or_else(
                                    || {
                                        crate::command::InstanceCommand::LoadPersonalBrush(
                                            name.clone(),
                                        )
                                    },
                                    |b| crate::command::InstanceCommand::ChooseBrush(b.id),
                                );
                            commands.push(Command::Instances(command));
                            if popup {
                                ui.close_kind(egui::UiKind::Menu);
                            }
                        }
                    }
                });
                self.instances.saved_brushes_listed = saved.body_returned.is_some();
                if ui
                    .button("Alpha Drag")
                    .customize(Action::NewBrush("Alpha Drag".into()))
                    .clicked()
                {
                    commands.push(Command::AddAlphaDragBrush);
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                for kind in Kind::ALL {
                    if ui
                        .button(format!("{kind:?}"))
                        .customize(Action::NewBrush(format!("{kind:?}")))
                        .clicked()
                    {
                        commands.push(Command::AddBrush(kind));
                        if popup {
                            ui.close_kind(egui::UiKind::Menu);
                        }
                    }
                }
            }
            BuiltinMenu::Transform => self.transform_controls(ui, commands),
            BuiltinMenu::Slice => self.slice_controls(ui, document, commands),
            BuiltinMenu::Primitive => {
                if document.primitive().is_some() {
                    self.primitive_controls(ui, document, commands);
                } else if let Some(shape) = ui
                    .add_enabled_ui(!self.mesh_busy, super::primitive::new_shape)
                    .inner
                {
                    commands.push(Command::RequestShape(shape));
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
            }
            BuiltinMenu::Edit => {
                for (action, command, label, available) in [
                    (
                        Action::Undo,
                        Command::Undo,
                        self.modifier_history
                            .map_or_else(|| document.undo_label(), |_| Some("preview edit")),
                        self.modifier_history
                            .map_or_else(|| document.can_undo(), |(n, _)| n > 0),
                    ),
                    (
                        Action::Redo,
                        Command::Redo,
                        self.modifier_history
                            .map_or_else(|| document.redo_label(), |_| Some("preview edit")),
                        self.modifier_history
                            .map_or_else(|| document.can_redo(), |(_, n)| n > 0),
                    ),
                ] {
                    let shortcut = self
                        .preferences
                        .bindings
                        .iter()
                        .find(|(a, _)| *a == action)
                        .and_then(|(_, binding)| binding.as_ref())
                        .map_or(String::new(), |b| b.label());
                    let text = format!(
                        "{}{}",
                        action.label(),
                        label.map_or(String::new(), |s| format!(" {s}"))
                    );
                    if ui
                        .add_enabled(
                            available && !self.mesh_busy && self.pending.is_none(),
                            design::button(
                                ui,
                                if action == Action::Undo {
                                    Glyph::Undo
                                } else {
                                    Glyph::Redo
                                },
                                text,
                            )
                            .shortcut_text(shortcut),
                        )
                        .customize(action.clone())
                        .clicked()
                    {
                        commands.push(command);
                        if popup {
                            ui.close_kind(egui::UiKind::Menu);
                        }
                    }
                }
                ui.separator();
                let (undo, redo) = self
                    .modifier_history
                    .unwrap_or_else(|| document.history_counts());
                ui.label(format!("{undo} undo steps • {redo} redo steps"));
                ui.label(if self.modifier_history.is_some() {
                    "Apply or cancel to return to model history"
                } else {
                    "Geometry and masks • history resets on New/Open"
                });
            }
            BuiltinMenu::Settings => {
                if ui
                    .add(design::button(ui, Glyph::Mesh, "Mesh capacity…"))
                    .clicked()
                {
                    self.mesh_capacity_open = true;
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                if ui.button("About SketchOtter").clicked() {
                    self.about_open = true;
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                ui.separator();
                if ui
                    .add(design::button(
                        ui,
                        Glyph::Export,
                        "Export diagnostic bundle…",
                    ))
                    .clicked()
                {
                    self.diagnostics_open = true;
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                if ui
                    .add(design::button(ui, Glyph::Restore, "Recovery saves…"))
                    .customize(Action::RecoverySettings)
                    .clicked()
                {
                    commands.push(Command::Action(Action::RecoverySettings));
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                if ui
                    .add(design::button(ui, Glyph::Settings, "Key settings…"))
                    .customize(Action::KeySettings)
                    .clicked()
                {
                    self.settings_open = true;
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                if ui
                    .add(design::button(ui, Glyph::Layers, "Customize workspace…"))
                    .customize(Action::CustomizeWorkspace)
                    .clicked()
                {
                    self.layout_open = true;
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
            }
            BuiltinMenu::Visibility => {
                let hidden = document.hidden_face_count();
                ui.label(format!(
                    "Inside active model: {}",
                    document.model(document.active_model_index()).unwrap().name
                ));
                ui.label(format!(
                    "{hidden} / {} triangles hidden",
                    document.mesh().triangles.len()
                ));
                ui.weak("Hidden faces only; other submodels stay intact.");
                ui.horizontal_wrapped(|ui| {
                    self.toolbar_action(
                        ui,
                        Glyph::View,
                        "Show all",
                        Action::ShowAllFaces,
                        document,
                        commands,
                    );
                    self.toolbar_action(
                        ui,
                        Glyph::Restore,
                        "Invert visibility",
                        Action::InvertVisibility,
                        document,
                        commands,
                    );
                });
                let mut reasons = Vec::new();
                ui.horizontal_wrapped(|ui| {
                    for (action, glyph) in [
                        (Action::SplitHidden, Glyph::Layers),
                        (Action::DeleteHidden, Glyph::Delete),
                    ] {
                        let reason = self.action_unavailable(&action, document);
                        if ui
                            .add_enabled(
                                reason.is_none(),
                                design::button(ui, glyph, action.label()),
                            )
                            .on_hover_text(action.help().unwrap_or_default())
                            .on_disabled_hover_text(reason.unwrap_or_default())
                            .customize(action.clone())
                            .clicked()
                        {
                            commands.push(Command::Action(action));
                            if popup {
                                ui.close_kind(egui::UiKind::Menu);
                            }
                        }
                        if let Some(reason) = reason
                            && !reasons.contains(&reason)
                        {
                            reasons.push(reason);
                        }
                    }
                });
                for reason in reasons {
                    ui.weak(reason);
                }
                ui.separator();
                ui.weak("Hide or isolate faces");
                ui.add_enabled_ui(!self.mesh_busy && document.primitive().is_none(), |ui| {
                    for (tool, action) in [
                        (crate::viewport::SelectionTool::Rectangle, Action::SelectRectangle),
                        (crate::viewport::SelectionTool::Lasso, Action::SelectLasso),
                        (crate::preferences::VisibilitySettings {shape: crate::preferences::VisibilityShape::Line, ..self.preferences.visibility_selection}.tool(), Action::SelectVisibilityLine),
                        (crate::preferences::VisibilitySettings {shape: crate::preferences::VisibilityShape::Path, ..self.preferences.visibility_selection}.tool(), Action::SelectVisibilityPath),
                    ] {
                        if ui.selectable_label(self.selection_tool == Some(tool), action.label()).on_hover_text("Selects face centers through all depths, keeping quads whole. Line and closed path use the chosen Hide/Isolate operation.").customize(action.clone()).clicked() {
                            commands.push(Command::Action(action));
                            if popup { ui.close_kind(egui::UiKind::Menu); }
                        }
                    }
                });
                ui.separator();
                ui.label(format!(
                    "Hold {}: mode chosen in Mask / visibility menu",
                    self.preferences.visibility_hold.label()
                ));
                ui.label(format!(
                    "Tool menu: {}",
                    self.preferences
                        .shortcut(&Action::MaskVisibilityMenu)
                        .map_or("Unbound".into(), |s| s.label())
                ));
                ui.label("Rectangle click: hide group; last visible group flips visibility");
                ui.label("Rectangle click background: show all");
                ui.label("Rectangle drag empty background: invert");
                ui.label("Release hold or Escape: cancel unfinished selection");
                ui.weak("Selects face centers through all depths; keeps quads whole.");
            }
            BuiltinMenu::Mesh => self.mesh_controls(ui, document, commands),
            BuiltinMenu::Submodels => self.submodel_controls(ui, document, commands),
            BuiltinMenu::Wireframe => {
                use crate::viewport::WireMode;
                if self.render_scene.enabled {
                    let o = &mut self.render_scene.options;
                    design::checkbox(ui, &mut o.wire, "Show wireframe")
                        .customize(Action::Wireframe);
                    design::checkbox(ui, &mut o.triangles, "Show triangle diagonals")
                        .customize(Action::WireTriangles);
                    ui.weak("Rendered view shows visible edges on all models.");
                    return;
                }
                design::checkbox(ui, &mut self.wire, "Show wireframe").customize(Action::Wireframe);
                ui.radio_value(&mut self.wire_active_only, false, "All submodels");
                ui.radio_value(&mut self.wire_active_only, true, "Active submodel only")
                    .on_hover_text("Follow the submodel you select and keep the others shaded.");
                ui.separator();
                ui.radio_value(
                    &mut self.wire_mode,
                    WireMode::Visible,
                    "Visible surface (hide occluded edges)",
                )
                .customize(Action::WireVisible);
                ui.radio_value(
                    &mut self.wire_mode,
                    WireMode::Front,
                    "Front facing (show through submodels)",
                )
                .customize(Action::WireFront);
                ui.radio_value(
                    &mut self.wire_mode,
                    WireMode::Transparent,
                    "Transparent (all edges)",
                )
                .customize(Action::WireTransparent);
                design::checkbox(ui, &mut self.wire_triangles, "Show triangle diagonals")
                    .customize(Action::WireTriangles);
            }
            BuiltinMenu::Symmetry => {
                self.mirror_controls(ui, document, commands);
                ui.separator();
                ui.strong("Brush symmetry");
                let mut symmetry = document.symmetry().clone();
                design::checkbox(ui, &mut symmetry.enabled, "Enable symmetry")
                    .customize(Action::Symmetry);

                ui.label("Mirror planes");
                ui.horizontal(|ui| {
                    for (i, label) in ["X", "Y", "Z"].iter().enumerate() {
                        design::checkbox(ui, &mut symmetry.mirror[i], *label);
                    }
                });
                design::checkbox(ui, &mut symmetry.radial, "Radial symmetry");
                ui.add_enabled_ui(symmetry.radial, |ui| {
                    egui::ComboBox::from_label("Radial axis")
                        .selected_text(format!("{:?}", symmetry.radial_axis))
                        .show_ui(ui, |ui| {
                            for axis in Axis::ALL {
                                ui.selectable_value(
                                    &mut symmetry.radial_axis,
                                    axis,
                                    format!("{axis:?}"),
                                );
                            }
                        });
                    ui.add(egui::Slider::new(&mut symmetry.radial_count, 2..=16).text("Repeats"));
                });
                ui.separator();
                ui.label("Symmetry center (object coordinates)");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut symmetry.center.0)
                            .speed(0.01)
                            .range(-1_000_000. ..=1_000_000.)
                            .prefix("X "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut symmetry.center.1)
                            .speed(0.01)
                            .range(-1_000_000. ..=1_000_000.)
                            .prefix("Y "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut symmetry.center.2)
                            .speed(0.01)
                            .range(-1_000_000. ..=1_000_000.)
                            .prefix("Z "),
                    );
                });
                if ui
                    .add(design::button(ui, Glyph::Transform, "Center on origin"))
                    .customize(Action::CenterSymmetry)
                    .clicked()
                {
                    symmetry.center = crate::sculpt::Vec3::default();
                }
                design::checkbox(ui, &mut self.show_symmetry_guides, "Show symmetry lines")
                    .customize(Action::Guides);
                ui.add(egui::Slider::new(&mut self.guide_opacity, 0.1..=1.).text("Guide opacity"));
                ui.label("Mirror planes and radial repeats can be combined.");

                if symmetry != *document.symmetry() {
                    commands.push(Command::SetSymmetry(symmetry));
                }
            }
            BuiltinMenu::Mask => {
                let mut threshold = document
                    .model(document.active_model_index())
                    .unwrap()
                    .metadata
                    .mask_threshold;
                if search::setting_response(ui.add_enabled(!self.mesh_busy, egui::Slider::new(&mut threshold, 0. ..=1.).text("Selection threshold").custom_formatter(|v,_| format!("{:.0}%",v*100.)).custom_parser(|text| text.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v|v/100.))), "Selection threshold").on_hover_text("Minimum vertex mask value for grouping, splitting, deletion and extraction. Zero-valued vertices are always excluded. Complete faces must meet the threshold at every corner.").changed() { commands.push(Command::MaskThreshold(threshold)); }
                ui.weak(format!(
                    "{} triangles meet the threshold at every corner.",
                    document.masked_face_count()
                ));
                ui.horizontal_wrapped(|ui| {
                    self.toolbar_action(
                        ui,
                        Glyph::Layers,
                        "Split masked",
                        Action::SplitMasked,
                        document,
                        commands,
                    );
                    self.toolbar_action(
                        ui,
                        Glyph::Delete,
                        "Delete masked",
                        Action::DeleteMasked,
                        document,
                        commands,
                    );
                });
                ui.add_enabled_ui(!self.mesh_busy && document.primitive().is_none(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(design::button(ui, Glyph::Mask, "Clear mask")).customize(Action::ClearMask).clicked() { commands.push(Command::ClearMask); }
                        if ui.add(design::button(ui, Glyph::Restore, "Invert mask")).on_hover_text("Swap masked and unmasked areas, preserving soft mask values on every subdivision level.").customize(Action::InvertMask).clicked() { commands.push(Command::InvertMask); }
                    });
                });
                if let Some(reason) = self.action_unavailable(&Action::SplitMasked, document) {
                    ui.weak(reason);
                }
                ui.separator();
                self.temporary_mask_controls(ui, document, commands);
                ui.add_enabled_ui(!self.mesh_busy && document.primitive().is_none(), |ui| {
                        ui.strong("Mask through");
                        if ui.add_enabled(document.active_visible(), egui::Button::new("Line").selected(matches!(self.selection_tool, Some(crate::viewport::SelectionTool::MaskLine { .. })))).on_hover_text("Draw a dividing line from empty space. Add or erase masking on one side, front to back; never cuts geometry.").customize(Action::MaskLine).clicked() {
                            commands.push(Command::Action(Action::MaskLine));
                            if popup { ui.close_kind(egui::UiKind::Menu); }
                        }
                        if ui.add_enabled(document.active_visible(), egui::Button::new("Mask lasso").selected(self.selection_tool == Some(crate::viewport::SelectionTool::MaskLasso))).on_hover_text("Drag to add masking; Alt to erase. Selects vertices through all depths. Hidden faces and their boundary vertices are protected.").customize(Action::MaskLasso).clicked() {
                            commands.push(Command::Action(Action::MaskLasso));
                            if popup { ui.close_kind(egui::UiKind::Menu); }
                        }
                        ui.horizontal(|ui| {
                            if ui.add(design::button(ui, Glyph::Plus, "Expand mask")).on_hover_text("Spread soft mask values by one mesh edge per click.").customize(Action::ExpandMask).clicked() { commands.push(Command::GrowMask(true)); }
                            if ui.add(design::button(ui, Glyph::Minus, "Contract mask")).on_hover_text("Tighten the mask by one mesh edge per click.").customize(Action::ContractMask).clicked() { commands.push(Command::GrowMask(false)); }
                        });
                        let mut intensity = document.mask_peak();
                        ui.horizontal(|ui| {
                            if ui.add_enabled(document.active_visible(), egui::Button::new("Blur mask")).on_hover_text("Soften the mask by one mesh-edge ring on every subdivision level, including hidden faces. Geometry and saved vertex group weights stay unchanged.").customize(Action::BlurMask).clicked() { commands.push(Command::BlurMask); }
                            if ui.add_enabled(document.active_visible(), egui::Button::new("Sharpen mask")).on_hover_text("Tighten soft mask transitions around 50% on every subdivision level, including hidden faces. Geometry and saved vertex group weights stay unchanged.").customize(Action::SharpenMask).clicked() { commands.push(Command::SharpenMask); }
                        });
                        if search::setting_response(ui.add(egui::Slider::new(&mut intensity, 0. ..=1.).text("Mask intensity").custom_formatter(|v,_| format!("{:.0}%",v*100.)).custom_parser(|text| text.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v|v/100.))), "Mask intensity").on_hover_text("Scale the mask on every subdivision level while preserving its soft falloff. Stored group weights stay unchanged.").changed() { commands.push(Command::MaskIntensity(intensity)); }
                    });
            }
            BuiltinMenu::View => {
                if ui
                    .button("Saved cameras…")
                    .customize(Action::SavedCameras)
                    .clicked()
                {
                    commands.push(Command::Action(Action::SavedCameras));
                    if popup {
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
                if ui
                    .button("Reset roll")
                    .customize(Action::ResetRoll)
                    .on_hover_text(
                        "Straighten the view without changing direction, pan, zoom or projection",
                    )
                    .clicked()
                {
                    commands.push(Command::Action(Action::ResetRoll));
                }
                ui.separator();
                let mut perspective = camera.perspective;
                if design::checkbox(ui, &mut perspective, "Perspective view")
                    .customize(Action::Perspective)
                    .on_hover_text("Show depth and foreshortening. Turn off for orthographic comparisons against drawings.")
                    .changed() {
                    commands.push(Command::SetPerspective(perspective));
                }
                if perspective {
                    let mut degrees = camera.field_of_view;
                    if ui.add(egui::Slider::new(&mut degrees, 20. ..=75.).text("Field of view").suffix("°"))
                        .on_hover_text("Wider angles emphasize depth; narrower angles flatten proportions. Preserves the apparent size of the visible models.")
                        .changed() {
                        commands.push(Command::SetFieldOfView(degrees));
                    }
                }
                ui.separator();
                egui::CollapsingHeader::new("Lighting")
                    .open(search::requested_section(ui.ctx(), "viewport_lighting"))
                    .show(ui, |ui| self.preferences.lighting.controls(ui, *camera));
                ui.separator();
                design::checkbox(ui, &mut self.preferences.keep_inactive_levels, "Keep inactive subdivision levels")
                    .on_hover_text("Show each submodel at its current level after switching. Turn off to use a lighter preview for unpainted models.");
                design::checkbox(
                    ui,
                    if self.render_scene.enabled {
                        &mut self.render_scene.options.flat
                    } else {
                        &mut self.flat_shading
                    },
                    "Flat shading",
                )
                .customize(Action::FlatShading)
                .on_hover_text(
                    "Light each triangle using its face normal. Turn off for smooth shading.",
                );
                design::checkbox(
                    ui,
                    if self.render_scene.enabled {
                        &mut self.render_scene.options.faces
                    } else {
                        &mut self.show_polygroups
                    },
                    if self.render_scene.enabled {
                        "Show face group colors"
                    } else {
                        "Show vertex group colors"
                    },
                )
                .customize(Action::PolygroupColors);
                design::checkbox(ui, &mut self.show_backfaces, "Faint back-facing surfaces").customize(Action::Backfaces).on_hover_text("Show the reverse side of open surfaces translucently. Front-facing surfaces stay solid.");
                if self.show_backfaces {
                    ui.add(
                        egui::Slider::new(&mut self.backface_opacity, 0.02..=0.5)
                            .text("Back-face opacity")
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.))
                            .custom_parser(|text| {
                                text.trim()
                                    .trim_end_matches('%')
                                    .trim()
                                    .parse::<f64>()
                                    .ok()
                                    .map(|v| v / 100.)
                            }),
                    );
                }
                ui.separator();
                if ui
                    .add(design::button(ui, Glyph::Plus, "Zoom in"))
                    .customize(Action::ZoomIn)
                    .clicked()
                {
                    commands.push(Command::ZoomIn);
                }
                if ui
                    .add(design::button(ui, Glyph::Minus, "Zoom out"))
                    .customize(Action::ZoomOut)
                    .clicked()
                {
                    commands.push(Command::ZoomOut);
                }
                let mut value = camera.zoom;
                ui.add(
                    egui::Slider::new(&mut value, Camera::MIN_ZOOM..=8.)
                        .logarithmic(true)
                        .text("Zoom")
                        .custom_formatter(|value, _| format!("{:.0}%", value * 100.))
                        .custom_parser(|text| {
                            text.trim()
                                .trim_end_matches('%')
                                .trim()
                                .parse::<f64>()
                                .ok()
                                .map(|percent| percent / 100.)
                        }),
                );
                if value != camera.zoom {
                    commands.push(Command::SetZoom(value));
                }
                if ui
                    .add(design::button(ui, Glyph::Restore, "Reset zoom to 100%"))
                    .customize(Action::ResetZoom)
                    .clicked()
                {
                    commands.push(Command::SetZoom(1.));
                }
                if ui
                    .add(design::button(ui, Glyph::Restore, "Reset view"))
                    .customize(Action::ResetView)
                    .clicked()
                {
                    commands.push(Command::ResetView);
                }
            }
        }
    }
}

impl UiState {
    pub(super) fn slice_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        commands: &mut Vec<Command>,
    ) {
        ui.add_enabled_ui(
            !self.mesh_busy && self.pending.is_none() && document.primitive().is_none(),
            |ui| {
                if ui
                    .selectable_label(
                        self.slice_active,
                        if self.slice_active {
                            "Done slicing"
                        } else {
                            "Start slicing"
                        },
                    )
                    .customize(Action::Slice)
                    .clicked()
                {
                    commands.push(Command::SliceTool(!self.slice_active));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.slice_path_mode, false, "Line");
                    ui.selectable_value(&mut self.slice_path_mode, true, "Path");
                    for mode in crate::sculpt::SliceMode::ALL {
                        ui.selectable_value(&mut self.slice_options.mode, mode, mode.label());
                    }
                });
                if self.slice_options.mode != crate::sculpt::SliceMode::Polygroups {
                    search::setting_response(design::checkbox(ui, &mut self.slice_options.cap, "Cap cuts"), "Cap cuts").on_hover_text(
                        "Close the cut with flat faces; requires a closed source surface",
                    );
                }
                if self.slice_options.mode == crate::sculpt::SliceMode::Trim {
                    search::setting_response(design::checkbox(ui, &mut self.slice_options.flip, "Flip kept side"), "Flip kept side");
                }
                ui.label("Active model · through all depths · resets subdivision levels");
                ui.separator();
                if ui.button("Mask through · Line").on_hover_text("Switch to non-destructive line masking. Keeps geometry and subdivision levels.").customize(Action::MaskLine).clicked() {
                    commands.push(Command::Action(Action::MaskLine));
                    ui.close_kind(egui::UiKind::Menu);
                }
                ui.label("Mask only · preserves geometry and subdivision levels");
            },
        );
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
#[test]
fn primitive_menu_stays_open_until_tile_choice() {
    let mut state = UiState::default();
    let ctx = egui::Context::default();
    let document = Document::default();
    let mut commands = Vec::new();
    let mut target = egui::Pos2::ZERO;
    for step in 0..12 {
        let events = match step % 4 {
            press @ (2 | 3) => vec![
                egui::Event::PointerMoved(target),
                egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: press == 2,
                    modifiers: Default::default(),
                },
            ],
            _ => vec![],
        };
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900., 800.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::TopBottomPanel::top("tools").show(ctx, |ui| {
                    egui::MenuBar::new().ui(ui, |ui| {
                        state.builtin_menu(
                            ui,
                            BuiltinMenu::Primitive,
                            &document,
                            &crate::camera::Camera::default(),
                            &mut commands,
                        );
                    });
                });
            },
        );
        if step % 4 == 1 {
            let label = [BuiltinMenu::Primitive.label(), "Forms", "Lathe"][step / 4];
            target = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .expect(label);
        }
    }
    assert!(
        matches!(&commands[..],[Command::RequestShape(p)] if p.kind==crate::sculpt::PrimitiveKind::Lathe)
    );
}

#[cfg(all(test, not(feature = "focused-retopology")))]
#[test]
fn dropdown_grip_resizes_without_closing() {
    let ctx = egui::Context::default();
    let frame = |events| {
        let mut button = egui::Pos2::ZERO;
        let mut grip = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900., 700.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    button = ui
                        .menu_button("Tools", |ui| {
                            grip = Some(ui.make_persistent_id("body").with("grip"));
                            menu_body(ui, "body", 100., false, |ui| {
                                for _ in 0..8 {
                                    ui.label("Modeling tools");
                                }
                            });
                        })
                        .response
                        .rect
                        .center();
                });
            },
        );
        (
            button,
            grip.and_then(|id| ctx.read_response(id))
                .map(|r| r.rect.center()),
        )
    };
    let click = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let button = frame(vec![]).0;
    frame(click(button, true));
    frame(click(button, false));
    frame(vec![]);
    let start = frame(vec![]).1.unwrap();
    let end = start + egui::vec2(120., 90.);
    frame(click(start, true));
    frame(vec![egui::Event::PointerMoved(end)]);
    frame(click(end, false));
    let after = frame(vec![]).1.unwrap();
    assert!(
        after.x > start.x + 80. && after.y > start.y + 60.,
        "{start:?} -> {after:?}"
    );
    frame(click(after, true));
    frame(vec![egui::Event::PointerMoved(start)]);
    frame(click(start, false));
    let smaller = frame(vec![]).1.unwrap();
    assert!(smaller.x < after.x - 30. && smaller.y < after.y - 50.);
}
