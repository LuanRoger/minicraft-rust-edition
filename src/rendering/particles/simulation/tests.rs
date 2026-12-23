use super::*;

#[test]
fn capacity_and_shader_layout() {
    assert_eq!(Particle::SHADER_SIZE.get(), 64);
    assert_eq!(Spawn::SHADER_SIZE.get(), 16);
    assert_eq!(Input::SHADER_SIZE.get(), 144);
    Input::assert_uniform_compat();
    assert_eq!(Capacity::DEFAULT.bytes(), 4 * 1024 * 1024);
    assert_eq!(Capacity::DEFAULT.groups(), 1024);
    assert_eq!("66".parse::<Capacity>().unwrap().groups(), 2);
    for invalid in ["0", "1", "3", "262146", "no"] {
        assert!(invalid.parse::<Capacity>().is_err());
    }
}

#[test]
fn timestep_pause_and_cap_preserve_fractional_remainder() {
    let mut clock = Clock::default();
    assert_eq!(clock.advance(Duration::from_millis(8), false), 0);
    clock.paused = true;
    assert_eq!(clock.advance(Duration::from_secs(3), false), 0);
    assert_eq!(clock.advance(Duration::ZERO, true), 1);
    clock.paused = false;
    assert_eq!(clock.advance(Duration::from_millis(9), false), 1);
    assert_eq!(clock.advance(Duration::from_secs(1), false), 4);
    assert_eq!(clock.dropped_ticks, 56);
    assert_eq!(clock.advance(Duration::from_millis(16), false), 0);
    assert_eq!(clock.advance(Duration::from_millis(1), false), 1);
}

#[test]
fn emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed() {
    let run = |frame_ms: u64| {
        let mut sim = Simulation {
            capacity: Capacity(6),
            clock: default(),
            emitters: default(),
            seed: None,
        };
        let mut requests = Vec::new();
        for _ in 0..1000 / frame_ms {
            let input = sim.advance(42, Duration::from_millis(frame_ms), false);
            for step in &input.steps[..input.step_count as usize] {
                requests.extend(step.emitters.iter().enumerate().filter_map(|(id, req)| {
                    (req.count != 0).then_some((id, req.cursor, req.sequence_low))
                }));
            }
        }
        assert_eq!(sim.clock.dropped_ticks, 0);
        assert_eq!(sim.emitters[0].sequence, 24);
        assert_eq!(sim.emitters[1].sequence, 12);
        assert!(requests.contains(&(0, 0, 3)));

        sim.clock.paused = true;
        assert_eq!(sim.advance(7, Duration::from_secs(2), false).step_count, 0);
        for _ in 0..3 {
            sim.advance(7, Duration::ZERO, true);
        }
        assert_eq!(sim.emitters[0].sequence, 1);
        assert_eq!(sim.emitters[1].sequence, 0);
        requests
    };
    assert_eq!(run(10), run(40));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires native Vulkan compute; uses test-only GPU readback"]
fn gpu_spawns_moves_pauses_expires_and_reuses_slots() {
    use bevy::{
        render::{
            renderer::initialize_renderer,
            settings::{Backends, RenderResources, WgpuSettings},
        },
        tasks::block_on,
    };
    let RenderResources(device, queue, _, adapter, _) = block_on(initialize_renderer(
        Backends::VULKAN,
        None,
        &WgpuSettings::default(),
    ));
    let capacity = Capacity(6);
    assert!(capacity.supported(&device, &adapter));
    let shader = shader(&device);
    let mut gpu = GpuSimulation::new(&device, &shader, capacity, BufferUsages::COPY_SRC);
    let bytes = capacity.bytes() + gpu.dropped.size();
    let readback = device.create_buffer(&BufferDescriptor {
        label: Some("test particle readback"),
        size: bytes,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut frame = |input: Input, capture: bool| {
        let mut encoder = device.wgpu_device().create_command_encoder(&default());
        gpu.encode(&device, &queue, &mut encoder, input, None);
        if capture {
            encoder.copy_buffer_to_buffer(&gpu.state, 0, &readback, 0, capacity.bytes());
            encoder.copy_buffer_to_buffer(
                &gpu.dropped,
                0,
                &readback,
                capacity.bytes(),
                gpu.dropped.size(),
            );
        }
        let submission = queue.submit([encoder.finish()]);
        if !capture {
            return Vec::new();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let slice = readback.slice(..);
        slice.map_async(MapMode::Read, move |status| tx.send(status).unwrap());
        let timeout = Duration::from_secs(10);
        device
            .poll(PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(timeout),
            })
            .unwrap();
        rx.recv_timeout(timeout).unwrap().unwrap();
        let words = slice
            .get_mapped_range()
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        readback.unmap();
        words
    };

    let stride = 16;
    let lifetime = 7;
    let seed = 11;
    let step = |step_count| Input {
        step_count,
        seed: 42,
        ..default()
    };
    let mut spawn = step(1);
    spawn.steps[0].emitters[0] = Spawn {
        count: 5,
        cursor: 2,
        sequence_low: u32::MAX,
        ..default()
    };
    spawn.steps[0].emitters[1].count = 1;
    let born = frame(spawn, true);
    assert!(f32::from_bits(born[lifetime]) > 0.);
    assert!(f32::from_bits(born[3 * stride + lifetime]) > 0.);
    assert_eq!(born[4 * stride + lifetime], 0);
    assert_ne!(born[seed], born[2 * stride + seed]);
    assert_ne!(born[seed], born[3 * stride + seed]);
    assert_eq!(&born[6 * stride..], &[0, 2, 0, 0]);
    assert_eq!(frame(step(0), true), born);

    let moved = frame(spawn, true);
    assert_ne!(&moved[..2], &born[..2]);
    assert_eq!(moved[seed], born[seed]);
    assert_eq!(&moved[6 * stride..], &[3, 4, 1, 0]);
    for _ in 0..53 {
        frame(step(4), false);
    }
    let expired = frame(step(0), true);
    assert_eq!(expired[lifetime], 0);
    assert_eq!(expired[3 * stride + lifetime], 0);

    spawn.steps[0].emitters[0] = Spawn {
        count: 1,
        sequence_low: 17,
        ..default()
    };
    let reused = frame(spawn, true);
    assert!(f32::from_bits(reused[lifetime]) > 0.);
    assert_ne!(reused[seed], born[seed]);
    let reset = frame(
        Input {
            seed: 7,
            ..default()
        },
        true,
    );
    assert!(reset.iter().all(|&word| word == 0));
}
