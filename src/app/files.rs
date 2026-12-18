//! File operations and unsaved-change decisions.
use super::{
    native_project_dialog::{self, Purpose},
    *,
};
use crate::command::AssetKind;
use std::{
    path::{Path, PathBuf},
    sync::mpsc::TryRecvError,
};

impl App {
    pub(super) fn browse_project(&mut self, save: bool, resume_pending: bool, ctx: &egui::Context) {
        let initial = if resume_pending {
            self.ui.pending_save_path.clone()
        } else {
            self.ui.path.clone()
        };
        if self.use_native_project_dialogs {
            let path = std::env::current_dir()
                .unwrap_or_else(|_| ".".into())
                .join(&initial);
            self.prepare_file_picker(&path, save, resume_pending, None);
            self.start_native_file_picker(path, Purpose::Project { save }, ctx);
        } else {
            self.browse_files(initial, save, resume_pending, None);
        }
    }

    fn start_native_file_picker(&mut self, path: PathBuf, purpose: Purpose, ctx: &egui::Context) {
        match native_project_dialog::spawn(path, purpose, ctx.clone()) {
            Ok(receiver) => {
                self.native_project_dialog = Some(receiver);
                self.ui.file_picker.as_mut().unwrap().native_waiting = true;
            }
            Err(error) => self.native_project_failed(error),
        }
    }

