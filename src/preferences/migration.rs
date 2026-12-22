//! Upgrade deserialized preferences before validating against the current schema.
use super::{
    Action, CustomItem, Dock, Key, Modifiers, Panel, Placement, Preferences, Shortcut, Tool,
};

pub(super) fn migrate(prefs: &mut Preferences) -> Result<(), String> {
    // Reconstruct historical bindings before swapping X/Z and adding new defaults.
    migrate_paint_and_search(prefs)?;
    migrate_transform_shortcuts(prefs);
    migrate_interaction_and_add_missing_actions(prefs)?;
    // Treat the live layout and all snapshots identically, including Paint's return layout.
    let mut live = prefs.workspace(String::new());
    repair_layout(&mut live);
    prefs.apply_workspace(&live);
    let count = prefs.workspaces.len();
    prefs.active_workspace = prefs.active_workspace.filter(|i| *i < count);
    if let Some((_, active)) = &mut prefs.paint_workspace_backup {
        *active = active.filter(|i| *i < count);
    }
    for layout in prefs
        .workspaces
        .iter_mut()
        .chain(&mut prefs.default_workspace)
        .chain(prefs.paint_workspace_backup.iter_mut().map(|(w, _)| w))
    {
        repair_layout(layout);
    }
    migrate_brush_controls(prefs);
    // Only extend the old, untouched seven-icon column. An edited layout,
    // including one where the user removed Symmetry, is never auto-upgraded.
    let defaults = super::default_viewport_controls();
    let upgrade = |controls: &mut Vec<super::ViewportControl>, auto: bool| {
        if auto && controls.as_slice() == &defaults[..7] {
            controls.clone_from(&defaults);
        }
    };
    upgrade(
        &mut prefs.viewport_controls,
        prefs.viewport_controls_auto_layout,
    );
    for workspace in prefs
        .workspaces
        .iter_mut()
        .chain(&mut prefs.default_workspace)
        .chain(prefs.paint_workspace_backup.iter_mut().map(|(w, _)| w))
    {
        upgrade(
            &mut workspace.viewport_controls,
            workspace.viewport_controls_auto_layout,
        );
    }
    Ok(())
}

fn migrate_paint_and_search(prefs: &mut Preferences) -> Result<(), String> {
    if prefs.paint_shortcuts_version == 0 {
        let shortcut = Action::PolygroupColors.default_shortcut();
        if !prefs.bindings.iter().any(|(_, key)| *key == shortcut)
            && let Some((_, key)) = prefs
                .bindings
                .iter_mut()
                .find(|(a, _)| *a == Action::PolygroupColors)
            && key.is_none()
        {
            *key = shortcut;
        }
        prefs.paint_shortcuts_version = 1;
    }
    if prefs.paint_shortcuts_version < 2 {
        // Upgrade this historical default before applying the newer X/Z swap.
        let shortcut = Some(Shortcut::new(Key::Z, Modifiers::NONE));
        if !prefs.bindings.iter().any(|(_, key)| *key == shortcut)
            && let Some((_, key)) = prefs
                .bindings
                .iter_mut()
                .find(|(a, _)| *a == Action::SwapPaintColours)
            && key.is_none()
        {
            *key = shortcut;
        }
        prefs.paint_shortcuts_version = 2;
    }
    if prefs.search_shortcuts_version == 0 {
        let previous = Shortcut::new(Key::K, Modifiers::CTRL);
        let replacement = Shortcut::new(Key::F, Modifiers::CTRL);
        if prefs.shortcut(&Action::Search) == Some(&previous)
            && !prefs
                .bindings
                .iter()
                .any(|(_, key)| key.as_ref() == Some(&replacement))
        {
            prefs.bind(Action::Search, replacement)?;
        }
        // Record even a skipped migration so later deliberate Ctrl+K bindings
        // and subsequently freed Ctrl+F assignments remain the user's choice.
        prefs.search_shortcuts_version = 1;
    }
    Ok(())
}

