//! Restricted editing surface for preserving fixed-topology sculpt layers.
//!
//! The document is never returned mutably: normal modelling operations, mesh
//! replacement, remesh and mutable previews cannot bypass layer validation.
use super::*;
use crate::sculpt::{
    StrokeMode, Vec3,
    sculpt_layers::{MAX_SCULPT_LAYERS, SculptLayer, SculptLayerStack, finite, topology_key},
};
use std::sync::Arc;

const MAX_STROKE_DABS: usize = 8192;
const MIN_RECORDING_STRENGTH: f32 = 0.001;

/// An explicit, fixed-topology editing session for named sculpt deformation
/// layers. Provides the real geometric brush engine without access to
/// topology-changing commands. The experimental desktop uses a dedicated
/// workspace format; only a baked copy can use the ordinary .clay format.
pub struct SculptLayerSession {
    document: Document,
}

impl SculptLayerSession {
    /// Start a layer session from an in-memory snapshot or an ordinary project.
    /// This does not change the input on disk.
    pub fn open(project: Project, path: &str) -> Result<Self, String> {
        let mut document = Document::default();
        document.install_project(project, path)?;
        Ok(Self { document })
    }

    /// Read-only access to the composed mesh, settings and edit history.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// In-memory snapshot. The ordinary project serializer refuses editable
    /// layer data, so use baked_project for an explicit saveable copy.
    pub fn project(&self) -> Project {
        self.document.project()
    }

    /// Produce an explicitly flattened copy. The original session, history,
    /// base and editable layers remain untouched.
    pub fn baked_project(&self) -> Project {
        let mut project = self.project();
        project.mesh_settings.sculpt_layers = None;
        for model in &mut project.submodels {
            model.mesh_settings.sculpt_layers = None;
        }
        project.version = Project::VERSION;
        project
    }

    pub fn layers(&self) -> Option<&SculptLayerStack> {
        self.document.geometry.settings.sculpt_layers.as_ref()
    }

    pub fn select_model(&mut self, model: usize) -> Result<(), String> {
        self.document.select_submodel(model)
    }

    pub fn set_symmetry(&mut self, symmetry: Symmetry) -> Result<(), String> {
        self.document.set_symmetry(symmetry)
    }

    pub fn undo(&mut self) {
        self.document.undo();
    }

    pub fn redo(&mut self) {
        self.document.redo();
    }

    pub fn create_layer(&mut self, name: &str) -> Result<usize, String> {
        let geometry = &self.document.geometry;
        SculptLayerStack::require_fixed(&geometry.settings, &geometry.mesh)?;
        let mut next = geometry.clone();
        let stack = next
            .settings
            .sculpt_layers
            .get_or_insert_with(|| SculptLayerStack {
                base: next.mesh.vertices.clone().into(),
                topology: topology_key(&next.mesh),
                layers: Vec::new(),
                active: None,
            });
        if stack.layers.len() >= MAX_SCULPT_LAYERS {
            return Err("Keep up to 16 sculpt layers per model".into());
        }
        let index = stack.layers.len();
        stack.layers.push(SculptLayer {
            name: name.trim().into(),
            visible: true,
            strength: 1.,
            offsets: Arc::default(),
        });
        stack.active = Some(index);
        self.commit(next, "Add sculpt layer", None)?;
        Ok(index)
    }

    /// Select a named layer by row, or select the Base with None.
    pub fn select_layer(&mut self, index: Option<usize>) -> Result<(), String> {
        self.edit("Select sculpt layer", |stack| {
            if index.is_some_and(|i| i >= stack.layers.len()) {
                return Err("Sculpt layer no longer exists".into());
            }
            stack.active = index;
            Ok(())
        })
    }

    pub fn rename_layer(&mut self, index: usize, name: &str) -> Result<(), String> {
        self.edit("Rename sculpt layer", |stack| {
            layer_mut(stack, index)?.name = name.trim().into();
            Ok(())
        })
    }

    pub fn set_layer_visible(&mut self, index: usize, visible: bool) -> Result<(), String> {
        self.edit("Set sculpt layer visibility", |stack| {
            layer_mut(stack, index)?.visible = visible;
            Ok(())
        })
    }

    pub fn set_layer_strength(&mut self, index: usize, strength: f32) -> Result<(), String> {
        if !strength.is_finite() || !(0. ..=1.).contains(&strength) {
            return Err("Sculpt layer strength must be between zero and one".into());
        }
        self.edit("Set sculpt layer strength", |stack| {
            layer_mut(stack, index)?.strength = strength;
            Ok(())
        })
    }

