//! File chooser presentation; directory reads and writes belong to App.
use super::*;
use crate::command::{AssetKind, FileAcceptance, FileOperation, ProjectOperation};
use std::path::PathBuf;

impl AssetKind {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Texture => "Import image into texture library",
            Self::ReplaceTexture(_) => "Replace selected image and all shared uses",
            Self::PaintWorking => "Choose external paint working document",
            Self::Reference => "Add reference image",
            Self::Alpha => "Preview alpha image",
            Self::TubeSilhouette(_) => "Choose a Tube silhouette",
            Self::Obj => "Import OBJ",
            Self::Brush => "Import brush",
            Self::BrushLibrary => "Import brush library",
        }
    }
    pub(crate) fn filter_label(self) -> &'static str {
        match self {
            Self::Texture | Self::ReplaceTexture(_) => {
                "PNG / JPEG / OpenEXR (.png, .jpg, .jpeg, .exr)"
            }
            Self::PaintWorking => "Paint working files (.psd, .xcf, .png, .exr)",
            Self::Reference | Self::Alpha | Self::TubeSilhouette(_) => {
                "PNG / JPEG images (.png, .jpg, .jpeg)"
            }
            Self::Obj => "Wavefront models (.obj)",
            Self::Brush => "Brush presets (.brush.json, .json)",
            Self::BrushLibrary => "Brush libraries (.brushes.json, .json)",
        }
    }
    pub(crate) fn accepts(self, path: &std::path::Path) -> bool {
        let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
            return false;
        };
        let extensions: &[&str] = match self {
            Self::Texture | Self::ReplaceTexture(_) => &["png", "jpg", "jpeg", "exr"],
            Self::PaintWorking => &["psd", "xcf", "png", "exr"],
            Self::Reference | Self::Alpha | Self::TubeSilhouette(_) => &["png", "jpg", "jpeg"],
            Self::Obj => &["obj"],
            Self::Brush | Self::BrushLibrary => &["json"],
        };
        extensions
            .iter()
            .any(|ext| extension.eq_ignore_ascii_case(ext))
    }
}

pub(crate) struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub directory: bool,
}
pub(crate) struct FilePicker {
    pub operation: FileOperation,
    pub include_lights: bool,
    pub native_waiting: bool,
    pub directory: PathBuf,
    pub location: String,
    pub filename: String,
    pub entries: Vec<FileEntry>,
    pub error: String,
    pub overwrite: Option<PathBuf>,
}

impl FilePicker {
    pub(crate) fn confirmed(&self, acceptance: FileAcceptance, path: &std::path::Path) -> bool {
        acceptance == FileAcceptance::ConfirmOverwrite && self.overwrite.as_deref() == Some(path)
    }
}

