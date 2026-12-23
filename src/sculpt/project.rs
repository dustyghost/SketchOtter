use super::{Brush, Mesh, MeshSettings, Symmetry, validate_brush};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Submodel {
    pub name: String,
    #[serde(default, skip_serializing_if = "ModelMetadata::is_default")]
    pub metadata: ModelMetadata,
    pub mesh: Mesh,
    pub mesh_settings: MeshSettings,
}
fn default_threshold() -> f32 {
    0.5
}
fn threshold_default(value: &f32) -> bool {
    *value == 0.5
}
fn is_zero_loops(value: &u32) -> bool {
    *value == 0
}
fn disabled(value: &bool) -> bool {
    !*value
}
fn zero_thickness(value: &f32) -> bool {
    *value == 0.
}
fn is_zero_id(value: &u64) -> bool {
    *value == 0
}
fn visible_default() -> bool {
    true
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BooleanMethod {
    #[default]
    Voxel,
    Surface,
}
impl BooleanMethod {
    fn is_voxel(&self) -> bool {
        *self == Self::Voxel
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Voxel => "Voxel",
            Self::Surface => "Preserve surfaces",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BooleanRole {
    #[default]
    Regular,
    Add,
    Subtract,
    Intersect,
}
impl BooleanRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Regular => "Regular",
            Self::Add => "Add",
            Self::Subtract => "Subtract",
            Self::Intersect => "Intersect",
        }
    }
    fn is_regular(&self) -> bool {
        *self == Self::Regular
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThicknessDirection {
    Inward,
    Outward,
    #[default]
    Both,
}

/// How material opacity is displayed; image alpha remains paint coverage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpacityMode {
    #[default]
    Cutout,
    Transparent,
}
impl OpacityMode {
    pub fn is_cutout(&self) -> bool {
        *self == Self::Cutout
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Cutout => "Cutout",
            Self::Transparent => "Transparent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelMetadata {
    /// Editable surface strokes belong to their sculpt even when it changes list position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topology_drawing: Option<Box<super::TopologyDrawing>>,
    /// Session identity for viewport flags, including models without a path ID.
    /// Arc<()> compares equal by value, so identity never affects edit equality.
    #[serde(skip)]
    pub view_key: std::sync::Arc<()>,
    #[serde(default, skip_serializing_if = "OpacityMode::is_cutout")]
    pub opacity_mode: OpacityMode,
    #[serde(default, skip_serializing_if = "BooleanRole::is_regular")]
    pub boolean_role: BooleanRole,
    /// Persistent path target identity; zero means no path has bound this model yet.
    #[serde(default, skip_serializing_if = "is_zero_id")]
    pub model_id: u64,
    #[serde(default = "visible_default")]
    pub visible: bool,
    #[serde(default)]
    pub group: String,
    #[serde(default, skip_serializing_if = "zero_thickness")]
    pub temporary_thickness: f32,
    #[serde(default)]
    pub thickness_direction: ThicknessDirection,
    #[serde(
        default = "default_threshold",
        skip_serializing_if = "threshold_default"
    )]
    pub mask_threshold: f32,
    #[serde(default, skip_serializing_if = "disabled")]
    pub thickness_groups: bool,
    #[serde(default, skip_serializing_if = "is_zero_loops")]
    pub thickness_loops: u32,
    #[serde(default, skip_serializing_if = "disabled")]
    pub thickness_crease: bool,
    #[serde(default, skip_serializing_if = "disabled")]
    pub thickness_mask_rim: bool,
    #[serde(default, skip_serializing_if = "disabled")]
    pub thickness_group_mask: bool,
}
impl Default for ModelMetadata {
    fn default() -> Self {
        Self {
            topology_drawing: None,
            view_key: Default::default(),
            opacity_mode: OpacityMode::Cutout,
            boolean_role: BooleanRole::Regular,
            model_id: 0,
            visible: true,
            group: String::new(),
            temporary_thickness: 0.,
            thickness_direction: ThicknessDirection::Both,
            mask_threshold: 0.5,
            thickness_groups: false,
            thickness_loops: 0,
            thickness_crease: false,
            thickness_mask_rim: false,
            thickness_group_mask: false,
        }
    }
}
impl ModelMetadata {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(drawing) = &self.topology_drawing {
            drawing.recipe.validate()?;
        }
        if self.thickness_loops > 8 {
            return Err("Thickness modifier supports up to 8 rim loops".into());
        }
        if !self.mask_threshold.is_finite() || !(0. ..=1.).contains(&self.mask_threshold) {
            return Err("Mask threshold must be between 0% and 100%".into());
        }
        if !self.temporary_thickness.is_finite()
            || !(0. ..=100.).contains(&self.temporary_thickness)
        {
            return Err("Invalid thickness modifier".into());
        }
        Ok(())
    }
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneSettings {
    /// Control points shared by separately editable paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) path_junctions: Vec<super::paths::PathJunction>,
    #[serde(default, skip_serializing_if = "super::instances::Library::is_empty")]
    pub instances: super::instances::Library,
    /// Images retained independently of model assignments. Live uses take precedence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texture_library: Vec<super::texture::Texture>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<super::material::layers::Asset>,
    /// None uses the default voxel count along the longest additive dimension.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boolean_resolution: Option<u32>,
    #[serde(default, skip_serializing_if = "BooleanMethod::is_voxel")]
    pub boolean_method: BooleanMethod,
    pub active_index: usize,
    pub active_metadata: ModelMetadata,
    pub groups: Vec<String>,
}
impl SceneSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}
fn is_default_model_name(name: &str) -> bool {
    name == "Model"
}
fn default_model_name() -> String {
    "Model".into()
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<super::paths::SurfacePath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alphas: Vec<super::alpha::Asset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stencil: Option<super::alpha::Stencil>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "crate::reference::deserialize_list"
    )]
    pub references: Vec<crate::reference::ReferenceImage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_cameras: Vec<crate::saved_camera::SavedCamera>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer_snapshots: Vec<super::layer_snapshots::LayerSnapshot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shape_snapshots: Vec<super::shape_snapshots::ShapeSnapshot>,
    pub version: u32,
    #[serde(default, skip_serializing_if = "SceneSettings::is_default")]
    pub scene: SceneSettings,
    #[serde(
        default = "default_model_name",
        skip_serializing_if = "is_default_model_name"
    )]
    pub model_name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub submodels: Vec<Submodel>,
    pub mesh: Mesh,
    pub brushes: Vec<Brush>,
    #[serde(default, skip_serializing_if = "Symmetry::is_default")]
    pub symmetry: Symmetry,
    #[serde(
        default = "MeshSettings::legacy_default",
        skip_serializing_if = "MeshSettings::is_legacy_default"
    )]
    pub mesh_settings: MeshSettings,
}
impl Project {
    pub(crate) fn restore_smooth_surfaces(&mut self) {
        self.mesh_settings.restore_smooth_surfaces(&mut self.mesh);
        for model in &mut self.submodels {
            model.mesh_settings.restore_smooth_surfaces(&mut model.mesh);
        }
    }