    pub fn delete_layer(&mut self, index: usize) -> Result<(), String> {
        let mut next = self.document.geometry.clone();
        let stack = stack_mut(&mut next.settings)?;
        layer_mut(stack, index)?;
        stack.layers.remove(index);
        stack.active = stack.active.and_then(|selected| {
            if selected == index {
                None
            } else {
                Some(selected - usize::from(selected > index))
            }
        });
        if stack.layers.is_empty() {
            next.mesh.vertices.copy_from_slice(&stack.base);
            next.settings.sculpt_layers = None;
        } else {
            stack.compose(&mut next.mesh.vertices);
        }
        self.commit(next, "Delete sculpt layer", None)
    }

    /// Explicitly flatten the *visible* result of the active model. The
    /// existing mesh does not change and the layer stack is restored by Undo.
    pub fn bake_active_model(&mut self) -> Result<(), String> {
        let mut next = self.document.geometry.clone();
        if next.settings.sculpt_layers.take().is_none() {
            return Ok(());
        }
        self.commit(next, "Bake visible sculpt layers", None)
    }

    /// Apply one already-sampled freehand stroke through the geometric brush
    /// engine in an isolated fixed-topology document. It becomes one Undo.
    /// Unsupported brushes never mutate the layered document.
    pub fn record_stroke(&mut self, brush: &Brush, dabs: &[Dab]) -> Result<bool, String> {
        let Some(mut result) = self.sculpted_mesh(brush, dabs)? else {
            return Ok(false);
        };
        let first = dabs[0];
        let source = &self.document.geometry;
        let positions = std::mem::replace(&mut result.vertices, source.mesh.vertices.clone());
        if result != source.mesh {
            return Err("This stroke changed mesh topology or attributes; sculpt layers were left untouched".into());
        }
        if positions == source.mesh.vertices {
            return Ok(false);
        }
        let mut next = source.clone();
        let stack = stack_mut(&mut next.settings)?;
        if let Some(index) = stack.active {
            let layer = &mut stack.layers[index];
            let offsets = Arc::make_mut(&mut layer.offsets);
            for (vertex, (&past, &now)) in source.mesh.vertices.iter().zip(&positions).enumerate() {
                if past != now {
                    let value = offsets.entry(vertex).or_default();
                    *value = *value + (now - past) * (1. / layer.strength);
                    if *value == Vec3::default() {
                        offsets.remove(&vertex);
                    }
                }
            }
        } else {
            for (base, (&past, &now)) in Arc::make_mut(&mut stack.base)
                .iter_mut()
                .zip(source.mesh.vertices.iter().zip(&positions))
            {
                *base = *base + (now - past);
            }
        }
        stack.compose(&mut next.mesh.vertices);
        if next.mesh.vertices == source.mesh.vertices {
            return Ok(false);
        }
        let settings = self.document.stroke_edit_settings(brush, first);
        self.commit(next, "Sculpt layer stroke", Some(settings))?;
        Ok(true)
    }

    /// Uses the same scratch brush engine as commit. Never touches the
    /// workspace's visible document, edit history or recovery revision.
    pub(crate) fn preview_stroke(
        &self,
        brush: &Brush,
        dabs: &[Dab],
    ) -> Result<Option<Mesh>, String> {
        self.sculpted_mesh(brush, dabs)
    }

    fn sculpted_mesh(&self, brush: &Brush, dabs: &[Dab]) -> Result<Option<Mesh>, String> {
        validate_brush(brush)?;
        if !matches!(
            brush.kind,
            Kind::Standard
                | Kind::Clay
                | Kind::Inflate
                | Kind::Smooth
                | Kind::Flatten
                | Kind::Polish
                | Kind::Pinch
                | Kind::Crease
        ) || brush.effective_stroke_mode() != StrokeMode::Freehand
        {
            return Err(
                "This sculpt-layer session supports fixed-topology freehand geometry brushes only"
                    .into(),
            );
        }
        if dabs.len() > MAX_STROKE_DABS
            || dabs.iter().any(|dab| {
                ![dab.center, dab.normal, dab.right, dab.up, dab.delta]
                    .into_iter()
                    .all(finite)
                    || !dab.radius.is_finite()
                    || dab.radius <= 0.
                    || !(0. ..=1.).contains(&dab.pressure)
            })
        {
            return Err("Invalid or oversized layered sculpt stroke".into());
        }
        if dabs.is_empty() {
            return Ok(None);
        }
        if !self.document.active_visible() {
            return Err("Show the active model before recording a sculpt stroke".into());
        }
        let source = &self.document.geometry;
        let stack = source
            .settings
            .sculpt_layers
            .as_ref()
            .ok_or("Create a sculpt layer first")?;
        if let Some(index) = stack.active {
            let layer = &stack.layers[index];
            if !layer.visible || layer.strength < MIN_RECORDING_STRENGTH {
                return Err(
                    "Show the active layer and raise its strength before recording a stroke".into(),
                );
            }
        }
        let scratch_geometry = Geometry::new(source.mesh.clone());
        let mut scratch = Document {
            geometry: scratch_geometry,
            symmetry: self.document.symmetry.clone(),
            ..Default::default()
        };
        scratch.begin_stroke_with_snapshot(false);
        for &dab in dabs {
            scratch.apply_dab(brush, dab);
        }
        scratch.end_stroke();
        let result = scratch.geometry.mesh;
        if result.vertices.len() != source.mesh.vertices.len() {
            return Err(
                "This stroke changed vertex count; sculpt layers were left untouched".into(),
            );
        }
        Ok(Some(result))
    }