impl UiState {
    pub(crate) fn asset_path_mut(&mut self, asset: AssetKind) -> &mut String {
        match asset {
            AssetKind::Texture | AssetKind::ReplaceTexture(_) => &mut self.uv.image_path,
            AssetKind::PaintWorking => &mut self.uv.working_path,
            AssetKind::Reference => &mut self.reference_path,
            AssetKind::Alpha | AssetKind::TubeSilhouette(_) => &mut self.alpha_path,
            AssetKind::Obj => &mut self.obj_path,
            AssetKind::Brush => &mut self.preset_path,
            AssetKind::BrushLibrary => &mut self.library_path,
        }
    }
    pub(crate) fn project_file_dialog(&mut self, ctx: &egui::Context) -> Option<Command> {
        let picker = self.file_picker.as_mut()?;
        let mut command = None;
        let modal = egui::Modal::new(egui::Id::new("project_file_picker")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 60.).clamp(240., 620.));
            let mut contents = |ui: &mut egui::Ui| {
                ui.heading(match picker.operation {
                    FileOperation::Export(format) => format.title(),
                    FileOperation::Import(asset) => asset.title(),
                    FileOperation::Project(ProjectOperation::Open) => "Open project",
                    FileOperation::Project(_) => "Save project as",
                });
                if picker.native_waiting {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Waiting for the system file chooser…");
                    });
                    ui.label("Choose a file or cancel in the system window.");
                    return;
                }
                if let Some(path) = &picker.overwrite {
                    ui.label(format!("Replace the existing file {}?", path.display()));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Replace file").clicked() {
                            command = Some(Command::AcceptProjectFile(FileAcceptance::ConfirmOverwrite));
                        }
                        if ui.button("Choose another name").clicked() {
                            picker.overwrite = None;
                        }
                        if ui.button("Cancel").clicked() {
                            command = Some(Command::CancelProjectFile);
                        }
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    if ui.button("Home").clicked() {
                        command = Some(Command::NavigateProjectFiles("~".into()));
                    }
                    if ui
                        .add_enabled(picker.directory.parent().is_some(), egui::Button::new("Up"))
                        .clicked()
                        && let Some(parent) = picker.directory.parent()
                    {
                        command = Some(Command::NavigateProjectFiles(
                            parent.to_string_lossy().into(),
                        ));
                    }
                    if ui.button("Refresh").clicked() {
                        command = Some(Command::NavigateProjectFiles(
                            picker.directory.to_string_lossy().into(),
                        ));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Folder");
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut picker.location)
                            .desired_width(ui.available_width() - 45.),
                    );
                    if ui.button("Go").clicked()
                        || response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        command = Some(Command::NavigateProjectFiles(picker.location.clone()));
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("project_files")
                    .max_height((ctx.content_rect().height() - 300.).clamp(100., 320.))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if picker.entries.is_empty() {
                            ui.weak(if matches!(picker.operation, FileOperation::Import(_)) {
                                "No matching files in this folder."
                            } else {
                                "This folder is empty."
                            });
                        }
                        for entry in &picker.entries {
                            let label = if entry.directory {
                                format!("{}/", entry.name)
                            } else {
                                entry.name.clone()
                            };
                            let response = ui.selectable_label(
                                !entry.directory && picker.filename == entry.name,
                                label,
                            );
                            if response.clicked() && !entry.directory {
                                picker.filename = entry.name.clone();
                            }
                            if response.double_clicked() {
                                command = Some(if entry.directory {
                                    Command::NavigateProjectFiles(entry.path.to_string_lossy().into())
                                } else {
                                    Command::AcceptProjectFile(FileAcceptance::Choose)
                                });
                            }
                        }
                    });
                ui.separator();
                ui.label("File name");
                let filename = ui
                    .add(egui::TextEdit::singleline(&mut picker.filename).desired_width(f32::INFINITY));
                let enter = filename.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.weak(match picker.operation {
                    FileOperation::Export(format) => format.description(),
                    FileOperation::Import(asset) => asset.filter_label(),
                    FileOperation::Project(ProjectOperation::Open) => "Double-click a folder to browse or a project to open it.",
                    FileOperation::Project(_) => "SketchOtter project (.clay) · existing files require confirmation",
                });
                if picker.operation == FileOperation::Export(crate::persistence::material_export::ExportFormat::Blender) {
                    crate::ui::design::checkbox(ui,&mut picker.include_lights, "Include viewport lights")
                        .on_hover_text("Export all current lights and ambient fill. Camera-relative lights use their current world positions. Blender shading may differ.");
                }
                if !picker.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &picker.error);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !picker.filename.trim().is_empty(),
                            egui::Button::new(match picker.operation {
                    FileOperation::Export(format) => format.title(),
                    FileOperation::Import(asset) => asset.title(),
                    FileOperation::Project(ProjectOperation::Open) => "Open project",
                    FileOperation::Project(_) => "Save project",
                }),
                        )
                        .clicked()
                        || (enter && !picker.filename.trim().is_empty())
                    {
                        command = Some(Command::AcceptProjectFile(FileAcceptance::Choose));
                    }
                    if ui.button("Cancel").clicked() {
                        command = Some(Command::CancelProjectFile);
                    }
                });
            };
            let height = ctx.content_rect().height();
            if height < 760. {
                egui::ScrollArea::vertical()
                    .id_salt("file_dialog")
                    .max_height((height - 48.).max(96.))
                    .show(ui, contents);
            } else {
                contents(ui);
            }
        });
        if !picker.native_waiting && modal.should_close() && command.is_none() {
            command = Some(Command::CancelProjectFile);
        }
        command
    }
}