    pub const VERSION: u32 = Self::TRANSPARENCY_VERSION;
    pub(crate) const TRANSPARENCY_VERSION: u32 = 14;
    pub(crate) const SMOOTH_LEVEL_VERSION: u32 = 13;
    pub(crate) const INDEPENDENT_SNAPSHOT_VERSION: u32 = 12;
    pub(crate) const STACK_LINEAGE_VERSION: u32 = 11;
    pub(crate) const LAYER_SNAPSHOT_VERSION: u32 = 9;
    const LAYER_VERSION: u32 = 8;
    pub(crate) const UNLAYERED_VERSION: u32 = 7;

    pub(crate) fn version_for_scene(
        active: &MeshSettings,
        metadata: &ModelMetadata,
        submodels: &[Submodel],
    ) -> u32 {
        if !metadata.opacity_mode.is_cutout()
            || submodels
                .iter()
                .any(|m| !m.metadata.opacity_mode.is_cutout())
        {
            Self::TRANSPARENCY_VERSION
        } else {
            Self::version_for_models(active, submodels)
        }
    }
    pub(crate) fn version_for_models(active: &MeshSettings, submodels: &[Submodel]) -> u32 {
        if std::iter::once(active)
            .chain(submodels.iter().map(|model| &model.mesh_settings))
            .any(|settings| settings.smooth_levels.iter().any(Option::is_some))
        {
            return Self::SMOOTH_LEVEL_VERSION;
        }
        let mut version = Self::UNLAYERED_VERSION;
        let stacks: Vec<_> = std::iter::once(active)
            .chain(submodels.iter().map(|model| &model.mesh_settings))
            .filter_map(|settings| settings.sculpt_layers.as_ref())
            .collect();
        if stacks.iter().any(|stack| stack.lineage != 0) {
            return Self::STACK_LINEAGE_VERSION;
        }
        for stack in stacks {
            if stack.layers.iter().any(|layer| layer.id != 0) {
                return Self::LAYER_SNAPSHOT_VERSION;
            }
            version = Self::LAYER_VERSION;
        }
        version
    }
    pub(crate) fn version_for_snapshots(
        presets: &[super::layer_snapshots::LayerSnapshot],
        shapes: &[super::shape_snapshots::ShapeSnapshot],
    ) -> u32 {
        if presets.iter().any(|preset| preset.model.is_some())
            || shapes.iter().any(|shape| shape.stack_anchor == 0)
        {
            Self::INDEPENDENT_SNAPSHOT_VERSION
        } else if !shapes.is_empty() {
            Self::STACK_LINEAGE_VERSION
        } else if !presets.is_empty() {
            Self::LAYER_SNAPSHOT_VERSION
        } else {
            Self::UNLAYERED_VERSION
        }
    }