    pub(super) fn poll_native_project_dialog(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.native_project_dialog else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("System file chooser ended unexpectedly.".into())
            }
        };
        self.native_project_dialog = None;

        let Some(picker) = self
            .ui
            .file_picker
            .as_mut()
            .filter(|picker| picker.native_waiting)
        else {
            return; // A dismissed/replaced request can no longer change the document.
        };
        picker.native_waiting = false;
        match result {
            Ok(None) => {
                self.ui.file_picker = None;
                self.viewport.wait_for_release();
            }
            Ok(Some(path)) => {
                if let Some(parent) = path.parent() {
                    picker.directory = parent.to_path_buf();
                    picker.location = parent.to_string_lossy().into_owned();
                }
                picker.filename = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                if let Some(asset) = picker.asset {
                    self.accept_asset_file(asset, path);
                } else {
                    self.accept_project_path(path, false, ctx);
                }

                // If there is more to resolve (overwrite, failed write, invalid
                // path), populate the in-app chooser so retry is available.
                if let Some(picker) = &self.ui.file_picker {
                    let location = picker.location.clone();
                    let error = picker.error.clone();
                    let overwrite = picker.overwrite.clone();
                    self.navigate_project_files(&location);
                    let picker = self.ui.file_picker.as_mut().unwrap();
                    picker.overwrite = overwrite;
                    if !error.is_empty() {
                        picker.error = error;
                    }
                }
            }
            Err(error) => {
                self.native_project_failed(error);
                self.viewport.wait_for_release();
            }
        }
    }

    fn native_project_failed(&mut self, error: String) {
        let Some(picker) = &self.ui.file_picker else {
            return;
        };
        let location = picker.location.clone();
        self.navigate_project_files(&location);
        self.ui.file_picker.as_mut().unwrap().error =
            format!("{error} Using SketchOtter’s file chooser instead.");
    }

    pub(super) fn browse_asset(
        &mut self,
        asset: AssetKind,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        let initial = self.ui.asset_path_mut(asset).clone();
        if asset == AssetKind::Reference {
            if self.document.references().len() >= crate::reference::MAX_REFERENCES {
                return Err("Keep up to 8 reference images per project".into());
            }
            if self.use_native_project_dialogs {
                let start = if !initial.is_empty() {
                    PathBuf::from(initial)
                } else {
                    let project = Path::new(self.document.current_path());
                    let home = std::env::var_os("HOME")
                        .or_else(|| std::env::var_os("USERPROFILE"))
                        .map(PathBuf::from);
                    project
                        .parent()
                        .filter(|path| path.is_dir())
                        .map(Path::to_path_buf)
                        .or_else(|| {
                            home.as_ref()
                                .map(|path| path.join("Pictures"))
                                .filter(|path| path.is_dir())
                        })
                        .or(home)
                        .unwrap_or_else(|| ".".into())
                };
                let path = std::env::current_dir()
                    .unwrap_or_else(|_| ".".into())
                    .join(start);
                self.prepare_file_picker(&path, false, false, Some(asset));
                self.start_native_file_picker(path, Purpose::Reference, ctx);
                return Ok(());
            }
        }
        self.browse_files(initial, false, false, Some(asset));
        Ok(())
    }

    pub(super) fn browse_files(
        &mut self,
        initial: String,
        save: bool,
        resume_pending: bool,
        asset: Option<AssetKind>,
    ) {
        let path = PathBuf::from(initial);
        self.prepare_file_picker(&path, save, resume_pending, asset);
        let location = self.ui.file_picker.as_ref().unwrap().location.clone();
        self.navigate_project_files(&location);
    }

    fn prepare_file_picker(
        &mut self,
        path: &Path,
        save: bool,
        resume_pending: bool,
        asset: Option<AssetKind>,
    ) {
        self.native_project_dialog = None;
        if asset != Some(AssetKind::Reference) {
            self.cancel_mesh_job();
            self.viewport.cancel(&mut self.document);
        }
        let directory = if path.is_dir() {
            path
        } else {
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        };
        let filename = if path.is_dir() {
            String::new()
        } else {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        self.ui.file_picker = Some(crate::ui::FilePicker {
            asset,
            export: None,
            include_lights: false,
            save,
            resume_pending,
            native_waiting: false,
            directory: std::env::current_dir().unwrap_or_else(|_| ".".into()),
            location: directory.to_string_lossy().into_owned(),
            filename,
            entries: Vec::new(),
            error: String::new(),
            overwrite: None,
        });
    }

    pub(super) fn navigate_project_files(&mut self, location: &str) {
        let Some(picker) = &mut self.ui.file_picker else {
            return;
        };
        let path = if location == "~" {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| picker.directory.clone())
        } else {
            picker.directory.join(location)
        };
        let result = (|| -> Result<_, std::io::Error> {
            let directory = path.canonicalize()?;
            let mut entries = Vec::new();
            for entry in std::fs::read_dir(&directory)? {
                let entry = entry?;
                let Ok(metadata) = std::fs::metadata(entry.path()) else {
                    continue;
                };
                if !metadata.is_file() && !metadata.is_dir() {
                    continue;
                }
                if metadata.is_file()
                    && picker
                        .asset
                        .is_some_and(|asset| !asset.accepts(&entry.path()))
                {
                    continue;
                }
                entries.push(crate::ui::FileEntry {
                    path: entry.path(),
                    name: entry.file_name().to_string_lossy().into_owned(),
                    directory: metadata.is_dir(),
                });
            }
            entries.sort_by_key(|e| (!e.directory, e.name.to_lowercase()));
            Ok((directory, entries))
        })();
        match result {
            Ok((directory, entries)) => {
                picker.location = directory.to_string_lossy().into_owned();
                picker.directory = directory;
                picker.entries = entries;
                picker.overwrite = None;
                picker.error.clear();
            }
            Err(error) => picker.error = format!("Cannot open folder {}: {error}", path.display()),
        }
    }
    pub(super) fn accept_project_file(&mut self, overwrite: bool, ctx: &egui::Context) {
        let Some(picker) = &mut self.ui.file_picker else {
            return;
        };
        if picker.native_waiting {
            return;
        }
        if picker.filename.trim().is_empty() && !(overwrite && picker.overwrite.is_some()) {
            picker.error = "Enter a file name first".into();
            return;
        }
        let mut path = if overwrite {
            picker
                .overwrite
                .clone()
                .unwrap_or_else(|| picker.directory.join(picker.filename.trim()))
        } else {
            picker.directory.join(picker.filename.trim())
        };
        if path.is_dir() {
            self.navigate_project_files(&path.to_string_lossy());
            return;
        }
        if let Some(format) = picker.export {
            if path.extension().is_none() {
                path.set_extension(format.extension());
            }
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_none_or(|e| !e.eq_ignore_ascii_case(format.extension()))
            {
                picker.error = format!("Choose a .{} file name", format.extension());
                return;
            }
            if path.exists() && !(overwrite && picker.overwrite.as_ref() == Some(&path)) {
                picker.overwrite = Some(path);
                return;
            }
            let include_lights = picker.include_lights;
            match self.start_export(path, format, include_lights) {
                Ok(()) => self.ui.file_picker = None,
                Err(error) => self.ui.file_picker.as_mut().unwrap().error = error,
            }
            self.viewport.wait_for_release();
            return;
        }
        if let Some(asset) = picker.asset {
            self.accept_asset_file(asset, path);
            return;
        }
        self.accept_project_path(path, overwrite, ctx);
    }

    fn accept_asset_file(&mut self, asset: AssetKind, path: PathBuf) {
        let result = if !path.is_file() {
            Err("Choose an existing file".into())
        } else if !asset.accepts(&path) {
            Err(format!("Choose {}", asset.filter_label()))
        } else if asset == AssetKind::Reference {
            // Keep the exact filesystem path returned by the system dialog.
            let remembered = path.to_string_lossy().into_owned();
            self.add_reference(egui::DroppedFile {
                path: Some(path),
                ..Default::default()
            })
            .map(|()| self.ui.reference_path = remembered)
        } else {
            // Alpha success opens its private preview; it does not apply it.
            self.import_asset(asset, path.to_string_lossy().into_owned())
        };
        match result {
            Ok(()) => self.ui.file_picker = None,
            Err(error) => self.ui.file_picker.as_mut().unwrap().error = error,
        }
        self.viewport.wait_for_release();
    }

    fn accept_project_path(&mut self, mut path: PathBuf, overwrite: bool, ctx: &egui::Context) {
        let Some(picker) = self.ui.file_picker.as_mut() else {
            return;
        };
        if picker.save && path.extension().is_none() {
            path.set_extension("clay");
        }
        let save = picker.save;
        let resume_pending = picker.resume_pending;
        let Some(path_text) = path.to_str() else {
            picker.error = "Choose a project path with valid Unicode characters.".into();
            self.viewport.wait_for_release();
            return;
        };
        if save {
            if resume_pending
                && matches!(&self.ui.pending, Some(PendingAction::Open(target)) if persistence::same_path(path_text, target))
            {
                picker.error =
                    "Choose a different save path to avoid overwriting the project you are opening"
                        .into();
                return;
            }
            if path.exists() && !(overwrite && picker.overwrite.as_ref() == Some(&path)) {
                picker.overwrite = Some(path);
                return;
            }
            if !self.save_to(path_text) {
                let picker = self.ui.file_picker.as_mut().unwrap();
                picker.overwrite = None;
                picker.error = self.ui.status.clone();
                return;
            }
            self.ui.file_picker = None;
            if resume_pending && let Some(action) = self.ui.pending.take() {
                self.execute_pending(action, ctx);
            }
        } else if !path.is_file() {
            picker.error = "Choose an existing project file".into();
        } else {
            self.ui.file_picker = None;
            self.request(PendingAction::Open(path_text.to_owned()), ctx);
        }
        self.viewport.wait_for_release();
    }
    pub(super) fn import_asset(&mut self, asset: AssetKind, path: String) -> Result<(), String> {
        match asset {
            AssetKind::PaintWorking => self.texture_command(
                crate::app::textures::TextureCommand::Relink(self.ui.uv.channel, path.clone()),
            )?,
            AssetKind::Texture => {
                let texture =
                    persistence::texture::load(&path, crate::sculpt::texture::Channel::Color)?;
                let id = texture.id;
                self.document.save_texture_asset(texture)?;
                self.ui.uv.select_asset(&self.document, id);
                self.ui.status =
                    "Imported image into the library. Assign to a model to paint.".into();
            }
            AssetKind::ReplaceTexture(id) => {
                let old = self
                    .document
                    .texture_asset(id)
                    .ok_or("Image no longer exists")?;
                if !old.is_paintable() {
                    return Err("Saved baked maps keep their reviewed pixels. Add a new bake or import a separate image instead.".into());
                }
                let mut texture = persistence::texture::load(&path, old.channel)?;
                if old.pixels.precision() == crate::sculpt::texture::Precision::Float32
                    && texture.pixels.precision() != crate::sculpt::texture::Precision::Float32
                {
                    return Err("Use an EXR replacement to preserve float precision. Import integer images as a separate asset.".into());
                }
                texture.id = id;
                texture.name = old.name.clone();
                self.document.save_texture_asset(texture)?;
                self.ui.status =
                    "Replaced image in all shared uses. Undo restores the original pixels.".into();
            }
            AssetKind::Reference => self.add_reference(egui::DroppedFile {
                path: Some(path.clone().into()),
                ..Default::default()
            })?,
            AssetKind::TubeSilhouette(tube) => {
                let alpha = persistence::load_tube_silhouette(&path)?;
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                self.select_tube_silhouette(tube, &name, &alpha)?;
            }
            AssetKind::Alpha => {
                let image = persistence::load_alpha(&path)?;
                self.viewport.cancel(&mut self.document);
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.ui.alphas.edit(
                    None,
                    crate::sculpt::alpha::Asset {
                        name,
                        category: String::new(),
                        image,
                    },
                );
            }
            AssetKind::Obj => self.start_mesh_job(Operation::ImportObj(path.clone()))?,
            AssetKind::Brush => {
                let brush = persistence::load_brush(&path)?;
                let (added, updated, index) = self.document.import_brushes(vec![brush])?;
                if let Some(index) = index {
                    self.ui.select_brush(index, &self.document);
                }
                self.ui.status = format!("Imported brush: {added} added, {updated} updated");
            }
            AssetKind::BrushLibrary => {
                let brushes = persistence::load_brush_library(&path)?;
                let (added, updated, _) = self.document.import_brushes(brushes)?;
                self.ui.status = format!("Imported library: {added} added, {updated} updated");
            }
        }
        *self.ui.asset_path_mut(asset) = path;
        Ok(())
    }
    pub(super) fn save_to(&mut self, path: &str) -> bool {
        match self
            .remember_object_options()
            .and_then(|()| persistence::save_project(path, &self.document.project()))
        {
            Ok(()) => {
                self.document.mark_saved(path);
                self.ui.path = path.into();
                self.retire_recovery();
                self.ui.status = format!("Saved {path}");
                true
            }
            Err(error) => {
                self.ui.status = error;
                false
            }
        }
    }
    pub(super) fn request(&mut self, action: PendingAction, ctx: &egui::Context) {
        // File/close confirmation takes precedence over a staged topology bake.
        self.pending_native_layer_bake = None;
        if self.ui.fusion.open {
            self.cancel_fusion();
        }
        self.native_project_dialog = None;
        self.ui.file_picker = None;
        self.cancel_mesh_job();
        self.viewport.cancel(&mut self.document);
        if self.document.is_dirty() {
            self.ui.pending_save_path = self.document.current_path().into();
            self.ui.pending = Some(action);
        } else {
            self.execute_pending(action, ctx);
        }
    }
    pub(super) fn execute_pending(&mut self, action: PendingAction, ctx: &egui::Context) {
        self.ui.arrange_references = false;
        self.ui.selected_reference = 0;
        self.ui.cameras = Default::default();
        match action {
            PendingAction::New => {
                self.document.new_sphere();
                self.reset_detail_bake_scene_inputs();
                self.viewport.object_brush = None;
                self.ui.instances = Default::default();
                if self.ui.boolean_enabled {
                    self.toggle_boolean_preview();
                }
                self.ui.path = self.document.current_path().into();
                self.retire_recovery();
                self.ui.status = "New sphere".into();
            }
            PendingAction::Open(path) => {
                let result = persistence::load_project(&path)
                    .and_then(|project| self.document.replace_project(project, &path));
                match result {
                    Ok(()) => {
                        self.reset_detail_bake_scene_inputs();
                        self.viewport.object_brush = None;
                        self.ui.instances = Default::default();
                        if self.ui.boolean_enabled {
                            self.toggle_boolean_preview();
                        }
                        self.ui.path = path.clone();
                        self.retire_recovery();
                        self.ui.selected = 0;
                        self.ui.status = format!("Opened {path}");
                    }
                    Err(error) => self.ui.status = error,
                }
            }
            PendingAction::Recover(entry) => {
                if let Err(error) = self.restore_recovery(entry) {
                    self.ui.status = format!("Could not recover project: {error}");
                    self.recovery_error = Some(error);
                    self.ui.recovery_open = true;
                } else {
                    self.reset_detail_bake_scene_inputs();
                }
            }
            PendingAction::Quit => {
                self.retire_recovery();
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

#[cfg(test)]
mod native_tests;
