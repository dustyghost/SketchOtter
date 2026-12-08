//! Opt-in lifecycle boundary for a future desktop Sculpt Layers workspace.
//!
//! Keep the ordinary document out of the command router while this workspace
//! is active. Only fixed-topology session methods can mutate the working copy.
use super::{Document, SculptLayerSession};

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
        let Some(session) = &self.session else {
            return Ok(None);
        };
        if decision == LayerWorkspaceDecision::Cancel {
            return Ok(None);
        }
        let mut document = Document::default();
        document.replace_project(session.baked_project(), "untitled.clay")?;
        document.has_saved_path = false;
        document.dirty = true;
        self.session = None;
        Ok(Some(document))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::{Brush, Dab, Kind, Vec3};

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
        let dab = Dab {
            center: Vec3(0., 0., 1.),
            normal: Vec3(0., 0., 1.),
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
            delta: Vec3(0., 0., 0.),
            radius: 0.45,
            pressure: 1.,
            invert: false,
        };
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
