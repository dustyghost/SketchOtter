//! Cached display geometry and camera-independent wire topology.
use super::atlas::Atlas;
use crate::{
    document::Document,
    sculpt::{Material, Mesh, SurfaceShading, SurfaceShadingTopology, Vec3},
};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

mod live_normals;
mod surface;
use surface::DisplaySurface;

#[derive(Default)]
pub(super) struct ShadingCache {
    revision: Option<u64>,
    data: HashMap<crate::sculpt::instances::Source, Arc<SurfaceShading>>,
    bytes: usize,
}
impl ShadingCache {
    fn prepare(&mut self, revision: u64) {
        if self.revision != Some(revision) {
            self.data.clear();
            self.bytes = 0;
            self.revision = Some(revision);
        }
    }
    fn insert(&mut self, key: crate::sculpt::instances::Source, data: Arc<SurfaceShading>) {
        let bytes = data.vertices.capacity() * std::mem::size_of::<(usize, Vec3)>()
            + data.triangles.capacity() * std::mem::size_of::<[usize; 3]>();
        if !self.data.contains_key(&key) && self.bytes + bytes <= 64 * 1024 * 1024 {
            self.data.insert(key, data);
            self.bytes += bytes;
        }
    }
}

#[derive(Clone)]
pub(crate) struct DisplayMesh {
    pub(super) geometry: Arc<DisplayGeometry>,
    pub(super) texture_pixels: Atlas,
    pub texture_info: Vec<[u32; 4]>,
    texture_sources: Vec<TextureSource>,
    region_stamp: Option<crate::document::regions::Stamp>,
    dirty_fans: Option<(std::sync::Weak<DisplayGeometry>, Arc<Vec<usize>>)>,
}
pub(super) struct VertexUpdate {
    pub(super) ranges: Vec<std::ops::Range<usize>>,
    #[cfg(test)]
    pub(super) changed_vertices: usize,
}
#[derive(Clone)]
struct TextureSource {
    id: u64,
    storage: usize,
    revision: u64,
}

// Face colour alpha is a discrete flag, never paint coverage.
// Low/high pairs encode ungrouped/grouped. GPU alpha packs group in bit 0,
// material transparency in bit 1 and temporary X-ray in bit 2 (viewport.wgsl).
const XRAY_CUTOUT: [u8; 2] = [32, 223];
const XRAY_TRANSPARENT: [u8; 2] = [96, 159];
fn transparent_colour(c: &[u8; 4]) -> bool {
    !matches!(c[3], 0 | 255)
}
pub(super) fn packed_face_colour(c: &[u8; 4]) -> [f32; 4] {
    let mut result = c.map(|v| v as f32 / 255.);
    if transparent_colour(c) {
        let mode = if XRAY_CUTOUT.contains(&c[3]) {
            4.
        } else if XRAY_TRANSPARENT.contains(&c[3]) {
            6.
        } else {
            2.
        };
        result[3] = mode + f32::from(c[3] > 127);
    }
    result
}

/// Source topology shared by successive fixed-topology stroke frames.
/// Hidden faces also contribute to the original smoothing fans.
struct StrokeTopology {
    source: Arc<StrokeSurfaceTopology>,
    fans: Arc<Vec<[usize; 3]>>,
}
struct UnfilteredFaces {
    triangles: Vec<[usize; 3]>,
    quads: Vec<[usize; 4]>,
}
struct StrokeSurfaceTopology {
    model_id: u64,
    // The single-model cache has zero index offset. Unless visibility filtered
    // faces, the immutable display indices already describe the source exactly.
    unfiltered_faces: Option<UnfilteredFaces>,
    loose_edges: Vec<[usize; 2]>,
    loose_vertices: Vec<usize>,
    hidden_faces: Vec<bool>,
    polygroups: Vec<usize>,
    group_visibility: Vec<bool>,
    shading_seams: Option<Arc<crate::sculpt::ShadingSeams>>,
    shading: SurfaceShadingTopology,
    normal_corners: OnceLock<Option<live_normals::VertexCorners>>,
}
impl StrokeSurfaceTopology {
    fn matches(&self, display: &DisplaySurface, mesh: &Mesh, model_id: u64) -> bool {
        let (triangles, quads) = match &self.unfiltered_faces {
            Some(source) => (&source.triangles, &source.quads),
            None => (display.triangles.as_ref(), display.quads.as_ref()),
        };
        self.model_id == model_id
            && triangles == &mesh.triangles
            && quads == &mesh.quads
            && self.loose_edges == mesh.loose_edges
            && self.loose_vertices == mesh.loose_vertices
            && self.shading_seams == mesh.shading_seams
            && self.hidden_faces == mesh.hidden_faces
            && self.polygroups == mesh.polygroups
            && self
                .group_visibility
                .iter()
                .copied()
                .eq(mesh.vertex_groups.iter().map(|g| g.visible))
    }
}
/// Display snapshots share immutable fan indices and normals. Deformation
/// replaces only the normal payload; Paint keeps both allocations.
#[derive(Clone, Default)]
pub(crate) struct DisplayShading {
    pub vertices: Arc<Vec<(usize, Vec3)>>,
    pub triangles: Arc<Vec<[usize; 3]>>,
}
impl From<SurfaceShading> for DisplayShading {
    fn from(shading: SurfaceShading) -> Self {
        Self {
            vertices: Arc::new(shading.vertices),
            triangles: Arc::new(shading.triangles),
        }
    }
}

#[derive(Clone)]
pub(crate) struct DisplayGeometry {
    pub mesh: DisplaySurface,
    // Immutable face payloads survive live snapshots and canonical release.
    // Keep the Vec allocation when wrapping freshly built data in an Arc.
    pub uv_corners: Arc<Vec<[[f32; 4]; 3]>>,
    pub shading: DisplayShading,
    pub owners: Arc<Vec<usize>>,
    muted_vertices: Arc<Vec<bool>>,
    pub source_faces: Arc<Vec<usize>>,
    pub poly_colors: Arc<Vec<[u8; 4]>>,
    pub edge_colors: Arc<HashMap<(usize, usize), eframe::egui::Color32>>,
    pub outlines: Arc<Vec<[usize; 2]>>,
    pub active_vertices: usize,
    pub active: usize,
    pub(in crate::viewport) depth_extent: f32,
    stroke_topology: Option<Arc<StrokeTopology>>,
    temporary_normals: bool,
}
impl DisplayGeometry {
    /// Copy retained display data for release, without copying shading that the
    /// caller immediately replaces with canonical normals and filtered fans.
    fn clone_without_shading(&self) -> Self {
        Self {
            mesh: self.mesh.clone(),
            uv_corners: self.uv_corners.clone(),
            shading: DisplayShading::default(),
            owners: self.owners.clone(),
            muted_vertices: self.muted_vertices.clone(),
            source_faces: self.source_faces.clone(),
            poly_colors: self.poly_colors.clone(),
            edge_colors: self.edge_colors.clone(),
            outlines: self.outlines.clone(),
            active_vertices: self.active_vertices,
            active: self.active,
            depth_extent: self.depth_extent,
            stroke_topology: self.stroke_topology.clone(),
            temporary_normals: self.temporary_normals,
        }
    }
}
impl std::ops::Deref for DisplayMesh {
    type Target = DisplayGeometry;
    fn deref(&self) -> &Self::Target {
        &self.geometry
    }
}
impl DisplayMesh {
    /// Retain display buffers for one inactive level without retaining its
    /// stroke adjacency. The next stroke can rebuild that optional acceleration.
    pub(super) fn level_snapshot(&self) -> Arc<Self> {
        let mut geometry = (*self.geometry).clone();
        geometry.stroke_topology = None;
        Arc::new(Self {
            geometry: Arc::new(geometry),
            region_stamp: None,
            dirty_fans: None,
            ..self.clone()
        })
    }

