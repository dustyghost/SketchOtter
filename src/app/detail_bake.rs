//! Read-only normal candidates with cancellation and scene/options validation.
use super::*;
use crate::{
    background_job::BackgroundJob,
    document::ProjectionSource,
    sculpt::detail_bake::normals::{NormalBakeOptions, NormalMap},
    ui::detail_bake::BakeCommand,
};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
#[derive(Clone, Copy, PartialEq)]
struct Key {
    revision: u64,
    target: u64,
    source: ProjectionSource,
    cage: Option<usize>,
    options: NormalBakeOptions,
    displacement: crate::sculpt::detail_bake::displacement::Settings,
}
struct Candidate {
    map: Arc<NormalMap>,
    review: Result<Arc<crate::viewport::bake_review::Scene>, String>,
}
#[derive(Default)]
pub(super) struct State {
    worker: Option<BackgroundJob<Candidate>>,
    export: Option<BackgroundJob<std::path::PathBuf>>,
    open_folder: Option<BackgroundJob<()>>,
    key: Option<Key>,
    progress: Arc<AtomicU32>,
}
impl State {
    pub fn busy(&self) -> bool {
        self.worker.is_some() || self.export.is_some()
    }
}
impl App {
    pub(super) fn reset_detail_bake_scene_inputs(&mut self) {
        if let Some(worker) = &self.detail_bake.worker {
            worker.cancel();
        }
        self.detail_bake.key = None;
        self.ui.detail_bake.clear_source();
        self.ui.detail_bake.cage = None;
        self.ui.detail_bake.clear_candidate();
        self.ui.detail_bake.notice = "Choose a detailed source for this project.".into();
    }
    fn ambient_occluders(&self, key: Key) -> Result<Vec<crate::sculpt::Mesh>, String> {
        if !key.options.ambient.enabled || !key.options.ambient.include_others {
            return Ok(Vec::new());
        }
        let mut edit_meshes = Vec::new();
        let mut bytes = 0usize;
        for i in 0..self.document.model_count() {
            if i == self.document.active_model_index()
                || key.source == ProjectionSource::Submodel(i)
                || key.cage == Some(i)
            {
                continue;
            }
            let model = self.document.model(i).expect("known model index");
            if !model.metadata.visible {
                continue;
            }
            bytes = bytes.saturating_add(
                model
                    .mesh
                    .vertices
                    .len()
                    .saturating_mul(64)
                    .saturating_add(model.mesh.triangles.len().saturating_mul(128)),
            );
            if bytes > 256 * 1024 * 1024 {
                return Err("Visible occluders exceed the 256 MiB snapshot budget. Hide distant models or choose Detailed source only.".into());
            }
            if model.metadata.temporary_thickness > 0. {
                return Err(format!(
                    "Apply the Thickness modifier on {} or hide it before including other models in ambient occlusion.",
                    model.name
                ));
            }
            edit_meshes.push(model.mesh);
        }
        Ok(edit_meshes
            .into_iter()
            .map(|mesh| {
                // AO needs only positions, triangles and individual face visibility.
                crate::sculpt::Mesh {
                    vertices: mesh.vertices.clone(),
                    triangles: mesh.triangles.clone(),
                    mask: vec![0.; mesh.vertices.len()],
                    hidden_faces: (0..mesh.triangles.len())
                        .map(|f| !mesh.face_visible(f))
                        .collect(),
                    ..Default::default()
                }
            })
            .collect())
    }