fn migrate_transform_shortcuts(prefs: &mut Preferences) {
    // This update introduces T and moves the stock selection-menu key from W to X.
    // Explicit unbindings and non-default assignments remain intact.
    if !prefs
        .bindings
        .iter()
        .any(|(a, _)| *a == Action::UniversalTransform)
    {
        let previous = prefs
            .bindings
            .iter()
            .find(|(a, _)| *a == Action::MaskVisibilityMenu);
        let had_selection_menu = previous.is_some();
        let migrate = previous.is_none()
            || previous.is_some_and(|(_, key)| {
                key.as_ref() == Some(&Shortcut::new(Key::W, Modifiers::NONE))
            });
        if migrate {
            if prefs.shortcut(&Action::Symmetry) == Some(&Shortcut::new(Key::X, Modifiers::NONE)) {
                let replacement = Shortcut::new(Key::X, Modifiers::SHIFT);
                let free = !prefs
                    .bindings
                    .iter()
                    .any(|(_, key)| key.as_ref() == Some(&replacement));
                if let Some((_, key)) = prefs
                    .bindings
                    .iter_mut()
                    .find(|(a, _)| *a == Action::Symmetry)
                {
                    *key = free.then_some(replacement);
                }
            }
            let replacement = Shortcut::new(Key::X, Modifiers::NONE);
            let free = !prefs
                .bindings
                .iter()
                .any(|(_, key)| key.as_ref() == Some(&replacement));
            if !had_selection_menu
                && prefs.interaction_shortcuts_version == 0
                && prefs.shortcut(&Action::SwapPaintColours)
                    == Some(&Shortcut::new(Key::Z, Modifiers::NONE))
            {
                // Complete the historical pair before the X/Z migration.
                // Files without either action receive the current defaults below.
                // A custom X binding must still leave the old menu unbound.
                prefs
                    .bindings
                    .push((Action::MaskVisibilityMenu, free.then_some(replacement)));
            } else if free
                && let Some((_, key)) = prefs
                    .bindings
                    .iter_mut()
                    .find(|(a, _)| *a == Action::MaskVisibilityMenu)
            {
                *key = Some(replacement);
            }
        }
        // Restore the displaced stock wireframe key only after W is free.
        let wireframe = Shortcut::new(Key::W, Modifiers::NONE);
        if had_selection_menu
            && prefs.shortcut(&Action::Wireframe) == Some(&Shortcut::new(Key::W, Modifiers::SHIFT))
            && !prefs
                .bindings
                .iter()
                .any(|(_, key)| key.as_ref() == Some(&wireframe))
            && let Some((_, key)) = prefs
                .bindings
                .iter_mut()
                .find(|(a, _)| *a == Action::Wireframe)
        {
            *key = Some(wireframe);
        }
    }
}

fn migrate_interaction_and_add_missing_actions(prefs: &mut Preferences) -> Result<(), String> {
    if prefs.interaction_shortcuts_version == 0 {
        let x = Shortcut::new(Key::X, Modifiers::NONE);
        let z = Shortcut::new(Key::Z, Modifiers::NONE);
        // Migrate the stock pair atomically. If either was customised or
        // explicitly cleared, keep both choices and avoid creating a conflict.
        if prefs.shortcut(&Action::SwapPaintColours) == Some(&z)
            && prefs.shortcut(&Action::MaskVisibilityMenu) == Some(&x)
        {
            prefs.clear_binding(&Action::SwapPaintColours);
            prefs.clear_binding(&Action::MaskVisibilityMenu);
            prefs.bind(Action::SwapPaintColours, x)?;
            prefs.bind(Action::MaskVisibilityMenu, z)?;
        }
        prefs.interaction_shortcuts_version = 1;
    }
    // Add newly introduced actions without stealing existing shortcuts or clearing explicit unbindings.
    for action in Action::ALL.iter().cloned() {
        let mut shortcut = action.default_shortcut();
        if !prefs.bindings.iter().any(|(a, _)| *a == action) {
            if shortcut.is_some() && prefs.bindings.iter().any(|(_, b)| *b == shortcut) {
                shortcut = None;
            }
            prefs.bindings.push((action, shortcut));
        }
    }
    Ok(())
}

fn repair_layout(prefs: &mut super::Workspace) {
    fn unique<T: PartialEq>(seen: &mut Vec<T>, key: T) -> bool {
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        true
    }
    prefs.left_width = prefs.left_width.clamp(180., 600.);
    prefs.right_width = prefs.right_width.clamp(180., 600.);
    for size in &mut prefs.shelf_sizes {
        *size = size.clamp(24., 800.);
    }
    let mut tools = Vec::new();
    prefs.panels.retain(|p| unique(&mut tools, p.tool));
    let mut menus = Vec::new();
    prefs.pinned_menus.retain(|p| unique(&mut menus, p.menu));
    prefs
        .menu_sections
        .retain(|p| matches!(p.dock, Dock::Left | Dock::Right) && unique(&mut menus, p.menu));
    let mut order = Vec::new();
    prefs.sidebar_order.retain(|s| unique(&mut order, *s));
    for menu in &mut prefs.menus {
        menu.columns = menu.columns.clamp(1, 8);
    }
    for position in prefs
        .panels
        .iter_mut()
        .map(|p| &mut p.position)
        .chain(prefs.menus.iter_mut().map(|m| &mut m.position))
        .chain(prefs.pinned_menus.iter_mut().map(|p| &mut p.position))
        .chain(prefs.quick_panel.iter_mut().map(|(_, p)| p))
    {
        if position.iter().any(|v| v.abs() > 100_000.) {
            *position = [16., 16.];
        }
    }

    // Upgrade the original five-panel workspace without losing its custom layout.
    if prefs.panels.len() == 5 && !prefs.panels.iter().any(|p| p.tool == Tool::Mesh) {
        prefs.panels.push(Panel {
            tool: Tool::Mesh,
            dock: Dock::Right,
            open: true,
            position: [600., 120.],
        });
    }
    for tool in [Tool::Transform, Tool::Submodels] {
        if !prefs.panels.iter().any(|p| p.tool == tool) {
            prefs.panels.push(Panel {
                tool,
                dock: Dock::Right,
                open: true,
                position: [600., 180.],
            });
        }
    }
    for default in Preferences::default().panels {
        if !prefs.panels.iter().any(|p| p.tool == default.tool) {
            prefs.panels.push(default);
        }
    }
}