    pub(super) fn level_cache_bytes(&self) -> usize {
        use std::mem::size_of;
        let g = &self.geometry;
        size_of::<Self>()
            + size_of::<DisplayGeometry>()
            + g.mesh.vertices.capacity() * size_of::<Vec3>()
            + g.mesh.triangles.capacity() * size_of::<[usize; 3]>()
            + g.mesh.quads.capacity() * size_of::<[usize; 4]>()
            + g.mesh.mask.capacity() * size_of::<f32>()
            + g.mesh.materials.capacity() * size_of::<Material>()
            + g.shading.vertices.capacity() * size_of::<(usize, Vec3)>()
            + g.shading.triangles.capacity() * size_of::<[usize; 3]>()
            + g.uv_corners.capacity() * size_of::<[[f32; 4]; 3]>()
            + g.owners.capacity() * size_of::<usize>()
            + g.source_faces.capacity() * size_of::<usize>()
            + g.poly_colors.capacity() * size_of::<[u8; 4]>()
            + g.outlines.capacity() * size_of::<[usize; 2]>()
            + g.mesh
                .materials
                .iter()
                .map(|m| {
                    m.links.capacity() * size_of::<crate::sculpt::material::layers::Influence>()
                })
                .sum::<usize>()
            + g.muted_vertices.capacity()
            + g.edge_colors.capacity() * (size_of::<((usize, usize), eframe::egui::Color32)>() + 16)
            + self.texture_info.capacity() * size_of::<[u32; 4]>()
            + self.texture_sources.capacity() * size_of::<TextureSource>()
            + self.texture_pixels.chunks.capacity() * size_of::<Arc<Vec<[u32; 2]>>>()
            + self
                .texture_pixels
                .chunks
                .iter()
                .map(|chunk| chunk.capacity() * size_of::<[u32; 2]>())
                .sum::<usize>()
    }

