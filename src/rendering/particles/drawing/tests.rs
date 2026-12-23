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
