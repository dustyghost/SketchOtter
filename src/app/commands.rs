//! Execute UI commands and enforce edit boundaries.
use super::*;
use egui::Vec2;
mod brushes;
mod mesh;
mod modeling;
mod scene;

impl App {
    fn reset_camera_view(&mut self) {
        self.camera.reset();
        let Some(rect) = self
            .ui
            .viewport_menu
            .viewport_rect
            .filter(|rect| rect.is_positive())
        else {
            return;
        };
        let mut bounds = egui::Rect::NOTHING;
        for index in 0..self.document.model_count() {
            let model = self.document.model(index).unwrap();
            if !model.metadata.visible || !self.document.source_is_displayed(index) {
                continue;
            }
            let mesh = model.display_mesh(index == self.document.active_model_index());
            let mut include = |point: crate::sculpt::Vec3| {
                bounds.extend_with(egui::pos2(point.0, -point.1));
            };
            if mesh.has_hidden_faces() {
                for (face, triangle) in mesh.triangles.iter().enumerate() {
                    if mesh.face_visible(face) {
                        for &vertex in triangle {
                            include(mesh.vertices[vertex]);
                        }
                    }
                }
            } else {
                for &point in &mesh.vertices {
                    include(point);
                }
            }
        }
        self.document
            .visit_instance_points(|p| bounds.extend_with(egui::pos2(p.0, -p.1)));
        if !bounds.is_finite() {
            return;
        }
        // Reset still faces front in orthographic view. Keep the usual scale
        // for small models; larger imports fit with room for navigation.
        let base_scale = rect.width().min(rect.height()) * 0.35;
        let margin = (rect.width().min(rect.height()) * 0.1).max(24.);
        let available = rect.shrink(margin).size().max(Vec2::splat(1.));
        let extent = bounds.size().max(Vec2::splat(1e-6));
        self.camera.set_zoom(
            (available.x / extent.x / base_scale)
                .min(available.y / extent.y / base_scale)
                .min(1.),
        );
        self.camera.pan = -bounds.center().to_vec2() * base_scale * self.camera.zoom;
    }

