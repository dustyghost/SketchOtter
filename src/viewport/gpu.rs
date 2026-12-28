//! Persistent wgpu scene buffers. Document geometry stays on the CPU.
use super::{WireMode, scene::Scene};
use crate::{
    document::Document,
    sculpt::{Alpha, Brush, Symmetry, Vec3},
};
use eframe::{
    egui,
    egui_wgpu::{self, wgpu},
};
use std::sync::{Arc, Mutex};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy)]
enum SurfacePass {
    Front,
    Offset,
    Back,
}

#[derive(Clone, Copy)]
enum PipelineKind {
    Surface(SurfacePass),
    BasicSurface(SurfacePass),
    WireSurface,
    Lines,
    XrayLines,
}

/// Inspect stored paint independently of the scene lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum InspectionMode {
    #[default]
    Lit,
    Color,
    Roughness,
    Metallic,
    UvChecker,
}
impl InspectionMode {
    fn shader_value(self) -> f32 {
        match self {
            Self::Lit => 0.,
            Self::Color => 1.,
            Self::Roughness => 2.,
            Self::Metallic => 3.,
            Self::UvChecker => 4.,
        }
    }
}

// Keep one inactive display, preferring the most expensive level when jumping
// past it. Dense/painted scenes beyond this budget use the normal rebuild path.
const LEVEL_CACHE_BYTES: usize = 192 * 1024 * 1024;
struct CachedLevel {
    key: (u64, usize),
    geometry: Arc<DisplayMesh>,
    render: Arc<DisplayMesh>,
}
pub(super) struct Renderer {
    scene_cache: super::scene::cache::Cache,
    preview_scene_cache: super::scene::cache::Cache,
    revision: Option<u64>,
    geometry_revision: Option<u64>,
    live_display: bool,
    level_key: Option<(u64, usize)>,
    cached_level: Option<CachedLevel>,
    source_shading: display::ShadingCache,
    #[cfg(test)]
    level_cache_hits: usize,
    geometry: Option<Arc<DisplayMesh>>,
    render_geometry: Option<Arc<DisplayMesh>>,
    gpu: Arc<Mutex<Gpu>>,
    preview: Arc<Mutex<Preview>>,
}
impl Renderer {
    pub fn new(state: &egui_wgpu::RenderState) -> Result<Self, String> {
        Ok(Self {
            preview: Arc::new(Mutex::new(Preview::default())),
            scene_cache: Default::default(),
            preview_scene_cache: Default::default(),
            revision: None,
            geometry_revision: None,
            live_display: false,
            level_key: None,
            cached_level: None,
            source_shading: Default::default(),
            #[cfg(test)]
            level_cache_hits: 0,
            geometry: None,
            render_geometry: None,
            gpu: Arc::new(Mutex::new(Gpu::new(
                &state.device,
                &state.queue,
                state.target_format,
            ))),
        })
    }
    pub(super) fn prepare_scene(
        &mut self,
        rect: egui::Rect,
        camera: &crate::camera::Camera,
        geometry: Arc<DisplayMesh>,
        preview: bool,
    ) -> Scene {
        let cache = if preview {
            &mut self.preview_scene_cache
        } else {
            &mut self.scene_cache
        };
        cache.get(rect, camera, geometry, false)
    }
    pub(super) fn clear_scene_preview(&mut self) {
        self.preview_scene_cache.clear();
    }
    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn level_cache_hits(&self) -> usize {
        self.level_cache_hits
    }

    fn retain_level(&self) -> Option<CachedLevel> {
        let key = self.level_key?;
        if self.live_display {
            return None;
        }
        let geometry = self.geometry.as_ref()?;
        let render = self.render_geometry.as_ref()?;
        let shared = Arc::ptr_eq(geometry, render);
        let bytes = geometry.level_cache_bytes()
            + if shared {
                0
            } else {
                render.level_cache_bytes()
            };
        if bytes > LEVEL_CACHE_BYTES {
            return None;
        }
        let geometry = geometry.level_snapshot();
        let render = if shared {
            geometry.clone()
        } else {
            render.level_snapshot()
        };
        Some(CachedLevel {
            key,
            geometry,
            render,
        })
    }

