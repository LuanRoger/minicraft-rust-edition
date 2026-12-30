use super::*;
use bevy::{
    render::{
        renderer::initialize_renderer,
        settings::{Backends, RenderResources, WgpuSettings},
    },
    tasks::block_on,
};

#[test]
#[ignore = "requires native Vulkan compute; uses test-only GPU readback"]
fn gpu_occlusion_uses_signed_pages_silhouettes_and_height() {
    use super::super::emission::Table;
    let RenderResources(device, queue, _, _, _) = block_on(initialize_renderer(
        Backends::VULKAN,
        None,
        &WgpuSettings::default(),
    ));
    let table = Table::new(&device);
    let stride = (2 + 128 * 128) * 4;
    // Last quadrant of chunk (-1,0), first row. A mirrored sprite means
    // x=-1 samples atlas column zero, x=-2 samples column one (transparent).
    let mut page = vec![0u8; stride];
    page[..4].copy_from_slice(&(-1i32).to_le_bytes());
    let quadrant = (2 + 127) * 4;
    page[quadrant..quadrant + 4].copy_from_slice(&(9u32 << 16).to_le_bytes());
    // The next quadrant uses the lower bank of the same physical slice.
    page[quadrant - 4..quadrant].copy_from_slice(&((9u32 << 16) | 256).to_le_bytes());
    queue.write_buffer(&table.occluders, (4 * stride) as u64, &page);
    let mut relief = [0u8; 8 * 16];
    relief[7 * 8] = 44;
    relief[15 * 8] = 19;
    // Use the production shader with an RGBA view so alpha carries height.
    let rgba: Vec<_> = relief
        .into_iter()
        .flat_map(|height| [0, 0, 0, height])
        .collect();
    let atlas = device.create_texture_with_data(
        &queue,
        &TextureDescriptor {
            label: Some("test relief"),
            size: Extent3d {
                width: 8,
                height: 16,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        TextureDataOrder::LayerMajor,
        &rgba,
    );
    let view = atlas.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    let shader = device
        .wgpu_device()
        .create_shader_module(ShaderModuleDescriptor {
            label: Some("occlusion test"),
            source: ShaderSource::Wgsl(
                concat!(
                    include_str!("../../../shaders/lighting/gust.wesl"),
                    "const WIND = 103; const CONTACT = 127; fn light_texel(i:i32) -> vec4<f32> { return vec4(0.0); }\n",
                    include_str!("../../../shaders/particle_occlusion.wgsl"),
                    r#"
@group(2) @binding(2) var<storage, read_write> output: array<u32, 8>;
@compute @workgroup_size(1)
fn probe() {
    output[0] = u32(sprite_occludes(vec2(-0.5, 0.5), 3.0, 0.0));
    output[1] = u32(sprite_occludes(vec2(-0.5, 0.5), 3.0, 44.0));
    output[2] = u32(sprite_occludes(vec2(-0.5, 0.5), -16.0, 0.0));
    output[3] = u32(sprite_occludes(vec2(-1.5, 0.5), 3.0, 0.0));
    output[4] = u32(sprite_occludes(vec2(0.5, 0.5), 3.0, 0.0));
    output[5] = u32(sprite_occludes(vec2(4096.5, 0.5), 3.0, 0.0));
    output[6] = u32(sprite_occludes(vec2(-8.5, 0.5), 3.0, 18.0));
    output[7] = u32(sprite_occludes(vec2(-8.5, 0.5), 3.0, 19.0));
}
"#,
                )
                .into(),
            ),
        });
    let pipeline = device.create_compute_pipeline(&RawComputePipelineDescriptor {
        label: Some("occlusion test"),
        layout: None,
        module: &shader,
        entry_point: Some("probe"),
        compilation_options: default(),
        cache: None,
    });
    let buffer = |usage| {
        device.create_buffer(&BufferDescriptor {
            label: None,
            size: 32,
            usage,
            mapped_at_creation: false,
        })
    };
    let output = buffer(BufferUsages::STORAGE | BufferUsages::COPY_SRC);
    let readback = buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
    let bindings = device.create_bind_group(
        "test relief",
        &pipeline.get_bind_group_layout(2).into(),
        &BindGroupEntries::sequential((
            table.occluders.as_entire_binding(),
            &view,
            output.as_entire_binding(),
        )),
    );
    let empty: [_; 2] = std::array::from_fn(|index| {
        device.create_bind_group(
            "unused groups",
            &pipeline.get_bind_group_layout(index as u32).into(),
            &[],
        )
    });
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &*empty[0], &[]);
        pass.set_bind_group(1, &*empty[1], &[]);
        pass.set_bind_group(2, &*bindings, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, 32);
    let submission = queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(MapMode::Read, move |result| tx.send(result).unwrap());
    let timeout = std::time::Duration::from_secs(10);
    device
        .poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })
        .unwrap();
    rx.recv_timeout(timeout).unwrap().unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    assert_eq!(
        mapped
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect::<Vec<_>>(),
        [1, 0, 0, 0, 0, 0, 1, 0]
    );
}

