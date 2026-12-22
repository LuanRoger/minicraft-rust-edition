use super::{ASSETS, COUNT, Frame, Mode, Params};
use crate::rendering::reflection::{Kind, Scene};
use bevy::{
    prelude::*,
    render::{
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
    },
};
use std::sync::Arc;

pub(in crate::rendering::reflection) struct Pass {
    uniform: Buffer,
    masks: TextureView,
    projected: RenderPipeline,
    rays: Option<ComputePipeline>,
    casters: Option<(Arc<Scene>, Buffer, u32)>,
}

impl Pass {
    pub(in crate::rendering::reflection) fn new(
        device: &RenderDevice,
        queue: &RenderQueue,
    ) -> Self {
        let raw = device.wgpu_device();
        let shader = raw.create_shader_module(ShaderModuleDescriptor {
            label: Some("projected object shadows"),
            source: ShaderSource::Wgsl(
                concat!(include_str!("params.wgsl"), include_str!("projected.wgsl")).into(),
            ),
        });
        let max = BlendComponent {
            operation: BlendOperation::Max,
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
        };
        let projected = raw.create_render_pipeline(&RawRenderPipelineDescriptor {
            label: Some("projected object shadows"),
            layout: None,
            vertex: RawVertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: default(),
                buffers: &[Some(RawVertexBufferLayout {
                    array_stride: 16,
                    step_mode: VertexStepMode::Instance,
                    attributes: &[VertexAttribute {
                        format: VertexFormat::Float32x4,
                        offset: 0,
                        shader_location: 0,
                    }],
                })],
            },
            fragment: Some(RawFragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: default(),
                targets: &[Some(ColorTargetState {
                    format: TextureFormat::Rgba8Unorm,
                    blend: Some(BlendState {
                        color: max,
                        alpha: max,
                    }),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: default(),
            depth_stencil: None,
            multisample: default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&BufferDescriptor {
            label: Some("object shadow parameters"),
            size: Params::min_size().get(),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            masks: device
                .create_texture_with_data(
                    queue,
                    &TextureDescriptor {
                        label: Some("caster silhouettes"),
                        size: Extent3d {
                            width: 16,
                            height: 16,
                            depth_or_array_layers: COUNT as u32,
                        },
                        dimension: TextureDimension::D2,
                        format: TextureFormat::R8Unorm,
                        mip_level_count: 1,
                        sample_count: 1,
                        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                        view_formats: &[],
                    },
                    default(),
                    ASSETS.masks.as_flattened(),
                )
                .create_view(&default()),
            uniform,
            projected: projected.into(),
            rays: None,
            casters: None,
        }
    }

    pub(in crate::rendering::reflection) fn draw(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        frame: &Frame,
        output: &WgpuTextureView,
        (scene, tlas): (&Arc<Scene>, Option<&Tlas>),
    ) {
        let mut bytes = encase::UniformBuffer::new(Vec::new());
        bytes.write(&frame.params).unwrap();
        queue.write_buffer(&self.uniform, 0, &bytes.into_inner());
        let hardware = frame.mode.hardware();
        if hardware {
            self.trace(
                device,
                encoder,
                frame,
                output,
                tlas.expect("prepared shadow geometry"),
            );
            if frame.mode == Mode::Hardware {
                return;
            }
        }
        let raw = device.wgpu_device();
        if !self
            .casters
            .as_ref()
            .is_some_and(|(old, _, _)| Arc::ptr_eq(old, scene))
        {
            let mut data = Vec::new();
            for proxy in &scene.objects {
                let [x, y] = (proxy.tile.as_vec2() * 16. + 8.).to_array();
                if proxy.kind == Kind::Bank {
                    continue;
                }
                data.extend(
                    [x, y, proxy.kind as u8 as f32, proxy.edges as f32]
                        .into_iter()
                        .flat_map(f32::to_ne_bytes),
                );
            }
            let count = data.len() as u32 / 16;
            if data.is_empty() {
                data.resize(16, 0);
            }
            let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("projected shadow casters"),
                contents: &data,
                usage: BufferUsages::VERTEX,
            });
            self.casters = Some((scene.clone(), buffer, count));
        }
        let (_, casters, count) = self.casters.as_ref().unwrap();
        let bindings = raw.create_bind_group(&BindGroupDescriptor {
            label: Some("projected object shadows"),
            layout: &self.projected.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(&self.masks),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("projected object shadows"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: output,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: if hardware {
                        LoadOp::Load
                    } else {
                        LoadOp::Clear(Default::default())
                    },
                    store: StoreOp::Store,
                },
            })],
            ..default()
        });
        pass.set_pipeline(&self.projected);
        pass.set_bind_group(0, &bindings, &[]);
        pass.set_vertex_buffer(0, *casters.slice(..));
        // One quad per active light. The first also carries ambient contact,
        // including at twilight when neither light contributes.
        pass.draw(
            0..if !hardware && frame.params.sun.w * frame.params.moon.w > 0. {
                12
            } else {
                6
            },
            0..*count,
        );
    }

    fn trace(
        &mut self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        frame: &Frame,
        output: &WgpuTextureView,
        tlas: &Tlas,
    ) {
        let raw = device.wgpu_device();
        let pipeline = self.rays.get_or_insert_with(|| {
            let shader = raw.create_shader_module(ShaderModuleDescriptor {
                label: Some("hardware object shadows"),
                source: ShaderSource::Wgsl(
                    concat!(
                        "enable wgpu_ray_query;\n",
                        include_str!("params.wgsl"),
                        include_str!("rays.wgsl")
                    )
                    .into(),
                ),
            });
            raw.create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some("hardware object shadows"),
                module: &shader,
                layout: None,
                entry_point: Some("trace"),
                compilation_options: default(),
                cache: None,
            })
            .into()
        });
        let bindings = raw.create_bind_group(&BindGroupDescriptor {
            label: Some("hardware object shadows"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: tlas.as_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(output),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(&self.masks),
                },
            ],
        });
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(frame.size.x.div_ceil(8), frame.size.y.div_ceil(8), 1);
    }
}