    fn set_camera_projection(&mut self, perspective: bool, field_of_view: f32) {
        if self.camera.perspective == perspective
            && self.camera.field_of_view == field_of_view.clamp(20., 75.)
        {
            return;
        }
        let before = self.camera;
        self.camera.perspective = perspective;
        self.camera.set_field_of_view(field_of_view);
        // Set the eye outside the visible scene when changing projection. Keep
        // this distance fixed during strokes, so deformation cannot move the view.
        let mut radius = 1_f32;
        for index in 0..self.document.model_count() {
            let model = self.document.model(index).unwrap();
            if model.metadata.visible && self.document.source_is_displayed(index) {
                for point in &model
                    .display_mesh(index == self.document.active_model_index())
                    .vertices
                {
                    radius = radius.max(point.len());
                }
            }
        }
        self.document
            .visit_instance_points(|p| radius = radius.max(p.len()));
        self.camera.perspective_radius = radius;
        let (mut old_extent, mut new_extent) = (0_f32, 0_f32);
        for index in 0..self.document.model_count() {
            let model = self.document.model(index).unwrap();
            if !model.metadata.visible || !self.document.source_is_displayed(index) {
                continue;
            }
            let points = model
                .display_mesh(index == self.document.active_model_index())
                .vertices
                .iter()
                .copied();
            old_extent = old_extent.max(before.projected_extent(points.clone()));
            new_extent = new_extent.max(self.camera.projected_extent(points));
        }
        self.document.visit_instance_points(|p| {
            old_extent = old_extent.max(before.projected_extent(std::iter::once(p)));
            new_extent = new_extent.max(self.camera.projected_extent(std::iter::once(p)));
        });
        if old_extent > 1e-6 && new_extent > 1e-6 {
            self.camera.set_zoom(before.zoom * old_extent / new_extent);
        }
    }
    fn activate_transform(&mut self, mode: crate::viewport::TransformMode) {
        use crate::viewport::{TransformMode as Mode, TransformOperation as Op};
        self.ui.selection_tool = None;
        self.ui.slice_active = false;
        self.viewport.finish_transform_drag(&mut self.document);
        if mode != Mode::World || self.ui.transform_mode != Mode::World {
            self.ui.edit_gizmo = false;
        }
        self.ui.transform_mode = mode;
        self.ui.transform_operation = if mode == Mode::ActionLine {
            Op::PlaceLine
        } else {
            Op::Move
        };
        self.ui.status = match mode {
            Mode::Sculpt => "Sculpt mode",
            Mode::World => "World axes: choose Move, Scale, Rotate, or Place pivot",
            Mode::ActionLine => {
                "Action Line: place a pivot and direction, then choose Move, Scale, or Rotate"
            }
        }
        .into();
    }
    pub(crate) fn dispatch(&mut self, command: Command, ctx: &egui::Context) {
        if self.route_native_layers(&command) {
            return;
        }
        self.viewport.cancel_duplicate_drag(&mut self.document);
        self.capture_diagnostic_context(ctx);
        self.ui.modifier_history = self.viewport.modifier_counts();
        self.sync_path_history_state();
        match command {
            Command::Instances(crate::command::InstanceCommand::ChooseBrush(id)) => {
                self.execute_action(Action::SelectObjectBrush(Some(id)), ctx);
                return;
            }
            Command::Instances(crate::command::InstanceCommand::ChooseShipGreebles) => {
                self.execute_action(Action::SelectObjectBrush(None), ctx);
                return;
            }
            _ => {}
        }

        if let Err(reason) =
            super::policy::EditorPolicy::new(&self.ui, &self.document).command(&command)
        {
            self.ui.status = reason.into();
            return;
        }
        if let Command::Action(action) = command {
            self.execute_action(action, ctx);
            return;
        }
        if let Command::Camera(command) = command {
            let result = self.dispatch_camera(command);
            self.ui.cameras.notice = result.err().unwrap_or_default();
            if !self.ui.cameras.notice.is_empty() {
                self.ui.status = self.ui.cameras.notice.clone();
            }
            return;
        }
        if let Command::Path(command) = command {
            if let Err(error) = self.dispatch_path(command) {
                if let Some(t) = &mut self.viewport.paths.topology {
                    t.report(error.clone());
                }
                self.ui.status = error;
            }
            self.sync_path_history_state();
            return;
        }
        if let Command::Instances(command) = command {
            use crate::command::InstanceCommand as C;
            let open_settings = matches!(
                command,
                C::CreateBrush(_)
                    | C::LoadPersonalBrush(_)
                    | C::ImportBrush(_)
                    | C::ChooseShipGreebles
            );
            let preview_command = matches!(
                &command,
                C::NewArray
                    | C::NewSurfaceArray
                    | C::SurfaceSelection(_)
                    | C::NewLegacyArray
                    | C::NewLinkedCopy
                    | C::RepeatArray(_)
                    | C::NewPath
                    | C::NewPathParts
                    | C::Edit(_)
                    | C::EditCopy(..)
                    | C::Preview(_)
            );
            let show_array = matches!(
                &command,
                C::NewArray
                    | C::ArrayMode(_)
                    | C::NewSurfaceArray
                    | C::SurfaceSelection(_)
                    | C::SurfaceGuide(..)
            );
            if let Err(error) = self.dispatch_instances(command) {
                if preview_command {
                    self.ui.instances.invalid = true;
                }
                self.ui.status = error;
            } else if open_settings {
                self.execute_action(Action::ShowPanel(crate::preferences::Tool::Brush), ctx);
            } else if show_array {
                self.execute_action(Action::ShowPanel(crate::preferences::Tool::Submodels), ctx);
            }
            return;
        }
        if matches!(command, Command::Undo | Command::Redo) && self.viewport.editing_modifiers() {
            let redo = matches!(command, Command::Redo);
            self.ui.status = if self.viewport.modifier_history(redo) {
                if redo {
                    "Redid preview edit"
                } else {
                    "Undid preview edit"
                }
            } else {
                "Apply or cancel the preview to use model history"
            }
            .into();
            self.ui.modifier_history = self.viewport.modifier_counts();
            ctx.request_repaint();
            return;
        }
        if matches!(command, Command::Undo | Command::Redo)
            && let Some(t) = &mut self.viewport.paths.topology
        {
            let redo = matches!(command, Command::Redo);
            if t.history(redo) {
                self.sync_path_history_state();
                ctx.request_repaint();
                return;
            }
            if t.has_lines()
                && !(redo
                    && self
                        .document
                        .topology_edit(true)
                        .is_some_and(|e| e.recipe == t.recipe))
            {
                self.ui.status = "Finish the topology draft before changing model history.".into();
                return;
            }
            let _ = self.dispatch_path(crate::command::PathCommand::Close);
        }
        if matches!(command, Command::Undo) && self.undo_tube_draft() {
            ctx.request_repaint();
            return;
        }
        if matches!(command, Command::Undo | Command::Redo)
            && let Err(error) = self.prepare_path_history()
        {
            self.ui.status = error;
            return;
        }
        if matches!(command, Command::Undo | Command::Redo) && self.ui.projection.open {
            self.clear_projection_preview();
        }
        let projection_changed = match command {
            Command::ResetView => true,
            Command::SetPerspective(value) => value != self.camera.perspective,
            Command::SetFieldOfView(value) => {
                value.is_finite() && value.clamp(20., 75.) != self.camera.field_of_view
            }
            _ => false,
        };
        if projection_changed && !self.viewport.editing_modifiers() {
            self.viewport.finish_transform_drag(&mut self.document);
        }
        // A new view must not change the projection underneath a latched
        // transform ring/axis. Keep the edit so far and require a fresh press.
        if matches!(
            command,
            Command::ZoomIn | Command::ZoomOut | Command::SetZoom(_) | Command::ResetView
        ) && (self.viewport.session.gesture == Some(crate::viewport::Gesture::Transform)
            || self.viewport.session.guided.dragging())
        {
            self.viewport.finish_transform_drag(&mut self.document);
        }
        if matches!(
            command,
            Command::SliceTool(_)
                | Command::SelectTool(_)
                | Command::TransformMode(_)
                | Command::TransformOperation(_)
                | Command::RequestPrimitive
                | Command::RequestShape(_)
                | Command::Undo
                | Command::Redo
        ) {
            self.ui.arrange_references = false;
            self.ui.edges.selecting = false;
            if !matches!(command, Command::Undo | Command::Redo) {
                self.ui.modeling.active = false;
            }
            self.viewport.cancel_reference_drag();
        }
        self.document.prepare_edit(command.edit_kind());
        let uv_attributes = matches!(
            command,
            Command::UvPack(_)
                | Command::UvPackSelected(..)
                | Command::UvTransform(..)
                | Command::UvReplace(_)
                | Command::UvRemove(_)
                | Command::UvClearMask
                | Command::UvSeams(_)
        );
        let result: Result<(), String> = match command {
            Command::SculptLayers(_) | Command::LayerSnapshot(_) | Command::ShapeSnapshot(_) => {
                unreachable!("routed before ordinary commands")
            }
            Command::Camera(_) => unreachable!("camera commands handled above"),
            Command::Texture(command) => self.texture_command(command),
            Command::ExportTextureMaps(recipe, path) => self.start_map_export(recipe, path),
            Command::CancelTextureMapsExport => {
                self.cancel_map_export();
                Ok(())
            }
            Command::DetailBake(command) => self.detail_bake_command(command),
            Command::UvUnwrap(automatic, padding) => {
                self.start_mesh_job(Operation::UvUnwrap(automatic, padding))
            }
            Command::UvPack(padding) => self
                .document
                .edit_uv("Auto arrange UV islands", |uv| uv.pack(padding)),
            Command::UvPackSelected(faces, padding) => {
                self.document.edit_uv("Arrange selected UV islands", |uv| {
                    uv.pack_selected(&faces, padding)
                })
            }
            Command::UvTransform(faces, offset, scale, angle) => {
                self.document.edit_uv("Transform UV islands", |uv| {
                    uv.transform(&faces, offset, scale, angle)
                })
            }
            Command::UvReplace(next) => self.document.edit_uv("Edit UV islands", |uv| {
                if uv.topology != next.topology {
                    return Err("UV edit is out of date".into());
                }
                *uv = *next;
                Ok(())
            }),
            Command::UvRemove(faces) => self
                .document
                .edit_uv("Remove UV islands", |uv| uv.remove_islands(&faces)),
            Command::UvClearMask => self.document.edit_uv("Clear UV mask", |uv| {
                uv.masks.clear();
                Ok(())
            }),
            Command::UvSeams(mark) => {
                let edges = self
                    .viewport
                    .modeling
                    .selected
                    .iter()
                    .filter_map(|c| {
                        if let crate::viewport::Component::Edge(e) = c {
                            Some(*e)
                        } else {
                            None
                        }
                    })
                    .collect();
                self.document.mark_uv_seams(edges, mark).map(|()| {
                    self.ui.wire = true;
                    self.viewport.modeling.revision = self.document.display_revision();
                })
            }
            Command::UvSelect(faces) => {
                let selected: std::collections::BTreeSet<_> = faces.into_iter().collect();
                self.viewport.modeling.selected =
                    crate::sculpt::uv::polygon_triangles(self.document.mesh())
                        .iter()
                        .enumerate()
                        .filter(|(_, fs)| fs.iter().any(|f| selected.contains(f)))
                        .map(|(i, _)| crate::viewport::Component::Face(i))
                        .collect();
                self.viewport.modeling.revision = self.document.display_revision();
                self.ui.transform_mode = crate::viewport::TransformMode::Sculpt;
                self.ui.slice_active = false;
                self.ui.selection_tool = None;
                self.ui.edges.selecting = false;
                self.ui.modeling.active = true;
                self.ui.modeling.mode = crate::viewport::ComponentMode::Face;
                self.ui.modeling.tool = crate::viewport::ModelTool::Select;
                Ok(())
            }
            Command::Path(_) | Command::Instances(_) => unreachable!(),
            command @ (Command::ModelingMode(..)
            | Command::ModelingComponent(..)
            | Command::ModelSnap
            | Command::ModelSnapApply
            | Command::ModelSnapCancel
            | Command::ModelSnapRetarget
            | Command::ClearModelSelection
            | Command::ModelResizeSelection(_)
            | Command::ModelSelectionHistory(_)
            | Command::ModelBoundary
            | Command::ModelTopology(..)
            | Command::ModelRepeat
            | Command::ModelPreviewFuse
            | Command::ModelBuildPaths
            | Command::ModelAcceptPaths
            | Command::ModelDiscardPaths
            | Command::ModelPreviewBoundary
            | Command::ModelApplyBoundary
            | Command::ModelCancelBoundary
            | Command::ModelCompareBoundary
            | Command::ModelApply
            | Command::ModelDissolveLoops
            | Command::ModelSelectLoop
            | Command::GroupModelSelection(..)) => self.dispatch_modeling(command),
            Command::EditEdges(edit) => self.start_mesh_job(Operation::Edges(edit)),
            Command::Mirror(axis, source_positive) => self.start_mesh_job(Operation::Mirror(
                crate::sculpt::MirrorOptions {
                    axis,
                    source_positive,
                    offset: self.document.symmetry().center.dot(axis.vector()),
                },
                self.ui.mirror_quad_bridge && self.document.mesh().quad_mirror_available(),
                self.ui.mirror_centreline,
            )),
            Command::Action(_) => unreachable!(),
            Command::AddReference(file) => self.add_reference(file),
            Command::ArrangeReferences(active) => {
                self.arrange_references(active);
                Ok(())
            }
            Command::PlaceReference(index, placement) => {
                self.viewport.cancel_reference_drag();
                self.document.place_reference(index, placement)
            }
            Command::RemoveReference(index) => {
                self.viewport.cancel_reference_drag();
                let result = self.document.remove_reference(index);
                if self.document.references().is_empty() {
                    self.arrange_references(false);
                }
                result
            }
            Command::SelectTool(active) => {
                self.viewport.finish_transform_drag(&mut self.document);
                self.ui.selection_tool = active;
                self.ui.slice_active = false;
                self.ui.transform_mode = crate::viewport::TransformMode::Sculpt;
                Ok(())
            }
            Command::ShowAllFaces => {
                self.viewport.cancel(&mut self.document);
                self.document.show_all_faces()
            }
            Command::InvertVisibility => {
                self.viewport.cancel(&mut self.document);
                self.document.invert_visibility()
            }
            Command::SplitSelectedFaces | Command::SplitDisconnectedIslands => {
                self.viewport.modeling.sync(&self.document);
                let faces = self.viewport.modeling.selected_faces();
                self.viewport.cancel(&mut self.document);
                let result = if matches!(command, Command::SplitSelectedFaces) {
                    self.document.split_selected_faces(&faces)
                } else {
                    self.document.split_disconnected_islands()
                };
                if result.is_ok() {
                    self.viewport.modeling.sync(&self.document);
                    self.ui.selected_vertex_group = None;
                    self.ui.status = if matches!(command, Command::SplitSelectedFaces) {
                        "Selected faces moved to a new visible, unmasked, unselected submodel in place. Subdivision/adaptive/voxel settings reset to the current surface. Undo restores both parts."
                    } else {
                        "Split into submodels in place. Surface attributes preserved; subdivision/adaptive/voxel settings reset to the current surface. Undo restores all parts."
                    }.into();
                }
                result
            }
            Command::SplitHidden | Command::DeleteHidden | Command::SplitMasked => {
                self.viewport.cancel(&mut self.document);
                let action = match command {
                    Command::SplitHidden => Action::SplitHidden,
                    Command::SplitMasked => Action::SplitMasked,
                    _ => Action::DeleteHidden,
                };
                self.ui.surface_edit_warning =
                    Some(crate::ui::SurfaceEditWarning::new(&self.document, action));
                Ok(())
            }
            Command::ConfirmSurfaceEdit(apply) => {
                if let Some(warning) = self.ui.surface_edit_warning.take() {
                    self.viewport.wait_for_release();
                    if !apply {
                        Ok(())
                    } else if warning.revision != self.document.source_revision()
                        || warning.model != self.document.active_model_index()
                    {
                        Err("The model changed; open the surface operation again".into())
                    } else {
                        let result = match warning.action {
                            Action::SplitHidden => self.document.split_hidden(),
                            Action::SplitMasked => self.document.split_masked(),
                            _ => self.document.delete_hidden(),
                        };
                        result.map(|()| {
                            self.viewport.modeling.sync(&self.document);
                            self.ui.selected_vertex_group = None;
                            self.ui.status = match warning.action {
                                Action::SplitHidden => "Hidden faces moved to a new visible, unmasked, unselected submodel. Undo restores the original.",
                                Action::SplitMasked => "Masked faces moved to a new visible, unmasked, unselected submodel. Undo restores the original.",
                                _ => "Hidden faces deleted; cut boundaries remain open. Undo restores the original.",
                            }.into();
                        })
                    }
                } else {
                    Ok(())
                }
            }
            Command::SliceTool(active) => {
                self.ui.selection_tool = None;
                self.viewport.finish_transform_drag(&mut self.document);
                self.ui.slice_active = active;
                self.ui.transform_mode = crate::viewport::TransformMode::Sculpt;
                self.ui.status = if active {
                    "Slice: draw a line across the active model; release to apply; Esc exits Slice"
                } else {
                    "Sculpt mode"
                }
                .into();
                Ok(())
            }
            Command::Request(action) => {
                self.request(action, ctx);
                Ok(())
            }
            Command::BrowseTextureExportFolder(bake) => {
                let mut result = Ok(());
                if self.texture_export_folder_dialog.is_none() {
                    let busy = if bake {
                        self.ui.detail_bake.exporting || self.ui.detail_bake.busy
                    } else {
                        self.ui.uv.texture_set_busy
                    };
                    if !busy {
                        let path = if bake {
                            &self.ui.detail_bake.export_directory
                        } else {
                            &self.ui.uv.texture_set_path
                        };
                        let initial = std::path::Path::new(path.trim())
                            .parent()
                            .filter(|p| p.is_dir())
                            .unwrap_or(std::path::Path::new("."))
                            .to_path_buf();
                        match super::native_project_dialog::spawn_folder(initial, ctx.clone()) {
                            Ok(receiver) => {
                                self.texture_export_folder_dialog = Some((bake, receiver))
                            }
                            Err(error) => result = Err(error),
                        }
                    }
                }
                result
            }
            Command::BrowseProject(operation) => {
                if self.ui.pending.is_none() {
                    self.browse_project(operation, ctx);
                }
                Ok(())
            }
            Command::ChooseTubeAlpha(id, profile) => {
                self.apply_tube_silhouette_profile(id, profile)
            }
            Command::BrowseAsset(asset) => {
                self.browse_asset(asset);
                Ok(())
            }
            Command::NavigateProjectFiles(path) => {
                self.navigate_project_files(&path);
                Ok(())
            }
            Command::AcceptProjectFile(acceptance) => {
                self.accept_project_file(acceptance, ctx);
                Ok(())
            }
            Command::CancelProjectFile => {
                self.native_project_dialog = None;
                self.ui.file_picker = None;
                self.viewport.wait_for_release();
                Ok(())
            }
            Command::Save => {
                if !self.document.has_saved_path()
                    || !persistence::same_path(&self.ui.path, self.document.current_path())
                {
                    self.browse_project(crate::command::ProjectOperation::SaveAs, ctx);
                } else {
                    let path = self.ui.path.clone();
                    self.save_to(&path);
                }
                Ok(())
            }
            Command::AssignModelMaterial(material) => self.document.assign_model_material(material),
            Command::SaveMaterial(asset) => self.document.save_material(asset),
            Command::SaveMaterialToLibrary(asset) => {
                self.ui.preferences.materials.save_asset(&asset).map(|()| {
                    self.ui.status =
                        "Saved to personal library. Project Undo does not change library presets."
                            .into();
                })
            }
            Command::RemoveMaterial(id) => self.document.remove_material(id).map(|()| {
                self.ui.status =
                    "Removed material; existing paint is preserved. Undo restores the material."
                        .into();
            }),
            Command::FillAllMaterial(brush) => self.document.fill_all_material(&brush),
            Command::FillMaterial(brush) => self.document.fill_material(&brush),
            Command::BrowseExport(format) => {
                self.browse_export(format);
                Ok(())
            }
            Command::CancelExport => {
                if let Some(job) = &self.export_job {
                    job.cancel();
                }
                Ok(())
            }
            Command::Export => {
                let path = std::path::Path::new(&self.ui.path).with_extension("obj");
                persistence::export_obj(&path.to_string_lossy(), self.document.mesh())
                    .map(|()| self.ui.status = format!("Exported {}", path.display()))
            }
            Command::Undo => {
                let dragging = self.viewport.session.gesture.is_some();
                self.viewport.finish_transform_drag(&mut self.document);
                if dragging {
                    self.viewport.wait_for_release();
                }
                let label = self.document.undo_label();
                let topology = self.document.topology_edit(false).cloned();
                self.document.undo();
                self.refresh_path_after_history();
                if let Some(edit) = &topology {
                    self.ui.modeling.projection.target = edit.target;
                    self.ui.modeling.projection.enabled = edit.projecting;
                    self.ui.wire = edit.wire;
                    self.ui.wire_active_only = edit.active_only;
                }
                if let Some(edit) = topology
                    && self
                        .dispatch_path(crate::command::PathCommand::ActivateTopology)
                        .is_ok()
                {
                    self.viewport.paths.topology = Some(
                        crate::viewport::paths::topology::Draft::new(&self.document, edit.recipe),
                    );
                    self.sync_path_history_state();
                }
                self.refresh_object_after_history();
                self.ui.status =
                    label.map_or("Nothing to undo".into(), |label| format!("Undid: {label}"));
                Ok(())
            }
            Command::Redo => {
                let dragging = self.viewport.session.gesture.is_some();
                self.viewport.finish_transform_drag(&mut self.document);
                if dragging {
                    self.viewport.wait_for_release();
                }
                let label = self.document.redo_label();
                let topology = self.document.topology_edit(true).is_some();
                self.document.redo();
                self.refresh_path_after_history();
                if topology
                    && let Some(reference) =
                        self.document.model(self.document.active_model_index() + 1)
                {
                    self.edit_generated_topology(reference.metadata.model_id);
                }
                self.refresh_object_after_history();
                self.ui.status =
                    label.map_or("Nothing to redo".into(), |label| format!("Redid: {label}"));
                Ok(())
            }
            Command::RequestModelingPrimitive => {
                self.viewport.cancel(&mut self.document);
                let mut primitive =
                    crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Cube);
                primitive.divisions = [3; 3];
                self.ui.modeling_primitive = Some((primitive, self.document.display_revision()));
                self.ui.primitive_warning = Some((
                    self.document.active_model_index(),
                    self.document
                        .model(self.document.active_model_index())
                        .unwrap()
                        .name
                        .into(),
                    None,
                ));
                Ok(())
            }
            request @ (Command::RequestPrimitive | Command::RequestShape(_)) => {
                self.ui.modeling_primitive = None;
                self.ui.selection_tool = None;
                self.ui.slice_active = false;
                self.viewport.cancel(&mut self.document);
                if self.document.primitive().is_some() {
                    self.ui.primitive_controls_requested = true;
                } else {
                    self.ui.primitive_warning = Some((
                        self.document.active_model_index(),
                        self.document
                            .model(self.document.active_model_index())
                            .unwrap()
                            .name
                            .into(),
                        match request {
                            Command::RequestShape(p) => Some(Box::new(p)),
                            _ => None,
                        },
                    ));
                }
                Ok(())
            }
            Command::CancelPrimitive => {
                self.ui.primitive_warning = None;
                self.ui.modeling_primitive = None;
                Ok(())
            }
            Command::ConfirmPrimitive => {
                let modeling = self.ui.modeling_primitive.take();
                if let Some((index, name, shape)) = self.ui.primitive_warning.take() {
                    if modeling
                        .as_ref()
                        .is_some_and(|(_, revision)| *revision != self.document.display_revision())
                        || self.document.active_model_index() != index
                        || self.document.model(index).is_none_or(|m| m.name != name)
                    {
                        Err("Submodel changed; request primitive replacement again".into())
                    } else if let Some((primitive, _)) = modeling {
                        self.document
                            .initialize_modeling_primitive(primitive)
                            .map(|()| {
                                self.ui.primitive_controls_requested = false;
                                self.dispatch(Command::ModelingMode(true), ctx);
                                self.dispatch(
                                    Command::ModelingComponent(
                                        crate::viewport::ComponentMode::Face,
                                    ),
                                    ctx,
                                );
                                self.ui.status =
                                    "Modeling cube ready · Undo restores the previous model".into();
                            })
                    } else {
                        self.document.initialize_shape(*shape.unwrap_or_default()).map(|()| {self.ui.primitive_controls_requested=true;self.ui.transform_mode=crate::viewport::TransformMode::Sculpt;self.ui.status="Parametric primitive: drag shape handles or edit parameters; convert when ready to sculpt".into();})
                    }
                } else {
                    Ok(())
                }
            }
            Command::UpdatePrimitive(primitive) => self.document.update_primitive(primitive),
            Command::ConvertPrimitive => {
                self.viewport.cancel(&mut self.document);
                self.document.convert_primitive().map(|()| {
                    self.ui.primitive_controls_requested = false;
                    self.ui.status =
                        "Primitive converted: geometry is now editable with sculpt brushes".into();
                })
            }
            Command::EditGizmo(edit) => {
                self.viewport.finish_transform_drag(&mut self.document);
                self.ui.edit_gizmo = edit;
                self.ui.status = if edit {
                    "Edit gizmo: move the pivot or rotate axes; geometry is unchanged. Esc cancels the current gizmo drag."
                } else {
                    "Affect model: transforms use the current gizmo pivot and axes"
                }.into();
                if edit
                    && matches!(
                        self.ui.transform_operation,
                        crate::viewport::TransformOperation::Scale
                            | crate::viewport::TransformOperation::Cage
                    )
                {
                    self.ui.transform_operation = crate::viewport::TransformOperation::Universal;
                }
                Ok(())
            }
            Command::ResetTransformAxes | Command::ResetTransformGizmo => {
                self.viewport.finish_transform_drag(&mut self.document);
                self.viewport.reset_transform_axes();
                if matches!(command, Command::ResetTransformGizmo) {
                    self.viewport
                        .reset_transform_pivot(&self.document, self.ui.transform_mode);
                }
                Ok(())
            }
            Command::TransformSpace(space) => {
                self.viewport.finish_transform_drag(&mut self.document);
                self.ui.transform_space = space;
                Ok(())
            }
            Command::TransformMode(mode) => {
                self.activate_transform(mode);
                Ok(())
            }
            Command::TransformOperation(operation) => {
                use crate::viewport::{TransformMode as Mode, TransformOperation as Op};
                if self.ui.edit_gizmo && operation == Op::Scale {
                    self.ui.status =
                        "Gizmos cannot be scaled; choose Affect model to scale geometry".into();
                    return;
                }
                if operation == Op::Cage {
                    if !self.ui.boolean_enabled
                        && self.ui.transform_mode == Mode::World
                        && self.ui.transform_operation == Op::Cage
                    {
                        self.activate_transform(Mode::Sculpt);
                        return;
                    }
                    if let Err(e) = self.document.require_sculpt_mesh() {
                        self.ui.status = e;
                        return;
                    }
                    if !self.document.active_visible() || self.document.mesh().vertices.is_empty() {
                        self.ui.status = "Select a visible mesh to fit the frame".into();
                        return;
                    }
                    if self.ui.boolean_enabled {
                        self.toggle_boolean_preview();
                    }
                    self.viewport.object_brush = None;
                    self.document.selected_instance = None;
                }
                let mode = match operation {
                    Op::PlaceLine => Mode::ActionLine,
                    Op::Cage | Op::PlacePivot | Op::Universal => Mode::World,
                    _ if self.ui.transform_mode == Mode::Sculpt => Mode::World,
                    _ => self.ui.transform_mode,
                };
                self.activate_transform(mode);
                if matches!(operation, Op::Scale | Op::Cage) {
                    self.ui.edit_gizmo = false;
                }
                self.ui.transform_operation = operation;
                self.ui.status = operation.hint().into();
                Ok(())
            }
            Command::ResetTransformPivot => {
                self.viewport.finish_transform_drag(&mut self.document);
                self.viewport
                    .reset_transform_pivot(&self.document, self.ui.transform_mode);
                self.ui.status = "Pivot reset to active model center".into();
                Ok(())
            }
            Command::RespectTransformMask(respect) => {
                self.viewport.finish_transform_drag(&mut self.document);
                self.ui.respect_transform_mask = respect;
                Ok(())
            }
            Command::ToggleBooleanResult => {
                self.toggle_boolean_preview();
                Ok(())
            }
            Command::BooleanMethod(method) => {
                self.document.set_boolean_method(method);
                Ok(())
            }
            Command::BooleanResolution(r) => self.document.set_boolean_resolution(r),
            Command::BakeBoolean => self.bake_boolean_preview(),
            Command::ToggleXray(index) => {
                let previous = self.document.display_revision();
                self.document.toggle_xray(index);
                self.viewport
                    .refresh_modifier_display(&self.document, previous);
                Ok(())
            }
            command @ (Command::EditSubmodel(..)
            | Command::ReorderSubmodel(..)
            | Command::AddGroup(..)
            | Command::RemoveGroup(..)
            | Command::ReorderGroup(..)
            | Command::GroupVisible(..)
            | Command::SelectSubmodel(..)
            | Command::DeleteSubmodel
            | Command::ConfirmDeleteSubmodel(_)
            | Command::MergeDown
            | Command::DuplicateModel
            | Command::ExtractMasked) => self.dispatch_scene(command),
            Command::GrowMask(grow) => {
                self.viewport.cancel(&mut self.document);
                self.document.grow_mask(grow)
            }
            Command::MaskIntensity(amount) => {
                self.viewport.cancel(&mut self.document);
                self.document.set_mask_intensity(amount)
            }
            Command::BlurMask | Command::SharpenMask => {
                self.viewport.cancel(&mut self.document);
                self.viewport.wait_for_release();
                if matches!(command, Command::BlurMask) {
                    self.document.blur_mask()
                } else {
                    self.document.sharpen_mask()
                }
            }
            Command::MaskThreshold(amount) => self.document.set_mask_threshold(amount),
            Command::CreateVertexGroup(name, all) => {
                self.viewport.cancel(&mut self.document);
                self.document.create_vertex_group(name, all).map(|index| {
                    self.ui.selected_vertex_group =
                        Some((self.document.active_model_index(), index));
                    self.ui.vertex_group_rename =
                        self.document.mesh().vertex_groups[index].name.clone();
                    self.ui.vertex_group_name.clear();
                    self.ui.modeling.group = index;
                    self.ui.status = "Vertex group created".into();
                })
            }
            Command::AssignMaskToGroup(index, remove) => {
                self.viewport.cancel(&mut self.document);
                self.document
                    .assign_mask_to_group(index, remove)
                    .map(|target| {
                        self.ui.selected_vertex_group =
                            target.map(|g| (self.document.active_model_index(), g));
                        self.ui.vertex_group_rename = target
                            .map(|g| self.document.mesh().vertex_groups[g].name.clone())
                            .unwrap_or_default();
                        self.ui.modeling.group = target.unwrap_or(0);
                    })
            }
            Command::MaskVertexGroup(index) => {
                self.viewport.cancel(&mut self.document);
                self.document.mask_from_group(index)
            }
            Command::RenameVertexGroup(index, name) => {
                self.document.rename_vertex_group(index, name)
            }
            Command::VertexGroupVisible(index, visible) => {
                self.viewport.cancel(&mut self.document);
                self.document.set_vertex_group_visible(index, visible)
            }
            Command::DeleteVertexGroup(index) => {
                self.ui.selected_vertex_group = None;
                self.document.remove_vertex_group(index)
            }
            Command::SetTemporaryThickness(value) => {
                self.viewport.cancel(&mut self.document);
                self.document.set_temporary_thickness(value)
            }
            Command::ApplyThickness => {
                self.viewport.cancel(&mut self.document);
                self.document
                    .apply_thickness()
                    .map(|()| self.ui.status = "Thickness applied; closed shell created".into())
            }
            Command::InvertMask => {
                self.viewport.cancel(&mut self.document);
                self.document
                    .invert_mask()
                    .map(|()| self.ui.status = "Mask inverted".into())
            }
            Command::DeleteMasked => {
                self.viewport.cancel(&mut self.document);
                self.document.delete_masked().map(|changed| {
                    self.ui.status = if changed {
                        "Masked surface deleted; subdivision levels reset".into()
                    } else {
                        "No complete faces meet the mask threshold".into()
                    };
                })
            }
            Command::ClearMask => {
                self.viewport.cancel(&mut self.document);
                self.document.clear_mask();
                Ok(())
            }
            Command::OpenProjection => self.open_projection(),
            Command::OpenPanels => self.open_panels(),
            Command::OpenRetopology => self.open_retopology(),
            Command::OpenFusion => self.open_fusion(),
            Command::DiscoverFusion => self.discover_fusion(),
            Command::PreviewFusion => self.preview_fusion(),
            Command::ClearFusion => {
                self.clear_fusion();
                Ok(())
            }
            Command::ApplyFusion => self.apply_fusion(),
            Command::CancelFusion => {
                self.cancel_fusion();
                Ok(())
            }
            Command::OpenRelaxation => self.open_relaxation(),
            Command::KeepProjectionReference => {
                self.viewport.cancel(&mut self.document);
                self.document.preserve_projection_reference().map(|index| {
                    self.ui.projection.source = Some(crate::document::ProjectionSource::Submodel(index));
                    self.ui.status = "Reference copy saved below the active model. Remesh or sculpt the target, then choose Project details.".into();
                })
            }
            Command::PreviewProjection => self.start_projection(),
            Command::ClearProjectionPreview => {
                if self.ui.projection.open
                    && self.ui.projection.mode == crate::ui::SurfaceMode::Panels
                {
                    let current = self.ui.projection.panels.key(&self.document);
                    let selection_changed = self
                        .projection
                        .draft
                        .as_ref()
                        .and_then(|d| d.panels.as_ref().map(|p| &p.key))
                        .or_else(|| {
                            self.projection
                                .worker
                                .as_ref()
                                .and_then(|w| w.panel_key.as_ref())
                        })
                        .or_else(|| self.projection.panel_display.as_ref().map(|d| &d.key))
                        .is_some_and(|old| !old.same_selection(&current));
                    self.invalidate_panel_preview();
                    if selection_changed {
                        self.start_panel_selection()
                    } else {
                        Ok(())
                    }
                } else {
                    self.clear_projection_preview();
                    Ok(())
                }
            }
            Command::ApplyProjection => self.apply_projection(),
            Command::CancelProjection => {
                self.cancel_projection();
                Ok(())
            }
            Command::SealHoles => self.open_repair(),
            command @ (Command::Subdivide
            | Command::Remesh
            | Command::CancelMeshJob
            | Command::SetMeshLevel(..)
            | Command::DeleteLowerLevels
            | Command::DeleteHigherLevels
            | Command::SetAdaptive(..)
            | Command::SetDynamicMesh(..)
            | Command::SetRemeshResolution(..)
            | Command::SetRemeshTopology(..)
            | Command::SetQuadRemeshAlgorithm(..)
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::SetZoom(..)
            | Command::ResetView
            | Command::SetPerspective(..)
            | Command::SetFieldOfView(..)
            | Command::SetSymmetry(..)) => self.dispatch_mesh(command),
            command @ (Command::AddBrush(..)
            | Command::AddAlphaDragBrush
            | Command::DuplicateBrush(..)
            | Command::UpdateBrush(..)
            | Command::SaveAlpha(..)
            | Command::RemoveAlpha(..)
            | Command::UseAlpha(..)
            | Command::ExportAlpha(..)
            | Command::SetStencil(..)
            | Command::AttachStencil
            | Command::SavePreset(..)
            | Command::CaptureBrushIcon(..)
            | Command::ExportIconImage(..)
            | Command::ExportBrushLibrary) => self.dispatch_brushes(command, ctx),
            Command::SaveAndContinue => {
                if let Some(action) = self.ui.pending.clone() {
                    let path = self.ui.pending_save_path.clone();
                    if matches!(&action,PendingAction::Open(target) if persistence::same_path(&path,target))
                    {
                        self.ui.status="Choose a different save path to avoid overwriting the project you are opening".into();
                    } else if !self.document.has_saved_path()
                        || !persistence::same_path(&path, self.document.current_path())
                    {
                        self.browse_project(crate::command::ProjectOperation::SaveAndContinue, ctx);
                    } else if self.save_to(&path) {
                        self.ui.pending = None;
                        self.execute_pending(action, ctx);
                    }
                }
                Ok(())
            }
            Command::DiscardAndContinue => {
                if let Some(action) = self.ui.pending.take() {
                    self.execute_pending(action, ctx);
                }
                Ok(())
            }
            Command::CancelPending => {
                self.ui.pending = None;
                Ok(())
            }
        };
        if result.is_ok() && uv_attributes {
            self.viewport
                .modeling
                .accept_attribute_revision(&self.document);
        }
        if let Err(error) = result {
            self.diagnostic_warning("An application command failed; detailed error text withheld to exclude personal paths");
            if self.ui.projection.open && self.ui.projection.mode == crate::ui::SurfaceMode::Panels
            {
                self.ui.projection.error = Some(error.clone());
            }
            if self.ui.fusion.open {
                self.ui.fusion.show_error(error.clone());
            }
            self.ui.status = error;
        }
    }
}