fn migrate_brush_controls(prefs: &mut Preferences) {
    if prefs.brush_controls_version == 0 {
        // A file with no menus field has already received the new default menu.
        if !prefs.menus.iter().any(|menu| {
            menu.items
                .iter()
                .any(|item| item.action == Some(Action::BrushSize))
        }) {
            prefs.add_brush_controls();
        } else if let Some(menu) = prefs
            .menus
            .iter()
            .find(|m| m.items.iter().any(|i| i.action == Some(Action::BrushSize)))
        {
            let action = Action::OpenMenu(menu.id);
            let shortcut = Shortcut::new(Key::S, Modifiers::NONE);
            if !prefs
                .bindings
                .iter()
                .any(|(a, b)| *a == action || b.as_ref() == Some(&shortcut))
            {
                prefs.bindings.push((action, Some(shortcut)));
            }
        }
        prefs.brush_controls_version = 1;
    }
    if prefs.brush_controls_version < 2 {
        for menu in prefs.menus.iter_mut().chain(
            prefs
                .workspaces
                .iter_mut()
                .chain(&mut prefs.default_workspace)
                .flat_map(|w| &mut w.menus),
        ) {
            let stock = [
                Action::BrushIcon,
                Action::BrushSize,
                Action::BrushStrength,
                Action::SurfaceFootprint,
                Action::StrokeMode,
                Action::StrokeStabilisation,
            ];
            if menu.name == "Brush controls"
                && menu.placement == Placement::Top
                && menu.items
                    == stock
                        .into_iter()
                        .map(CustomItem::action)
                        .collect::<Vec<_>>()
            {
                menu.placement = Placement::LeftPanel;
                menu.columns = 1;
                menu.collapsible = true;
            }
            if menu
                .items
                .iter()
                .any(|i| i.action == Some(Action::BrushIcon))
                && !menu
                    .items
                    .iter()
                    .any(|i| i.action == Some(Action::BrushInnerRadius))
                && let Some(index) = menu
                    .items
                    .iter()
                    .position(|i| i.action == Some(Action::BrushSize))
            {
                menu.items
                    .insert(index + 1, CustomItem::action(Action::BrushInnerRadius));
            }
        }
        prefs.brush_controls_version = 2;
    }
    if prefs.brush_controls_version < 3 {
        for menu in prefs
            .menus
            .iter_mut()
            .chain(
                prefs
                    .workspaces
                    .iter_mut()
                    .chain(&mut prefs.default_workspace)
                    .flat_map(|w| &mut w.menus),
            )
            .chain(
                prefs
                    .paint_workspace_backup
                    .iter_mut()
                    .flat_map(|(w, _)| &mut w.menus),
            )
        {
            if menu
                .items
                .iter()
                .any(|i| i.action == Some(Action::BrushIcon))
                && menu
                    .items
                    .iter()
                    .any(|i| i.action == Some(Action::BrushSize))
            {
                if menu.name == "Brush controls" {
                    menu.name = "Tool controls".into();
                }
                if !menu
                    .items
                    .iter()
                    .any(|i| i.action == Some(Action::AppearanceControls))
                {
                    menu.items
                        .insert(0, CustomItem::action(Action::AppearanceControls));
                }
            }
        }
        prefs.brush_controls_version = 3;
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
#[test]
fn viewport_symmetry_migrates_only_untouched_layouts() {
    let mut p = Preferences::default();
    p.viewport_controls.pop();
    p.save_workspace_as("Stock").unwrap();
    p.save_workspace_as("Custom").unwrap();
    p.workspaces[1].viewport_controls[0].offset[0] = 12.;
    let custom = p.workspaces[1].viewport_controls.clone();
    migrate(&mut p).unwrap();
    assert_eq!(p.viewport_controls, super::default_viewport_controls());
    assert_eq!(p.workspaces[0].viewport_controls, p.viewport_controls);
    assert_eq!(p.workspaces[1].viewport_controls, custom);
    p.viewport_controls.pop();
    p.viewport_controls_auto_layout = false;
    migrate(&mut p).unwrap();
    assert_eq!(p.viewport_controls.len(), 7);
}