    pub fn geometry(&mut self, document: &Document) -> Arc<DisplayMesh> {
        if self.revision != Some(document.display_revision())
            || (self.live_display && !document.stroke_active())
        {
            let key = document.level_display_key();
            let same_content = self.level_key.is_some_and(|previous| previous.0 == key.0);
            if !same_content {
                self.cached_level = None;
            }
            let navigating = same_content
                && self.level_key != Some(key)
                && !document.stroke_active()
                && !document.instance_preview_active();
            if navigating
                && self
                    .cached_level
                    .as_ref()
                    .is_some_and(|cache| cache.key == key)
            {
                #[cfg(test)]
                {
                    self.level_cache_hits += 1;
                }
                let current = self.retain_level();
                let cached = self.cached_level.take().unwrap();
                self.geometry = Some(cached.geometry);
                self.render_geometry = Some(cached.render);
                self.cached_level = current;
                self.live_display = false;
                self.level_key = Some(key);
                self.geometry_revision = Some(document.geometry_display_revision());
                self.revision = Some(document.display_revision());
                return self.geometry.as_ref().unwrap().clone();
            }
            if navigating
                && self
                    .cached_level
                    .as_ref()
                    .is_none_or(|cache| cache.key.1 < self.level_key.unwrap().1)
                && let Some(current) = self.retain_level()
            {
                self.cached_level = Some(current);
            }
            let geometry_unchanged = self.geometry_revision
                == Some(document.geometry_display_revision())
                && !(self.live_display && !document.stroke_active());
            let updated = geometry_unchanged
                .then(|| self.geometry.as_ref()?.with_texture_updates(document))
                .flatten();
            if let Some(updated) = updated {
                let shared = self
                    .geometry
                    .as_ref()
                    .zip(self.render_geometry.as_ref())
                    .is_some_and(|(a, b)| Arc::ptr_eq(a, b));
                self.geometry = Some(Arc::new(updated));
                self.render_geometry = if shared {
                    self.geometry.clone()
                } else {
                    self.render_geometry
                        .as_ref()
                        .and_then(|display| display.with_texture_updates(document))
                        .map(Arc::new)
                };
                if self.render_geometry.is_none() {
                    self.render_geometry = Some(Arc::new(DisplayMesh::preview(document)));
                }
            } else {
                let finished = (self.live_display && !document.stroke_active())
                    .then(|| self.geometry.as_ref()?.after_stroke(document))
                    .flatten();
                let preview = self
                    .geometry
                    .as_ref()
                    .and_then(|display| display.during_stroke(document));
                self.live_display = preview.is_some();
                self.geometry = Some(finished.unwrap_or_else(|| {
                    Arc::new(preview.unwrap_or_else(|| {
                        DisplayMesh::new_cached(document, &mut self.source_shading)
                    }))
                }));
                self.render_geometry = Some(
                    if (0..document.model_count())
                        .any(|i| document.model(i).unwrap().metadata.temporary_thickness > 0.)
                    {
                        Arc::new(DisplayMesh::preview(document))
                    } else {
                        self.geometry.as_ref().unwrap().clone()
                    },
                );
            }
            self.level_key = Some(key);
            self.geometry_revision = Some(document.geometry_display_revision());
            self.revision = Some(document.display_revision());
        }
        self.geometry.as_ref().unwrap().clone()
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        scene: &Scene,
        wire: bool,
        mode: WireMode,
        triangles: bool,
        geometry: Option<Arc<DisplayMesh>>,
    ) {
        let gpu = self.gpu.clone();
        let preview = self.preview.clone();
        // Explicit previews have their own geometry, not this base revision.
        #[cfg(test)]
        let revision = geometry.is_none().then_some(self.revision).flatten();
        let geometry = geometry.unwrap_or_else(|| self.render_geometry.as_ref().unwrap().clone());
        let mut params = Params::new(
            rect,
            scene.right,
            scene.up,
            scene.view,
            scene.scale,
            scene.center,
            geometry.depth_extent,
        );
        params.set_perspective(scene.eye_distance, geometry.depth_extent);
        params.wire_active_only = super::wire_active_only(painter.ctx());
        params.flat_shading = super::flat_shading(painter.ctx());
        params.lighting = crate::lighting::Lighting::current(painter.ctx());
        params.background = crate::preferences::viewport_background(painter.ctx()).to_array()[..3]
            .try_into()
            .unwrap();
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            ViewCallback {
                #[cfg(test)]
                revision,
                gpu,
                preview,
                geometry,
                params,
                rect,
                wire,
                mode,
                triangles,
            },
        ));
    }

    pub fn clear_preview(&self) {
        let mut preview = self.preview.lock().unwrap();
        // App-level display choices are set before Viewport::show clears transient guides.
        let (inspection, uv_checker, texture_exposure) = (
            preview.inspection,
            preview.uv_checker,
            preview.texture_exposure,
        );
        *preview = Preview {
            inspection,
            uv_checker,
            texture_exposure,
            ..Default::default()
        };
    }
    pub fn set_backfaces(&self, opacity: f32) {
        self.preview.lock().unwrap().backface_opacity = opacity.clamp(0., 1.);
    }
    pub fn set_texture_exposure(&self, stops: f32) {
        self.preview.lock().unwrap().texture_exposure = stops.clamp(-12., 12.);
    }
    pub fn set_inspection_mode(&self, mode: InspectionMode) {
        self.preview.lock().unwrap().inspection = mode;
    }
    pub fn set_uv_checker(&self, enabled: bool) {
        self.preview.lock().unwrap().uv_checker = enabled;
    }
    pub fn set_polygroups(&self, enabled: bool) {
        self.preview.lock().unwrap().show_polygroups = enabled;
    }
    pub fn set_guides(&self, symmetry: &Symmetry, opacity: f32) {
        let mut preview = self.preview.lock().unwrap();
        preview.symmetry = Some((symmetry.clone(), opacity));
    }
    pub fn set_brush(
        &self,
        scene: &Scene,
        pos: egui::Pos2,
        radius: f32,
        brush: &Brush,
        color: egui::Color32,
    ) {
        if let Some((center, normal)) = scene.pick_brush(pos) {
            self.preview.lock().unwrap().brush = Some(BrushPreview {
                center,
                normal,
                radius: radius / scene.scale_at(center),
                brush: brush.clone(),
                color: [
                    color.r() as f32 / 255.,
                    color.g() as f32 / 255.,
                    color.b() as f32 / 255.,
                ],
            });
        }
    }
    pub fn destroy(&self) {
        // wgpu resources are reference counted; release cached allocations now.
        self.gpu.lock().unwrap().clear();
    }
}

mod atlas;
mod state;
use state::{BrushPreview, Params, Preview};