    pub(super) fn shares_geometry(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.geometry, &other.geometry)
    }
    /// Retain geometry/shading and copy only atlas chunks touched since the last frame.
    pub(super) fn with_texture_updates(&self, document: &Document) -> Option<Self> {
        let mut next = self.clone();
        let mut sources = HashMap::new();
        let active = document.active_model_index();
        // The active model wins when several models share a texture ID.
        for i in std::iter::once(active).chain((0..document.model_count()).filter(|i| *i != active))
        {
            let model = document.model(i)?;
            for texture in &model
                .display_mesh(document.show_current_level(i))
                .uv
                .textures
            {
                sources.entry(texture.id).or_insert(texture);
            }
        }
        for asset in &document.instances().assets {
            for texture in &asset.mesh.uv.textures {
                sources.entry(texture.id).or_insert(texture);
            }
        }
        for (i, previous) in next.texture_sources.iter_mut().enumerate() {
            let texture = *sources.get(&previous.id)?;
            let info = next.texture_info[i + 1];
            let encoding = if matches!(texture.pixels, crate::sculpt::texture::Pixels::Float32(_)) {
                2
            } else {
                u32::from(texture.channel.is_colour())
            };
            if info[0] != texture.width || info[1] != texture.height || info[3] != encoding {
                return None;
            }
            let revision = texture.upload.revision();
            let storage = texture.pixels.storage_id();
            if revision != previous.revision || storage != previous.storage {
                let dirty = if revision == previous.revision {
                    None
                } else {
                    texture.upload.changes_since(previous.revision)
                }
                .unwrap_or(0..texture.width as usize * texture.height as usize);
                next.texture_pixels.update(texture, info[2] as usize, dirty);
                previous.revision = revision;
                previous.storage = storage;
            }
        }
        Some(next)
    }

    /// Reuse the smoothing fans while dragging a dense, fixed-topology mesh.
    /// Paint retains exact normals; deformation uses cheap temporary normals.
    /// The renderer restores full angle-weighted shading when the stroke ends.
    pub(super) fn during_stroke(&self, document: &Document) -> Option<Self> {
        let source = document.mesh();
        if !document.stroke_active()
            || !document.instance_placements().ok()?.is_empty()
            || document.model_count() != 1
            || !document.active_visible()
            || source.vertices.len() < 20_000
            || document.model(0)?.metadata.temporary_thickness != 0.
            || document.primitive().is_some()
            || !source.uv.textures.is_empty()
            || !source.creases.is_empty()
            || self.mesh.vertices.len() != source.vertices.len()
        {
            return None;
        }
        let edits = self
            .region_stamp
            .and_then(|stamp| document.display_edits(stamp));
        let fans = if let Some(topology) = &self.stroke_topology {
            if !source.uv.is_empty()
                || (edits.is_none()
                    && !topology.source.matches(
                        &self.mesh,
                        source,
                        document.model(0)?.metadata.model_id,
                    ))
            {
                return None;
            }
            &topology.fans
        } else {
            if source.has_hidden_faces()
                || *self.mesh.triangles != source.triangles
                || *self.mesh.quads != source.quads
            {
                return None;
            }
            &self.shading.triangles
        };
        #[cfg(test)]
        stroke_profile::mark("live.validate");
        let positions_unchanged = edits.as_ref().map_or_else(
            || self.mesh.same_positions(source),
            |e| {
                e.positions.iter().all(|&i| {
                    let a = self.mesh.vertices[i];
                    let b = source.vertices[i];
                    [a.0, a.1, a.2].map(f32::to_bits) == [b.0, b.1, b.2].map(f32::to_bits)
                })
            },
        );
        let mesh = self
            .mesh
            .update_regions(source, positions_unchanged, edits.as_ref());
        #[cfg(test)]
        stroke_profile::mark("live.mesh_copy");
        let mut geometry = DisplayGeometry {
            mesh,
            uv_corners: self.uv_corners.clone(),
            shading: self.shading.clone(),
            owners: self.owners.clone(),
            muted_vertices: self.muted_vertices.clone(),
            source_faces: self.source_faces.clone(),
            poly_colors: self.poly_colors.clone(),
            edge_colors: self.edge_colors.clone(),
            outlines: self.outlines.clone(),
            active_vertices: self.active_vertices,
            active: self.active,
            depth_extent: self.depth_extent,
            stroke_topology: self.stroke_topology.clone(),
            temporary_normals: self.temporary_normals,
        };
        #[cfg(test)]
        stroke_profile::mark("live.display_copy");
        let mut affected = Some(Vec::new());
        if !positions_unchanged {
            geometry.temporary_normals = true;
            let normals = self.normals_in_region(
                source,
                fans,
                edits.as_ref().map(|e| e.positions.as_slice()),
            );
            affected = normals.changed_fans;
            geometry.shading.vertices = Arc::new(normals.vertices);
            geometry.depth_extent = source
                .vertices
                .iter()
                .map(|p| p.len())
                .fold(1_f32, f32::max)
                + 1.;
        }
        #[cfg(test)]
        stroke_profile::mark("live.normals_and_bounds");
        let dirty_fans = edits.and_then(|edits| {
            let mut affected = affected?;
            if !edits.mask.is_empty() || !edits.materials.is_empty() {
                let topology = self.stroke_topology.as_ref()?;
                // A Paint or Mask stroke alone needs no normal adjacency.
                // Until a sculpt stroke has built it, retain the full packer.
                let corners = topology.source.normal_corners.get()?.as_ref()?;
                for &vertex in edits.mask.iter().chain(&edits.materials) {
                    for &corner in corners.incident(vertex) {
                        affected.push(fans[corner as usize / 3][corner as usize % 3]);
                        if affected.len() > source.vertices.len() / 4 {
                            return None;
                        }
                    }
                }
            }
            affected.sort_unstable();
            affected.dedup();
            Some((Arc::downgrade(&self.geometry), Arc::new(affected)))
        });
        Some(Self {
            region_stamp: Some(document.region_stamp()),
            dirty_fans,
            geometry: Arc::new(geometry),
            texture_pixels: self.texture_pixels.clone(),
            texture_info: self.texture_info.clone(),
            texture_sources: self.texture_sources.clone(),
        })
    }

    /// Restore exact canonical shading using validated source topology.
    /// All source faces still contribute, including faces hidden from display.
    pub(super) fn after_stroke(self: &Arc<Self>, document: &Document) -> Option<Arc<Self>> {
        let cached = self.stroke_topology.as_ref()?;
        let source = document.mesh();
        if document.stroke_active()
            || !document.instance_placements().ok()?.is_empty()
            || document.model_count() != 1
            || !document.active_visible()
            || document.model(0)?.metadata.temporary_thickness != 0.
            || document.primitive().is_some()
            || !source.uv.is_empty()
            || !source.creases.is_empty()
            || !cached.source.matches(&self.mesh, source, document.model(0)?.metadata.model_id)
            // A final dab or another edit may not have been displayed yet.
            || !self.mesh.same_positions(source)
            || !self.mesh.same_mask(source)
            || !Material::slices_bitwise_equal(&self.mesh.materials, &source.materials)
        {
            return None;
        }
        #[cfg(test)]
        stroke_profile::mark("release.validate");
        if !self.temporary_normals {
            return Some(self.clone());
        }
        let shading = cached.source.shading.shade(source);
        #[cfg(test)]
        stroke_profile::mark("release.shade");
        let mut geometry = self.geometry.clone_without_shading();
        #[cfg(test)]
        stroke_profile::mark("release.copy");
        let fans = Arc::new(shading.triangles);
        geometry.shading = DisplayShading {
            vertices: Arc::new(shading.vertices),
            triangles: if cached.source.unfiltered_faces.is_some() {
                Arc::new(self.source_faces.iter().map(|&f| fans[f]).collect())
            } else {
                fans.clone()
            },
        };
        geometry.stroke_topology = Some(Arc::new(StrokeTopology {
            source: cached.source.clone(),
            fans,
        }));
        geometry.temporary_normals = false;
        #[cfg(test)]
        stroke_profile::mark("release.fans");
        Some(Arc::new(Self {
            region_stamp: Some(document.region_stamp()),
            dirty_fans: None,
            geometry: Arc::new(geometry),
            texture_pixels: self.texture_pixels.clone(),
            texture_info: self.texture_info.clone(),
            texture_sources: self.texture_sources.clone(),
        }))
    }
    pub fn new(document: &Document) -> Self {
        Self::build(document, false, None, None, None, None)
    }
    pub(super) fn new_cached(document: &Document, cache: &mut ShadingCache) -> Self {
        cache.prepare(document.source_revision());
        Self::build(document, false, None, None, None, Some(cache))
    }
    pub(super) fn preview(document: &Document) -> Self {
        Self::build(document, true, None, None, None, None)
    }
    pub fn with_active_mesh(document: &Document, mesh: &Mesh) -> Self {
        Self::build(document, true, Some(mesh), None, None, None)
    }
    /// A cage drag keeps the source revision fixed. Reuse the dense stroke's
    /// canonical face fans, including hidden faces, for its temporary normals.
    pub(in crate::viewport) fn cage_preview(
        &self,
        document: &Document,
        positions: Vec<Vec3>,
        scratch: &mut Option<Mesh>,
    ) -> Self {
        if let Some(cached) = &self.stroke_topology {
            let mut next = self.clone();
            next.region_stamp = None;
            next.dirty_fans = None;
            let geometry = Arc::make_mut(&mut next.geometry);
            let normals = live_normals::normals_at_positions(
                &positions,
                &document.mesh().triangles,
                &cached.fans,
                &self.shading.vertices,
            );
            geometry.shading.vertices = Arc::new(normals.vertices);
            geometry.depth_extent = positions.iter().map(|p| p.len()).fold(1_f32, f32::max) + 1.;
            geometry.mesh.vertices = Arc::new(positions);
            geometry.temporary_normals = true;
            return next;
        }
        let mesh = scratch.get_or_insert_with(|| document.mesh().clone());
        mesh.vertices = positions;
        Self::with_active_mesh(document, mesh)
    }
    pub fn with_boolean_result(document: &Document, mesh: &Mesh) -> Self {
        Self::build(document, true, None, Some(mesh), None, None)
    }
    pub(in crate::viewport) fn with_tube_preview(document: &Document, mesh: &[Mesh]) -> Self {
        Self::build(document, true, None, None, Some(mesh), None)
    }
    pub(super) fn render_scene(
        document: &Document,
        options: &super::render::Options,
    ) -> Result<Self, String> {
        Self::assemble(document, true, None, None, None, None, Some(options))
    }
    fn build(
        document: &Document,
        preview: bool,
        active_mesh: Option<&Mesh>,
        boolean_result: Option<&Mesh>,
        tube_preview: Option<&[Mesh]>,
        source_cache: Option<&mut ShadingCache>,
    ) -> Self {
        Self::assemble(
            document,
            preview,
            active_mesh,
            boolean_result,
            tube_preview,
            source_cache,
            None,
        )
        .expect("viewport uses current geometry")
    }
    fn assemble(
        document: &Document,
        preview: bool,
        active_mesh: Option<&Mesh>,
        boolean_result: Option<&Mesh>,
        tube_preview: Option<&[Mesh]>,
        mut source_cache: Option<&mut ShadingCache>,
        render: Option<&super::render::Options>,
    ) -> Result<Self, String> {
        // Stable order also determines which copy of a shared texture is used.
        let active = if render.is_some() {
            0
        } else {
            document.active_model_index()
        };
        let group = &document.model(active).unwrap().metadata.group;
        let operand = |meta: &crate::sculpt::ModelMetadata| {
            &meta.group == group && meta.boolean_role != crate::sculpt::BooleanRole::Regular
        };
        let result_slot = boolean_result.and_then(|_| {
            std::iter::once(active)
                .chain(0..document.model_count())
                .find(|&i| operand(document.model(i).unwrap().metadata))
        });
        let result_owner = super::super::boolean::RESULT_OWNER;
        let mut mesh = Mesh {
            loose_edges: Vec::new(),
            loose_vertices: Vec::new(),
            uv: Default::default(),
            creases: Vec::new(),
            shading_seams: None,
            materials: Vec::new(),
            vertex_groups: Vec::new(),
            hidden_faces: Vec::new(),
            polygroups: Vec::new(),
            vertices: Vec::new(),
            triangles: Vec::new(),
            quads: Vec::new(),
            mask: Vec::new(),
        };
        let mut uv_corners = Vec::new();
        let mut texture_pixels = Atlas::default();
        let mut texture_sources = Vec::new();
        let mut texture_info = vec![[0; 4]];
        let mut texture_ids = HashMap::new();
        let mut edge_colors = HashMap::new();
        let mut shading = SurfaceShading::default();
        let mut owners = Vec::new();
        let mut muted_vertices = Vec::new();
        let mut source_faces = Vec::new();
        let mut poly_colors = Vec::new();
        let mut outlines = Vec::new();
        let mut active_vertices = 0;
        let mut stroke_topology = None;
        let mut shared_shading: HashMap<crate::sculpt::instances::Source, Arc<SurfaceShading>> =
            HashMap::new();
        let instances = if render.is_some() {
            document.instance_placements()?
        } else {
            document.instance_placements().unwrap_or_default()
        };
        let instance_metadata = crate::sculpt::ModelMetadata::default();
        let instance_settings = crate::sculpt::MeshSettings::default();
        let tube_slot = document.model_count() + instances.len();
        for index in std::iter::once(active)
            .chain((0..document.model_count()).filter(|i| *i != active))
            .chain(document.model_count()..tube_slot + tube_preview.map_or(0, <[Mesh]>::len))
        {
            if index < document.model_count() && !document.source_is_displayed(index) {
                continue;
            }
            let resolved = index
                .checked_sub(document.model_count())
                .and_then(|i| instances.get(i));
            let generated = resolved.and_then(|&(id, slot, _)| instances.meshes.get(&(id, slot)));
            let placement = resolved
                .filter(|_| generated.is_none())
                .map(|entry| entry.2);
            if let Some(&(id, _, p)) = resolved
                && document.array_copy_is_source_duplicate(id, p)
            {
                continue;
            }
            let result_mesh = boolean_result.filter(|_| result_slot == Some(index));
            let mut derived_metadata = instance_metadata.clone();
            let mut placement_settings = &instance_settings;
            if result_mesh.is_some() {
                let source = document.model(active).unwrap();
                derived_metadata.view_key = source.metadata.view_key.clone();
                derived_metadata.opacity_mode = source.metadata.opacity_mode;
            } else if let Some((_, _, placement)) = resolved
                && let crate::sculpt::instances::Source::Model(id) = placement.piece.source
                && let Some(source) = (0..document.model_count())
                    .filter_map(|i| document.model(i))
                    .find(|m| m.metadata.model_id == id)
            {
                derived_metadata.view_key = source.metadata.view_key.clone();
                derived_metadata.opacity_mode = source.metadata.opacity_mode;
                if render.is_some() {
                    placement_settings = source.settings;
                }
            }
            let model = if let Some(mesh) = result_mesh {
                crate::document::ModelRef {
                    name: "Boolean result",
                    metadata: &derived_metadata,
                    settings: &instance_settings,
                    mesh,
                }
            } else if let Some(mesh) = tube_preview
                .and_then(|meshes| index.checked_sub(tube_slot).and_then(|i| meshes.get(i)))
            {
                crate::document::ModelRef {
                    name: "Tube preview",
                    metadata: &derived_metadata,
                    mesh,
                    settings: &instance_settings,
                }
            } else if let Some(mesh) = generated {
                crate::document::ModelRef {
                    name: "Path assembly",
                    metadata: &derived_metadata,
                    mesh,
                    settings: &instance_settings,
                }
            } else if let Some(p) = placement {
                crate::document::ModelRef {
                    name: "Instance",
                    metadata: &derived_metadata,
                    mesh: document
                        .instance_source(p.piece.source)
                        .expect("validated instance source"),
                    settings: placement_settings,
                }
            } else {
                document.model(index).unwrap()
            };
            if !model.metadata.visible || (boolean_result.is_some() && operand(model.metadata)) {
                continue;
            }
            let face_flags = match (
                render.is_none() && (document.xray_all || document.xray_part(model.metadata)),
                model.metadata.opacity_mode.is_cutout(),
            ) {
                (false, true) => [0, 255],
                (false, false) => [64, 191],
                (true, true) => XRAY_CUTOUT,
                (true, false) => XRAY_TRANSPARENT,
            };
            let guide = (index < document.model_count())
                .then(|| {
                    instances
                        .source_meshes
                        .get(&document.instance_model_id(index))
                })
                .flatten();
            let snapshot;
            let original = if let Some(guide) = guide {
                guide.as_ref()
            } else if let Some(options) = render {
                let level = options
                    .level
                    .resolve(model.settings.level(), model.settings.levels());
                if level == model.settings.level() {
                    model.mesh
                } else {
                    snapshot = model.settings.snapshot_level(model.mesh, level)?;
                    &snapshot
                }
            } else if index == active {
                active_mesh.unwrap_or_else(|| model.display_mesh(true))
            } else {
                model.display_mesh(document.show_current_level(index))
            };
            let shell = if preview && model.metadata.temporary_thickness > 0. {
                original.solidify_with_metadata(model.metadata).ok()
            } else {
                None
            };
            let surface = shell.as_ref().unwrap_or(original);
            let offset = mesh.vertices.len();
            if surface.triangles.is_empty()
                && surface.loose_edges.is_empty()
                && surface.loose_vertices.is_empty()
                && surface.vertices.len() > 1
            {
                for i in 0..surface.vertices.len() {
                    outlines.push([offset + i, offset + (i + 1) % surface.vertices.len()]);
                }
            }
            let key = |mut t: [usize; 3]| {
                t.sort_unstable();
                t
            };
            let has_hidden = surface.has_hidden_faces();
            let visible_faces: std::collections::HashSet<_> = if has_hidden {
                surface
                    .triangles
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| surface.face_visible(*i))
                    .map(|(_, &t)| key(t))
                    .collect()
            } else {
                std::collections::HashSet::new()
            };
            mesh.quads.extend(
                surface
                    .quads
                    .iter()
                    .filter(|&&[a, b, c, d]| {
                        !has_hidden
                            || (visible_faces.contains(&key([a, b, c]))
                                && visible_faces.contains(&key([a, c, d])))
                            || (visible_faces.contains(&key([a, b, d]))
                                && visible_faces.contains(&key([b, c, d])))
                    })
                    .map(|q| q.map(|i| i + offset)),
            );
            if surface.uv.corners.is_empty() || surface.uv.current(surface) {
                for &[a, b] in &surface.uv.seams {
                    edge_colors.insert(
                        (a + offset, b + offset),
                        eframe::egui::Color32::from_rgb(195, 115, 235),
                    );
                }
            }
            for &[a, b] in &surface.creases {
                edge_colors.insert(
                    (a + offset, b + offset),
                    eframe::egui::Color32::from_rgb(255, 170, 65),
                );
            }
            mesh.loose_vertices
                .extend(surface.loose_vertices.iter().map(|v| v + offset));
            mesh.loose_edges.extend(
                surface
                    .visible_loose_edges()
                    .into_iter()
                    .map(|e| e.map(|v| v + offset)),
            );
            mesh.vertices.extend(
                surface
                    .vertices
                    .iter()
                    .map(|&p| placement.map_or(p, |instance| instance.point(p))),
            );
            mesh.mask.extend_from_slice(&surface.mask);
            muted_vertices.extend(std::iter::repeat_n(
                render.is_none()
                    && index != active
                    && result_mesh.is_none()
                    && !resolved.is_some_and(|&(id, _, _)| {
                        document.array_owner(id) == Some(active) && !document.editing_array_source()
                    })
                    && surface.materials.is_empty(),
                surface.vertices.len(),
            ));
            if render.is_some_and(|o| o.groups) {
                mesh.materials.extend(
                    (0..surface.vertices.len()).map(|i| super::render::group_material(surface, i)),
                );
            } else if !render.is_some_and(|o| o.clay)
                && (!mesh.materials.is_empty() || !surface.materials.is_empty())
            {
                mesh.materials
                    .resize(offset, crate::sculpt::Material::default());
                mesh.materials
                    .extend((0..surface.vertices.len()).map(|i| surface.material(i)));
            }
            let uv_current = render.is_none_or(|o| o.textures && !o.clay && !o.groups)
                && surface.uv.current(surface);
            let mut texture_channels = [0.; 5];
            if uv_current {
                for texture in &surface.uv.textures {
                    let id = *texture_ids.entry(texture.id).or_insert_with(|| {
                        let id = texture_info.len();
                        texture_info.push([
                            texture.width,
                            texture.height,
                            texture_pixels.len() as u32,
                            (if texture.pixels.precision()
                                == crate::sculpt::texture::Precision::Float32
                            {
                                2
                            } else {
                                u32::from(texture.channel.is_colour())
                            }),
                        ]);
                        texture_pixels.append(texture);
                        texture_sources.push(TextureSource {
                            id: texture.id,
                            storage: texture.pixels.storage_id(),
                            revision: texture.upload.revision(),
                        });
                        id
                    });
                    texture_channels[texture.channel.index()] = id as f32;
                }
            }
            let cache_stroke = document.model_count() == 1
                && instances.is_empty()
                && index == active
                && active_mesh.is_none()
                && boolean_result.is_none()
                && surface.vertices.len() >= 20_000
                && model.metadata.temporary_thickness == 0.
                && model.settings.primitive.is_none()
                && surface.creases.is_empty()
                && surface.uv.is_empty();
            let topology = cache_stroke.then(|| SurfaceShadingTopology::new(surface));
            let source_key = (shell.is_none()
                && active_mesh.is_none()
                && generated.is_none()
                && topology.is_none()
                && std::ptr::eq(surface, model.mesh))
            .then(|| {
                placement.map(|p| p.piece.source).or_else(|| {
                    (model.metadata.model_id != 0).then_some(
                        crate::sculpt::instances::Source::Model(model.metadata.model_id),
                    )
                })
            })
            .flatten();
            let retained =
                source_key.and_then(|key| source_cache.as_ref()?.data.get(&key).cloned());
            let surface_shading = if let Some(retained) = retained {
                retained
            } else if let Some(placement) = placement {
                shared_shading
                    .entry(placement.piece.source)
                    .or_insert_with(|| Arc::new(surface.surface_shading()))
                    .clone()
            } else {
                let result = Arc::new(topology.as_ref().map_or_else(
                    || surface.surface_shading(),
                    |topology| topology.shade(surface),
                ));
                if shell.is_none()
                    && std::ptr::eq(surface, model.mesh)
                    && model.metadata.model_id != 0
                    && !instances.is_empty()
                {
                    shared_shading.insert(
                        crate::sculpt::instances::Source::Model(model.metadata.model_id),
                        result.clone(),
                    );
                }
                result
            };
            if let Some(key) = source_key
                && let Some(cache) = source_cache.as_mut()
            {
                cache.insert(key, surface_shading.clone());
            }
            let shading_offset = shading.vertices.len();
            let normal_basis = placement.map(|p| (p.normal_basis(), p.transform.basis.is_some()));
            shading
                .vertices
                .extend(surface_shading.vertices.iter().map(|&(i, n)| {
                    (
                        i + offset,
                        normal_basis.map_or(n, |(basis, stretched)| {
                            let normal = basis.vector(n);
                            if stretched { normal.norm() } else { normal }
                        }),
                    )
                }));
            for (face, &triangle) in surface.triangles.iter().enumerate() {
                if !surface.face_visible(face) {
                    continue;
                }
                uv_corners.push(if uv_current && surface.uv.mapped(face) {
                    std::array::from_fn(|c| {
                        let q = surface.uv.corners[face][c];
                        [
                            q[0],
                            q[1],
                            if c == 0 { 1. } else { texture_channels[c + 2] },
                            texture_channels[c],
                        ]
                    })
                } else {
                    [[0.; 4]; 3]
                });
                mesh.triangles.push(triangle.map(|i| i + offset));
                shading
                    .triangles
                    .push(surface_shading.triangles[face].map(|i| i + shading_offset));
                if render.is_none()
                    && index == active
                    && let Some(primitive) = &model.settings.primitive
                {
                    let [a, b, c] = triangle;
                    for (a, b) in [(a, b), (b, c), (c, a)] {
                        if let Some(axis) =
                            span_edge_axis(primitive, surface.vertices[a], surface.vertices[b])
                        {
                            let key = if a < b {
                                (a + offset, b + offset)
                            } else {
                                (b + offset, a + offset)
                            };
                            edge_colors.insert(key, super::super::controls::AXES[axis]);
                        }
                    }
                }
                owners.push(if result_mesh.is_some() {
                    result_owner
                } else {
                    index
                });
                source_faces.push(face);
                let id = surface.polygroups.get(face).copied().unwrap_or(0);
                let mut colour = if id == 0 {
                    [0; 4]
                } else {
                    let c = Mesh::group_color(id - 1).map(|v| (v * 255.) as u8);
                    [c[0], c[1], c[2], 255]
                };
                colour[3] = face_flags[usize::from(id != 0)];
                poly_colors.push(colour);
            }
            if let Some(topology) = topology {
                stroke_topology = Some(Arc::new(StrokeTopology {
                    source: Arc::new(StrokeSurfaceTopology {
                        model_id: model.metadata.model_id,
                        unfiltered_faces: has_hidden.then(|| UnfilteredFaces {
                            triangles: surface.triangles.clone(),
                            quads: surface.quads.clone(),
                        }),
                        loose_edges: surface.loose_edges.clone(),
                        loose_vertices: surface.loose_vertices.clone(),
                        hidden_faces: surface.hidden_faces.clone(),
                        polygroups: surface.polygroups.clone(),
                        group_visibility: surface.vertex_groups.iter().map(|g| g.visible).collect(),
                        shading_seams: surface.shading_seams.clone(),
                        shading: topology,
                        normal_corners: OnceLock::new(),
                    }),
                    fans: if has_hidden {
                        Arc::new(
                            Arc::try_unwrap(surface_shading)
                                .unwrap_or_else(|_| {
                                    unreachable!("single-model stroke owns its shading")
                                })
                                .triangles,
                        )
                    } else {
                        Arc::default()
                    },
                }));
            }
            if render.is_none() && index == active {
                active_vertices = surface.vertices.len();
            }
        }
        // Shared snapshots retain the builder allocation, so do not keep its
        // geometric growth slack alive throughout the stroke.
        uv_corners.shrink_to_fit();
        poly_colors.shrink_to_fit();
        owners.shrink_to_fit();
        source_faces.shrink_to_fit();
        muted_vertices.shrink_to_fit();
        outlines.shrink_to_fit();
        edge_colors.shrink_to_fit();
        shading.vertices.shrink_to_fit();
        shading.triangles.shrink_to_fit();
        let depth_extent = mesh.vertices.iter().map(|p| p.len()).fold(1_f32, f32::max) + 1.;
        let shading = DisplayShading::from(shading);
        if let Some(cached) = &mut stroke_topology {
            // Only one model can take the cached path, so these indices are identical.
            if cached.source.unfiltered_faces.is_none() {
                Arc::get_mut(cached).unwrap().fans = shading.triangles.clone();
            }
        }
        Ok(Self {
            region_stamp: (!preview && active_mesh.is_none() && boolean_result.is_none())
                .then(|| document.region_stamp()),
            dirty_fans: None,
            texture_pixels,
            texture_info,
            texture_sources,
            geometry: Arc::new(DisplayGeometry {
                mesh: mesh.into(),
                uv_corners: Arc::new(uv_corners),
                shading,
                owners: Arc::new(owners),
                muted_vertices: Arc::new(muted_vertices),
                source_faces: Arc::new(source_faces),
                poly_colors: Arc::new(poly_colors),
                edge_colors: Arc::new(edge_colors),
                outlines: Arc::new(outlines),
                active_vertices,
                active: if result_slot == Some(active) {
                    result_owner
                } else {
                    active
                },
                depth_extent,
                stroke_topology,
                temporary_normals: false,
            }),
        })
    }
    /// Bilinear, coverage-aware linear sample matching the fragment shader.
    pub(crate) fn sample_texture(&self, id: usize, uv: [f32; 2]) -> [f32; 4] {
        if id == 0 {
            return [0.; 4];
        }
        let [width, height, first, encoding] = self.texture_info[id];
        let xy = [
            uv[0].clamp(0., 1.) * width as f32 - 0.5,
            (1. - uv[1]).clamp(0., 1.) * height as f32 - 0.5,
        ];
        let size = [width, height];
        let lo = std::array::from_fn::<_, 2, _>(|i| {
            xy[i].floor().clamp(0., size[i] as f32 - 1.) as usize
        });
        let hi = std::array::from_fn::<_, 2, _>(|i| {
            (xy[i].floor() + 1.).clamp(0., size[i] as f32 - 1.) as usize
        });
        let t = xy.map(|v| v - v.floor());
        let pixel = |x: usize, y: usize| {
            let index =
                first as usize + (y * width as usize + x) * if encoding == 2 { 2 } else { 1 };
            let a = self.texture_pixels.get(index);
            let mut rgba = if encoding == 2 {
                let b = self.texture_pixels.get(index + 1);
                [a[0], a[1], b[0], b[1]].map(f32::from_bits)
            } else {
                [a[0] & 65535, a[0] >> 16, a[1] & 65535, a[1] >> 16].map(|v| v as f32 / 65535.)
            };
            for c in 0..3 {
                if encoding == 1 {
                    rgba[c] = crate::sculpt::material::srgb_to_linear(rgba[c]);
                }
                rgba[c] *= rgba[3];
            }
            rgba
        };
        let samples = [
            pixel(lo[0], lo[1]),
            pixel(hi[0], lo[1]),
            pixel(lo[0], hi[1]),
            pixel(hi[0], hi[1]),
        ];
        let weights = [
            (1. - t[0]) * (1. - t[1]),
            t[0] * (1. - t[1]),
            (1. - t[0]) * t[1],
            t[0] * t[1],
        ];
        let mut result: [f32; 4] =
            std::array::from_fn(|c| samples.iter().zip(weights).map(|(p, w)| p[c] * w).sum());
        for c in 0..3 {
            result[c] /= result[3].max(0.000001);
        }
        result
    }
    pub fn material(&self, i: usize) -> crate::sculpt::Material {
        if self.muted_vertices[i] {
            let mut muted =
                crate::sculpt::Material::from_srgb([130., 143., 155.].map(|v| v / 255.), 0.85, 0.);
            muted.opacity = self.mesh.material(i).opacity;
            muted
        } else {
            self.mesh.material(i)
        }
    }
    pub(in crate::viewport) fn xray_face(&self, face: usize) -> bool {
        let flag = self.poly_colors[face][3];
        XRAY_CUTOUT.contains(&flag) || XRAY_TRANSPARENT.contains(&flag)
    }

    pub(super) fn has_transparency(&self) -> bool {
        self.poly_colors.iter().any(transparent_colour)
    }
    pub(super) fn vertex_stride(&self) -> usize {
        if self
            .mesh
            .materials
            .iter()
            .any(|m| m.needs_extended_shading())
        {
            crate::sculpt::material::layers::VERTEX_STRIDE
        } else {
            12
        }
    }
    pub(super) fn vertices(&self, stride: usize) -> Vec<f32> {
        let mut vertices = Vec::with_capacity(self.shading.vertices.len() * stride);
        let default = crate::sculpt::Material::default();
        let muted =
            crate::sculpt::Material::from_srgb([130., 143., 155.].map(|v| v / 255.), 0.85, 0.);
        for &(i, n) in self.shading.vertices.iter() {
            let p = self.mesh.vertices[i];
            let material = if self.muted_vertices[i] {
                &muted
            } else {
                self.mesh.materials.get(i).unwrap_or(&default)
            };
            let color = material.base_color;
            let mask = if i < self.active_vertices {
                self.mesh.mask[i]
            } else {
                -1.
            };
            vertices.extend_from_slice(&[
                p.0,
                p.1,
                p.2,
                n.0,
                n.1,
                n.2,
                color[0],
                color[1],
                color[2],
                mask,
                material.roughness,
                material.metallic,
            ]);
            if stride > 12 {
                let mut values = material.values();
                if self.muted_vertices[i] {
                    values[70] = self.mesh.materials.get(i).unwrap_or(&default).opacity;
                }
                vertices.extend_from_slice(&values[5..]);
            }
        }
        vertices
    }
    // Frozen owned-material packer for byte-exact regression checks and diagnosis.
    #[cfg(test)]
    pub(super) fn reference_vertices(&self, stride: usize) -> Vec<f32> {
        let mut vertices = Vec::with_capacity(self.shading.vertices.len() * stride);
        for &(i, n) in self.shading.vertices.iter() {
            let p = self.mesh.vertices[i];
            let material = self.material(i);
            let color = material.base_color;
            let mask = if i < self.active_vertices {
                self.mesh.mask[i]
            } else {
                -1.
            };
            vertices.extend_from_slice(&[
                p.0,
                p.1,
                p.2,
                n.0,
                n.1,
                n.2,
                color[0],
                color[1],
                color[2],
                mask,
                material.roughness,
                material.metallic,
            ]);
            if stride > 12 {
                vertices.extend_from_slice(&material.values()[5..]);
            }
        }
        vertices
    }
    /// Refresh only records whose effective GPU values changed. This scans
    /// inputs but avoids owned material copies, a second packed array and a
    /// separate byte-difference pass. Fan mappings may change at the same size.
    #[cfg(test)]
    pub(super) fn update_vertices(&self, stride: usize, packed: &mut [f32]) -> VertexUpdate {
        self.update_vertices_from(stride, packed, None)
    }
    #[cfg(test)]
    pub(super) fn disable_region_input(&mut self) {
        self.region_stamp = None;
        self.dirty_fans = None;
    }
    pub(super) fn update_vertices_from(
        &self,
        stride: usize,
        packed: &mut [f32],
        previous: Option<&Arc<DisplayGeometry>>,
    ) -> VertexUpdate {
        debug_assert!(stride == 12 || stride == crate::sculpt::material::layers::VERTEX_STRIDE);
        assert_eq!(packed.len(), self.shading.vertices.len() * stride);
        let default = crate::sculpt::Material::default();
        let muted =
            crate::sculpt::Material::from_srgb([130., 143., 155.].map(|v| v / 255.), 0.85, 0.);
        let mut dirty = super::upload::DirtyRanges::new(packed.len() * 4);
        #[cfg(test)]
        let mut changed_vertices = 0;
        let changed = self.dirty_fans.as_ref().and_then(|(old, ids)| {
            previous
                .filter(|p| std::ptr::eq(old.as_ptr(), Arc::as_ptr(p)))
                .map(|_| ids)
        });
        let mut write_fan = |fan: usize| {
            let record = &mut packed[fan * stride..(fan + 1) * stride];
            let (i, n) = self.shading.vertices[fan];
            let p = self.mesh.vertices[i];
            let material = if self.muted_vertices[i] {
                &muted
            } else {
                self.mesh.materials.get(i).unwrap_or(&default)
            };
            let mask = if i < self.active_vertices {
                self.mesh.mask[i]
            } else {
                -1.
            };
            let compact = [
                p.0,
                p.1,
                p.2,
                n.0,
                n.1,
                n.2,
                material.base_color[0],
                material.base_color[1],
                material.base_color[2],
                mask,
                material.roughness,
                material.metallic,
            ];
            let extended = (stride > 12).then(|| material.values());
            let same_compact = bytemuck::cast_slice::<_, u8>(&record[..12])
                == bytemuck::cast_slice::<_, u8>(&compact);
            let same_extended = extended.as_ref().is_none_or(|values| {
                bytemuck::cast_slice::<_, u8>(&record[12..])
                    == bytemuck::cast_slice::<_, u8>(&values[5..])
            });
            if same_compact && same_extended {
                return;
            }
            record[..12].copy_from_slice(&compact);
            if let Some(values) = extended {
                record[12..].copy_from_slice(&values[5..]);
            }
            dirty.mark(fan * stride * 4, (fan + 1) * stride * 4);
            #[cfg(test)]
            {
                changed_vertices += 1;
            }
        };
        if let Some(fans) = changed {
            for &fan in fans.iter() {
                write_fan(fan);
            }
        } else {
            for fan in 0..self.shading.vertices.len() {
                write_fan(fan);
            }
        }
        VertexUpdate {
            ranges: dirty.finish(),
            #[cfg(test)]
            changed_vertices,
        }
    }
    /// Adjacent face normals let the shader reject back-facing edges without
    /// rebuilding edge buffers on every camera movement.
    pub(super) fn edges(&self, triangles: bool, active_only: bool) -> Vec<f32> {
        let key = |a, b| if a < b { (a, b) } else { (b, a) };
        let mut hidden = std::collections::HashSet::new();
        if !triangles {
            for &[a, b, c, d] in self.mesh.quads.iter() {
                if active_only && a >= self.active_vertices {
                    continue;
                }
                hidden.insert(key(a, c));
                hidden.insert(key(b, d));
            }
        }
        let mut edges: HashMap<(usize, usize), (Vec3, Vec3)> = HashMap::new();
        for &[a, b, c] in self.mesh.triangles.iter() {
            if active_only && a >= self.active_vertices {
                continue;
            }
            let normal = (self.mesh.vertices[b] - self.mesh.vertices[a])
                .cross(self.mesh.vertices[c] - self.mesh.vertices[a])
                .norm();
            for (i, j) in [(a, b), (b, c), (c, a)] {
                if hidden.contains(&key(i, j)) {
                    continue;
                }
                edges
                    .entry(key(i, j))
                    .and_modify(|normals| normals.1 = normal)
                    .or_insert((normal, normal));
            }
        }
        edges
            .into_iter()
            .flat_map(|((a, b), (n, m))| {
                let color = self
                    .edge_colors
                    .get(&(a, b))
                    .map(|c| {
                        [
                            c.r() as f32 / 255.,
                            c.g() as f32 / 255.,
                            c.b() as f32 / 255.,
                        ]
                    })
                    .unwrap_or([-1.; 3]);
                [a, b].into_iter().flat_map(move |i| {
                    let p = self.mesh.vertices[i];
                    [
                        p.0, p.1, p.2, n.0, n.1, n.2, m.0, m.1, m.2, color[0], color[1], color[2],
                    ]
                })
            })
            .collect()
    }
}

