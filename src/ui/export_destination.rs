//! Shared destination controls for assigned textures and reviewed bake maps.
use super::*;

impl UiState {
    /// Returns whether the new destination can be used. Export still checks
    /// collisions atomically when it creates the directory.
    pub(crate) fn texture_export_destination(
        &mut self,
        ui: &mut egui::Ui,
        bake: bool,
        commands: &mut Vec<Command>,
    ) -> bool {
        let busy = if bake {
            self.detail_bake.busy || self.detail_bake.exporting
        } else {
            self.uv.texture_set_busy
        };
        let path = if bake {
            &mut self.detail_bake.export_directory
        } else {
            &mut self.uv.texture_set_path
        };
        controls(ui, path, busy, bake, commands)
    }
}

pub(super) fn controls(
    ui: &mut egui::Ui,
    path: &mut String,
    busy: bool,
    bake: bool,
    commands: &mut Vec<Command>,
) -> bool {
    ui.add_enabled_ui(!busy, |ui| {
        ui.strong("Destination");
        let current = std::path::Path::new(path.trim());
        let parent = current
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        let parent = parent.to_path_buf();
        let fallback_name = current
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "textures".into());
        let id = ui.make_persistent_id(("export_folder_name", bake));
        let mut stored = ui
            .ctx()
            .data_mut(|d| d.get_temp::<(String, String)>(id))
            .unwrap_or_else(|| (path.clone(), fallback_name.clone()));
        if stored.0 != *path {
            stored = (path.clone(), fallback_name);
        }
        let mut name = stored.1;
        ui.horizontal_wrapped(|ui| {
            ui.label("Parent folder");
            ui.label(parent.display().to_string());
            if ui.button("Choose folder…").clicked() {
                commands.push(Command::BrowseTextureExportFolder(bake));
            }
        });
        ui.label("New export folder name");
        let changed = ui.text_edit_singleline(&mut name).changed();
        let valid_name = valid_folder_name(&name);
        if changed && valid_name {
            *path = parent.join(&name).to_string_lossy().into_owned();
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(id, (path.clone(), name)));
        if !valid_name {
            ui.label("Use one folder name, without slashes, . or ..");
        }
        ui.weak(
            "Creates a new folder inside the parent. Existing folders and files are preserved.",
        );
        ui.collapsing("Enter full destination path", |ui| {
            ui.text_edit_singleline(path);
        });
        if path.trim().is_empty() {
            ui.label("Choose a parent folder or enter a full destination path to continue.");
            return false;
        }
        ui.label(format!("Export to: {}", path.trim()));
        let destination = std::path::Path::new(path.trim());
        if destination.exists() {
            ui.label("This destination already exists. Choose a new export folder name.");
            return false;
        }
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        if !parent.is_dir() {
            ui.label("The parent folder does not exist. Choose an existing parent folder.");
            return false;
        }
        valid_name
    })
    .inner
}

fn valid_folder_name(name: &str) -> bool {
    !name.trim().is_empty() && name != "." && name != ".." && !name.contains(['/', '\\'])
}