struct ViewCallback {
    #[cfg(test)]
    revision: Option<u64>,
    gpu: Arc<Mutex<Gpu>>,
    preview: Arc<Mutex<Preview>>,
    geometry: Arc<DisplayMesh>,
    params: Params,
    rect: egui::Rect,
    wire: bool,
    mode: WireMode,
    triangles: bool,
}
impl egui_wgpu::CallbackTrait for ViewCallback {
    fn prepare(
        &self,
        _: &wgpu::Device,
        _: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        _: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        // Match egui's endpoint rounding, including fractional DPI and clipping.
        let viewport = egui::PaintCallbackInfo {
            viewport: self.rect,
            clip_rect: self.rect,
            pixels_per_point: screen.pixels_per_point,
            screen_size_px: screen.size_in_pixels,
        }
        .viewport_in_pixels();
        let size = [
            viewport.width_px.max(1) as u32,
            viewport.height_px.max(1) as u32,
        ];
        let mut gpu = self.gpu.lock().unwrap();
        #[cfg(test)]
        super::frame_trace::record(super::frame_trace::Stage::Callback {
            revision: self.revision,
        });
        gpu.upload(&self.geometry);
        gpu.encode(
            encoder,
            &self.params,
            size,
            self.wire,
            self.mode,
            self.triangles,
            &self.preview.lock().unwrap(),
        );
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &egui_wgpu::CallbackResources,
    ) {
        let gpu = self.gpu.lock().unwrap();
        if let Some(target) = &gpu.target {
            pass.set_pipeline(&gpu.composite);
            pass.set_bind_group(
                0,
                target
                    .transparency
                    .as_ref()
                    .map_or(&target.composite, |t| &t.composite),
                &[],
            );
            pass.draw(0..3, 0..1);
        }
    }
}

