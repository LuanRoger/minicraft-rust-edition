use super::*;

#[test]
fn capacity_and_shader_layout() {
    assert_eq!(Particle::SHADER_SIZE.get(), 64);
    assert_eq!(Spawn::SHADER_SIZE.get(), 48);
    assert_eq!(Input::SHADER_SIZE.get(), 720);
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
fn ground_wind_uses_cloud_direction_without_cloud_displacement_or_clock() {
    let mut clouds = Clouds::default();
    clouds.wind_angle = 90.0;
    clouds.wind_speed = 10.0;
    let settings = WindSettings::default();
    let ground = settings.sample(&clouds).ground;
    assert!(ground.abs_diff_eq(Vec2::new(0., 6.5), 0.0001));
    clouds.paused = !clouds.paused;
    assert_eq!(settings.sample(&clouds).ground, ground);
    clouds.wind_speed = 0.0;
    assert_eq!(settings.sample(&clouds).ground, Vec2::ZERO);
}

#[test]
fn rain_ramps_on_simulation_ticks_and_preserves_other_budgets() {
    let mut rain = Rain {
        target: 1.,
        ..default()
    };
    let mut input = Input {
        step_count: 4,
        ..default()
    };
    for _ in 0..15 {
        rain.advance(&mut input);
    }
    assert!((rain.current - 0.5).abs() < 0.00001);
    assert!(
        input
            .steps
            .windows(2)
            .all(|pair| pair[0].rain < pair[1].rain)
    );
    let paused = rain.current;
    rain.target = 0.;
    rain.advance(&mut Input::default());
    assert_eq!(rain.current, paused);
    for _ in 0..16 {
        rain.advance(&mut input);
    }
    assert_eq!(rain.current, 0.);
    assert_eq!(Capacity::DEFAULT.budgets(), [32768, 12288, 16384]);
}

#[test]
fn emission_depends_on_ticks_not_frame_grouping_and_restarts_on_new_seed() {
    let settings = crate::world::Settings::default();
    let chunk = crate::world::generate(&settings, 0, 0).unwrap();
    let sites = Sites::new(&chunk, IVec2::ZERO, 42, 1);
    let pages = Pages::collect(std::iter::once(&sites), 1);
    let bounds = Rect::new(-1024., -1024., 1024., 1024.);
    let run = |frame_ms: u64| {
        let mut sim = Simulation {
            capacity: Capacity(6),
            clock: default(),
            cursors: default(),
            world: None,
        };
        let mut requests = Vec::new();
        for _ in 0..3000 / frame_ms {
            let mut input = sim.advance(42, 1, Duration::from_millis(frame_ms), false);
            sim.emit(&mut input, &pages, bounds, 1.);
            assert_eq!(input.first_tick + input.step_count, sim.clock.tick);
            for step in &input.steps[..input.step_count as usize] {
                requests.extend(step.emitters.iter().enumerate().filter_map(|(id, req)| {
                    (req.count != 0).then_some((id, req.cursor, req.sites))
                }));
            }
        }
        assert_eq!(sim.clock.dropped_ticks, 0);
        assert_eq!(sim.clock.tick, 180);
        assert!(!requests.is_empty());

        sim.clock.paused = true;
        assert_eq!(
            sim.advance(7, 2, Duration::from_secs(2), false).step_count,
            0
        );
        for _ in 0..3 {
            sim.advance(7, 2, Duration::ZERO, true);
        }
        assert_eq!(sim.cursors, [0; STYLES]);
        assert_eq!(sim.clock.tick, 3);
        requests
    };
    assert_eq!(run(10), run(40));
}

#[cfg(not(target_arch = "wasm32"))]
fn load_surface(queue: &RenderQueue, gpu: &GpuSimulation, chunk: IVec2, tile: u32) {
    let ring = chunk.rem_euclid(IVec2::splat(5));
    let stride = 2 + 64 * 64;
    let mut page = vec![tile; stride];
    page[0] = chunk.x as u32;
    page[1] = chunk.y as u32;
    let offset = (ring.y * 5 + ring.x) as u64 * stride as u64 * 4;
    let bytes: Vec<_> = page.into_iter().flat_map(u32::to_le_bytes).collect();
    queue.write_buffer(&gpu.sites.surface, offset, &bytes);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires native Vulkan compute; uses test-only GPU readback"]
fn gpu_impacts_classify_crossings_bound_overflow_and_clear_ripples() {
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
    let capacity = Capacity(16_384);
    assert!(capacity.supported(&device, &adapter));
    let mut gpu = GpuSimulation::new(&device, capacity, BufferUsages::COPY_SRC, false);
    load_surface(&queue, &gpu, IVec2::new(-1, 0), 1);
    load_surface(&queue, &gpu, IVec2::ZERO, 4 | (44 << 8) | (6 << 16));
    let texture = device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: RIPPLE_SIDE,
            height: RIPPLE_SIDE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: RIPPLE_FORMAT,
        usage: RIPPLE_USAGE,
        view_formats: &[],
    });
    let view = texture.create_view(&default());
    let bin = 159 * 16; // World cell (-1, 0).
    let first_rain = (8192 + 2 * 3072) * 64;
    let readback = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 152,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut frame = |tick, revision, drops: &[(f32, f32)]| {
        let mut particles = Vec::new();
        for &(x, height) in drops {
            // Rain slots are interleaved with fireflies.
            let mut words = [0.0f32; 32];
            words[0] = x;
            words[1] = 8.;
            words[4] = height;
            words[5] = -180.;
            words[7] = 1.;
            particles.extend(words.into_iter().flat_map(f32::to_le_bytes));
        }
        if !drops.is_empty() {
            queue.write_buffer(&gpu.state, first_rain, &particles);
        }
        let mut input = Input {
            step_count: 1,
            first_tick: tick,
            revision,
            region: Vec4::new(-8192., -8192., 8192., 8192.),
            ..default()
        };
        // Enables the impact dispatch; tick 59 avoids replacing our seeded slots.
        input.steps[0].rain = f32::MIN_POSITIVE;
        let mut encoder = device.wgpu_device().create_command_encoder(&default());
        gpu.encode(&device, &queue, &mut encoder, input, None, Some(&view));
        encoder.copy_buffer_to_buffer(&gpu.impacts, 0, &readback, 0, 104);
        encoder.copy_buffer_to_buffer(&gpu.ripples, bin, &readback, 104, 16);
        let splash = (8192 + 2 * (4096 - 256 + tick * 17 % 256)) as u64 * 64;
        encoder.copy_buffer_to_buffer(&gpu.state, splash + 16, &readback, 120, 32);
        let submission = queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(MapMode::Read, move |result| tx.send(result).unwrap());
        let timeout = Duration::from_secs(10);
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
        words
    };
    frame(58, 0, &[]);
    let hits = frame(59, 0, &[(-8., 1.), (16.5, 1.), (8., 45.), (5112., 1.)]);
    assert_eq!(&hits[..2], &[3, 0]);
    let mut materials: Vec<_> = hits[2..26]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|hit| {
            assert_eq!(hit[5], 59);
            (hit[3], f32::from_bits(hit[2]) as u32)
        })
        .collect();
    materials.sort_unstable();
    assert_eq!(materials, [(1, 0), (4, 0), (5, 44)]);
    assert_eq!(f32::from_bits(hits[26]), -8.);
    assert!(f32::from_bits(hits[28]) > 0.);
    assert_eq!(f32::from_bits(hits[36]), 3.);
    assert_eq!(frame(60, 0, &[])[0], 0);
    assert_eq!(&frame(61, 0, &[(-8., 1.); 520])[..2], &[520, 8]);
    let reset = frame(62, 1, &[]);
    assert_eq!(&reset[..2], &[0, 0]);
    assert_eq!(&reset[26..30], &[0; 4]);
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
    let capacity = Capacity(14);
    assert!(capacity.supported(&device, &adapter));
    let mut gpu = GpuSimulation::new(&device, capacity, BufferUsages::COPY_SRC, false);
    for y in -1..=0 {
        for x in -1..=0 {
            load_surface(&queue, &gpu, IVec2::new(x, y), 4);
        }
    }
    let mut records = Vec::new();
    for id in 1u32..=3 {
        records.extend((-135.0f32).to_le_bytes());
        records.extend(48.0f32.to_le_bytes());
        records.extend(u64::from(id).to_le_bytes());
        records.extend(44.0f32.to_le_bytes());
        records.extend(6.0f32.to_le_bytes());
    }
    queue.write_buffer(&gpu.sites.buffer, 0, &records);
    let bytes = capacity.bytes() + gpu.dropped.size();
    let readback = device.create_buffer(&BufferDescriptor {
        label: Some("test particle readback"),
        size: bytes,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut frame = |input: Input, capture: bool| {
        let mut encoder = device.wgpu_device().create_command_encoder(&default());
        gpu.encode(&device, &queue, &mut encoder, input, None, None);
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
        region: Vec4::new(-512., -512., 512., 512.),
        ..default()
    };
    let mut spawn = step(1);
    spawn.steps[0].emitters[0] = Spawn {
        count: 9,
        cursor: 6,
        sites: [UVec4::new(0, 1, 2, 0), UVec4::ZERO],
    };
    spawn.steps[0].emitters[1].count = 1;
    let born = frame(spawn, true);
    assert!(f32::from_bits(born[lifetime]) > 0.);
    let pollen = 7 * stride;
    let firefly = 8 * stride;
    let drop_slot = 13 * stride;
    assert!(f32::from_bits(born[pollen + lifetime]) > 0.);
    assert_eq!(born[firefly + lifetime], 0);
    assert_eq!(born[drop_slot + lifetime], 0);
    assert_ne!(born[seed], born[2 * stride + seed]);
    assert_ne!(born[seed], born[pollen + seed]);
    assert!((f32::from_bits(born[0]) + 135.).abs() <= 6.);
    assert!((28.5..=44.).contains(&f32::from_bits(born[4])));
    assert_eq!(&born[14 * stride..], &[0, 2, 0, 0, 0, 0]);
    assert_eq!(frame(step(0), true), born);

    spawn.steps[0].rain = 1.;
    spawn.steps[0].night = 0.75;
    spawn.steps[0].emitters[2].count = 1;
    let moved = frame(spawn, true);
    assert_ne!(&moved[..2], &born[..2]);
    assert_eq!(moved[seed], born[seed]);
    assert_eq!(&moved[14 * stride..], &[7, 4, 1, 0, 0, 0]);
    assert_eq!(f32::from_bits(moved[firefly + 15]), 0.75);
    assert_eq!(f32::from_bits(moved[firefly + 8]), -135.);
    assert!(f32::from_bits(moved[drop_slot + 5]) <= -150.);
    let falling = frame(step(4), true);
    assert!(f32::from_bits(falling[drop_slot + 4]) < f32::from_bits(moved[drop_slot + 4]));
    assert_eq!(falling[firefly + 15], 0);
    for _ in 0..13 {
        frame(step(4), false);
    }
    let grounded = frame(step(0), true);
    assert_eq!(grounded[drop_slot + lifetime], 0);
    assert!(f32::from_bits(grounded[drop_slot + 4]) <= 0.);
    for _ in 0..137 {
        frame(step(4), false);
    }
    let expired = frame(step(0), true);
    assert_eq!(expired[lifetime], 0);
    assert_eq!(expired[pollen + lifetime], 0);

    spawn.steps[0].emitters[0] = Spawn {
        count: 1,
        ..default()
    };
    spawn.first_tick = 217;
    let reused = frame(spawn, true);
    assert!(f32::from_bits(reused[lifetime]) > 0.);
    assert_ne!(reused[seed], born[seed]);
    let distant = frame(
        Input {
            region: Vec4::splat(2048.),
            ..step(1)
        },
        true,
    );
    assert_eq!(distant[lifetime], 0);
    assert!(f32::from_bits(frame(spawn, true)[lifetime]) > 0.);
    let regenerated = frame(
        Input {
            revision: 1,
            ..step(0)
        },
        true,
    );
    assert!(regenerated.iter().all(|&word| word == 0));
    let reset = frame(
        Input {
            seed: 7,
            ..default()
        },
        true,
    );
    assert!(reset.iter().all(|&word| word == 0));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires native Vulkan compute; uses test-only GPU readback"]
fn gpu_wind_is_coherent_bounded_and_stable_across_frame_grouping() {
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
    assert!(Field::supported(&device, &adapter));
    let capacity = Capacity(8);
    let readback = device.create_buffer(&BufferDescriptor {
        label: Some("test particle wind readback"),
        size: capacity.bytes(),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let clouds = Clouds::default();
    let run = |use_field, step_count, wind| {
        let mut gpu = GpuSimulation::new(&device, capacity, BufferUsages::COPY_SRC, use_field);
        for y in -1..=0 {
            for x in -1..=0 {
                load_surface(&queue, &gpu, IVec2::new(x, y), 4);
            }
        }
        let mut reset = device.wgpu_device().create_command_encoder(&default());
        gpu.encode(
            &device,
            &queue,
            &mut reset,
            Input {
                seed: 42,
                ..default()
            },
            None,
            None,
        );
        queue.submit([reset.finish()]);
        // Adjacent pairs across a signed coordinate boundary and the field edge.
        let particles: Vec<_> = [
            Vec2::new(-0.05, 19.0),
            Vec2::new(0.05, 19.0),
            Vec2::new(247.9, -31.0),
            Vec2::new(248.1, -31.0),
        ]
        .into_iter()
        .flat_map(|position| {
            let mut words = [0_f32; 16];
            words[0] = position.x;
            words[1] = position.y;
            words[4] = 1.;
            words[7] = 10.0;
            words.into_iter().flat_map(f32::to_le_bytes)
        })
        .collect();
        queue.write_buffer(&gpu.state, 0, &particles);
        let mut last = None;
        for first_tick in (118..130).step_by(step_count as usize) {
            let mut encoder = device.wgpu_device().create_command_encoder(&default());
            gpu.encode(
                &device,
                &queue,
                &mut encoder,
                Input {
                    seed: 42,
                    first_tick,
                    step_count,
                    wind,
                    region: Vec4::new(-512., -512., 512., 512.),
                    ..default()
                },
                None,
                None,
            );
            if first_tick + step_count == 130 {
                encoder.copy_buffer_to_buffer(&gpu.state, 0, &readback, 0, capacity.bytes());
            }
            last = Some(queue.submit([encoder.finish()]));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let slice = readback.slice(..);
        slice.map_async(MapMode::Read, move |result| tx.send(result).unwrap());
        let timeout = Duration::from_secs(10);
        device
            .poll(PollType::Wait {
                submission_index: last,
                timeout: Some(timeout),
            })
            .unwrap();
        rx.recv_timeout(timeout).unwrap().unwrap();
        let velocities: Vec<_> = slice.get_mapped_range().unwrap().as_chunks::<64>().0[..4]
            .iter()
            .map(|p| {
                (
                    Vec2::new(
                        f32::from_le_bytes(p[8..12].try_into().unwrap()),
                        f32::from_le_bytes(p[12..16].try_into().unwrap()),
                    ),
                    f32::from_le_bytes(p[20..24].try_into().unwrap()),
                )
            })
            .collect();
        readback.unmap();
        velocities
    };
    let wind = WindSettings::default().sample(&clouds);
    let direct = run(false, 1, wind);
    let field = run(true, 1, wind);
    for (mode, reference) in [(false, &direct), (true, &field)] {
        let grouped = run(mode, 4, wind);
        assert!(reference[0].0.distance(reference[1].0) < 0.1);
        assert!(reference[2].0.distance(reference[3].0) < 0.1);
        assert!(reference[0].0.distance(reference[2].0) > 0.1);
        for (&(v, _), (grouped, _)) in reference.iter().zip(grouped) {
            assert!(v.abs_diff_eq(grouped, 0.0001));
        }
    }
    for (&(a, _), &(b, _)) in direct.iter().zip(&field) {
        assert!(a.distance(b) < 0.6);
    }
    let mut settings = WindSettings {
        ground_scale: 1.0,
        altitude_gain: 1.5,
        gust: 1.0,
        ..default()
    };
    settings.effects[0] = super::super::wind::EffectWind {
        drag: 6.0,
        turbulence: 32.0,
        gravity: 32.0,
        terminal_speed: 2.0,
    };
    for (horizontal, vertical) in run(true, 4, settings.sample(&clouds)) {
        assert!(horizontal.length() <= 48.0);
        assert!(vertical.abs() <= 2.0);
    }
    let calm = run(false, 4, Wind::default());
    assert!(
        calm.iter()
            .all(|&(horizontal, vertical)| horizontal == Vec2::ZERO && vertical == 0.0)
    );
}
