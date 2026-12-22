//! Validate live and saved layouts with the same rules before use or storage.
use super::{Action, CustomMenu, Dock, Key, Preferences, Tool, viewport_controls};

impl Preferences {
    pub fn validate(&self) -> Result<(), String> {
        self.detail_bake.validate()?;
        self.mesh_capacity.validate()?;
        self.touch.validate()?;
        self.materials.validate()?;
        self.lighting.validate()?;
        self.mask_hold.validate()?;
        self.visibility_hold.validate()?;
        if self.modeling_presets.len() > 128 || self.next_modeling_preset_id == 0 {
            return Err("Invalid modeling preset library".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for preset in &self.modeling_presets {
            if preset.id == 0
                || preset.id >= self.next_modeling_preset_id
                || !ids.insert(preset.id)
                || preset.name.trim().is_empty()
                || preset.name.len() > 128
            {
                return Err("Invalid modeling preset".into());
            }
            preset.options.validate()?;
        }
        if self.version != 1 {
            return Err("Unsupported preferences version".into());
        }
        if self.bindings.len() < Action::ALL.len() || self.panels.len() != Tool::ALL.len() {
            return Err("Incomplete preferences".into());
        }
        for action in Action::ALL {
            if self.bindings.iter().filter(|(a, _)| a == action).count() != 1 {
                return Err("Duplicate or missing key action".into());
            }
        }
        for tool in Tool::ALL {
            if self.panels.iter().filter(|p| p.tool == tool).count() != 1 {
                return Err("Duplicate or missing tool panel".into());
            }
        }
        self.recovery.validate()?;
        self.history_retention.validate()?;
        self.appearance.validate()?;
        if self
            .active_workspace
            .is_some_and(|index| index >= self.workspaces.len())
        {
            return Err("Unknown active workspace".into());
        }
        if let Some((_, position)) = self.quick_panel
            && position
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 100_000.)
        {
            return Err("Invalid quick menu position".into());
        }
        validate_menus(&self.menus)?;
        viewport_controls::validate(&self.viewport_controls)?;
        for (index, pinned) in self.pinned_menus.iter().enumerate() {
            if self.pinned_menus[..index]
                .iter()
                .any(|p| p.menu == pinned.menu)
                || pinned
                    .position
                    .iter()
                    .any(|p| !p.is_finite() || p.abs() > 100_000.)
            {
                return Err("Invalid pinned menu position or duplicate menu".into());
            }
        }
        for (index, section) in self.menu_sections.iter().enumerate() {
            if !matches!(section.dock, Dock::Left | Dock::Right)
                || self.menu_sections[..index]
                    .iter()
                    .any(|s| s.menu == section.menu)
                || self.pinned_menus.iter().any(|p| p.menu == section.menu)
            {
                return Err("Invalid or duplicate sidebar menu".into());
            }
        }
        for (index, section) in self.sidebar_order.iter().enumerate() {
            if self.sidebar_order[..index].contains(section) {
                return Err("Duplicate sidebar section order".into());
            }
        }
        for workspace in self.workspaces.iter().chain(&self.default_workspace).chain(
            self.paint_workspace_backup
                .iter()
                .map(|(workspace, _)| workspace),
        ) {
            let prefs = Self {
                panels: workspace.panels.clone(),
                menus: workspace.menus.clone(),
                viewport_controls: workspace.viewport_controls.clone(),
                viewport_controls_auto_layout: workspace.viewport_controls_auto_layout,
                pinned_menus: workspace.pinned_menus.clone(),
                quick_panel: workspace.quick_panel,
                menu_sections: workspace.menu_sections.clone(),
                sidebar_order: workspace.sidebar_order.clone(),
                left_width: workspace.left_width,
                right_width: workspace.right_width,
                shelf_sizes: workspace.shelf_sizes,
                appearance: workspace.appearance.clone(),
                ..Self::default()
            };
            prefs.validate()?;
        }
        for (i, (action, binding)) in self.bindings.iter().enumerate() {
            if self.bindings[..i].iter().any(|(a, _)| a == action) {
                return Err("Duplicate key action".into());
            }
            if let Some(b) = binding {
                if Key::from_name(&b.key).is_none() || b.key == "Escape" {
                    return Err("Unknown key".into());
                }
                if self.bindings[..i]
                    .iter()
                    .any(|(_, other)| other.as_ref() == Some(b))
                {
                    return Err("Duplicate keyboard shortcut".into());
                }
            }
        }
        if self
            .shelf_sizes
            .iter()
            .any(|v| !v.is_finite() || !(24. ..=800.).contains(v))
        {
            return Err("Invalid shelf size".into());
        }
        if !self.left_width.is_finite()
            || !self.right_width.is_finite()
            || !(180. ..=600.).contains(&self.left_width)
            || !(180. ..=600.).contains(&self.right_width)
            || self.panels.iter().any(|p| {
                p.position
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 100_000.)
            })
        {
            return Err("Invalid panel geometry".into());
        }
        Ok(())
    }
}

fn validate_menus(menus: &[CustomMenu]) -> Result<(), String> {
    for (i, menu) in menus.iter().enumerate() {
        if menu.id == 0
            || menus[..i].iter().any(|m| m.id == menu.id)
            || !(1..=8).contains(&menu.columns)
            || menu
                .position
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 100_000.)
        {
            return Err("Invalid custom menu layout".into());
        }
    }
    Ok(())
}
