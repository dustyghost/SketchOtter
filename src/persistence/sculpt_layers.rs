//! Versioned Sculpt Layers workspace files. They are not ordinary .clay
//! projects: an older reader must reject them rather than flatten them.
use super::{read_json, write_json};
use crate::sculpt::{Project, sculpt_layers::SculptLayerStack};
use serde::{Deserialize, Serialize};
use std::path::Path;

const FORMAT: &str = "sketchotter-sculpt-layers";
const WORKSPACE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Purpose {
    Workspace,
    Recovery,
}

impl Purpose {
    fn validate_path(self, path: &str) -> Result<(), String> {
        let extension = match self {
            Self::Workspace => "claylayers",
            Self::Recovery => "claylayers-recovery",
        };
        if Path::new(path).extension().and_then(|s| s.to_str()) != Some(extension) {
            return Err(format!("Sculpt Layers requires a .{extension} file"));
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LayerFile {
    format: String,
    workspace_version: u32,
    purpose: Purpose,
    // The ordinary project snapshot includes the composed vertex positions.
    // Stores for active model and submodels are in the exact same order.
    project: Project,
    model_layers: Vec<Option<SculptLayerStack>>,
}

pub(crate) fn save(path: &str, mut project: Project, purpose: Purpose) -> Result<(), String> {
    purpose.validate_path(path)?;
    project.validate()?;
    let model_layers = std::iter::once(&mut project.mesh_settings)
        .chain(
            project
                .submodels
                .iter_mut()
                .map(|model| &mut model.mesh_settings),
        )
        .map(|settings| settings.sculpt_layers.take())
        .collect();
    write_json(
        path,
        &LayerFile {
            format: FORMAT.into(),
            workspace_version: WORKSPACE_VERSION,
            purpose,
            project,
            model_layers,
        },
    )
}

pub(crate) fn load(path: &str, purpose: Purpose) -> Result<Project, String> {
    purpose.validate_path(path)?;
    let file: LayerFile = read_json(path)?;
    if file.format != FORMAT || file.workspace_version != WORKSPACE_VERSION {
        return Err("Unsupported Sculpt Layers workspace version".into());
    }
    if file.purpose != purpose {
        return Err("Sculpt Layers workspace and recovery files are not interchangeable".into());
    }
    let mut project = file.project;
    if file.model_layers.len() != project.submodels.len() + 1 {
        return Err("Sculpt Layers model mapping does not match the project".into());
    }
    for (settings, layers) in std::iter::once(&mut project.mesh_settings)
        .chain(
            project
                .submodels
                .iter_mut()
                .map(|model| &mut model.mesh_settings),
        )
        .zip(file.model_layers)
    {
        settings.sculpt_layers = layers;
    }
    if project.has_sculpt_layers() {
        project.version = Project::VERSION;
    }
    project.validate()?;
    Ok(project)
}
