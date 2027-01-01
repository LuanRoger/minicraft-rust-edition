use super::{
    ASSETS, Frame, Params,
    assets::{MASKS, SIDE},
};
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
            source: ShaderSource::Wgsl(crate::shaders::SHADOWS.into()),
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
                            width: SIDE as u32,
                            height: SIDE as u32,
                            depth_or_array_layers: MASKS as u32,
                        },
                        dimension: TextureDimension::D2,
                        format: TextureFormat::Rg8Unorm,
                        mip_level_count: 1,
                        sample_count: 1,
                        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                        view_formats: &[],
                    },
                    default(),
                    &ASSETS.texture(),
                )
                .create_view(&default()),
            uniform,
            projected: projected.into(),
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
        scene: &Arc<Scene>,
    ) {
        let mut bytes = encase::UniformBuffer::new(Vec::new());
        bytes.write(&frame.params).unwrap();
        queue.write_buffer(&self.uniform, 0, &bytes.into_inner());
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
            // Reserve a short dynamic tail; never re-upload static geometry on movement.
            data.resize(
                data.len() + 16 * (crate::player::gameplay::creatures::ACTOR_LIMIT + 1),
                0,
            );
            let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("projected shadow casters"),
                contents: &data,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            });
            self.casters = Some((scene.clone(), buffer, count));
        }
        let (_, casters, count) = self.casters.as_ref().unwrap();
        let mut tail = [[0u8; 16]; crate::player::gameplay::creatures::ACTOR_LIMIT + 1];
        let mut used = 0;
        for caster in frame
            .actors
            .iter()
            .chain(std::iter::once(&frame.params.player).filter(|p| p.z != 0.))
        {
            for (bytes, n) in tail[used]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(caster.to_array())
            {
                bytes.copy_from_slice(&n.to_ne_bytes());
            }
            used += 1;
        }
        if used > 0 {
            queue.write_buffer(casters, u64::from(*count) * 16, tail[..used].as_flattened());
        }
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
                    load: LoadOp::Clear(Default::default()),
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
            0..if frame.params.sun.w * frame.params.moon.w > 0. {
                12
            } else {
                6
            },
            0..*count + used as u32,
        );
    }
}