    fn normal_bake_key(&self) -> Option<Key> {
        Some(Key {
            revision: self.document.display_revision(),
            target: self.document.active_model_id(),
            source: self.ui.detail_bake.source?,
            cage: self.ui.detail_bake.cage,
            options: self.ui.detail_bake.options,
            displacement: self.ui.detail_bake.displacement,
        })
    }
    pub(super) fn checked_map_export_bundle(
        &self,
    ) -> Result<crate::persistence::texture_set::DetailBundle, String> {
        if self.detail_bake.key.is_none() || self.detail_bake.key != self.normal_bake_key() {
            return Err(
                "The current bake is stale. Bake again or choose a saved image source.".into(),
            );
        }
        Ok(crate::persistence::texture_set::DetailBundle {
            target: self.document.mesh().clone(),
            map: self
                .ui
                .detail_bake
                .candidate
                .clone()
                .ok_or("Bake a preview or choose saved map sources first.")?,
            settings: self.ui.detail_bake.displacement,
            source_description: crate::ui::detail_bake::source_label(
                &self.document,
                self.ui.detail_bake.source,
            ),
        })
    }
    pub(super) fn detail_bake_command(&mut self, command: BakeCommand) -> Result<(), String> {
        let result = self.execute_detail_bake_command(command);
        if let Err(error) = &result {
            self.ui.detail_bake.notice = error.clone();
        }
        result
    }
    fn execute_detail_bake_command(&mut self, command: BakeCommand) -> Result<(), String> {
        match command {
            BakeCommand::Open => {
                self.ui.detail_bake.open = true;
                self.ui.uv.close_expanded();
                Ok(())
            }
            BakeCommand::Cancel | BakeCommand::Stop => {
                self.cancel_combined_texture_set_export();
                if let Some(worker) = &self.detail_bake.worker {
                    worker.cancel();
                }
                if let Some(worker) = &self.detail_bake.export {
                    worker.cancel();
                }
                if matches!(command, BakeCommand::Cancel) {
                    self.ui.detail_bake.clear_candidate();
                    self.ui.detail_bake.notice =
                        "Candidate discarded; original scene and maps kept.".into();
                } else {
                    self.ui.detail_bake.notice =
                        "Stopping the current job. Any completed bake is kept.".into();
                }
                Ok(())
            }
            BakeCommand::Preview => {
                if self.detail_bake.busy() || self.ui.detail_bake.exporting {
                    return Err("Wait for or cancel the current bake operation".into());
                }
                crate::ui::detail_bake::readiness(&self.document, self.ui.detail_bake.source)
                    .map_err(|blocked| blocked.message().to_owned())?;
                self.ui.detail_bake.options.validate()?;
                self.ui.detail_bake.displacement.validate()?;
                let key = self.normal_bake_key().ok_or("Choose a detailed source")?;
                if let ProjectionSource::Submodel(i) = key.source
                    && let Some(source) = self.document.model(i)
                {
                    key.options
                        .require_budget(self.document.mesh(), source.mesh)?;
                }
                if let ProjectionSource::Level(level) = key.source
                    && let Some(source) = self.document.mesh_settings().stored_level(level)
                {
                    key.options.require_budget(self.document.mesh(), source)?;
                }
                let occluders = self.ambient_occluders(key)?;
                let source = self.document.projection_source(key.source)?;
                let cage = key
                    .cage
                    .map(|i| {
                        self.document
                            .projection_source(ProjectionSource::Submodel(i))
                    })
                    .transpose()?;
                let target = self.document.mesh().clone();
                let progress = Arc::new(AtomicU32::new(0));
                let worker_progress = progress.clone();
                let worker = BackgroundJob::start("sketchotter-normal-bake", move |cancel| {
                    let map = Arc::new(target.bake_detail_bundle(
                        &source,
                        cage.as_ref(),
                        &occluders,
                        key.options,
                        &cancel,
                        &|p| worker_progress.store((p * 850.) as u32, Ordering::Relaxed),
                    )?);
                    let review = crate::viewport::bake_review::Scene::with_settings(
                        &target,
                        &source,
                        map.clone(),
                        key.displacement,
                        &cancel,
                    )
                    .map(Arc::new);
                    worker_progress.store(1000, Ordering::Relaxed);
                    Ok(Candidate { map, review })
                })?;
                self.ui.detail_bake.clear_candidate();
                self.ui.detail_bake.busy = true;
                self.ui.detail_bake.notice = if key.options.ambient.enabled {
                    "Baking detail and ambient occlusion…".into()
                } else {
                    "Baking normal candidate…".into()
                };
                self.detail_bake.key = Some(key);
                self.detail_bake.progress = progress;
                self.detail_bake.worker = Some(worker);
                Ok(())
            }
            BakeCommand::OpenFolder => {
                let directory = self
                    .ui
                    .detail_bake
                    .last_export_directory
                    .clone()
                    .ok_or("No completed export folder yet")?;
                if !directory.is_dir() {
                    return Err(format!(
                        "Export folder is no longer available: {}",
                        directory.display()
                    ));
                }
                if self.detail_bake.open_folder.is_none() {
                    self.detail_bake.open_folder = Some(BackgroundJob::start(
                        "sketchotter-open-export",
                        move |_| open_export_directory(&directory),
                    )?);
                }
                Ok(())
            }
            BakeCommand::AddToLibrary(selection) => {
                if self.detail_bake.busy() || self.ui.detail_bake.exporting {
                    return Err("Wait for or cancel the current bake operation.".into());
                }
                if self.detail_bake.key.is_none() || self.detail_bake.key != self.normal_bake_key()
                {
                    return Err("Scene or bake settings changed; bake a new candidate before saving images.".into());
                }
                let map = self
                    .ui
                    .detail_bake
                    .candidate
                    .clone()
                    .ok_or("Bake a preview first.")?;
                let target = self
                    .document
                    .model(self.document.active_model_index())
                    .unwrap()
                    .name;
                let source = crate::ui::detail_bake::source_label(
                    &self.document,
                    self.ui.detail_bake.source,
                );
                let images = crate::sculpt::texture::baked::images(
                    &map,
                    self.ui.detail_bake.displacement,
                    target,
                    &source,
                    selection,
                )?;
                let count = images.len();
                let first = images.first().ok_or("Choose at least one baked map.")?.id;
                self.document.add_baked_images(images)?;
                // Saving images changes document history but not the sampled surfaces.
                // Keep this checked candidate and its explicit source pairing usable.
                if let Some(key) = &mut self.detail_bake.key {
                    key.revision = self.document.display_revision();
                }
                self.ui
                    .detail_bake
                    .preserve_source_after_library_edit(&self.document);
                self.ui.show_saved_bake_images(&self.document, first);
                self.ui.detail_bake.notice = format!(
                    "Added {count} baked maps to Project images. The bake preview is kept."
                );
                self.ui.status = format!(
                    "Added {count} baked maps to Project images. Select an image to inspect or export it; Undo removes this batch."
                );
                Ok(())
            }
            BakeCommand::Export | BakeCommand::ExportWithTextureSet => {
                if self.detail_bake.busy() || self.ui.detail_bake.exporting {
                    return Err("Wait for the current bake operation".into());
                }
                if self.detail_bake.key.is_none() || self.detail_bake.key != self.normal_bake_key()
                {
                    self.ui.detail_bake.clear_candidate();
                    return Err("Scene or bake settings changed; bake a new candidate".into());
                }
                let map = self
                    .ui
                    .detail_bake
                    .candidate
                    .clone()
                    .ok_or("Bake a normal candidate first")?;
                let target = self.document.mesh().clone();
                let settings = self.ui.detail_bake.displacement;
                let source = crate::ui::detail_bake::source_label(
                    &self.document,
                    self.ui.detail_bake.source,
                );
                let directory = std::path::absolute(self.ui.detail_bake.export_directory.trim())
                    .map_err(|e| format!("Cannot resolve export folder: {e}"))?;
                if matches!(command, BakeCommand::ExportWithTextureSet) {
                    return self.start_texture_set_export(
                        directory.to_string_lossy().into_owned(),
                        Some(crate::persistence::texture_set::DetailBundle {
                            target,
                            map,
                            settings,
                            source_description: source,
                        }),
                    );
                }
                self.detail_bake.export = Some(BackgroundJob::start(
                    "sketchotter-normal-export",
                    move |cancel| {
                        persistence::detail_bake::export_candidate(
                            &directory, &target, &map, settings, &source, &cancel,
                        )?;
                        Ok(directory.canonicalize().unwrap_or(directory))
                    },
                )?);
                self.ui.detail_bake.exporting = true;
                self.ui.detail_bake.notice = "Exporting frozen candidate…".into();
                Ok(())
            }
        }
    }
    pub(super) fn poll_detail_bake(&mut self, ctx: &egui::Context) {
        if self.detail_bake.key.is_some() && self.detail_bake.key != self.normal_bake_key() {
            if let Some(worker) = &self.detail_bake.worker {
                worker.cancel();
            }
            self.ui.detail_bake.clear_candidate();
            self.ui.detail_bake.notice =
                "Scene or bake settings changed; bake a new candidate.".into();
            self.detail_bake.key = None;
        }
        self.ui.detail_bake.progress =
            self.detail_bake.progress.load(Ordering::Relaxed) as f32 / 1000.;
        if let Some(result) = self.detail_bake.worker.as_mut().and_then(|w| w.poll()) {
            self.detail_bake.worker = None;
            self.ui.detail_bake.busy = false;
            match result {
                Ok(candidate) if self.detail_bake.key.is_some() => {
                    self.ui
                        .detail_bake
                        .prepare_review(candidate.map.ambient.is_some());
                    self.ui.detail_bake.candidate = Some(candidate.map);
                    self.ui.detail_bake.notice = match candidate.review {
                        Ok(scene) => {
                            self.ui.detail_bake.review = Some(scene);
                            "Candidate ready. Compare in 3D and inspect coverage before export."
                                .into()
                        }
                        Err(error) => format!("Candidate ready for export. {error}"),
                    };
                }
                Ok(_) => {}
                Err(error) => self.ui.detail_bake.notice = error,
            }
        }
        if let Some(result) = self.detail_bake.export.as_mut().and_then(|w| w.poll()) {
            self.detail_bake.export = None;
            self.ui.detail_bake.exporting = false;
            self.ui.detail_bake.notice = match result {
                Ok(directory) => {
                    let notice = format!(
                        "Export complete: {}. bake.json records encoding, reference and validity.",
                        directory.display()
                    );
                    self.ui.detail_bake.last_export_directory = Some(directory);
                    notice
                }
                Err(error) => error,
            };
        }
        if let Some(result) = self.detail_bake.open_folder.as_mut().and_then(|w| w.poll()) {
            self.detail_bake.open_folder = None;
            if let Err(error) = result {
                self.ui.detail_bake.notice = error;
            }
        }
        if self.detail_bake.busy() || self.detail_bake.open_folder.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

// No shell: paths (including spaces and punctuation) are one literal argument.
fn export_directory_command(directory: &std::path::Path) -> std::process::Command {
    #[cfg(target_os = "windows")]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let program = "xdg-open";
    let mut command = std::process::Command::new(program);
    command.arg(directory);
    command
}
fn open_export_directory(directory: &std::path::Path) -> Result<(), String> {
    let status = export_directory_command(directory)
        .status()
        .map_err(|e| format!("Cannot open export folder {}: {e}", directory.display()))?;
    if !status.success() {
        return Err(format!(
            "Cannot open export folder {} ({status}); open the displayed path in your file manager.",
            directory.display()
        ));
    }
    Ok(())
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{Geometry, detail_bake::tests::plane};
    fn setup() -> App {
        let mut app = App::default();
        app.document
            .replace_geometry(Geometry::new(plane(0.)))
            .unwrap();
        app.document.preserve_projection_reference().unwrap();
        app.detail_bake_command(BakeCommand::Open).unwrap();
        app.ui.detail_bake.source = Some(ProjectionSource::Submodel(1));
        app.ui.detail_bake.options.capture.size = 16;
        app
    }
    fn finish(app: &mut App) {
        let ctx = egui::Context::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.detail_bake.busy() {
            app.poll_detail_bake(&ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    #[test]
    #[ignore = "produces a combined export for scripts/review-texture-set.py"]
    fn texture_set_blender_review_fixture() {
        use crate::persistence::texture_set::{Component, Format, Output, Resolution, Source};
        use crate::sculpt::{
            Material, Submodel,
            detail_bake::{displacement, normals::NormalOrientation},
            texture::{Channel, Texture},
        };
        let root = std::path::PathBuf::from(
            std::env::var_os("SKETCHOTTER_TEXTURE_SET_REVIEW").expect("new fixture root"),
        );
        std::fs::create_dir(&root).unwrap();
        for (name, orientation) in [
            ("opengl", NormalOrientation::OpenGl),
            ("directx", NormalOrientation::DirectX),
        ] {
            let mut app = App::default();
            let mut geometry = Geometry::new(plane(0.));
            geometry.name = "Review".into();
            let ramp = |extra: f32, x_scale: f32| {
                let mut mesh = plane(0.);
                for p in &mut mesh.vertices {
                    p.0 *= x_scale;
                    p.2 = 0.05 + 0.10 * p.0 + 0.20 * p.1 + extra;
                }
                mesh
            };
            geometry.submodels.push(Submodel {
                name: "Analytic ramp".into(),
                mesh: ramp(0., 1.),
                mesh_settings: Default::default(),
                metadata: Default::default(),
            });
            geometry.submodels.push(Submodel {
                name: "Nearby half-width blocker".into(),
                mesh: ramp(0.09, 0.5),
                mesh_settings: Default::default(),
                metadata: Default::default(),
            });
            app.document.replace_geometry(geometry).unwrap();
            let material = Material {
                base_color: [0.20, 0.40, 0.80],
                roughness: 0.40,
                metallic: 0.80,
                ..Default::default()
            };
            for channel in Channel::ALL {
                app.document
                    .assign_texture(Texture::new(channel, 32, &material).unwrap())
                    .unwrap();
            }
            app.ui.preferences.texture_set_preset.outputs = vec![
                Output {
                    name: "base_colour".into(),
                    format: Format::Exr32,
                    source: Source::Image {
                        channel: Channel::Color,
                    },
                    resolution: Resolution::Native,
                },
                Output {
                    name: "orm".into(),
                    format: Format::Png16,
                    source: Source::Packed {
                        rgba: [
                            Component::Constant { value: 0.20 },
                            Component::Roughness,
                            Component::Metallic,
                            Component::Constant { value: 1. },
                        ],
                    },
                    resolution: Resolution::Fixed {
                        width: 16,
                        height: 32,
                    },
                },
            ];
            app.detail_bake_command(BakeCommand::Open).unwrap();
            app.ui.detail_bake.source = Some(ProjectionSource::Submodel(1));
            let opts = &mut app.ui.detail_bake.options;
            opts.capture.size = 64;
            opts.capture.outward = 0.5;
            opts.orientation = orientation;
            opts.ambient.enabled = true;
            opts.ambient.include_others = true;
            opts.ambient.distance = 0.20;
            opts.ambient.samples = 32;
            if orientation == NormalOrientation::DirectX {
                let settings = &mut app.ui.detail_bake.displacement;
                settings.precision = displacement::Precision::Integer16;
                settings.encoding.midlevel = 0.3;
                settings.encoding.scale = 2.;
            }
            let before = app.document.geometry_snapshot();
            let history = app.document.history_counts();
            app.detail_bake_command(BakeCommand::Preview).unwrap();
            finish(&mut app);
            assert_eq!(
                app.ui.detail_bake.candidate.as_ref().unwrap().report.valid,
                4096
            );
            let directory = root.join(name);
            app.ui.detail_bake.export_directory = directory.to_string_lossy().into_owned();
            app.detail_bake_command(BakeCommand::ExportWithTextureSet)
                .unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            let ctx = egui::Context::default();
            while app.ui.detail_bake.exporting {
                assert!(std::time::Instant::now() < deadline);
                app.poll_texture_set_export(&ctx);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(
                app.ui.detail_bake.notice.contains("complete"),
                "{}",
                app.ui.detail_bake.notice
            );
            assert!(directory.join("textures.json").is_file());
            assert_eq!(before, app.document.geometry_snapshot());
            assert_eq!(history, app.document.history_counts());
        }
    }

    #[test]
    fn texture_set_with_detail_uses_the_same_candidate_and_keeps_scene() {
        export_bundle(false);
    }

    #[test]
    fn ambient_occlusion_texture_set_exports_with_no_authored_colour_edit() {
        export_bundle(true);
    }

    fn export_bundle(ambient: bool) {
        use crate::sculpt::texture::{Channel, Texture};
        let mut app = setup();
        app.document
            .assign_texture(Texture::new(Channel::Color, 16, &Default::default()).unwrap())
            .unwrap();
        app.ui.detail_bake.options.ambient.enabled = ambient;
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        let map = app.ui.detail_bake.candidate.as_ref().unwrap();
        assert_eq!(map.ambient.is_some(), ambient);
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        let directory =
            std::env::temp_dir().join(format!("sketchotter-combined-export-{}", Texture::new_id()));
        app.ui.detail_bake.export_directory = directory.to_string_lossy().into_owned();
        app.detail_bake_command(BakeCommand::ExportWithTextureSet)
            .unwrap();
        assert!(app.ui.detail_bake.exporting);
        let ctx = egui::Context::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.ui.detail_bake.exporting {
            assert!(std::time::Instant::now() < deadline);
            app.poll_texture_set_export(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            app.ui.detail_bake.notice.contains("complete"),
            "{}",
            app.ui.detail_bake.notice
        );
        assert_eq!(
            app.ui.detail_bake.last_export_directory.as_deref(),
            Some(directory.canonicalize().unwrap().as_path())
        );
        let read = |name: &str| -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(directory.join(name)).unwrap()).unwrap()
        };
        let set = read("textures.json");
        assert_eq!(set["detail_manifest"], "detail/bake.json");
        let detail = read(set["detail_manifest"].as_str().unwrap());
        assert_eq!(detail["complete"], true);
        assert_eq!(detail["size"], 16);
        assert_eq!(detail["displacement"]["units"], "model units");
        assert!(directory.join("detail/normal.png").is_file());
        assert!(directory.join("detail/displacement.exr").is_file());
        assert!(directory.join("detail/target.obj").is_file());
        assert_eq!(
            directory.join("detail/ambient-occlusion.png").is_file(),
            ambient
        );
        if ambient {
            assert_eq!(detail["ambient_occlusion"]["file"], "ambient-occlusion.png");
            assert_eq!(detail["ambient_occlusion"]["encoding"], "grayscale UNORM16");
            let png = image::open(directory.join("detail/ambient-occlusion.png"))
                .unwrap()
                .into_luma16();
            assert!(
                png.into_raw()
                    .into_iter()
                    .all(|visibility| visibility == u16::MAX)
            );
        } else {
            assert!(detail.get("ambient_occlusion").is_none());
        }
        assert!(
            directory
                .join(set["outputs"][0]["file"].as_str().unwrap())
                .is_file()
        );
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn detail_bake_never_guesses_a_source_in_a_three_model_scene() {
        let mut app = App::default();
        let mut geometry = Geometry::new(plane(0.));
        for (name, height) in [
            ("Unrelated neighbour", 0.02),
            ("Intended detailed surface", 0.05),
        ] {
            geometry.submodels.push(crate::sculpt::Submodel {
                name: name.into(),
                mesh: plane(height),
                mesh_settings: Default::default(),
                metadata: Default::default(),
            });
        }
        app.document.replace_geometry(geometry).unwrap();
        let before = app.document.geometry_snapshot();
        app.execute_action(Action::OpenBakeMaps, &egui::Context::default());
        assert!(app.ui.detail_bake.open);
        assert!(app.ui.detail_bake.source.is_none());
        assert!(
            app.detail_bake_command(BakeCommand::Preview)
                .unwrap_err()
                .contains("Choose a separate detailed model")
        );
        app.ui.detail_bake.source = Some(ProjectionSource::Submodel(2));
        app.ui.detail_bake.options.capture.size = 16;
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        let map = app.ui.detail_bake.candidate.as_ref().unwrap();
        assert!((map.heights[0] - 0.05).abs() < 1e-5);
        app.ui.detail_bake.open = false;
        app.detail_bake_command(BakeCommand::Open).unwrap();
        assert_eq!(
            app.ui.detail_bake.source,
            Some(ProjectionSource::Submodel(2))
        );
        assert_eq!(app.document.geometry_snapshot(), before);
    }

    #[test]
    fn detail_bake_completed_export_path_survives_preview_errors_and_cancel() {
        let mut app = setup();
        assert!(app.ui.detail_bake.last_export_directory.is_none());
        assert!(app.detail_bake_command(BakeCommand::OpenFolder).is_err());
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        assert!(app.ui.detail_bake.last_export_directory.is_none());
        let directory = std::env::temp_dir().join(format!(
            "sketchotter-completed-export-{}-{}",
            std::process::id(),
            crate::sculpt::texture::Texture::new_id(),
        ));
        app.ui.detail_bake.export_directory = directory.display().to_string();
        app.detail_bake_command(BakeCommand::Export).unwrap();
        assert!(app.ui.detail_bake.last_export_directory.is_none());
        assert!(
            app.detail_bake.open_folder.is_none(),
            "never open automatically"
        );
        finish(&mut app);
        let completed = directory.canonicalize().unwrap();
        assert_eq!(
            app.ui.detail_bake.last_export_directory.as_ref(),
            Some(&completed)
        );
        assert!(directory.join("bake.json").exists());
        assert!(
            app.ui
                .detail_bake
                .notice
                .contains(&completed.display().to_string())
        );
        // A real failed export (existing directory) cannot claim a new path.
        app.detail_bake_command(BakeCommand::Export).unwrap();
        finish(&mut app);
        assert!(
            app.ui
                .detail_bake
                .notice
                .contains("Choose a new export directory")
        );
        assert_eq!(
            app.ui.detail_bake.last_export_directory.as_ref(),
            Some(&completed)
        );
        // Poll a cancelled export result through exactly the normal completion path.
        app.detail_bake.export = Some(
            BackgroundJob::start("cancelled-export-state", |_| {
                Err("Normal export cancelled".into())
            })
            .unwrap(),
        );
        finish(&mut app);
        assert!(app.ui.detail_bake.notice.contains("cancelled"));
        assert_eq!(
            app.ui.detail_bake.last_export_directory.as_ref(),
            Some(&completed)
        );
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        app.detail_bake_command(BakeCommand::Cancel).unwrap();
        assert_eq!(
            app.ui.detail_bake.last_export_directory.as_ref(),
            Some(&completed)
        );
        app.ui.detail_bake.export_directory = "another unexported folder".into();
        let command = export_directory_command(&completed);
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            vec![completed.as_os_str()]
        );
        // Exercise the visible action without opening a desktop file manager.
        let ctx = egui::Context::default();
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut commands = Vec::new();
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200., 1800.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| commands.extend(app.ui.detail_bake_window(ctx, &app.document)),
            )
        };
        for _ in 0..3 {
            frame(vec![]);
        }
        let output = frame(vec![]);
        let button = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Open folder" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("completed folder action is visible even after candidate discarded");
        assert!(output.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text() == completed.display().to_string())));
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(button),
                egui::Event::PointerButton {
                    pos: button,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        assert!(
            commands
                .iter()
                .any(|c| matches!(c, Command::DetailBake(BakeCommand::OpenFolder)))
        );
        assert!(app.detail_bake.open_folder.is_none());
        std::fs::remove_dir_all(directory).unwrap();
        assert!(
            app.detail_bake_command(BakeCommand::OpenFolder)
                .unwrap_err()
                .contains("no longer available")
        );
    }

    #[test]
    fn detail_bake_candidate_is_read_only_and_settings_or_scene_edits_invalidate_it() {
        let mut app = setup();
        let before = app.document.project();
        let history = app.document.history_counts();
        let dirty = app.document.is_dirty();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        assert!(
            app.ui.detail_bake.candidate.is_some(),
            "{}",
            app.ui.detail_bake.notice
        );
        assert!(app.ui.detail_bake.review.is_some());
        app.ui.detail_bake.comparison_open = true;
        assert!(app.document.project() == before);
        assert_eq!(app.document.history_counts(), history);
        assert_eq!(app.document.is_dirty(), dirty);
        app.ui.detail_bake.options.padding += 1;
        app.poll_detail_bake(&egui::Context::default());
        assert!(app.ui.detail_bake.candidate.is_none());
        assert!(app.ui.detail_bake.review.is_none() && !app.ui.detail_bake.comparison_open);
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        let mut geometry = app.document.geometry_snapshot();
        geometry.mesh.vertices[0].2 += 0.01;
        app.document.replace_geometry(geometry).unwrap();
        finish(&mut app);
        assert!(app.ui.detail_bake.candidate.is_none());
        assert!(!app.ui.detail_bake.busy);
    }
    #[test]
    fn detail_bake_new_project_clears_pairing_but_keeps_numeric_settings() {
        let mut app = setup();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        app.ui.detail_bake.cage = Some(1);
        let options = app.ui.detail_bake.options;
        app.execute_pending(PendingAction::New, &egui::Context::default());
        assert!(app.ui.detail_bake.source.is_none() && app.ui.detail_bake.cage.is_none());
        assert!(app.ui.detail_bake.candidate.is_none() && app.ui.detail_bake.review.is_none());
        assert_eq!(app.ui.detail_bake.options, options);
    }
    #[test]
    fn detail_bake_settings_roundtrip_without_storing_scene_indices() {
        let mut app = setup();
        app.ui.detail_bake.options.capture.inward = 0.37;
        app.ui.detail_bake.displacement.precision =
            crate::sculpt::detail_bake::displacement::Precision::Half;
        app.ui.detail_bake.displacement.refinement = 16;
        let preferences = app.ui.preferences_for_save();
        let mut json = serde_json::to_value(&preferences).unwrap();
        let restored: Preferences = serde_json::from_value(json.clone()).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.detail_bake.normal, app.ui.detail_bake.options);
        assert_eq!(
            restored.detail_bake.displacement,
            app.ui.detail_bake.displacement
        );
        assert!(json["detail_bake"].get("source").is_none());
        json.as_object_mut().unwrap().remove("detail_bake");
        let legacy: Preferences = serde_json::from_value(json).unwrap();
        assert_eq!(legacy.detail_bake, Default::default());
    }
    #[test]
    fn detail_bake_cancel_discards_worker_and_can_rebake() {
        let mut app = setup();
        let before = app.document.project();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        app.detail_bake_command(BakeCommand::Cancel).unwrap();
        finish(&mut app);
        assert!(app.ui.detail_bake.candidate.is_none());
        assert!(app.document.project() == before);
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        assert!(app.ui.detail_bake.candidate.is_some());
    }

    #[test]
    fn baked_library_batch_undo_redo_disk_reopen_and_candidate_preservation() {
        use crate::sculpt::texture::baked::{BakedImageKind, Selection};
        let mut app = setup();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        let candidate = app.ui.detail_bake.candidate.clone().unwrap();
        let source = app.ui.detail_bake.source;
        let paint = app.document.texture_paint;
        app.detail_bake_command(BakeCommand::AddToLibrary(Selection::default()))
            .unwrap();
        let after = app.document.geometry_snapshot();
        assert_eq!(after.mesh, before.mesh);
        assert_eq!(after.submodels, before.submodels);
        assert_eq!(app.document.texture_paint, paint);
        assert_eq!(after.scene.texture_library.len(), 2);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        assert_eq!(
            after.scene.texture_library[0].baked.as_ref().unwrap().kind,
            BakedImageKind::Normal
        );
        assert_eq!(
            after.scene.texture_library[0].pixels.u16(),
            candidate
                .pixels
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>()
        );
        assert!(
            app.document
                .assign_texture(after.scene.texture_library[0].clone())
                .is_err()
        );
        app.poll_detail_bake(&egui::Context::default());
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            app.ui.detail_bake_window(ctx, &app.document);
        });
        assert!(Arc::ptr_eq(
            &candidate,
            app.ui.detail_bake.candidate.as_ref().unwrap()
        ));
        assert_eq!(app.ui.detail_bake.source, source);
        assert!(app.detail_bake.key == app.normal_bake_key());
        app.document.undo();
        assert_eq!(app.document.geometry_snapshot(), before);
        app.document.redo();
        assert_eq!(app.document.geometry_snapshot(), after);
        let path = std::env::temp_dir().join(format!(
            "sketchotter-baked-library-{}.clay",
            crate::sculpt::texture::Texture::new_id()
        ));
        persistence::save_project(path.to_str().unwrap(), &app.document.project()).unwrap();
        let loaded = persistence::load_project(path.to_str().unwrap()).unwrap();
        let mut reopened = App::default();
        reopened
            .document
            .replace_project(loaded, path.to_str().unwrap())
            .unwrap();
        assert_eq!(reopened.document.geometry_snapshot(), after);
        assert_eq!(reopened.document.texture_assets().len(), 2);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn baked_library_rejects_empty_and_stale_batches_without_history_edits() {
        use crate::sculpt::texture::baked::Selection;
        let mut app = setup();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        let empty = Selection {
            normal: false,
            displacement: false,
            ambient_occlusion: false,
            curvature: false,
            thickness: false,
        };
        assert!(
            app.detail_bake_command(BakeCommand::AddToLibrary(empty))
                .is_err()
        );
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        app.ui.detail_bake.options.padding += 1;
        assert!(
            app.detail_bake_command(BakeCommand::AddToLibrary(Selection::default()))
                .is_err()
        );
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
    }

