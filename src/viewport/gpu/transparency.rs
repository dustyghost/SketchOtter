//! Bounded weighted blended opacity; opaque-only frames allocate no extra targets.
//! Coverage is order independent; overlapping layer colour is an approximation.
use super::*;
const ACCUMULATE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const REVEAL: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
// About 112 MiB of extra colour attachments at 4K, including the resolved image.
const MAX_PIXELS: f64 = 8_388_608.;
pub(super) fn bounded_size(size: [u32; 2], limit: u32) -> [u32; 2] {
    let pixels = f64::from(size[0]) * f64::from(size[1]);
    let scale = (MAX_PIXELS / pixels.max(1.))
        .sqrt()
        .min(1.)
        .min(f64::from(limit) / f64::from(size[0].max(size[1]).max(1)));
    size.map(|n| (f64::from(n) * scale).floor().max(1.) as u32)
}
pub(super) struct Pipelines {
    surface: wgpu::RenderPipeline,
    wire: wgpu::RenderPipeline,
    back: wgpu::RenderPipeline,
    resolve: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}
pub(super) struct Target {
    _accumulated: wgpu::Texture,
    accumulated: wgpu::TextureView,
    _revealed: wgpu::Texture,
    revealed: wgpu::TextureView,
    pub(super) _color: wgpu::Texture,
    pub(super) color_view: wgpu::TextureView,
    resolve: wgpu::BindGroup,
    pub(super) composite: wgpu::BindGroup,
}
impl Pipelines {
    pub(super) fn new(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
    ) -> Self {
        let additive = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let reveal = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::OneMinusSrc,
            operation: wgpu::BlendOperation::Add,
        };
        let make = |wire: bool, back: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("transparent surface"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some(if wire {
                        "wire_surface_vertex"
                    } else {
                        "surface_vertex"
                    }),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(if back {
                        wgpu::Face::Front
                    } else {
                        wgpu::Face::Back
                    }),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(if wire {
                        "transparent_wire_fragment"
                    } else {
                        "transparent_fragment"
                    }),
                    compilation_options: Default::default(),
                    targets: &[
                        Some(wgpu::ColorTargetState {
                            format: ACCUMULATE,
                            blend: Some(wgpu::BlendState {
                                color: additive,
                                alpha: additive,
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        }),
                        Some(wgpu::ColorTargetState {
                            format: REVEAL,
                            blend: Some(wgpu::BlendState {
                                color: reveal,
                                alpha: reveal,
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        }),
                    ],
                }),
                multiview: None,
                cache: None,
            })
        };
        let surface = make(false, false);
        let wire = make(true, false);
        let back = make(false, true);
        let entries: Vec<_> = (0..3)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("transparency resolve"),
            entries: &entries,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("transparency resolve"),
            source: wgpu::ShaderSource::Wgsl(include_str!("transparency.wgsl").into()),
        });
        let resolve = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("transparency resolve"),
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
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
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
        Self {
            surface,
            wire,
            back,
            resolve,
            layout,
        }
    }
    pub(super) fn target(&self, gpu: &Gpu, base: &super::Target) -> Target {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let accumulated = Gpu::texture(&gpu.device, base.size, ACCUMULATE, usage);
        let revealed = Gpu::texture(&gpu.device, base.size, REVEAL, usage);
        let color = Gpu::texture(
            &gpu.device,
            base.size,
            COLOR,
            usage | wgpu::TextureUsages::COPY_SRC,
        );
        let av = accumulated.create_view(&Default::default());
        let rv = revealed.create_view(&Default::default());
        let cv = color.create_view(&Default::default());
        let resolve = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("transparency resolve"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&base.color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&av),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&rv),
                },
            ],
        });
        let composite = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("transparent viewport composite"),
            layout: &gpu.composite_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&cv),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&gpu.sampler),
                },
            ],
        });
        Target {
            _accumulated: accumulated,
            accumulated: av,
            _revealed: revealed,
            revealed: rv,
            _color: color,
            color_view: cv,
            resolve,
            composite,
        }
    }
    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &super::Target,
        meshes: &[MeshBuffers],
        bindings: &[wgpu::BindGroup],
        back_bindings: &[wgpu::BindGroup],
        wire: Option<bool>,
    ) {
        let oit = target.transparency.as_ref().unwrap();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("transparent accumulation"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &oit.accumulated,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &oit.revealed,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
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
            if let Some(wire) = wire {
                pass.set_pipeline(if wire { &self.wire } else { &self.surface });
                for (mesh, bind) in meshes.iter().zip(bindings) {
                    pass.set_bind_group(0, bind, &[]);
                    pass.draw(0..mesh.count, 0..1);
                }
                if !back_bindings.is_empty() {
                    pass.set_pipeline(&self.back);
                    for (mesh, bind) in meshes.iter().zip(back_bindings) {
                        pass.set_bind_group(0, bind, &[]);
                        pass.draw(0..mesh.count, 0..1);
                    }
                }
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("resolve transparency"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &oit.color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, &oit.resolve, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(all(test, any(not(feature = "focused-retopology"), feature = "qa-divide")))]
mod tests;