/// Cut lines follow the axis whose span count places them, in primitive-local space.
fn span_edge_axis(p: &crate::sculpt::Primitive, a: Vec3, b: Vec3) -> Option<usize> {
    use crate::sculpt::PrimitiveKind as Kind;
    if !matches!(
        p.kind,
        Kind::Cube | Kind::Plane | Kind::Grid | Kind::Cylinder | Kind::Cone
    ) {
        return None;
    }
    let det = p.basis[0].dot(p.basis[1].cross(p.basis[2]));
    let local = |v: Vec3| {
        let v = v - p.center;
        [
            v.dot(p.basis[1].cross(p.basis[2])) / det * 2. / p.size.0,
            v.dot(p.basis[2].cross(p.basis[0])) / det * 2. / p.size.1,
            v.dot(p.basis[0].cross(p.basis[1])) / det * 2. / p.size.2,
        ]
    };
    let a = local(a);
    let b = local(b);
    if matches!(p.kind, Kind::Cylinder | Kind::Cone) {
        return ((a[1] - b[1]).abs() < 1e-5 && a[1].abs() < 1. - 1e-5).then_some(1);
    }
    if !matches!(p.kind, Kind::Cube | Kind::Plane | Kind::Grid) {
        return None;
    }
    let axes = if p.kind == Kind::Cube { 3 } else { 2 };
    for axis in 0..axes {
        if (a[axis] - b[axis]).abs() < 1e-5 && a[axis].abs() < 1. - 1e-5 {
            return Some(axis);
        }
    }
    // The outer edges are subdivided along their own axis.
    let changing: Vec<_> = (0..axes)
        .filter(|&axis| (a[axis] - b[axis]).abs() > 1e-5)
        .collect();
    (changing.len() == 1).then(|| changing[0])
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind};
    use eframe::egui;
    #[test]
    #[ignore = "focused level-3 memory/reuse probe"]
    fn attached_array_level_three_hover_reuses_geometry_and_source_normals() {
        use crate::sculpt::instances::{Layout, Source};
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [14; 3];
        let mut g = Geometry::new(p.mesh().unwrap());
        for _ in 0..3 {
            g.subdivide().unwrap();
        }
        let mut d = Document::default();
        d.replace_geometry(g).unwrap();
        d.set_history_retention(crate::history::Retention {
            edits: 24,
            memory_mib: 128,
        })
        .unwrap();
        d.create_submodel_array().unwrap();
        let source = d.mesh().vertices.as_ptr();
        let key = Source::Model(d.instance_model_id(0));
        let mut shading = ShadingCache::default();
        let display = Arc::new(DisplayMesh::new_cached(&d, &mut shading));
        let normals = shading.data[&key].clone();
        let placements = d.instance_placements().unwrap();
        let history = d.history_counts();
        let mut scenes = crate::viewport::scene::cache::Cache::default();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 800.));
        let camera = crate::camera::Camera::default();
        let first = scenes.get(rect, &camera, display.clone(), false);
        for _ in 0..90 {
            let hover = scenes.get(rect, &camera, display.clone(), false);
            assert!(Arc::ptr_eq(&first.geometry, &hover.geometry));
            assert!(Arc::ptr_eq(&placements, &d.instance_placements().unwrap()));
            assert_eq!(d.history_counts(), history);
        }
        let mut s = d.attached_array(0).unwrap().clone();
        if let Layout::Array(a) = &mut s.layout {
            a.spacing.0 = 1.5;
        }
        d.preview_instance_set(s).unwrap();
        let next = DisplayMesh::new_cached(&d, &mut shading);
        assert_eq!(d.mesh().vertices.as_ptr(), source);
        assert!(Arc::ptr_eq(&normals, &shading.data[&key]));
        assert_eq!(shading.data.len(), 1);
        assert!(shading.bytes <= 64 * 1024 * 1024);
        assert_eq!(
            next.geometry.mesh.triangles.len(),
            d.mesh().triangles.len() * 2
        );
        eprintln!(
            "level 3: {} source vertices; 90 hover frames reuse display/placements; source shading {} bytes",
            d.mesh().vertices.len(),
            shading.bytes
        );
    }
    #[test]
    fn attached_array_display_counts_source_once_and_retains_only_unchanged_source_shading() {
        use crate::sculpt::instances::{Layout, Source};
        let mut document = Document::default();
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [1; 3];
        document
            .replace_geometry(Geometry::new(p.mesh().unwrap()))
            .unwrap();
        let faces = document.mesh().triangles.len();
        document.create_submodel_array().unwrap();
        let key = Source::Model(document.instance_model_id(0));
        let mut cache = ShadingCache::default();
        let display = DisplayMesh::new_cached(&document, &mut cache);
        assert_eq!(display.geometry.mesh.triangles.len(), faces * 2);
        let normals = cache.data[&key].clone();
        let mut s = document.attached_array(0).unwrap().clone();
        if let Layout::Array(a) = &mut s.layout {
            a.spacing.0 = 1.5;
        }
        document.preview_instance_set(s).unwrap();
        let next = DisplayMesh::new_cached(&document, &mut cache);
        assert_eq!(next.geometry.mesh.triangles.len(), faces * 2);
        assert!(Arc::ptr_eq(&normals, &cache.data[&key]));
        document.apply_instance_preview().unwrap();
        document.set_array_source_mode(true).unwrap();
        let source = DisplayMesh::new_cached(&document, &mut cache);
        assert_eq!(source.geometry.mesh.triangles.len(), faces * 2);
        document
            .apply_transform(
                crate::sculpt::Transform {
                    scale: Vec3(1., 1., 1.2),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        let _ = DisplayMesh::new_cached(&document, &mut cache);
        assert!(!Arc::ptr_eq(&normals, &cache.data[&key]));
        document.end_stroke();
        document.set_array_source_mode(false).unwrap();
        let id = document.attached_array(0).unwrap().id;
        document.remove_instance_set(id).unwrap();
        let removed = DisplayMesh::new_cached(&document, &mut cache);
        assert_eq!(removed.geometry.mesh.triangles.len(), faces);
        document.undo();
        let restored = DisplayMesh::new_cached(&document, &mut cache);
        assert_eq!(restored.geometry.mesh.triangles.len(), faces * 2);
    }
    #[test]
    fn texture_update_reuses_geometry_and_unmodified_atlas_chunks() {
        use crate::sculpt::{
            Material,
            texture::{Channel, Texture},
        };
        let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
        mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
        let texture = Texture::new(Channel::Color, 256, &Material::default()).unwrap();
        mesh.uv.textures.push(texture);
        let mut document = Document::default();
        document
            .replace_geometry(Geometry::new(mesh.clone()))
            .unwrap();
        let old = DisplayMesh::new(&document);
        mesh.uv.textures[0]
            .pixels
            .set_pixel(20_000, [1., 0., 0., 1.]);
        mesh.uv.textures[0].upload.record(20_000..20_001);
        document.replace_geometry(Geometry::new(mesh)).unwrap();
        let next = old.with_texture_updates(&document).unwrap();
        assert!(old.shares_geometry(&next));
        for i in 0..old.texture_pixels.chunks.len() {
            assert_eq!(
                Arc::ptr_eq(
                    &old.texture_pixels.chunks[i],
                    &next.texture_pixels.chunks[i]
                ),
                i != 20_000 / super::super::atlas::CHUNK
            );
        }
        assert_ne!(
            old.texture_pixels.get(20_000),
            next.texture_pixels.get(20_000)
        );
    }
    #[test]
    fn span_cut_colors_follow_local_axes_after_rotation_and_scaling() {
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [2; 3];
        p.center = Vec3(2., -1., 0.3);
        p.basis = [Vec3(0., 2., 0.), Vec3(-0.7, 0., 0.), Vec3(0., 0., 1.4)];
        for axis in 0..3 {
            let other = (axis + 1) % 3;
            let face = (axis + 2) % 3;
            let mut a = [0.; 3];
            let mut b = [0.; 3];
            a[face] = 1.;
            b[face] = 1.;
            a[other] = -1.;
            b[other] = 1.;
            let point = |v: [f32; 3]| p.control_point(Vec3(v[0], v[1], v[2]));
            assert_eq!(span_edge_axis(&p, point(a), point(b)), Some(axis));
        }
        let mut plane = Primitive::for_kind(PrimitiveKind::Plane);
        plane.divisions = [2, 2, 1];
        let mut geometry = Geometry::new(plane.mesh().unwrap());
        geometry.settings.primitive = Some(plane);
        let mut document = Document::default();
        document.replace_geometry(geometry).unwrap();
        let display = DisplayMesh::new(&document);
        for (&(a, b), &color) in display.edge_colors.iter() {
            let a = display.mesh.vertices[a];
            let b = display.mesh.vertices[b];
            if a.0.abs() < 1e-6 && b.0.abs() < 1e-6 {
                assert_eq!(color, super::super::super::controls::AXES[0]);
            }
            if a.1.abs() < 1e-6 && b.1.abs() < 1e-6 {
                assert_eq!(color, super::super::super::controls::AXES[1]);
            }
        }
        assert!(
            display
                .edge_colors
                .values()
                .any(|&c| c == super::super::super::controls::AXES[0])
        );
        assert!(
            display
                .edge_colors
                .values()
                .any(|&c| c == super::super::super::controls::AXES[1])
        );
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod stroke_tests;

#[cfg(all(test, not(feature = "focused-retopology")))]
mod packing_tests;

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
impl DisplayMesh {
    pub(super) fn profile_after_stroke(
        &self,
        document: &Document,
        use_angles: bool,
    ) -> Vec<(&'static str, f64)> {
        fn timed<T>(
            out: &mut Vec<(&'static str, f64)>,
            name: &'static str,
            f: impl FnOnce() -> T,
        ) -> T {
            let start = std::time::Instant::now();
            let result = f();
            out.push((name, start.elapsed().as_secs_f64() * 1000.));
            result
        }
        let mut times = Vec::new();
        let cached = self.stroke_topology.as_ref().unwrap();
        let source = document.mesh();
        assert!(!document.stroke_active());
        assert!(timed(&mut times, "validate.topology", || cached
            .source
            .matches(
                &self.mesh,
                source,
                document.model(0).unwrap().metadata.model_id
            )));
        assert!(timed(&mut times, "validate.positions_mask", || self
            .mesh
            .same_positions(source)
            && self.mesh.same_mask(source)));
        assert!(timed(&mut times, "validate.materials", || {
            Material::slices_bitwise_equal(&self.mesh.materials, &source.materials)
        }));
        if !self.temporary_normals {
            return times;
        }
        let (shading, shading_times) = cached.source.shading.profile_shade(source, use_angles);
        times.extend(shading_times);
        let mut geometry = timed(&mut times, "clone_geometry", || {
            self.geometry.clone_without_shading()
        });
        geometry.shading = timed(&mut times, "filter_shading", || DisplayShading {
            vertices: Arc::new(shading.vertices),
            triangles: Arc::new(
                self.source_faces
                    .iter()
                    .map(|&f| shading.triangles[f])
                    .collect(),
            ),
        });
        // Check the diagnostic's staged shading against the production result outside timers.
        let expected = cached.source.shading.shade(source);
        assert_eq!(*geometry.shading.vertices, expected.vertices);
        assert_eq!(
            *geometry.shading.triangles,
            self.source_faces
                .iter()
                .map(|&f| expected.triangles[f])
                .collect::<Vec<_>>()
        );
        times
    }
    pub(super) fn release_cache_stats(&self, document: &Document) -> (usize, usize) {
        self.stroke_topology
            .as_ref()
            .unwrap()
            .source
            .shading
            .angle_cache_stats(document.mesh())
    }
}

#[cfg(test)]
pub(in crate::viewport::gpu) mod stroke_profile;