    fn comparison_escape() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn detail_bake_comparison_escape_keeps_candidate_and_running_export() {
        let mut app = setup();
        app.detail_bake_command(BakeCommand::Preview).unwrap();
        finish(&mut app);
        let candidate = app.ui.detail_bake.candidate.clone().unwrap();
        let review = app.ui.detail_bake.review.clone().unwrap();
        let directory = std::env::temp_dir().join(format!(
            "sketchotter-comparison-export-{}-{}",
            std::process::id(),
            crate::sculpt::texture::Texture::new_id(),
        ));
        app.ui.detail_bake.export_directory = directory.display().to_string();
        app.detail_bake_command(BakeCommand::Export).unwrap();
        app.ui.detail_bake.comparison_open = true;
        let ctx = egui::Context::default();
        let _ = ctx.run(
            egui::RawInput {
                events: vec![comparison_escape()],
                ..Default::default()
            },
            |ctx| {
                for command in app.ui.detail_bake_window(ctx, &app.document) {
                    app.dispatch(command, ctx);
                }
                assert!(!ctx.input(|i| i.key_pressed(egui::Key::Escape)));
            },
        );
        assert!(app.ui.detail_bake.open);
        assert!(!app.ui.detail_bake.comparison_open);
        assert!(Arc::ptr_eq(
            &candidate,
            app.ui.detail_bake.candidate.as_ref().unwrap()
        ));
        assert!(Arc::ptr_eq(
            &review,
            app.ui.detail_bake.review.as_ref().unwrap()
        ));
        assert!(app.ui.detail_bake.exporting);
        finish(&mut app);
        assert_eq!(
            app.ui.detail_bake.last_export_directory,
            Some(directory.canonicalize().unwrap())
        );
        assert!(directory.join("bake.json").is_file());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires Vulkan; clicks the bake, comparison and diagnostic controls without screenshot readback"]
    fn detail_bake_controls_interaction() {
        let mut app = setup();
        let before = app.document.project();
        let history = app.document.history_counts();
        let ctx = egui::Context::default();
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut capture = crate::viewport::UiCapture::new([1100, 900]);
        app.ui
            .detail_bake
            .canvas
            .initialize(capture.state.target_format);
        fn frame(
            app: &mut App,
            ctx: &egui::Context,
            capture: &mut crate::viewport::UiCapture,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100., 900.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.poll_detail_bake(ctx);
                    let commands = app.ui.detail_bake_window(ctx, &app.document);
                    for command in commands {
                        app.dispatch(command, ctx);
                    }
                },
            );
            capture.render_without_readback(ctx, out.clone());
            out
        }
        fn click(
            app: &mut App,
            ctx: &egui::Context,
            capture: &mut crate::viewport::UiCapture,
            label: &str,
        ) {
            let out = frame(app, ctx, capture, vec![]);
            let point = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t)
                        if t.galley.text() == label
                            && s.clip_rect.contains(t.pos + t.galley.size() * 0.5) =>
                    {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing visible control: {label}"));
            for pressed in [true, false] {
                frame(
                    app,
                    ctx,
                    capture,
                    vec![
                        egui::Event::PointerMoved(point),
                        egui::Event::PointerButton {
                            pos: point,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        }
        for _ in 0..3 {
            frame(&mut app, &ctx, &mut capture, vec![]);
        }
        click(&mut app, &ctx, &mut capture, "Bake detail preview");
        finish(&mut app);
        assert!(
            app.ui.detail_bake.candidate.is_some(),
            "{}",
            app.ui.detail_bake.notice
        );
        click(&mut app, &ctx, &mut capture, "Compare in 3D…");
        assert!(app.ui.detail_bake.comparison_open);
        click(&mut app, &ctx, &mut capture, "Show bounds / cage wire");
        assert!(app.ui.detail_bake.camera.bounds);
        click(&mut app, &ctx, &mut capture, "Normal — shading detail");
        click(
            &mut app,
            &ctx,
            &mut capture,
            "Displacement — changes geometry",
        );
        assert!(
            app.ui.detail_bake.camera.effect == crate::viewport::bake_review::Effect::Displacement
        );
        frame(&mut app, &ctx, &mut capture, vec![comparison_escape()]);
        assert!(app.ui.detail_bake.open && app.ui.detail_bake.candidate.is_some());
        assert!(!app.ui.detail_bake.comparison_open);
        for _ in 0..3 {
            frame(&mut app, &ctx, &mut capture, vec![]);
        }
        frame(
            &mut app,
            &ctx,
            &mut capture,
            vec![
                egui::Event::PointerMoved(egui::pos2(400., 600.)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0., -450.),
                    modifiers: Default::default(),
                },
            ],
        );
        for _ in 0..5 {
            frame(&mut app, &ctx, &mut capture, vec![]);
        }
        frame(&mut app, &ctx, &mut capture, vec![]);
        let rect = app
            .ui
            .detail_bake
            .image_visible_rect
            .expect("candidate image laid out");
        assert!(
            rect.width() > 100. && rect.height() > 20.,
            "candidate image visible: {rect:?}"
        );
        let image = rect.center();
        for pressed in [true, false] {
            frame(
                &mut app,
                &ctx,
                &mut capture,
                vec![
                    egui::Event::PointerMoved(image),
                    egui::Event::PointerButton {
                        pos: image,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        assert!(
            app.ui.detail_bake.camera.marker.is_some() && app.ui.detail_bake.comparison_open,
            "image click locates the target"
        );
        assert!(app.document.project() == before);
        assert_eq!(app.document.history_counts(), history);
    }
}