mod transparency;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
struct Target {
    _color: wgpu::Texture,
    color_view: wgpu::TextureView,
    _depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    composite: wgpu::BindGroup,
    transparency: Option<transparency::Target>,
    size: [u32; 2],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    right: [f32; 4],
    up: [f32; 4],
    view: [f32; 4],
    projection: [f32; 4],
    perspective: [f32; 4],
    brush_center: [f32; 4],
    brush_normal: [f32; 4],
    brush_color: [f32; 4],
    brush_shape: [f32; 4],
    guide_center: [f32; 4],
    flags: [f32; 4],
    light_position: [[f32; 4]; crate::lighting::MAX_LIGHTS],
    light_colour: [[f32; 4]; crate::lighting::MAX_LIGHTS],
    light_info: [f32; 4],
    material_info: [f32; 4],
    wire_scope: [f32; 4],
    guide_normals: [[f32; 4]; 32],
    guide_sides: [[f32; 4]; 32],
    guide_colors: [[f32; 4]; 32],
}
struct MeshBuffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    colors: wgpu::Buffer,
    uv: wgpu::Buffer,
    count: u32,
}
struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::RenderPipeline,
    offset_surface: wgpu::RenderPipeline,
    backs: wgpu::RenderPipeline,
    basic_surface: wgpu::RenderPipeline,
    basic_offset_surface: wgpu::RenderPipeline,
    wire_surface: wgpu::RenderPipeline,
    ordered_wire_quads: Option<bool>,
    #[cfg(test)]
    force_wire_lines: bool,
    basic_backs: wgpu::RenderPipeline,
    #[cfg(test)]
    force_general_surface: bool,
    lines: wgpu::RenderPipeline,
    xray_lines: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    transparency: transparency::Pipelines,
    has_transparency: bool,
    layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    // Backfaces use a separate buffer: queue writes are visible to the entire submission.
    back_uniform: wgpu::Buffer,
    meshes: Vec<MeshBuffers>,
    vertex_stride: usize,
    mesh_geometry: Option<Arc<display::DisplayGeometry>>,
    mesh_binding_limit: usize,
    single_mesh_upload: bool,
    packed_vertices: Vec<f32>,
    #[cfg(test)]
    vertex_write_bytes: usize,
    #[cfg(test)]
    vertex_pack_count: usize,
    #[cfg(test)]
    upload_trace: upload::Trace,
    /// Test accounting for index, face-colour and UV payloads, respectively.
    #[cfg(test)]
    face_write_bytes: [usize; 3],
    texture_pixels: wgpu::Texture,
    texture_info: wgpu::Buffer,
    edges_active_only: bool,
    edges: Option<Vec<(wgpu::Buffer, u32)>>,
    triangle_edges: Option<Vec<(wgpu::Buffer, u32)>>,
    uploaded: Option<Arc<DisplayMesh>>,
    target: Option<Target>,
    alpha: wgpu::Texture,
    alpha_source: Option<Alpha>,
    sampler: wgpu::Sampler,
}
fn buffer(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: if contents.is_empty() {
            &[0; 16]
        } else {
            contents
        },
        usage,
    })
}
impl Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let uniform_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let mut entries = vec![
            uniform_entry,
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ];
        for binding in (2..=7).filter(|&b| b != 6) {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::VERTEX
                    | if binding == 2 || binding == 7 {
                        wgpu::ShaderStages::FRAGMENT
                    } else {
                        wgpu::ShaderStages::empty()
                    },
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            });
        }
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 6,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport inputs"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("viewport WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("gpu/viewport.wgsl").into()),
        });
        use PipelineKind::*;
        use SurfacePass::*;
        let make_pipeline = |kind: PipelineKind| {
            let (vertex_entry, fragment_entry) = match kind {
                Surface(_) => ("surface_vertex", "surface_fragment"),
                BasicSurface(_) => ("basic_surface_vertex", "surface_fragment"),
                WireSurface => ("wire_surface_vertex", "wire_surface_fragment"),
                Lines | XrayLines => ("line_vertex", "line_fragment"),
            };
            let line = matches!(kind, Lines | XrayLines);
            let back = matches!(kind, Surface(Back) | BasicSurface(Back));
            let offset = matches!(kind, Surface(Offset) | BasicSurface(Offset));
            let xray = matches!(kind, XrayLines);
            let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3];
            let buffers = [wgpu::VertexBufferLayout {
                array_stride: 48,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            }];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if line { "wireframe" } else { "clay surface" }),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex_entry),
                    compilation_options: Default::default(),
                    buffers: if line { &buffers } else { &[] },
                },
                primitive: wgpu::PrimitiveState {
                    topology: if line {
                        wgpu::PrimitiveTopology::LineList
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    cull_mode: if line {
                        None
                    } else {
                        Some(if back {
                            wgpu::Face::Front
                        } else {
                            wgpu::Face::Back
                        })
                    },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: !line && !back,
                    depth_compare: if xray {
                        wgpu::CompareFunction::Always
                    } else if line || back {
                        wgpu::CompareFunction::LessEqual
                    } else {
                        wgpu::CompareFunction::Less
                    },
                    stencil: Default::default(),
                    bias: if offset {
                        wgpu::DepthBiasState {
                            constant: 1,
                            slope_scale: 1.,
                            clamp: 0.,
                        }
                    } else {
                        Default::default()
                    },
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment_entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR,
                        blend: if line || back {
                            Some(wgpu::BlendState::ALPHA_BLENDING)
                        } else {
                            None
                        },
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let surface = make_pipeline(Surface(Front));
        let offset_surface = make_pipeline(Surface(Offset));
        let backs = make_pipeline(Surface(Back));
        let basic_surface = make_pipeline(BasicSurface(Front));
        let basic_offset_surface = make_pipeline(BasicSurface(Offset));
        let basic_backs = make_pipeline(BasicSurface(Back));
        let wire_surface = make_pipeline(WireSurface);
        let lines = make_pipeline(Lines);
        let xray_lines = make_pipeline(XrayLines);
        let transparency = transparency::Pipelines::new(device, &pipeline_layout, &shader);
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport composite"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let composite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("viewport composite WGSL"),
            source: wgpu::ShaderSource::Wgsl(include_str!("gpu/composite.wgsl").into()),
        });
        let composite = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport composite"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[&composite_layout],
                    push_constant_ranges: &[],
                }),
            ),
            vertex: wgpu::VertexState {
                module: &composite_shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &composite_shader,
                entry_point: Some(if format.is_srgb() {
                    "fragment_srgb"
                } else {
                    "fragment"
                }),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview: None,
            cache: None,
        });
        let uniform = || {
            buffer(
                device,
                "viewport uniforms",
                bytemuck::bytes_of(&<Uniforms as bytemuck::Zeroable>::zeroed()),
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            )
        };
        let alpha = Self::texture(
            device,
            [1, 1],
            wgpu::TextureFormat::R32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        queue.write_texture(
            alpha.as_image_copy(),
            bytemuck::cast_slice(&[1f32]),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: None,
            },
            alpha.size(),
        );
        Self {
            device: device.clone(),
            queue: queue.clone(),
            surface,
            offset_surface,
            backs,
            basic_surface,
            basic_offset_surface,
            wire_surface,
            ordered_wire_quads: None,
            #[cfg(test)]
            force_wire_lines: false,
            basic_backs,
            #[cfg(test)]
            force_general_surface: false,
            lines,
            xray_lines,
            composite,
            transparency,
            has_transparency: false,
            layout,
            composite_layout,
            uniform: uniform(),
            back_uniform: uniform(),
            meshes: vec![Self::mesh_buffers(device, &[], &[], &[], &[])],
            texture_pixels: Self::pixel_texture(device, queue, &atlas::Atlas::default()),
            texture_info: buffer(
                device,
                "texture descriptors",
                &[],
                wgpu::BufferUsages::STORAGE,
            ),
            vertex_stride: 12,
            mesh_geometry: None,
            mesh_binding_limit: 0,
            single_mesh_upload: false,
            packed_vertices: Vec::new(),
            #[cfg(test)]
            vertex_write_bytes: 0,
            #[cfg(test)]
            vertex_pack_count: 0,
            #[cfg(test)]
            upload_trace: upload::Trace::default(),
            #[cfg(test)]
            face_write_bytes: [0; 3],
            edges_active_only: false,
            edges: None,
            triangle_edges: None,
            uploaded: None,
            target: None,
            alpha,
            alpha_source: None,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor::default()),
        }
    }
    fn clear(&mut self) {
        self.ordered_wire_quads = None;
        self.target = None;
        self.uploaded = None;
        self.mesh_geometry = None;
        self.mesh_binding_limit = 0;
        self.single_mesh_upload = false;
        self.packed_vertices = Vec::new();
        self.edges = None;
        self.triangle_edges = None;
        self.meshes = vec![Self::mesh_buffers(&self.device, &[], &[], &[], &[])];
    }
    fn mesh_buffers(
        device: &wgpu::Device,
        vertices: &[f32],
        indices: &[u32],
        colors: &[[f32; 4]],
        uv: &[[[f32; 4]; 3]],
    ) -> MeshBuffers {
        MeshBuffers {
            uv: buffer(
                device,
                "face UVs",
                bytemuck::cast_slice(uv),
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            ),
            vertices: buffer(
                device,
                "mesh vertices",
                bytemuck::cast_slice(vertices),
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            ),
            indices: buffer(
                device,
                "mesh indices",
                bytemuck::cast_slice(indices),
                wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::INDEX,
            ),
            colors: buffer(
                device,
                "face colors",
                bytemuck::cast_slice(colors),
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            ),
            count: indices.len() as u32,
        }
    }

    fn texture(
        device: &wgpu::Device,
        size: [u32; 2],
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("viewport target"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }
    fn upload(&mut self, data: &Arc<DisplayMesh>) {
        #[cfg(test)]
        {
            self.vertex_write_bytes = 0;
            self.vertex_pack_count = 0;
            self.face_write_bytes = [0; 3];
        }
        if self
            .uploaded
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, data))
            && self.mesh_binding_limit
                == self.device.limits().max_storage_buffer_binding_size as usize
            && self
                .mesh_geometry
                .as_ref()
                .is_some_and(|old| Arc::ptr_eq(old, &data.geometry))
        {
            return;
        }
        if !self
            .uploaded
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(&old.poly_colors, &data.poly_colors))
        {
            self.has_transparency = data.has_transparency();
        }
        self.upload_meshes(
            data,
            self.device.limits().max_storage_buffer_binding_size as usize,
        );
        if !self
            .uploaded
            .as_ref()
            .is_some_and(|old| old.shares_geometry(data))
        {
            self.edges = None;
            self.triangle_edges = None;
        }
        if !self.uploaded.as_ref().is_some_and(|old| {
            Arc::ptr_eq(&old.mesh.triangles, &data.mesh.triangles)
                && Arc::ptr_eq(&old.mesh.quads, &data.mesh.quads)
        }) {
            self.ordered_wire_quads = None;
        }
        self.uploaded = Some(data.clone());
        #[cfg(test)]
        self.upload_trace.mark("display_replace");
    }
    // A document may contain several maximum-density models. Chunk the display
    // data at the device binding limit instead of imposing a new geometry limit.
    fn upload_meshes(&mut self, data: &DisplayMesh, limit: usize) {
        #[cfg(test)]
        {
            self.vertex_write_bytes = 0;
            self.vertex_pack_count = 0;
            self.face_write_bytes = [0; 3];
        }
        if let Some(old) = &self.uploaded
            && old.texture_pixels.len() == data.texture_pixels.len()
        {
            for (index, (before, after)) in old
                .texture_pixels
                .chunks
                .iter()
                .zip(&data.texture_pixels.chunks)
                .enumerate()
            {
                if !Arc::ptr_eq(before, after) {
                    Self::write_pixel_chunk(&self.queue, &self.texture_pixels, index, after);
                }
            }
        } else {
            self.texture_pixels =
                Self::pixel_texture(&self.device, &self.queue, &data.texture_pixels);
        }
        if !self
            .uploaded
            .as_ref()
            .is_some_and(|old| old.texture_info == data.texture_info)
        {
            self.texture_info = buffer(
                &self.device,
                "texture descriptors",
                bytemuck::cast_slice(&data.texture_info),
                wgpu::BufferUsages::STORAGE,
            );
        }
        if limit == self.mesh_binding_limit
            && self
                .mesh_geometry
                .as_ref()
                .is_some_and(|old| Arc::ptr_eq(old, &data.geometry))
        {
            return;
        }
        #[cfg(test)]
        self.upload_trace.mark("texture_and_geometry_checks");
        let stride = data.vertex_stride();
        #[cfg(test)]
        self.upload_trace.mark("stride");
        let vertex_len = data.shading.vertices.len() * stride;
        let single = vertex_len * 4 <= limit && data.shading.triangles.len() * 48 <= limit;
        let (vertices, dirty_ranges) = if single
            && self.single_mesh_upload
            && self.mesh_binding_limit == limit
            && self.vertex_stride == stride
            && self.packed_vertices.len() == vertex_len
        {
            let mut vertices = std::mem::take(&mut self.packed_vertices);
            let update =
                data.update_vertices_from(stride, &mut vertices, self.mesh_geometry.as_ref());
            #[cfg(test)]
            {
                self.vertex_pack_count = update.changed_vertices;
            }
            (vertices, Some(update.ranges))
        } else {
            #[cfg(test)]
            {
                self.vertex_pack_count = data.shading.vertices.len();
            }
            (data.vertices(stride), None)
        };
        #[cfg(test)]
        self.upload_trace.mark("vertex_pack");
        if single {
            if self.single_mesh_upload && self.mesh_binding_limit == limit {
                let old = self.mesh_geometry.as_ref().unwrap();
                let mesh = &mut self.meshes[0];
                let bytes = bytemuck::cast_slice(&vertices);
                if let Some(ranges) = dirty_ranges {
                    for range in ranges {
                        self.queue.write_buffer(
                            &mesh.vertices,
                            range.start as u64,
                            &bytes[range.clone()],
                        );
                        #[cfg(test)]
                        {
                            self.vertex_write_bytes += range.len();
                        }
                    }
                } else {
                    // Fan splitting/merging and material-stride changes affect
                    // vertex storage without invalidating the other buffers.
                    mesh.vertices = buffer(
                        &self.device,
                        "mesh vertices",
                        bytes,
                        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    );
                    #[cfg(test)]
                    {
                        self.vertex_write_bytes = bytes.len();
                    }
                }
                #[cfg(test)]
                self.upload_trace.mark("vertex_storage");
                if old.shading.triangles != data.shading.triangles {
                    let indices: Vec<u32> = data
                        .shading
                        .triangles
                        .iter()
                        .flatten()
                        .map(|&i| i as u32)
                        .collect();
                    upload::write_buffer(
                        &self.device,
                        &self.queue,
                        &mut mesh.indices,
                        "mesh indices",
                        bytemuck::cast_slice(&indices),
                    );
                    #[cfg(test)]
                    {
                        self.face_write_bytes[0] = indices.len() * 4;
                    }
                }
                #[cfg(test)]
                self.upload_trace.mark("index_compare_pack_write");
                if !upload::face_data_unchanged(&old.poly_colors, &data.poly_colors) {
                    let colors: Vec<[f32; 4]> = data
                        .poly_colors
                        .iter()
                        .map(display::packed_face_colour)
                        .collect();
                    upload::write_buffer(
                        &self.device,
                        &self.queue,
                        &mut mesh.colors,
                        "face colors",
                        bytemuck::cast_slice(&colors),
                    );
                    #[cfg(test)]
                    {
                        self.face_write_bytes[1] = colors.len() * 16;
                    }
                }
                if !upload::face_data_unchanged(&old.uv_corners, &data.uv_corners) {
                    upload::write_buffer(
                        &self.device,
                        &self.queue,
                        &mut mesh.uv,
                        "face UVs",
                        bytemuck::cast_slice(&data.uv_corners),
                    );
                    #[cfg(test)]
                    {
                        self.face_write_bytes[2] = data.uv_corners.len() * 48;
                    }
                }
                #[cfg(test)]
                self.upload_trace.mark("face_compare_write");
                mesh.count = (data.shading.triangles.len() * 3) as u32;
            } else {
                let indices: Vec<u32> = data
                    .shading
                    .triangles
                    .iter()
                    .flatten()
                    .map(|&i| i as u32)
                    .collect();
                let colors: Vec<[f32; 4]> = data
                    .poly_colors
                    .iter()
                    .map(display::packed_face_colour)
                    .collect();
                self.meshes = vec![Self::mesh_buffers(
                    &self.device,
                    &vertices,
                    &indices,
                    &colors,
                    &data.uv_corners,
                )];
                #[cfg(test)]
                {
                    self.vertex_write_bytes = vertices.len() * 4;
                    self.face_write_bytes = [
                        indices.len() * 4,
                        colors.len() * 16,
                        data.uv_corners.len() * 48,
                    ];
                }
            }
            self.vertex_stride = stride;
            self.mesh_binding_limit = limit;
            self.single_mesh_upload = true;
            self.mesh_geometry = Some(data.geometry.clone());
            self.packed_vertices = vertices;
            #[cfg(test)]
            self.upload_trace.mark("cache_replace");
            return;
        }
        self.vertex_stride = stride;
        self.mesh_binding_limit = limit;
        self.single_mesh_upload = false;
        self.mesh_geometry = Some(data.geometry.clone());
        self.packed_vertices = Vec::new();
        let colors: Vec<[f32; 4]> = data
            .poly_colors
            .iter()
            .map(display::packed_face_colour)
            .collect();
        self.meshes.clear();
        let per_batch = (limit / (3 * stride * 4)).max(1);
        for (batch, triangles) in data.shading.triangles.chunks(per_batch).enumerate() {
            let mut mapping = std::collections::HashMap::new();
            let mut packed = Vec::new();
            let mut indices = Vec::with_capacity(triangles.len() * 3);
            for &source in triangles.iter().flatten() {
                let index = *mapping.entry(source).or_insert_with(|| {
                    let index = (packed.len() / stride) as u32;
                    packed.extend_from_slice(&vertices[source * stride..(source + 1) * stride]);
                    index
                });
                indices.push(index);
            }
            let start = batch * per_batch;
            #[cfg(test)]
            {
                self.vertex_write_bytes += packed.len() * 4;
                self.face_write_bytes[0] += indices.len() * 4;
                self.face_write_bytes[1] += triangles.len() * 16;
                self.face_write_bytes[2] += triangles.len() * 48;
            }
            self.meshes.push(Self::mesh_buffers(
                &self.device,
                &packed,
                &indices,
                &colors[start..start + triangles.len()],
                &data.uv_corners[start..start + triangles.len()],
            ));
        }
        if self.meshes.is_empty() {
            self.meshes
                .push(Self::mesh_buffers(&self.device, &[], &[], &[], &[]));
        }
    }
    fn upload_edges(&mut self, triangles: bool) {
        let cache = if triangles {
            &mut self.triangle_edges
        } else {
            &mut self.edges
        };
        if cache.is_some() {
            return;
        }
        let edges = self
            .uploaded
            .as_ref()
            .unwrap()
            .edges(triangles, self.edges_active_only);
        // Split on whole line segments. Build only the requested topology.
        let per_batch = (self.device.limits().max_buffer_size as usize / 96).max(1) * 24;
        *cache = Some(
            edges
                .chunks(per_batch)
                .map(|edge| {
                    (
                        buffer(
                            &self.device,
                            "wire edges",
                            bytemuck::cast_slice(edge),
                            wgpu::BufferUsages::VERTEX,
                        ),
                        (edge.len() / 12) as u32,
                    )
                })
                .collect(),
        );
    }

    fn use_wire_surface(&mut self, triangles: bool, preview: &Preview) -> bool {
        #[cfg(test)]
        if self.force_wire_lines {
            return false;
        }
        let Some(display) = self.uploaded.as_ref() else {
            return false;
        };
        if display.mesh.triangles.len() < 32_768
            || !self.single_mesh_upload
            || self.vertex_stride != 12
            || !display.edge_colors.is_empty()
            || display.texture_info.len() != 1
            || preview.uv_checker
            || preview.inspection == InspectionMode::UvChecker
            || preview.backface_opacity > 0.
        {
            return false;
        }
        triangles
            || display.mesh.quads.is_empty()
            || *self.ordered_wire_quads.get_or_insert_with(|| {
                let (pairs, remainder) = display.mesh.triangles.as_chunks::<2>();
                remainder.is_empty()
                    && pairs.len() == display.mesh.quads.len()
                    && pairs
                        .iter()
                        .zip(display.mesh.quads.iter())
                        .all(|(pair, &[a, b, c, d])| *pair == [[a, b, c], [a, c, d]])
            })
    }

    fn uniforms(&mut self, p: &Params, preview: &Preview, mode: WireMode) -> Uniforms {
        let vector = |v: Vec3, w| [v.0, v.1, v.2, w];
        let mut u: Uniforms = bytemuck::Zeroable::zeroed();
        u.material_info = [
            self.vertex_stride as f32,
            if preview.uv_checker {
                4.
            } else {
                preview.inspection.shader_value()
            },
            preview.texture_exposure,
            f32::from(p.flat_shading),
        ];
        u.right = vector(p.right, 0.);
        u.up = vector(p.up, 0.);
        u.view = vector(p.view, 0.);
        u.projection = p.projection;
        u.perspective = [
            p.perspective[0],
            p.perspective[1],
            p.perspective[2],
            p.depth,
        ];
        u.light_info = [
            p.lighting.lights.iter().filter(|l| l.enabled).count() as f32,
            p.lighting.fill,
            0.,
            0.,
        ];
        for (i, light) in p.lighting.lights.iter().filter(|l| l.enabled).enumerate() {
            u.light_position[i] = vector(
                light.vector(p.right, p.up, p.view),
                f32::from(light.kind == crate::lighting::LightKind::Point),
            );
            u.light_colour[i] = [
                light.colour[0] * light.intensity,
                light.colour[1] * light.intensity,
                light.colour[2] * light.intensity,
                0.,
            ];
        }
        u.flags = [
            f32::from(preview.show_polygroups),
            f32::from(mode == WireMode::Transparent),
            0.,
            1.,
        ];
        if let Some(b) = &preview.brush {
            u.brush_center = vector(b.center, b.radius);
            u.brush_normal = vector(b.normal, 1.);
            u.brush_color = [
                b.color[0],
                b.color[1],
                b.color[2],
                match b.brush.alpha {
                    Alpha::Soft => 0.,
                    Alpha::Hard => 1.,
                    Alpha::Square => 2.,
                    Alpha::Image { .. } => 3.,
                },
            ];
            let (s, c) = b.brush.rotation.to_radians().sin_cos();
            u.brush_shape = [b.brush.inner_radius, b.brush.falloff, s, c];
            if let Alpha::Image {
                width,
                height,
                pixels,
            } = &b.brush.alpha
            {
                let fresh = !matches!(&self.alpha_source, Some(Alpha::Image { width:w, height:h, pixels:p }) if w == width && h == height && Arc::ptr_eq(p,pixels));
                if fresh {
                    self.alpha = Self::texture(
                        &self.device,
                        [*width as u32, *height as u32],
                        wgpu::TextureFormat::R32Float,
                        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    );
                    self.queue.write_texture(
                        self.alpha.as_image_copy(),
                        bytemuck::cast_slice(pixels),
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(*width as u32 * 4),
                            rows_per_image: None,
                        },
                        self.alpha.size(),
                    );
                    self.alpha_source = Some(b.brush.alpha.clone());
                }
            }
        }
        if let Some((symmetry, opacity)) = &preview.symmetry {
            u.guide_center = vector(symmetry.center, *opacity);
            for (i, guide) in symmetry.guides().into_iter().take(32).enumerate() {
                u.right[3] = (i + 1) as f32; // Uniform guide count for derivative-safe loops.
                u.guide_normals[i] = vector(guide.normal, 1.);
                u.guide_sides[i] = vector(
                    guide.side.unwrap_or_default(),
                    f32::from(guide.side.is_some()),
                );
                let n = guide.normal;
                let rgb = if guide.side.is_some() {
                    [255., 215., 115.]
                } else if n.0.abs() > 0.99999 {
                    [255., 120., 140.]
                } else if n.1.abs() > 0.99999 {
                    [135., 245., 160.]
                } else if n.2.abs() > 0.99999 {
                    [130., 190., 255.]
                } else {
                    [255., 215., 115.]
                };
                u.guide_colors[i] = [rgb[0] / 255., rgb[1] / 255., rgb[2] / 255., 0.];
            }
        }
        u
    }
    fn bindings(&self, uniform: &wgpu::Buffer, mesh: &MeshBuffers) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport bindings"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &self.alpha.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: mesh.vertices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: mesh.indices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: mesh.colors.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: mesh.uv.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&self.texture_pixels.create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..Default::default()
                        },
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: self.texture_info.as_entire_binding(),
                },
            ],
        })
    }
    fn pixel_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pixels: &atlas::Atlas,
    ) -> wgpu::Texture {
        const SIDE: usize = 1024;
        const PAGE: usize = SIDE * SIDE;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lossless image pixel pages"),
            size: wgpu::Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                depth_or_array_layers: pixels.len().div_ceil(PAGE).max(1) as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Uint,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        for (index, chunk) in pixels.chunks.iter().enumerate() {
            Self::write_pixel_chunk(queue, &texture, index, chunk);
        }
        texture
    }
    fn write_pixel_chunk(
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        index: usize,
        pixels: &[[u32; 2]],
    ) {
        let offset = index * atlas::CHUNK;
        let rows = pixels.len().div_ceil(1024);
        let mut bytes = std::borrow::Cow::Borrowed(bytemuck::cast_slice(pixels));
        if !pixels.len().is_multiple_of(1024) {
            bytes.to_mut().resize(rows * 1024 * 8, 0);
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: ((offset / 1024) % 1024) as u32,
                    z: (offset / (1024 * 1024)) as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(1024 * 8),
                rows_per_image: Some(rows as u32),
            },
            wgpu::Extent3d {
                width: 1024,
                height: rows as u32,
                depth_or_array_layers: 1,
            },
        );
    }
    fn target(&mut self, size: [u32; 2]) {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let color = Self::texture(
            &self.device,
            size,
            COLOR,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let depth_usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        #[cfg(test)]
        let depth_usage = depth_usage | wgpu::TextureUsages::COPY_SRC;
        let depth = Self::texture(&self.device, size, DEPTH, depth_usage);
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let composite = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport composite"),
            layout: &self.composite_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.target = Some(Target {
            _color: color,
            color_view,
            _depth: depth,
            depth_view,
            composite,
            transparency: None,
            size,
        });
    }
    fn basic_surface_eligible(&self, preview: &Preview) -> bool {
        #[cfg(test)]
        if self.force_general_surface {
            return false;
        }
        // These inspection modes read interpolated base channels and suppress
        // the face-group overlay. Lighting still needs the extended corner IDs.
        let base_channel = matches!(
            preview.inspection,
            InspectionMode::Color | InspectionMode::Roughness | InspectionMode::Metallic
        );
        !self.has_transparency
            && (self.vertex_stride == 12 || base_channel)
            && (!preview.show_polygroups || base_channel)
            && !preview.uv_checker
            && preview.inspection != InspectionMode::UvChecker
            && self
                .uploaded
                .as_ref()
                .is_some_and(|display| display.texture_info.len() == 1)
    }
    #[allow(clippy::too_many_arguments)]
    fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        p: &Params,
        size: [u32; 2],
        wire: bool,
        mode: WireMode,
        triangles: bool,
        preview: &Preview,
    ) {
        if size.contains(&0) {
            return;
        }
        let size = if self.has_transparency {
            transparency::bounded_size(size, self.device.limits().max_texture_dimension_2d)
        } else {
            size
        };
        self.target(size);
        if self.has_transparency && self.target.as_ref().unwrap().transparency.is_none() {
            let oit = self
                .transparency
                .target(self, self.target.as_ref().unwrap());
            self.target.as_mut().unwrap().transparency = Some(oit);
        } else if !self.has_transparency {
            self.target.as_mut().unwrap().transparency = None;
        }
        let surface_wire =
            wire && mode == WireMode::Visible && self.use_wire_surface(triangles, preview);
        let line_wire = wire && !surface_wire;
        let active_only = wire && p.wire_active_only;
        let draw_surfaces = !wire || mode != WireMode::Transparent || active_only;
        if line_wire {
            if self.edges_active_only != active_only {
                self.edges = None;
                self.triangle_edges = None;
                self.edges_active_only = active_only;
            }
            self.upload_edges(triangles);
        }
        let mut u = self.uniforms(p, preview, mode);
        u.wire_scope[0] = f32::from(active_only);
        // The wire vertex shader uses the spare up.w slot to hide quad diagonals.
        u.up[3] = f32::from(
            surface_wire && !triangles && !self.uploaded.as_ref().unwrap().mesh.quads.is_empty(),
        );
        let basic = self.basic_surface_eligible(preview);
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let bindings: Vec<_> = self
            .meshes
            .iter()
            .map(|m| self.bindings(&self.uniform, m))
            .collect();
        let back_bindings: Vec<_> = if preview.backface_opacity > 0. && draw_surfaces {
            let mut back_u = u;
            back_u.flags[2] = 1.;
            back_u.flags[3] = preview.backface_opacity;
            self.queue
                .write_buffer(&self.back_uniform, 0, bytemuck::bytes_of(&back_u));
            self.meshes
                .iter()
                .map(|m| self.bindings(&self.back_uniform, m))
                .collect()
        } else {
            Vec::new()
        };
        let target = self.target.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clay viewport"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: p.background[0] as f64 / 255.,
                        g: p.background[1] as f64 / 255.,
                        b: p.background[2] as f64 / 255.,
                        a: 1.,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &bindings[0], &[]);
        if draw_surfaces {
            pass.set_pipeline(if surface_wire {
                &self.wire_surface
            } else {
                match (basic, wire && mode == WireMode::Visible) {
                    (true, true) => &self.basic_offset_surface,
                    (true, false) => &self.basic_surface,
                    (false, true) => &self.offset_surface,
                    (false, false) => &self.surface,
                }
            });
            for (mesh, bind) in self.meshes.iter().zip(&bindings) {
                pass.set_bind_group(0, bind, &[]);
                if basic && !surface_wire {
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.count, 0, 0..1);
                } else {
                    pass.draw(0..mesh.count, 0..1);
                }
            }
            if preview.backface_opacity > 0. {
                pass.set_pipeline(if basic {
                    &self.basic_backs
                } else {
                    &self.backs
                });
                for (mesh, bind) in self.meshes.iter().zip(&back_bindings) {
                    pass.set_bind_group(0, bind, &[]);
                    if basic {
                        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..mesh.count, 0, 0..1);
                    } else {
                        pass.draw(0..mesh.count, 0..1);
                    }
                }
                pass.set_bind_group(0, &bindings[0], &[]);
            }
        }
        drop(pass);
        if self.has_transparency {
            self.transparency.encode(
                encoder,
                target,
                &self.meshes,
                &bindings,
                &back_bindings,
                draw_surfaces.then_some(surface_wire),
            );
        }
        if line_wire {
            let color_view = target
                .transparency
                .as_ref()
                .map_or(&target.color_view, |t| &t.color_view);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("wire overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &bindings[0], &[]);
            pass.set_pipeline(if mode == WireMode::Visible {
                &self.lines
            } else {
                &self.xray_lines
            });
            let edges = if triangles {
                self.triangle_edges.as_ref().unwrap()
            } else {
                self.edges.as_ref().unwrap()
            };
            for (buffer, count) in edges {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
    }
    #[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        p: &Params,
        size: [u32; 2],
        wire: bool,
        mode: WireMode,
        triangles: bool,
        preview: &Preview,
    ) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode(&mut encoder, p, size, wire, mode, triangles, preview);
        self.queue.submit([encoder.finish()]);
    }
}

mod display;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod indexed_test;
#[cfg(all(
    test,
    any(target_os = "linux", target_os = "macos"),
    not(feature = "focused-retopology")
))]
mod profile;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod scene_cache_tests;
#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;
mod upload;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod wire_test;
pub(crate) use display::DisplayMesh;
#[cfg(all(
    test,
    target_os = "linux",
    any(not(feature = "focused-retopology"), feature = "qa-divide")
))]
mod backfaces_test;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod custom_ui_test;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod lasso_test;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod perspective_test;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod rotation_test;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod slice_test;
#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
pub(super) mod ui_capture;
#[cfg(all(test, target_os = "linux", not(feature = "focused-retopology")))]
mod visibility_test;