    fn edit(
        &mut self,
        label: &'static str,
        edit: impl FnOnce(&mut SculptLayerStack) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut next = self.document.geometry.clone();
        let stack = stack_mut(&mut next.settings)?;
        edit(stack)?;
        stack.compose(&mut next.mesh.vertices);
        self.commit(next, label, None)
    }

    fn commit(
        &mut self,
        geometry: Geometry,
        label: &'static str,
        settings: Option<crate::diagnostics::EditSettings>,
    ) -> Result<(), String> {
        if self.document.geometry == geometry {
            return Ok(());
        }
        // Submodels are never mutated here. Apply the budget to the whole
        // project before replacing the validated active mesh.
        let count = std::iter::once(&geometry.settings)
            .chain(geometry.submodels.iter().map(|model| &model.mesh_settings))
            .filter_map(|settings| settings.sculpt_layers.as_ref())
            .map(SculptLayerStack::position_count)
            .sum::<usize>();
        if count > crate::sculpt::sculpt_layers::MAX_LAYER_POSITIONS {
            return Err("Sculpt layers exceed the project position budget".into());
        }
        self.document
            .replace_geometry_recorded(geometry, label, settings)
    }
}

fn stack_mut(settings: &mut MeshSettings) -> Result<&mut SculptLayerStack, String> {
    settings
        .sculpt_layers
        .as_mut()
        .ok_or("Create a sculpt layer first".into())
}

