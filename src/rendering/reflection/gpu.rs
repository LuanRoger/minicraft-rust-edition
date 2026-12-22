use super::{Frame, Kind, Params, Scene};
use bevy::{
    prelude::*,
    render::{
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};
use std::sync::Arc;

pub(super) fn dispatch(
    frame: Res<Frame>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    mut tracer: Local<Option<Tracer>>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
) {
    let Some(target) = &frame.target else {
        *tracer = None;
        return;
    };
    let Some(image) = images.get(target) else {
        return;
    };
    let diagnostics = diagnostics.as_deref();
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    let tracer = tracer.get_or_insert_with(|| {
        let span = diagnostics.time_span(&mut encoder, "water_blas");
        let tracer = Tracer::new(&device, &mut encoder);
        span.end(&mut encoder);
        tracer
    });
    if !tracer
        .current
        .as_ref()
        .is_some_and(|scene| Arc::ptr_eq(&scene.source, &frame.scene))
    {
        let span = diagnostics.time_span(&mut encoder, "water_tlas");
        tracer.prepare(&device, &mut encoder, &frame.scene);
        span.end(&mut encoder);
    }
    let span = diagnostics.time_span(&mut encoder, "water_trace");
    tracer.trace(
        &device,
        &queue,
        &mut encoder,
        &frame.params,
        &image.texture_view,
        frame.size,
    );
    span.end(&mut encoder);
    // Submit the trace before the terrain camera samples the reflection image.
    queue.submit([encoder.finish()]);
}

// Two crossed opaque silhouettes per object. For trees, each plane starts
// with two trunk triangles followed by the asymmetric crown.
fn vertices(tree: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    for rotated in [false, true] {
        let mut quad = |points: [[f32; 2]; 4]| {
            for i in [0, 1, 2, 0, 2, 3] {
                let [x, z] = points[i];
                let vertex = if rotated { [0., x, z] } else { [x, 0., z] };
                bytes.extend(vertex.into_iter().flat_map(f32::to_ne_bytes));
            }
        };
        if tree {
            quad([[-0.15, 0.], [0.15, 0.], [0.15, 0.5], [-0.15, 0.5]]);
            quad([[-1., 0.32], [0.88, 0.32], [0.55, 0.82], [-0.38, 1.]]);
        } else {
            quad([[-1., 0.], [1., 0.], [0.85, 0.85], [-0.72, 1.]]);
        }
    }
    bytes
}

struct PreparedScene {
    source: Arc<Scene>,
    tlas: Tlas,
    mask: Buffer,
}

pub(super) struct Tracer {
    shapes: [Blas; 2],
    pipeline: ComputePipeline,
    params: Buffer,
    current: Option<PreparedScene>,
}

impl Tracer {
    pub(super) fn new(device: &RenderDevice, encoder: &mut CommandEncoder) -> Self {
        let raw = device.wgpu_device();
        let shapes = [false, true].map(|tree| {
            let data = vertices(tree);
            let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("shore vertices"),
                contents: &data,
                usage: BufferUsages::BLAS_INPUT,
            });
            let size = BlasTriangleGeometrySizeDescriptor {
                vertex_format: VertexFormat::Float32x3,
                vertex_count: data.len() as u32 / 12,
                index_format: None,
                index_count: None,
                flags: AccelerationStructureGeometryFlags::OPAQUE,
            };
            let blas = raw.create_blas(
                &CreateBlasDescriptor {
                    label: Some("shore BLAS"),
                    flags: AccelerationStructureFlags::empty(),
                    update_mode: AccelerationStructureUpdateMode::Build,
                },
                BlasGeometrySizeDescriptors::Triangles {
                    descriptors: vec![size.clone()],
                },
            );
            encoder.build_acceleration_structures(
                [&BlasBuildEntry {
                    blas: &blas,
                    geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry {
                        size: &size,
                        vertex_buffer: &buffer,
                        first_vertex: 0,
                        vertex_stride: 12,
                        index_buffer: None,
                        first_index: None,
                        transform_buffer: None,
                        transform_buffer_offset: None,
                    }]),
                }],
                [],
            );
            blas
        });
        let shader = raw.create_shader_module(ShaderModuleDescriptor {
            label: Some("water ray query"),
            source: ShaderSource::Wgsl(
                concat!(
                    "enable wgpu_ray_query;\n",
                    include_str!("../waves.wesl"),
                    include_str!("../reflection.wgsl")
                )
                .into(),
            ),
        });
        let pipeline = raw
            .create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some("water reflection"),
                layout: None,
                module: &shader,
                entry_point: Some("trace"),
                compilation_options: default(),
                cache: None,
            })
            .into();
        let params = device.create_buffer(&BufferDescriptor {
            label: Some("water ray parameters"),
            size: Params::min_size().get(),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            shapes,
            pipeline,
            params,
            current: None,
        }
    }

    pub(super) fn prepare(
        &mut self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        scene: &Arc<Scene>,
    ) {
        let mut tlas = device.wgpu_device().create_tlas(&CreateTlasDescriptor {
            label: Some("shore TLAS"),
            max_instances: scene.objects.len().max(1) as u32,
            flags: AccelerationStructureFlags::empty(),
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        for (index, proxy) in scene.objects.iter().enumerate() {
            let [x, y] = (proxy.tile.as_vec2() * 16. + 8.).to_array();
            let (width, height) = match proxy.kind {
                Kind::Tree => (10., crate::rendering::TREE_HEIGHT),
                Kind::Rock => (9., crate::rendering::ROCK_HEIGHT),
                Kind::Bank => (8., 4.),
            };
            // 24-bit custom index: material and two signed tile residues.
            let tile = proxy.tile;
            let id = ((proxy.kind as u32) << 20)
                | ((tile.x as u32 & 1023) << 10)
                | (tile.y as u32 & 1023);
            tlas[index] = Some(TlasInstance::new(
                &self.shapes[usize::from(proxy.kind == Kind::Tree)],
                [width, 0., 0., x, 0., width, 0., y, 0., 0., height, 0.],
                id,
                255,
            ));
        }
        encoder.build_acceleration_structures([], [&tlas]);
        let mask = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("resident water bits"),
            contents: &scene
                .mask
                .iter()
                .copied()
                .flat_map(u32::to_ne_bytes)
                .collect::<Vec<_>>(),
            usage: BufferUsages::STORAGE,
        });
        self.current = Some(PreparedScene {
            source: scene.clone(),
            tlas,
            mask,
        });
    }

    pub(super) fn trace(
        &self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        params: &Params,
        target: &WgpuTextureView,
        size: UVec2,
    ) {
        let scene = self
            .current
            .as_ref()
            .expect("prepare the reflection scene before tracing");
        let mut data = encase::UniformBuffer::new(Vec::new());
        data.write(params).unwrap();
        queue.write_buffer(&self.params, 0, &data.into_inner());
        let bindings = device
            .wgpu_device()
            .create_bind_group(&BindGroupDescriptor {
                label: Some("water reflections"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: scene.tlas.as_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(target),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: self.params.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: scene.mask.as_entire_binding(),
                    },
                ],
            });
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(size.x.div_ceil(8), size.y.div_ceil(8), 1);
    }
}
