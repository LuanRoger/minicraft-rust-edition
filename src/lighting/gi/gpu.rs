use super::*;
use bevy::render::{
    diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
    render_asset::RenderAssets,
    renderer::RenderQueue,
    texture::GpuImage,
};

pub(super) fn dispatch(
    frame: Res<Frame>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
    mut state: Local<Option<Cascades>>,
) {
    let Some(handle) = &frame.target else {
        *state = None;
        return;
    };
    let Some(output) = images.get(handle) else {
        return;
    };
    let key = (frame.size, frame.settings.directions);
    if state.as_ref().is_none_or(|c| c.key != key) {
        *state = Some(Cascades::new(&device, key));
    }
    let cascades = state.as_mut().unwrap();
    // The storage texture persists. Invalidate on replacement, not just resize.
    let signature = (output.texture_view.id(), frame.settings);
    if cascades.output == Some(signature) && Arc::ptr_eq(&cascades.last, &frame.scene) {
        return;
    }
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    cascades.run(
        &device,
        &queue,
        &mut encoder,
        &frame,
        &output.texture_view,
        diagnostics.as_deref(),
    );
    queue.submit([encoder.finish()]);
    cascades.output = Some(signature);
}

pub(super) struct Cascades {
    key: (UVec2, u32),
    pipeline: ComputePipeline,
    params: [Buffer; 8],
    scene: Buffer,
    last: Arc<Vec<[f32; 4]>>,
    output: Option<(TextureViewId, Settings)>,
    reflected: Buffer,
    intervals: [Buffer; 2],
}

impl Cascades {
    pub(super) fn new(device: &RenderDevice, key: (UVec2, u32)) -> Self {
        let raw = device.wgpu_device();
        let shader = raw.create_shader_module(ShaderModuleDescriptor {
            label: Some("planar radiance cascades"),
            source: ShaderSource::Wgsl(crate::shaders::CASCADES.into()),
        });
        let pipeline = raw
            .create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some("planar radiance cascades"),
                layout: None,
                module: &shader,
                entry_point: Some("main"),
                compilation_options: default(),
                cache: None,
            })
            .into();
        let buffer = |label, size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let bytes = u64::from(key.0.element_product()) * 16;
        Self {
            key,
            pipeline,
            params: std::array::from_fn(|_| {
                buffer(
                    "GI parameters",
                    32,
                    BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                )
            }),
            scene: buffer(
                "GI materials",
                bytes,
                BufferUsages::STORAGE | BufferUsages::COPY_DST,
            ),
            last: default(),
            output: None,
            reflected: buffer("GI diffuse source", bytes, BufferUsages::STORAGE),
            intervals: std::array::from_fn(|_| {
                buffer(
                    "GI intervals",
                    bytes * u64::from(key.1),
                    BufferUsages::STORAGE | BufferUsages::COPY_SRC,
                )
            }),
        }
    }

    pub(super) fn run(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        frame: &Frame,
        output: &WgpuTextureView,
        diagnostics: Option<&DiagnosticsRecorder>,
    ) {
        if !Arc::ptr_eq(&self.last, &frame.scene) {
            let bytes = scene_bytes(&frame.scene);
            queue.write_buffer(&self.scene, 0, &bytes);
            self.last = frame.scene.clone();
        }
        let s = frame.settings;
        let size = frame.size;
        for bounce in 0..s.mode {
            let span = diagnostics.time_span(
                encoder,
                if bounce == 0 {
                    "gi_emitted"
                } else {
                    "gi_bounce"
                },
            );
            for (step, level) in [2, 1, 0, 3].into_iter().enumerate() {
                let params = &self.params[bounce as usize * 4 + step];
                let data = [
                    size.x,
                    size.y,
                    s.directions,
                    s.range,
                    level,
                    bounce,
                    s.view,
                    0,
                ];
                queue.write_buffer(params, 0, data.map(u32::to_ne_bytes).as_flattened());
                let bindings = device
                    .wgpu_device()
                    .create_bind_group(&BindGroupDescriptor {
                        label: Some("GI interval"),
                        layout: &self.pipeline.get_bind_group_layout(0),
                        entries: &[
                            BindGroupEntry {
                                binding: 0,
                                resource: params.as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 1,
                                resource: self.scene.as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 2,
                                resource: self.intervals[1 - step % 2].as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 3,
                                resource: self.intervals[step % 2].as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 4,
                                resource: self.reflected.as_entire_binding(),
                            },
                            BindGroupEntry {
                                binding: 5,
                                resource: BindingResource::TextureView(output),
                            },
                        ],
                    });
                let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &bindings, &[]);
                let n = size.element_product() * if level == 3 { 1 } else { s.directions };
                pass.dispatch_workgroups(n.div_ceil(64).min(1024), n.div_ceil(65536), 1);
            }
            span.end(encoder);
        }
    }
    #[cfg(test)]
    pub(super) fn finest(&self) -> &Buffer {
        &self.intervals[0]
    }
}

pub(crate) fn scene_bytes(scene: &[[f32; 4]]) -> Vec<u8> {
    scene
        .iter()
        .flatten()
        .flat_map(|v| v.to_ne_bytes())
        .collect()
}
