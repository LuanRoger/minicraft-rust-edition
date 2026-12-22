use super::{Frame, Kind, Params, Scene, shadows};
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
    mut state: Local<(Option<Tracer>, Option<shadows::gpu::Pass>)>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
) {
    let (tracer, shadow_pass) = &mut *state;
    let reflection = frame.target.as_ref().and_then(|target| images.get(target));
    let shadow = frame
        .shadows
        .target
        .as_ref()
        .and_then(|target| images.get(target));
    let geometry = Geometry::from_frame(&frame.shadows);
    let ray_shadows = shadow.is_some() && geometry.is_some();
    if reflection.is_none() && !ray_shadows {
        *tracer = None;
    }
    if shadow.is_none() {
        *shadow_pass = None;
    }
    if reflection.is_none() && shadow.is_none() {
        return;
    }
    let diagnostics = diagnostics.as_deref();
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    let mut tracer = (reflection.is_some() || ray_shadows).then(|| {
        tracer.get_or_insert_with(|| {
            let span = diagnostics.time_span(&mut encoder, "water_blas");
            let tracer = Tracer::new(&device, &mut encoder);
            span.end(&mut encoder);
            tracer
        })
    });
    if let Some(tracer) = tracer.as_deref_mut()
        && !tracer.current.as_ref().is_some_and(|scene| {
            scene.geometry == geometry && Arc::ptr_eq(&scene.source, &frame.scene)
        })
    {
        let span = diagnostics.time_span(&mut encoder, "water_tlas");
        tracer.prepare(&device, &mut encoder, &frame.scene, geometry);
        span.end(&mut encoder);
    }
    if let (Some(image), Some(tracer)) = (reflection, tracer.as_deref()) {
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
    }
    if let Some(image) = shadow {
        let span = diagnostics.time_span(&mut encoder, "object_shadows");
        let tlas = tracer
            .and_then(|tracer| tracer.current.as_ref())
            .map(|scene| &scene.tlas);
        shadow_pass
            .get_or_insert_with(|| shadows::gpu::Pass::new(&device, &queue))
            .draw(
                &device,
                &queue,
                &mut encoder,
                &frame.shadows,
                &image.texture_view,
                (&frame.scene, tlas),
            );
        span.end(&mut encoder);
    }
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

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Geometry {
    mode: shadows::Mode,
    dimensions: [Vec3; shadows::assets::COUNT],
    width: f32,
    depth: f32,
}

impl Geometry {
    pub(super) fn from_frame(frame: &shadows::Frame) -> Option<Self> {
        frame.mode.hardware().then(|| Self {
            mode: frame.mode,
            dimensions: frame.params.shapes.map(|s| s.pivot_height.truncate()),
            width: frame.params.options.x * 16.,
            depth: frame.params.tuning.y * 16.,
        })
    }
}

struct PreparedScene {
    source: Arc<Scene>,
    tlas: Tlas,
    mask: Buffer,
    geometry: Option<Geometry>,
}

pub(super) struct Tracer {
    shapes: Vec<Blas>,
    pipeline: ComputePipeline,
    params: Buffer,
    current: Option<PreparedScene>,
}

impl Tracer {
    #[cfg(test)]
    pub(super) fn tlas(&self) -> &Tlas {
        &self.current.as_ref().unwrap().tlas
    }
    pub(super) fn new(device: &RenderDevice, encoder: &mut CommandEncoder) -> Self {
        let raw = device.wgpu_device();
        let shapes = [
            vertices(false),
            vertices(true),
            box_vertices(),
            shadows::assets::billboards(),
        ]
        .into_iter()
        .chain(shadows::assets::VOLUMES.iter().cloned())
        .enumerate()
        .map(|(i, data)| {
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
                flags: if i == 3 {
                    AccelerationStructureGeometryFlags::empty()
                } else {
                    AccelerationStructureGeometryFlags::OPAQUE
                },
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
        })
        .collect();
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
        geometry: Option<Geometry>,
    ) {
        let mut tlas = device.wgpu_device().create_tlas(&CreateTlasDescriptor {
            label: Some("shore TLAS"),
            max_instances: (scene.objects.len() * if geometry.is_some() { 2 } else { 1 }).max(1)
                as u32,
            flags: AccelerationStructureFlags::empty(),
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        let mut index = 0;
        for proxy in &scene.objects {
            if proxy.kind == Kind::Fern
                && geometry.is_some_and(|g| g.mode == shadows::Mode::Hardware)
            {
                continue;
            }
            let [x, y] = (proxy.tile.as_vec2() * 16. + 8.).to_array();
            let (width, height, material) = match proxy.kind {
                Kind::Rock | Kind::Ridge => (9., crate::rendering::ROCK_HEIGHT, 2u32),
                Kind::Bank => (8., 4., 3),
                _ => (10., crate::rendering::TREE_HEIGHT, 1),
            };
            let kind = proxy.kind as usize;
            let id = (material << 20) | kind as u32;
            if let Some(g) = geometry
                && proxy.kind != Kind::Bank
            {
                let pivot = g.dimensions[kind];
                let ax = x + (pivot.x - 0.5) * 16.;
                let ay = y - (pivot.y - 0.5) * 16.;
                let volume = g.mode == shadows::Mode::Volume
                    || (g.mode == shadows::Mode::Billboard && proxy.kind == Kind::Ridge);
                let (mesh, w, d, h, tx, ty, z) = if volume {
                    let (w, d) = if proxy.kind == Kind::Ridge {
                        (16., 16.)
                    } else {
                        (g.width, g.depth)
                    };
                    (
                        4 + shadows::assets::volume_index(kind),
                        w,
                        d,
                        pivot.z,
                        ax - w * 0.5,
                        ay - d * 0.5,
                        0.,
                    )
                } else if g.mode == shadows::Mode::Billboard {
                    (3, g.width, g.width, pivot.z, ax, ay, 0.)
                } else {
                    let (half, base) = if material == 1 {
                        (6., height * 0.30)
                    } else {
                        (7., 0.)
                    };
                    (2, half, half, height - base, x, y, base)
                };
                tlas[index] = Some(TlasInstance::new(
                    &self.shapes[mesh],
                    [w, 0., 0., tx, 0., d, 0., ty, 0., 0., h, z],
                    id | if volume { 256 } else { 0 },
                    if volume { 3 } else { 2 },
                ));
                index += 1;
                if volume {
                    continue;
                }
            }
            if proxy.kind == Kind::Fern {
                continue;
            }
            tlas[index] = Some(TlasInstance::new(
                &self.shapes[usize::from(material == 1)],
                [width, 0., 0., x, 0., width, 0., y, 0., 0., height, 0.],
                id,
                1,
            ));
            index += 1;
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
            geometry,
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

fn box_vertices() -> Vec<u8> {
    let corners: [[f32; 3]; 8] = [
        [-1., -1., 0.],
        [1., -1., 0.],
        [1., 1., 0.],
        [-1., 1., 0.],
        [-1., -1., 1.],
        [1., -1., 1.],
        [1., 1., 1.],
        [-1., 1., 1.],
    ];
    let faces = [
        [0, 1, 2, 3],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ];
    faces
        .into_iter()
        .flat_map(|face| [0, 1, 2, 0, 2, 3].map(|i| corners[face[i]]))
        .flatten()
        .flat_map(f32::to_ne_bytes)
        .collect()
}