fn layer_mut(stack: &mut SculptLayerStack, index: usize) -> Result<&mut SculptLayer, String> {
    stack
        .layers
        .get_mut(index)
        .ok_or("Sculpt layer no longer exists".into())
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;

    fn dab(center: Vec3, normal: Vec3) -> Dab {
        Dab {
            center,
            normal,
            right: Vec3(1., 0., 0.),
            up: normal.cross(Vec3(1., 0., 0.)),
            radius: 0.42,
            pressure: 1.,
            delta: Vec3::default(),
            invert: false,
        }
    }

    #[test]
    fn sculpt_layers_keep_two_independent_details_and_stroke_undo() {
        let mut document = Document::default();
        let front = Vec3(0., 0., 1.);
        let top = Vec3(0., 1., 0.);
        let mut symmetry = document.symmetry().clone();
        symmetry.enabled = false;
        document.set_symmetry(symmetry).unwrap();
        let mut session = SculptLayerSession::open(document.project(), "start.clay").unwrap();
        let base = session.document().mesh().vertices.clone();
        let expression = session.create_layer("Expression").unwrap();
        let brush = Brush::new(Kind::Standard);
        let history = session.document().history_counts().0;
        assert!(session.record_stroke(&brush, &[dab(front, front)]).unwrap());
        let with_expression = session.document().mesh().vertices.clone();
        assert_ne!(with_expression, base);
        assert_eq!(session.document().history_counts().0, history + 1);
        session.undo();
        assert_eq!(session.document().mesh().vertices, base);
        session.redo();
        assert_eq!(session.document().mesh().vertices, with_expression);

        let surface = session.create_layer("Wrinkle").unwrap();
        // Record at partial strength to verify that the layer weight is
        // accounted for rather than reducing already weighted changes again.
        session.set_layer_strength(surface, 0.5).unwrap();
        assert!(session.record_stroke(&brush, &[dab(top, top)]).unwrap());
        let both = session.document().mesh().vertices.clone();
        session.set_layer_visible(expression, false).unwrap();
        let with_surface = session.document().mesh().vertices.clone();
        assert_ne!(with_surface, base);
        assert_ne!(with_surface, both);
        session.set_layer_strength(surface, 0.).unwrap();
        assert_eq!(session.document().mesh().vertices, base);
        assert!(session.record_stroke(&brush, &[dab(top, top)]).is_err());
        session.set_layer_strength(surface, 0.5).unwrap();
        assert_eq!(session.document().mesh().vertices, with_surface);
        session.set_layer_visible(expression, true).unwrap();
        assert_eq!(session.document().mesh().vertices, both);
        session.delete_layer(expression).unwrap();
        assert_eq!(session.document().mesh().vertices, with_surface);
        session.undo();
        assert_eq!(session.document().mesh().vertices, both);
        assert_eq!(session.layers().unwrap().base_positions(), &base);
    }

    #[test]
    fn sculpt_layers_follow_models_and_only_an_explicit_bake_can_be_saved() {
        let mut document = Document::default();
        document.duplicate_model(false).unwrap();
        let mut session = SculptLayerSession::open(document.project(), "start.clay").unwrap();
        session.select_model(0).unwrap();
        session.create_layer("First").unwrap();
        session.select_model(1).unwrap();
        assert!(session.layers().is_none());
        session.create_layer("Second").unwrap();
        let front = Vec3(0., 0., 1.);
        assert!(
            session
                .record_stroke(&Brush::new(Kind::Inflate), &[dab(front, front)])
                .unwrap()
        );
        let file = std::env::temp_dir().join(format!(
            "sketchotter-sculpt-layers-{}-{}.clay",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        let path = file.to_str().unwrap();
        let project = session.project();
        assert_eq!(project.version, Project::VERSION);
        assert!(project.has_sculpt_layers());
        assert!(
            serde_json::to_vec(&project)
                .unwrap_err()
                .to_string()
                .contains("Editable sculpt layers")
        );
        assert!(crate::persistence::save_project(path, &project).is_err());
        assert!(
            !file.exists(),
            "failed save must leave no baked-looking project"
        );
        let mut desktop = Document::default();
        let before = desktop.geometry_snapshot();
        assert!(desktop.replace_project(project.clone(), path).is_err());
        assert_eq!(desktop.geometry_snapshot(), before);

        let mut reopened = SculptLayerSession::open(project, path).unwrap();
        assert!(reopened.project() == session.project());
        let baked = reopened.baked_project();
        assert!(!baked.has_sculpt_layers());
        assert_eq!(baked.version, Project::VERSION);
        assert_eq!(baked.mesh, reopened.project().mesh);
        crate::persistence::save_project(path, &baked).unwrap();
        let loaded = crate::persistence::load_project(path).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(loaded == baked);
        desktop.replace_project(loaded, "baked.clay").unwrap();
        reopened.bake_active_model().unwrap();
        assert!(reopened.layers().is_none());
        reopened.undo();
        assert_eq!(reopened.layers().unwrap().layers()[0].name(), "Second");
        reopened.select_model(0).unwrap();
        assert_eq!(reopened.layers().unwrap().layers()[0].name(), "First");
    }

    #[test]
    fn sculpt_layers_reject_unsupported_input_and_incompatible_saved_topology() {
        let mut project = Document::default().project();
        project.mesh_settings.dynamic = true;
        let mut session = SculptLayerSession::open(project, "dynamic.clay").unwrap();
        assert!(session.create_layer("Layer").is_err());
        assert!(session.layers().is_none());
        assert!(!session.document().can_undo());

        let mut session =
            SculptLayerSession::open(Document::default().project(), "regular.clay").unwrap();
        session.create_layer("Layer").unwrap();
        let before = session.document().geometry_snapshot();
        let front = Vec3(0., 0., 1.);
        assert!(
            session
                .record_stroke(&Brush::new(Kind::Decimate), &[dab(front, front)])
                .is_err()
        );
        assert!(session.rename_layer(0, "").is_err());
        assert!(session.set_layer_strength(0, f32::NAN).is_err());
        assert!(session.create_layer("Layer").is_err());
        assert_eq!(session.document().geometry_snapshot(), before);

        let mut tampered = session.project();
        tampered.mesh.triangles.swap(0, 1); // Same vertex count, incompatible topology/index record.
        assert!(tampered.validate().unwrap_err().contains("layer stack"));
        let mut tampered = session.project();
        tampered.mesh.vertices[0].0 += 0.1;
        assert!(tampered.validate().unwrap_err().contains("composition"));
        let mut tampered = session.project();
        tampered.version = Project::VERSION + 1;
        assert!(tampered.validate().is_err());
        let mut wire = serde_json::to_value(Document::default().project()).unwrap();
        wire["mesh_settings"]["sculpt_layers"] = serde_json::json!({"layers": []});
        assert!(serde_json::from_value::<Project>(wire).is_err());
        assert!(session.document().geometry_snapshot().subdivide().is_err());
    }
}
