//! Opt-in lifecycle boundary for a future desktop Sculpt Layers workspace.
//!
//! Keep the ordinary document out of the command router while this workspace
//! is active. Only fixed-topology session methods can mutate the working copy.
use super::{Document, SculptLayerSession};
use crate::persistence::sculpt_layers::{self, Purpose};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerWorkspaceCommand {
    TopologyEdit,
    OrdinarySave,
    AutosaveOrRecovery,
    ReplaceProject,
    CloseWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerWorkspaceRoute {
    /// Don't use the ordinary command router until the user explicitly bakes.
    /// The caller may then pass the returned document to the normal workflow.
    BakeVisibleOrCancel,
    /// Background jobs cannot prompt or write an ordinary project with layers.
    KeepWorkspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerWorkspaceDecision {
    BakeVisible,
    Cancel,
}

/// The editable copy is isolated from the ordinary editor and its file path.
/// The caller retains the source document unchanged while the workspace is
/// active. Nothing currently constructs this from the desktop.
pub struct SculptLayerWorkspace {
    session: Option<SculptLayerSession>,
}

impl SculptLayerWorkspace {
    pub fn begin(source: &Document) -> Result<Self, String> {
        if source.edit_in_progress()
            || source.instance_preview.is_some()
            || source.array_source_edit.is_some()
        {
            return Err("Finish the active edit before opening Sculpt Layers".into());
        }
        Ok(Self {
            session: Some(SculptLayerSession::open(
                source.project(),
                "sculpt-layers-preview.clay",
            )?),
        })
    }

    /// Open an editable .claylayers file in isolation. The ordinary editor
    /// must never route this through its .clay project loader.
    pub fn open_saved(path: &str) -> Result<Self, String> {
        Self::open_file(path, Purpose::Workspace)
    }

    pub fn save_editable(&self, path: &str) -> Result<(), String> {
        self.save_file(path, Purpose::Workspace)
    }

    /// Write a dedicated recoverable snapshot, never to an ordinary project
    /// or to the user's explicitly saved layer workspace.
    pub fn write_checkpoint(&self, path: &str) -> Result<(), String> {
        self.save_file(path, Purpose::Recovery)
    }

    /// Restore into a new workspace only after complete validation, so a bad
    /// checkpoint does not replace the current document.
    pub fn restore_checkpoint(path: &str) -> Result<Self, String> {
        Self::open_file(path, Purpose::Recovery)
    }

    fn open_file(path: &str, purpose: Purpose) -> Result<Self, String> {
        Ok(Self {
            session: Some(SculptLayerSession::open(
                sculpt_layers::load(path, purpose)?,
                "sculpt-layers-preview.clay",
            )?),
        })
    }

    fn save_file(&self, path: &str, purpose: Purpose) -> Result<(), String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Sculpt Layers workspace has closed")?;
        sculpt_layers::save(path, session.project(), purpose)
    }

    pub fn session(&self) -> Option<&SculptLayerSession> {
        self.session.as_ref()
    }

    pub fn session_mut(&mut self) -> Option<&mut SculptLayerSession> {
        self.session.as_mut()
    }

    pub fn route(&self, command: LayerWorkspaceCommand) -> Option<LayerWorkspaceRoute> {
        self.session.as_ref()?;
        Some(match command {
            LayerWorkspaceCommand::AutosaveOrRecovery => LayerWorkspaceRoute::KeepWorkspace,
            LayerWorkspaceCommand::TopologyEdit
            | LayerWorkspaceCommand::OrdinarySave
            | LayerWorkspaceCommand::ReplaceProject
            | LayerWorkspaceCommand::CloseWindow => LayerWorkspaceRoute::BakeVisibleOrCancel,
        })
    }

    /// Cancel leaves the working copy and its history intact. A successful
    /// bake hands off a dirty, **unsaved** document with no layer history:
    /// normal close/replace must still prompt, and Save must still ask where.
    /// A failed conversion doesn't consume the working copy.
    pub fn handoff(
        &mut self,
        decision: LayerWorkspaceDecision,
    ) -> Result<Option<Document>, String> {
        let mut document = Document::default();
        if self.handoff_into(decision, &mut document)? {
            Ok(Some(document))
        } else {
            Ok(None)
        }
    }

    /// Install into an existing desktop document so its editing IDs and
    /// renderer revisions are invalidated without reusing old cache keys.
    pub(crate) fn handoff_into(
        &mut self,
        decision: LayerWorkspaceDecision,
        document: &mut Document,
    ) -> Result<bool, String> {
        let Some(session) = &self.session else {
            return Ok(false);
        };
        if decision == LayerWorkspaceDecision::Cancel {
            return Ok(false);
        }
        document.replace_project(session.baked_project(), "untitled.clay")?;
        document.has_saved_path = false;
        document.dirty = true;
        self.session = None;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::{Brush, Dab, Kind, Vec3};

    fn fixture_dab(center: Vec3) -> Dab {
        Dab {
            center,
            normal: center,
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
            delta: Vec3(0., 0., 0.),
            radius: 0.45,
            pressure: 1.,
            invert: false,
        }
    }

    struct FixtureDirectory(std::path::PathBuf);
    impl FixtureDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "sketchotter-layer-persistence-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn path(&self, name: &str) -> String {
            self.0.join(name).into_os_string().into_string().unwrap()
        }
    }
    impl Drop for FixtureDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn sculpt_layer_workspace_roundtrips_editable_geometry_and_recovery_independently() {
        let files = FixtureDirectory::new();
        let saved = files.path("sculpt.claylayers");
        let recovery = files.path("auto.claylayers-recovery");
        let mut source = Document::default();
        source.duplicate_model(false).unwrap();
        let mut workspace = SculptLayerWorkspace::begin(&source).unwrap();
        let session = workspace.session_mut().unwrap();
        session.select_model(0).unwrap();
        let base = session.document().mesh().vertices.clone();
        let first = session.create_layer("Expression").unwrap();
        let brush = Brush::new(Kind::Inflate);
        assert!(
            session
                .record_stroke(&brush, &[fixture_dab(Vec3(0., 0., 1.))])
                .unwrap()
        );
        session.set_layer_strength(first, 0.5).unwrap();
        let half = session.document().mesh().vertices.clone();
        let second = session.create_layer("Surface detail").unwrap();
        assert!(
            session
                .record_stroke(&brush, &[fixture_dab(Vec3(0., 1., 0.))])
                .unwrap()
        );
        let both = session.document().mesh().vertices.clone();
        session.set_layer_visible(second, false).unwrap();
        assert_eq!(session.document().mesh().vertices, half);
        // Put the edited stack on an inactive submodel at save time.
        session.select_model(1).unwrap();
        session.create_layer("Second model").unwrap();
        let expected = session.project();
        workspace.save_editable(&saved).unwrap();
        assert!(crate::persistence::load_project(&saved).is_err());
        assert!(
            workspace
                .save_editable(&files.path("ordinary.clay"))
                .is_err()
        );

        let session = workspace.session_mut().unwrap();
        session.select_model(0).unwrap();
        session.set_layer_visible(second, true).unwrap();
        workspace.write_checkpoint(&recovery).unwrap();
        assert!(crate::persistence::load_project(&recovery).is_err());
        assert!(workspace.write_checkpoint(&saved).is_err());
        assert!(SculptLayerWorkspace::restore_checkpoint(&saved).is_err());
        assert!(SculptLayerWorkspace::open_saved(&recovery).is_err());

        let mut reopened = SculptLayerWorkspace::open_saved(&saved).unwrap();
        let session = reopened.session_mut().unwrap();
        assert!(session.project() == expected);
        assert_eq!(session.layers().unwrap().layers()[0].name(), "Second model");
        session.select_model(0).unwrap();
        let layers = session.layers().unwrap().layers();
        assert_eq!(layers[0].name(), "Expression");
        assert_eq!(layers[0].strength(), 0.5_f32);
        assert_eq!(layers[1].name(), "Surface detail");
        assert!(!layers[1].visible());
        assert_eq!(session.document().mesh().vertices, half);
        session.set_layer_visible(second, true).unwrap();
        assert_eq!(session.document().mesh().vertices, both);
        session.set_layer_strength(first, 0.).unwrap();
        session.set_layer_strength(second, 0.).unwrap();
        assert_eq!(session.document().mesh().vertices, base);

        let restored = SculptLayerWorkspace::restore_checkpoint(&recovery).unwrap();
        let session = restored.session().unwrap();
        assert_eq!(session.document().mesh().vertices, both);
        assert!(session.layers().unwrap().layers()[second].visible());
    }

    #[test]
    fn sculpt_layer_workspace_refuses_incompatible_or_incomplete_files() {
        let files = FixtureDirectory::new();
        let path = files.path("fixture.claylayers");
        let source = Document::default();
        let mut workspace = SculptLayerWorkspace::begin(&source).unwrap();
        workspace
            .session_mut()
            .unwrap()
            .create_layer("Detail")
            .unwrap();
        workspace.save_editable(&path).unwrap();
        let raw = std::fs::read(&path).unwrap();
        let original: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        for (field, bad) in [
            ("workspace_version", serde_json::json!(2)),
            ("format", serde_json::json!("wrong")),
            ("purpose", serde_json::json!("recovery")),
            ("model_layers", serde_json::json!([])),
        ] {
            let mut mutated = original.clone();
            mutated[field] = bad;
            std::fs::write(&path, serde_json::to_vec(&mutated).unwrap()).unwrap();
            assert!(SculptLayerWorkspace::open_saved(&path).is_err(), "{field}");
        }
        let mut mutated = original.clone();
        mutated.as_object_mut().unwrap().remove("model_layers");
        std::fs::write(&path, serde_json::to_vec(&mutated).unwrap()).unwrap();
        assert!(SculptLayerWorkspace::open_saved(&path).is_err());
        let mut mutated = original;
        mutated["project"]["mesh"]["vertices"][0][0] = serde_json::json!(2);
        std::fs::write(&path, serde_json::to_vec(&mutated).unwrap()).unwrap();
        assert!(
            SculptLayerWorkspace::open_saved(&path)
                .err()
                .unwrap()
                .contains("composition")
        );
        assert_eq!(
            workspace.session().unwrap().layers().unwrap().layers()[0].name(),
            "Detail"
        );
    }

    #[test]
    fn sculpt_layer_workspace_cancel_preserves_editability_and_blocks_ordinary_commands() {
        let source = Document::default();
        let mut workspace = SculptLayerWorkspace::begin(&source).unwrap();
        workspace
            .session_mut()
            .unwrap()
            .create_layer("Detail")
            .unwrap();
        for command in [
            LayerWorkspaceCommand::TopologyEdit,
            LayerWorkspaceCommand::OrdinarySave,
            LayerWorkspaceCommand::ReplaceProject,
            LayerWorkspaceCommand::CloseWindow,
        ] {
            assert_eq!(
                workspace.route(command),
                Some(LayerWorkspaceRoute::BakeVisibleOrCancel)
            );
            assert!(
                workspace
                    .handoff(LayerWorkspaceDecision::Cancel)
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(
            workspace.route(LayerWorkspaceCommand::AutosaveOrRecovery),
            Some(LayerWorkspaceRoute::KeepWorkspace)
        );
        let session = workspace.session_mut().unwrap();
        assert_eq!(session.layers().unwrap().layers()[0].name(), "Detail");
        session.undo();
        assert!(session.layers().is_none());
        session.redo();
        assert_eq!(session.layers().unwrap().layers()[0].name(), "Detail");
        assert!(!source.project().has_sculpt_layers());
    }

    #[test]
    fn sculpt_layer_workspace_explicit_bake_hands_off_visible_geometry_as_unsaved() {
        let mut source = Document::default();
        source.mark_saved("existing.clay");
        let mut workspace = SculptLayerWorkspace::begin(&source).unwrap();
        let session = workspace.session_mut().unwrap();
        session.create_layer("Keep visible").unwrap();
        let dab = fixture_dab(Vec3(0., 0., 1.));
        assert!(
            session
                .record_stroke(&Brush::new(Kind::Inflate), &[dab])
                .unwrap()
        );
        let visible = session.document().mesh().vertices.clone();
        let hidden = session.create_layer("Hidden").unwrap();
        assert!(
            session
                .record_stroke(&Brush::new(Kind::Inflate), &[dab])
                .unwrap()
        );
        assert_ne!(session.document().mesh().vertices, visible);
        session.set_layer_visible(hidden, false).unwrap();

        let mut desktop = workspace
            .handoff(LayerWorkspaceDecision::BakeVisible)
            .unwrap()
            .unwrap();
        assert!(workspace.session().is_none());
        assert!(
            workspace
                .route(LayerWorkspaceCommand::CloseWindow)
                .is_none()
        );
        assert_eq!(desktop.mesh().vertices, visible);
        assert!(!desktop.project().has_sculpt_layers());
        assert!(desktop.is_dirty());
        assert!(!desktop.has_saved_path());
        assert!(!desktop.can_undo());
        desktop.set_dynamic_mesh(true).unwrap();
        assert!(desktop.mesh_settings().dynamic);
        assert!(source.has_saved_path());
        assert_eq!(source.current_path(), "existing.clay");
        assert!(!source.is_dirty());
        assert_ne!(source.mesh().vertices, visible);
    }
}