    fn layer_stacks(&self) -> impl Iterator<Item = &super::sculpt_layers::SculptLayerStack> {
        std::iter::once(&self.mesh_settings)
            .chain(self.submodels.iter().map(|model| &model.mesh_settings))
            .filter_map(|settings| settings.sculpt_layers.as_ref())
    }
    /// Check the active and inactive models for a layer stack, including empty stacks.
    pub fn has_sculpt_layers(&self) -> bool {
        self.layer_stacks().next().is_some()
    }
    pub(crate) fn validate_sculpt_layer_budget(&self) -> Result<(), String> {
        if self
            .layer_stacks()
            .map(|layers| layers.position_count())
            .sum::<usize>()
            > super::sculpt_layers::MAX_LAYER_POSITIONS
        {
            return Err("Sculpt layers exceed the project position budget".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self
            .scene
            .boolean_resolution
            .is_some_and(|r| !(16..=96).contains(&r))
        {
            return Err("Invalid Boolean resolution".into());
        }
        let models: Vec<_> = std::iter::once((self.scene.active_metadata.model_id, &self.mesh))
            .chain(
                self.submodels
                    .iter()
                    .map(|m| (m.metadata.model_id, &m.mesh)),
            )
            .collect();
        self.scene.instances.validate(&models, &self.paths)?;
        super::texture::validate_library(
            std::iter::once(&self.mesh)
                .chain(self.submodels.iter().map(|m| &m.mesh))
                .chain(self.scene.instances.assets.iter().map(|a| a.mesh.as_ref())),
            &self.scene.texture_library,
        )?;
        super::paths::validate_library(&self.paths)?;
        super::paths::validate_junctions(&self.paths, &self.scene.path_junctions)?;
        super::material::layers::validate_assets(&self.scene.materials)?;
        let mut model_ids = std::collections::HashSet::new();
        for metadata in std::iter::once(&self.scene.active_metadata)
            .chain(self.submodels.iter().map(|m| &m.metadata))
        {
            if metadata.model_id != 0 && !model_ids.insert(metadata.model_id) {
                return Err("Duplicate model identity".into());
            }
        }
        super::alpha::validate_library(&self.alphas)?;
        if let Some(stencil) = &self.stencil {
            stencil.validate()?;
        }
        crate::reference::validate(&self.references)?;
        crate::saved_camera::validate(&self.saved_cameras)?;
        if !(1..=Self::VERSION).contains(&self.version) {
            return Err("Unsupported project version".into());
        }
        let expected = Self::version_for_scene(
            &self.mesh_settings,
            &self.scene.active_metadata,
            &self.submodels,
        );
        if !self.layer_snapshots.is_empty() && self.version < Self::LAYER_SNAPSHOT_VERSION {
            return Err("Sculpt Layer Snapshots require project format 9".into());
        }
        if expected == Self::TRANSPARENCY_VERSION && self.version < expected {
            return Err("Transparent materials require project format 14".into());
        }
        if expected == Self::SMOOTH_LEVEL_VERSION && self.version < expected {
            return Err("Editable smooth subdivision requires project format 13".into());
        }
        if expected > Self::UNLAYERED_VERSION && self.version < expected {
            return Err(format!(
                "Editable sculpt layers require project format {expected}"
            ));
        }
        if self.version >= Self::LAYER_SNAPSHOT_VERSION {
            let mut ids = std::collections::HashSet::new();
            for (metadata, settings) in
                std::iter::once((&self.scene.active_metadata, &self.mesh_settings)).chain(
                    self.submodels
                        .iter()
                        .map(|model| (&model.metadata, &model.mesh_settings)),
                )
            {
                if let Some(stack) = &settings.sculpt_layers
                    && (metadata.model_id == 0
                        || !stack
                            .layers
                            .iter()
                            .all(|layer| layer.id != 0 && ids.insert(layer.id)))
                {
                    return Err("Invalid or duplicate stable sculpt layer identity".into());
                }
            }
        }
        super::layer_snapshots::validate(&self.layer_snapshots)?;
        if !self.shape_snapshots.is_empty() && self.version < 10 {
            return Err("Shape snapshots require project format 10".into());
        }
        if self.version < Self::INDEPENDENT_SNAPSHOT_VERSION
            && Self::version_for_snapshots(&self.layer_snapshots, &self.shape_snapshots)
                == Self::INDEPENDENT_SNAPSHOT_VERSION
        {
            return Err(
                "Submodel layer presets and independent shape snapshots require project format 12"
                    .into(),
            );
        }
        super::shape_snapshots::validate(&self.shape_snapshots)?;
        self.validate_sculpt_layer_budget()?;
        if self.scene.active_index > self.submodels.len() || self.scene.groups.len() > 64 {
            return Err("Invalid scene organization".into());
        }
        for (i, group) in self.scene.groups.iter().enumerate() {
            if group.trim().is_empty()
                || group.len() > 128
                || self.scene.groups[..i].contains(group)
            {
                return Err("Invalid or duplicate group name".into());
            }
        }
        for metadata in std::iter::once(&self.scene.active_metadata)
            .chain(self.submodels.iter().map(|m| &m.metadata))
        {
            metadata.validate()?;
            if !metadata.group.is_empty() && !self.scene.groups.contains(&metadata.group) {
                return Err("Submodel refers to a missing group".into());
            }
        }
        if self.submodels.len() >= 64
            || self.model_name.trim().is_empty()
            || self.model_name.len() > 128
        {
            return Err("Invalid submodel collection".into());
        }
        for model in &self.submodels {
            if model.name.trim().is_empty() || model.name.len() > 128 {
                return Err("Invalid submodel name".into());
            }
            model.mesh_settings.validate(&model.mesh)?;
        }
        self.mesh.validate()?;
        self.symmetry.validate()?;
        self.mesh_settings.validate(&self.mesh)?;
        if self.brushes.is_empty() || self.brushes.len() > 256 {
            return Err("Invalid brush library".into());
        }
        let mut identities = std::collections::HashSet::new();
        for brush in &self.brushes {
            if brush.kind == super::Kind::RestoreShape {
                return Err("Restore Shape is an editing tool, not a saved project preset".into());
            }
            validate_brush(brush)?;
            if let Some(id) = &brush.id
                && !identities.insert(id.to_ascii_lowercase())
            {
                return Err("Duplicate brush identity in project".into());
            }
        }
        Ok(())
    }
}
