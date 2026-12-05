//! Dedicated, bounded GPU resources for the three review panes.
use super::*;
use wgpu::util::DeviceExt;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    right: [f32; 4],
    up: [f32; 4],
    view: [f32; 4],
    centre: [f32; 4],
    options: [f32; 4],
    light: [f32; 4],
    pan: [f32; 4],
    extra: [f32; 4],
}
struct Target {
    size: [u32; 2],
    _color: wgpu::Texture,
    color: wgpu::TextureView,
    _depth: wgpu::Texture,
    depth: wgpu::TextureView,
    composite: wgpu::BindGroup,
}
pub(super) struct Gpu {
    pub scene: Arc<Scene>,
    surface: wgpu::RenderPipeline,
    bounds_pipeline: wgpu::RenderPipeline,
    marker_pipeline: wgpu::RenderPipeline,
    marker: wgpu::Buffer,
    bounds: wgpu::Buffer,
    composite: wgpu::RenderPipeline,
    composite_layout: wgpu::BindGroupLayout,
    source: wgpu::Buffer,
    target_mesh: wgpu::Buffer,
    displaced: wgpu::Buffer,
    uniforms: [wgpu::Buffer; 3],
    groups: [wgpu::BindGroup; 3],
    target: Option<Target>,
}
fn texture(
    device: &wgpu::Device,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bake comparison image"),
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
impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        scene: Arc<Scene>,
    ) -> Self {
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
        let uint_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bake comparison"),
            entries: &[
                uniform_entry,
                uint_entry(1),
                uint_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bake comparison"),
            source: wgpu::ShaderSource::Wgsl(include_str!("review.wgsl").into()),
        });
        const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32x2];
        let surface = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bake comparison surface"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[&layout],
                    push_constant_ranges: &[],
                }),
            ),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                }],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR.into())],
            }),
            multiview: None,
            cache: None,
        });
        const LINE_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3];
        let line_pipeline = |depth_compare| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("projection bounds"),
                layout: Some(
                    &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: None,
                        bind_group_layouts: &[&layout],
                        push_constant_ranges: &[],
                    }),
                ),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("line_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<LineVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &LINE_ATTRIBUTES,
                    }],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::LineList,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("line_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR.into())],
                }),
                multiview: None,
                cache: None,
            })
        };
        let bounds_pipeline = line_pipeline(wgpu::CompareFunction::LessEqual);
        let marker_pipeline = line_pipeline(wgpu::CompareFunction::Always);
        let marker = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bake target location"),
            size: 6 * std::mem::size_of::<LineVertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bounds = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("projection bounds vertices"),
            contents: bytemuck::cast_slice(&scene.bounds),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let size = scene.map.review_size() as u32;
        let pixels: Vec<_> = (0..size as usize * size as usize)
            .map(|r| scene.map.pixels[scene.map.review_index(r)])
            .collect();
        let heights: Vec<_> = (0..size as usize * size as usize)
            .map(|r| scene.heights[scene.map.review_index(r)])
            .collect();
        let normal = texture(
            device,
            [size, size],
            wgpu::TextureFormat::Rgba16Uint,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        queue.write_texture(
            normal.as_image_copy(),
            bytemuck::cast_slice(&pixels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 8),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        let validity = texture(
            device,
            [size, size],
            wgpu::TextureFormat::R8Uint,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let status: Vec<u8> = (0..size as usize * size as usize)
            .map(|r| {
                let i = scene.map.review_index(r);
                let s = scene.map.status[i];
                if scene.map.padding_mask[i] {
                    1
                } else {
                    s.code()
                }
            })
            .collect();
        queue.write_texture(
            validity.as_image_copy(),
            &status,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        let height = texture(
            device,
            [size, size],
            wgpu::TextureFormat::R32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        queue.write_texture(
            height.as_image_copy(),
            bytemuck::cast_slice(&heights),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        let height_view = height.create_view(&Default::default());
        let normals_view = normal.create_view(&Default::default());
        let validity_view = validity.create_view(&Default::default());
        let uniforms = std::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("bake comparison uniforms"),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let groups = std::array::from_fn(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bake comparison inputs"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniforms[i].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&normals_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&validity_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&height_view),
                    },
                ],
            })
        });
        let source = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bake source snapshot"),
            contents: bytemuck::cast_slice(&scene.source),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let target_mesh = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bake target snapshot"),
            contents: bytemuck::cast_slice(&scene.target),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let displaced = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("displacement linear reference"),
            contents: bytemuck::cast_slice(&scene.displaced),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bake comparison composite"),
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
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bake comparison composite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../gpu/composite.wgsl").into()),
        });
        let composite = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bake comparison composite"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[&composite_layout],
                    push_constant_ranges: &[],
                }),
            ),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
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
        Self {
            scene,
            surface,
            bounds_pipeline,
            marker_pipeline,
            marker,
            bounds,
            composite,
            composite_layout,
            source,
            target_mesh,
            displaced,
            uniforms,
            groups,
            target: None,
        }
    }
    fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let color = texture(
            device,
            size,
            COLOR,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let depth = texture(
            device,
            size,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let composite = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bake comparison composite"),
            layout: &self.composite_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        self.target = Some(Target {
            size,
            _color: color,
            color: color_view,
            _depth: depth,
            depth: depth_view,
            composite,
        });
    }
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        camera: Camera,
    ) {
        self.resize(device, size);
        let [right, up, view] = camera.basis();
        let row = |v: Vec3| [v.0, v.1, v.2, 0.];
        let sign = if self.scene.map.options.orientation == NormalOrientation::OpenGl {
            1.
        } else {
            -1.
        };
        let c = camera.focus.unwrap_or(self.scene.centre);
        if let Some(p) = camera.marker {
            let size = self.scene.radius * 0.025 / camera.zoom;
            let vertices: [LineVertex; 6] = std::array::from_fn(|i| {
                let axis = match i / 2 {
                    0 => Vec3(1., 0., 0.),
                    1 => Vec3(0., 1., 0.),
                    _ => Vec3(0., 0., 1.),
                };
                let point = p + axis * (if i % 2 == 0 { -size } else { size });
                LineVertex {
                    position: xyz(point),
                    color: [1., 0.2, 0.7],
                }
            });
            queue.write_buffer(&self.marker, 0, bytemuck::cast_slice(&vertices));
        }
        let pane = size[0] / 3;
        for i in 0..3 {
            let width = if i == 2 { size[0] - pane * 2 } else { pane };
            let uniforms = Uniforms {
                right: row(right),
                up: row(up),
                view: row(view),
                centre: [
                    c.0,
                    c.1,
                    c.2,
                    (if camera.bounds {
                        self.scene.cage_radius
                    } else {
                        self.scene.radius
                    }) + (camera.strength - 1.).abs()
                        * self
                            .scene
                            .map
                            .report
                            .height_range
                            .map_or(0., |[a, b]| a.abs().max(b.abs())),
                ],
                options: [
                    sign,
                    i as f32,
                    width as f32 / size[1] as f32,
                    0.9 * camera.zoom * (width as f32 / size[1] as f32).min(1.),
                ],
                light: [
                    camera.light.cos(),
                    0.5,
                    camera.light.sin(),
                    if camera.coverage { 1. } else { 0. },
                ],
                pan: [camera.pan[0], camera.pan[1], 0., 0.],
                extra: [
                    match camera.effect {
                        Effect::Normal => 0.,
                        Effect::Bump => 1.,
                        Effect::Displacement => 2.,
                    },
                    camera.strength,
                    0.,
                    0.,
                ],
            };
            queue.write_buffer(&self.uniforms[i], 0, bytemuck::bytes_of(&uniforms));
        }
        let target = self.target.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bake comparison"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.07,
                        g: 0.08,
                        b: 0.1,
                        a: 1.,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.surface);
        for i in 0..3 {
            pass.set_pipeline(&self.surface);
            let width = if i == 2 { size[0] - pane * 2 } else { pane };
            pass.set_viewport(
                (pane * i as u32) as f32,
                0.,
                width as f32,
                size[1] as f32,
                0.,
                1.,
            );
            pass.set_scissor_rect(pane * i as u32, 0, width, size[1]);
            pass.set_bind_group(0, &self.groups[i], &[]);
            if i == 0 {
                pass.set_vertex_buffer(0, self.source.slice(..));
                pass.draw(0..self.scene.source.len() as u32, 0..1);
            } else if i == 2 && camera.effect == Effect::Displacement {
                pass.set_vertex_buffer(0, self.displaced.slice(..));
                pass.draw(0..self.scene.displaced.len() as u32, 0..1);
            } else {
                pass.set_vertex_buffer(0, self.target_mesh.slice(..));
                pass.draw(0..self.scene.target.len() as u32, 0..1);
            }
            if i > 0 && camera.bounds {
                pass.set_pipeline(&self.bounds_pipeline);
                pass.set_vertex_buffer(0, self.bounds.slice(..));
                pass.draw(0..self.scene.bounds.len() as u32, 0..1);
            }
            if i > 0 && camera.marker.is_some() {
                pass.set_pipeline(&self.marker_pipeline);
                pass.set_vertex_buffer(0, self.marker.slice(..));
                pass.draw(0..6, 0..1);
            }
        }
    }
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'static>) {
        if let Some(target) = &self.target {
            pass.set_pipeline(&self.composite);
            pass.set_bind_group(0, &target.composite, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
