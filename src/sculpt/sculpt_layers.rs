//! Internal fixed-topology sculpt deformation data. Positions remain
//! composed on the mesh, so ordinary rendering and export can use the result.
use super::{Mesh, MeshSettings, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

pub const MAX_SCULPT_LAYERS: usize = 16;
pub(crate) const MAX_LAYER_POSITIONS: usize = 2_000_000;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SculptLayer {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) visible: bool,
    pub(crate) strength: f32,
    pub(crate) offsets: Arc<BTreeMap<usize, Vec3>>,
}
fn is_zero(id: &u64) -> bool {
    *id == 0
}

impl SculptLayer {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn visible(&self) -> bool {
        self.visible
    }
    pub fn strength(&self) -> f32 {
        self.strength
    }
    pub fn edited_vertices(&self) -> usize {
        self.offsets.len()
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SculptLayerStack {
    // v11: persisted independently of removable live layers. Zero in v8–v10.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) lineage: u64,
    pub(crate) base: Arc<[Vec3]>,
    pub(crate) topology: u64,
    pub(crate) layers: Vec<SculptLayer>,
    pub(crate) active: Option<usize>,
}

impl SculptLayerStack {
    pub(crate) fn lineage(&self) -> u64 {
        if self.lineage != 0 {
            self.lineage
        } else {
            self.layers.first().map_or(0, |layer| layer.id)
        }
    }
    pub fn layers(&self) -> &[SculptLayer] {
        &self.layers
    }
    pub fn active_layer(&self) -> Option<usize> {
        self.active
    }
    pub fn base_positions(&self) -> &[Vec3] {
        &self.base
    }
    pub(crate) fn position_count(&self) -> usize {
        self.base.len()
            + self
                .layers
                .iter()
                .map(SculptLayer::edited_vertices)
                .sum::<usize>()
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        self.base.len() * std::mem::size_of::<Vec3>()
            + self
                .layers
                .iter()
                .map(|layer| {
                    layer.name.len()
                        + 2 * layer.offsets.len() * std::mem::size_of::<(usize, Vec3)>()
                })
                .sum::<usize>()
    }
    pub(crate) fn require_fixed(settings: &MeshSettings, mesh: &Mesh) -> Result<(), String> {
        if settings.primitive.is_some()
            || settings.dynamic
            || settings.adaptive.enabled
            || settings.levels() != 1
            || mesh.triangles.is_empty()
        {
            return Err("Sculpt layers require a fixed-topology sculpt mesh with a single level; turn Dynamic Mesh off and discard other levels first".into());
        }
        Ok(())
    }
    fn validate_fields(
        &self,
        settings: &MeshSettings,
        mesh: &Mesh,
        cancel: &impl Fn() -> bool,
    ) -> Result<(), String> {
        Self::require_fixed(settings, mesh)?;
        if self.base.len() != mesh.vertices.len()
            || self.topology != topology_key(mesh)
            || self.base.iter().any(|v| !finite(*v))
            || self.layers.len() > MAX_SCULPT_LAYERS
            || (self.layers.is_empty() && self.lineage == 0)
            || self.active.is_some_and(|i| i >= self.layers.len())
            || self.position_count() > MAX_LAYER_POSITIONS
        {
            return Err("Invalid sculpt layer stack or position budget exceeded".into());
        }
        for (i, layer) in self.layers.iter().enumerate() {
            if cancel() {
                return Err("Operation cancelled".into());
            }
            if layer.name.trim().is_empty()
                || layer.name.len() > 96
                || layer.name.chars().any(char::is_control)
                || self.layers[..i]
                    .iter()
                    .any(|other| other.name == layer.name)
                || !layer.strength.is_finite()
                || !(0. ..=1.).contains(&layer.strength)
                || layer
                    .offsets
                    .iter()
                    .any(|(&vertex, offset)| vertex >= self.base.len() || !finite(*offset))
            {
                return Err("Invalid sculpt layer name, strength or vertex offset".into());
            }
        }
        Ok(())
    }
    pub(super) fn validate(
        &self,
        settings: &MeshSettings,
        mesh: &Mesh,
        cancel: &impl Fn() -> bool,
    ) -> Result<(), String> {
        self.validate_fields(settings, mesh, cancel)?;
        let mut composed = mesh.vertices.clone();
        self.compose(&mut composed);
        if composed != mesh.vertices {
            return Err("Sculpt layer composition does not match the saved mesh".into());
        }
        Ok(())
    }
    pub(crate) fn compose(&self, vertices: &mut [Vec3]) {
        vertices.copy_from_slice(&self.base);
        for layer in &self.layers {
            if layer.visible && layer.strength > 0. {
                for (&index, &offset) in layer.offsets.iter() {
                    vertices[index] = vertices[index] + offset * layer.strength;
                }
            }
        }
    }
}

pub(crate) fn finite(v: Vec3) -> bool {
    [v.0, v.1, v.2].into_iter().all(f32::is_finite)
}

// Stable across platforms; used to detect incompatible index/connectivity
// changes, not as an identity or an integrity guarantee for an untrusted file.
pub(crate) fn topology_key(mesh: &Mesh) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    let mut feed = |index: usize| {
        for byte in (index as u64).to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    };
    for len in [
        mesh.vertices.len(),
        mesh.triangles.len(),
        mesh.quads.len(),
        mesh.loose_edges.len(),
        mesh.loose_vertices.len(),
    ] {
        feed(len);
    }
    for &index in mesh
        .triangles
        .iter()
        .flatten()
        .chain(mesh.quads.iter().flatten())
        .chain(mesh.loose_edges.iter().flatten())
        .chain(&mesh.loose_vertices)
    {
        feed(index);
    }
    hash
}
