#![cfg(all(feature = "game", not(target_arch = "wasm32")))]

use bevy::{
    render::{
        render_resource::*,
        renderer::initialize_renderer,
        settings::{Backends, RenderResources, WgpuSettings, WgpuSettingsPriority},
    },
    tasks::block_on,
};
use std::time::Duration;

// Two WGSL TraceResult records, each containing three u32 values.
const RESULT_BYTES: u64 = 24;

#[test]
#[ignore = "requires a native Vulkan adapter; run explicitly for water compatibility"]
fn triangle_hit_and_miss_on_bevys_device() {
    let settings = WgpuSettings {
        backends: Some(Backends::VULKAN),
        priority: WgpuSettingsPriority::Functionality,
        ..Default::default()
    };
    let RenderResources(device, queue, info, adapter, _) =
        block_on(initialize_renderer(Backends::VULKAN, None, &settings));
    let feature = WgpuFeatures::EXPERIMENTAL_RAY_QUERY;
    println!(
        "{:?}; ray query: adapter={}, device={}",
        *info,
        adapter.features().contains(feature),
        device.features().contains(feature),
    );
    assert!(
        device.features().contains(feature),
        "ray query unavailable on this Vulkan device"
    );
    let raw = device.wgpu_device();
    let vertices: [f32; 9] = [-1., -1., 2., 1., -1., 2., 0., 1., 2.];
    let bytes: Vec<_> = vertices.into_iter().flat_map(f32::to_ne_bytes).collect();
    let vertices = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("ray query triangle"),
        contents: &bytes,
        usage: BufferUsages::BLAS_INPUT,
    });
    let size = BlasTriangleGeometrySizeDescriptor {
        vertex_format: VertexFormat::Float32x3,
        vertex_count: 3,
        index_format: None,
        index_count: None,
        flags: AccelerationStructureGeometryFlags::OPAQUE,
    };
    let blas = raw.create_blas(
        &CreateBlasDescriptor {
            label: Some("triangle BLAS"),
            flags: AccelerationStructureFlags::empty(),
            update_mode: AccelerationStructureUpdateMode::Build,
        },
        BlasGeometrySizeDescriptors::Triangles {
            descriptors: vec![size.clone()],
        },
    );
    let mut tlas = raw.create_tlas(&CreateTlasDescriptor {
        label: Some("triangle TLAS"),
        max_instances: 1,
        flags: AccelerationStructureFlags::empty(),
        update_mode: AccelerationStructureUpdateMode::Build,
    });
    tlas[0] = Some(TlasInstance::new(
        &blas,
        [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.],
        42,
        0xff,
    ));
    let shader = raw.create_shader_module(ShaderModuleDescriptor {
        label: Some("triangle ray query"),
        source: ShaderSource::Wgsl(include_str!("water_ray_query.wgsl").into()),
    });
    let pipeline = raw.create_compute_pipeline(&RawComputePipelineDescriptor {
        label: Some("triangle ray query"),
        layout: None,
        module: &shader,
        entry_point: Some("trace"),
        compilation_options: Default::default(),
        cache: None,
    });
    let buffer = |usage| {
        raw.create_buffer(&BufferDescriptor {
            label: None,
            size: RESULT_BYTES,
            usage,
            mapped_at_creation: false,
        })
    };
    let result = buffer(BufferUsages::STORAGE | BufferUsages::COPY_SRC);
    let readback = buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
    let bindings = raw.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: tlas.as_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: result.as_entire_binding(),
            },
        ],
    });
    let mut encoder = raw.create_command_encoder(&CommandEncoderDescriptor::default());
    encoder.build_acceleration_structures(
        [&BlasBuildEntry {
            blas: &blas,
            geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry {
                size: &size,
                vertex_buffer: &vertices,
                first_vertex: 0,
                vertex_stride: 12,
                index_buffer: None,
                first_index: None,
                transform_buffer: None,
                transform_buffer_offset: None,
            }]),
        }],
        [&tlas],
    );
    {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(2, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&result, 0, &readback, 0, RESULT_BYTES);
    let submission = queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    let slice = readback.slice(..);
    slice.map_async(MapMode::Read, move |status| tx.send(status).unwrap());
    device
        .poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(10)),
        })
        .unwrap();
    rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    let (words, remainder) = mapped.as_chunks::<4>();
    assert!(remainder.is_empty());
    let words: Vec<_> = words.iter().copied().map(u32::from_ne_bytes).collect();
    println!("hit and miss records [color, distance, object ID]: {words:?}");
    assert_eq!(words[0], 0xff0000);
    assert!((f32::from_bits(words[1]) - 2.0).abs() < 0.0001);
    assert_eq!(words[2], 42);
    assert_eq!(words[3..], [0x0000ff, 0, u32::MAX]);
}