#[test]
#[ignore = "requires native Vulkan compute; uses test-only GPU readback"]
fn gpu_compacts_finalizes_and_resets_per_view() {
    let RenderResources(device, queue, _, _, _) = block_on(initialize_renderer(
        Backends::VULKAN,
        None,
        &WgpuSettings::default(),
    ));
    // The first camera sees slots 0, 2 (edge margin), 4, 5 and 6 (height).
    // Slot 1 is inactive; slots 3 and 7 are too far offscreen.
    let records = [
        (0., 0., 0., 3.),
        (0., 0., 0., 0.),
        (2., 0., 0., 3.),
        (8., 0., 0., 3.),
        (0.5, 0., 0., 3.),
        (-0.5, 0., 0., 3.),
        (0., -4., 4., 3.),
        (0., -4., 0., 3.),
    ];
    let data: Vec<u8> = records
        .into_iter()
        .flat_map(|(x, y, height, lifetime)| {
            let mut words = [0_f32; 16];
            words[0] = x;
            words[1] = y;
            words[4] = height;
            words[7] = lifetime;
            words[8] = std::f32::consts::FRAC_PI_4;
            words[10] = 1.5;
            words.into_iter().flat_map(f32::to_le_bytes)
        })
        .collect();
    let state = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("test particle records"),
        contents: &data,
        usage: BufferUsages::STORAGE,
    });
    let mut uniforms = DynamicUniformBuffer::default();
    let offsets =
        [0., -8., -32.].map(|x| uniforms.push(&Mat4::from_translation(Vec3::new(x, 0., 0.))));
    // Identity projects z=1 onto the valid far clip edge.
    uniforms.write_buffer(&device, &queue);
    let layout = view_layout(&device);
    let view = device.create_bind_group(
        "test particle view",
        &layout,
        &BindGroupEntries::single(uniforms.binding().unwrap()),
    );
    let shader = shader(&device);
    let exact = Visibility::new(&device, &shader, &layout, &state, 4, BufferUsages::COPY_SRC);
    let capped = Visibility::new(&device, &shader, &layout, &state, 1, BufferUsages::COPY_SRC);
    let readback = device.create_buffer(&BufferDescriptor {
        label: Some("test particle visibility readback"),
        size: 512,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    let mut copies = 0;
    for (v, offset) in [
        (&exact, offsets[0]),
        (&exact, offsets[1]),
        (&exact, offsets[2]),
        (&capped, offsets[0]),
    ] {
        v.encode(&mut encoder, &view, offset, 1, None);
        for buffer in [&v.args, &v.counts, &v.indices] {
            encoder.copy_buffer_to_buffer(buffer, 0, &readback, copies, buffer.size());
            copies += buffer.size();
        }
    }
    let submission = queue.submit([encoder.finish()]);
    let slice = readback.slice(..copies);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(MapMode::Read, move |result| tx.send(result).unwrap());
    let timeout = std::time::Duration::from_secs(10);
    device
        .poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })
        .unwrap();
    rx.recv_timeout(timeout).unwrap().unwrap();
    let words: Vec<_> = slice
        .get_mapped_range()
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_le_bytes)
        .collect();
    readback.unmap();

    let (exact_views, capped_view) = words.split_at(3 * 30);
    let check_args = |view: &[u32], expected: [u32; BATCHES]| {
        for (args, count) in view[..12].as_chunks::<4>().0.iter().zip(expected) {
            assert_eq!(args, &[6, count, 0, 0]);
        }
    };
    let first = &exact_views[..30];
    check_args(first, [2, 2, 1]);
    assert_eq!(&first[12..18], &[2, 0, 2, 0, 1, 0]);
    let mut indices = [first[18], first[19], first[22], first[23], first[26]];
    indices.sort_unstable();
    assert_eq!(indices, [0, 2, 4, 5, 6]);
    let second = &exact_views[30..60];
    check_args(second, [1, 0, 0]);
    assert_eq!(second[18], 3);
    check_args(&exact_views[60..], [0, 0, 0]);
    assert_eq!(&exact_views[72..78], &[0; 6]);
    check_args(capped_view, [1, 1, 1]);
    assert_eq!(&capped_view[12..18], &[2, 1, 2, 1, 1, 0]);
}