impl App {
    pub(super) fn poll_texture_export_folder_dialog(&mut self, ctx: &egui::Context) {
        let Some((bake, receiver)) = &self.texture_export_folder_dialog else {
            return;
        };
        let selection = match receiver.try_recv() {
            Ok(selection) => selection,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("The export folder chooser closed unexpectedly.".into())
            }
        };
        let bake = *bake;
        self.texture_export_folder_dialog = None;
        match selection {
            Ok(Some(_))
                if self.ui.uv.texture_set_busy
                    || self.ui.detail_bake.busy
                    || self.ui.detail_bake.exporting =>
            {
                self.ui.status = "Export destination kept while an operation is running. Choose a folder after it finishes.".into();
            }
            Ok(Some(parent)) => {
                let path = if bake {
                    &mut self.ui.detail_bake.export_directory
                } else {
                    &mut self.ui.uv.texture_set_path
                };
                let name = std::path::Path::new(path.as_str())
                    .file_name()
                    .filter(|n| !n.is_empty())
                    .unwrap_or(std::ffi::OsStr::new("textures"));
                let chosen = parent.join(name).to_string_lossy().into_owned();
                *path = chosen;
            }
            Ok(None) => {}
            Err(error) => {
                if bake {
                    self.ui.detail_bake.notice = error.clone();
                } else {
                    self.ui.uv.texture_set_notice = error.clone();
                }
                self.ui.status = error;
            }
        }
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod texture_export_folder_tests {
    use super::*;

    #[test]
    fn late_folder_choice_keeps_the_running_exports_destination() {
        for bake in [false, true] {
            let mut app = App::default();
            app.ui.uv.texture_set_path = "paint/original".into();
            app.ui.detail_bake.export_directory = "bake/original".into();
            app.ui.uv.texture_set_busy = !bake;
            app.ui.detail_bake.exporting = bake;
            let before = app.document.project();
            let (send, receive) = std::sync::mpsc::channel();
            app.texture_export_folder_dialog = Some((bake, receive));
            send.send(Ok(Some(std::env::temp_dir()))).unwrap();
            app.poll_texture_export_folder_dialog(&egui::Context::default());
            assert_eq!(app.ui.uv.texture_set_path, "paint/original");
            assert_eq!(app.ui.detail_bake.export_directory, "bake/original");
            assert!(app.document.project() == before);
        }
    }

    #[test]
    fn folder_chooser_cancel_preserves_both_export_destinations() {
        let mut app = App::default();
        app.ui.uv.texture_set_path = "paint/old".into();
        app.ui.detail_bake.export_directory = "bake/old".into();
        for bake in [false, true] {
            let (send, receive) = std::sync::mpsc::channel();
            app.texture_export_folder_dialog = Some((bake, receive));
            send.send(Ok(None)).unwrap();
            app.poll_texture_export_folder_dialog(&egui::Context::default());
            assert_eq!(app.ui.uv.texture_set_path, "paint/old");
            assert_eq!(app.ui.detail_bake.export_directory, "bake/old");
            assert!(app.texture_export_folder_dialog.is_none());
        }
    }

    #[test]
    fn folder_chooser_updates_only_requested_destination_and_preserves_child_name() {
        let mut app = App::default();
        app.ui.uv.texture_set_path = "paint/paint-set".into();
        app.ui.detail_bake.export_directory = "bake/detail-set".into();
        let parent = std::env::temp_dir().join("chosen-parent");
        for bake in [false, true] {
            let (send, receive) = std::sync::mpsc::channel();
            app.texture_export_folder_dialog = Some((bake, receive));
            send.send(Ok(Some(parent.clone()))).unwrap();
            app.poll_texture_export_folder_dialog(&egui::Context::default());
            if bake {
                assert_eq!(
                    std::path::Path::new(&app.ui.detail_bake.export_directory),
                    parent.join("detail-set")
                );
            } else {
                assert_eq!(
                    std::path::Path::new(&app.ui.uv.texture_set_path),
                    parent.join("paint-set")
                );
                assert_eq!(app.ui.detail_bake.export_directory, "bake/detail-set");
            }
        }
    }
}
