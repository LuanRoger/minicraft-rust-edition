use crate::{lighting::gi::benchmark::*, rendering, world};
use bevy::{
    prelude::*,
    render::{
        render_resource::*,
        renderer::initialize_renderer,
        settings::{Backends, RenderResources, WgpuSettings},
    },
};
use std::{hint::black_box, time::Instant};

pub(super) fn chunk_fixture(
    settings: &world::Settings,
) -> (impl Fn() -> Image + '_, impl Fn() -> Image + '_) {
    let (chunk, neighbor) = world::generate_with_neighbors(settings, 0, 0).unwrap();
    let chunk = std::rc::Rc::new(chunk);
    let water_chunk = chunk.clone();
    (
        move || rendering::tile_image(&chunk, false),
        move || {
            rendering::water_image(&water_chunk, settings.thresholds[1], &neighbor)
                .expect("benchmark requires a wet chunk")
        },
    )
}

fn time<T>(label: &str, bytes: usize, mut workload: impl FnMut() -> T) {
    const WARMUP: usize = 10;
    const SAMPLES: usize = 60;
    for _ in 0..WARMUP {
        black_box(workload());
    }
    let mut samples = [0.; SAMPLES];
    for sample in &mut samples {
        let start = Instant::now();
        let result = black_box(workload());
        *sample = start.elapsed().as_secs_f64() * 1e6;
        drop(result);
    }
    samples.sort_unstable_by(f64::total_cmp);
    let median = (samples[SAMPLES / 2 - 1] + samples[SAMPLES / 2]) / 2.;
    let p95 = samples[(95 * SAMPLES).div_ceil(100) - 1];
    println!("{label:<32} {bytes:>10} B {median:>9.2} / {p95:>9.2} µs (median / p95)");
}

#[test]
#[ignore = "opt-in release construction benchmark"]
fn construction_cpu() {
    use world::{SIDE, Structure};
    let mut stream = crate::Stream::default();
    let mut chunk = world::generate(&default(), 0, 0).unwrap();
    let mut built = 0;
    let mut pos = IVec2::ZERO;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let t = chunk.tile(x, y);
            if !matches!(t.terrain, world::Terrain::Grass | world::Terrain::Sand)
                || t.feature.is_some()
            {
                continue;
            }
            if pos == IVec2::ZERO && x > 0 && x < SIDE - 1 && y > 0 && y < SIDE - 1 {
                pos = IVec2::new(x, y);
                continue;
            }
            let kind = match built % 32 {
                0 => Structure::Lantern,
                1..=3 => Structure::Chest,
                4..=13 => Structure::Wall,
                _ => Structure::Floor,
            };
            chunk.set_structure(x, y, Some(kind), false);
            built += 1;
        }
    }
    println!("builds={built} at {pos}");
    stream
        .loaded
        .insert(IVec2::ZERO, (Entity::PLACEHOLDER, chunk));
    time("place + remove journal", 0, || {
        stream.build(pos, Some(Structure::Fence));
        stream.build(pos, None);
    });
    let chunk = &stream.loaded[&IVec2::ZERO].1;
    time("dense tiles + shore + sites", 131072, || {
        let image = rendering::tile_image(chunk, false);
        let shore = rendering::reflection::Shore::new(chunk, IVec2::ZERO);
        let sites =
            rendering::Sites::new(chunk, IVec2::ZERO, 42, 0).with_occluders(IVec2::ZERO, &image);
        (image, shore, sites)
    });
}

#[test]
#[ignore = "opt-in release rendering benchmark"]
fn rendering_cpu_baseline() {
    let settings = world::Settings::default();
    let mut chunk = world::generate(&settings, 0, 0).unwrap();
    assert!(chunk.clear_resource(2, 1));
    time("edited tiles + shore + sites", 131072, || {
        let image = rendering::tile_image(&chunk, false);
        let shore = rendering::reflection::Shore::new(&chunk, IVec2::ZERO);
        let sites = rendering::Sites::new(&chunk, IVec2::ZERO, settings.seed, 1)
            .with_occluders(IVec2::ZERO, &image);
        (image, shore, sites)
    });
    let (tiles, water) = chunk_fixture(&settings);
    time("chunk tiles", tiles().data.unwrap().len(), tiles);
    time("chunk water + shore", water().data.unwrap().len(), water);

    let mut snapshot = snapshot_fixture();
    for size in DOMAINS {
        let scene = snapshot(size);
        let bytes = std::mem::size_of_val(scene.as_slice());
        time(&format!("GI snapshot {size}"), bytes, || snapshot(size));
        time(&format!("GI serialization {size}"), bytes, || {
            scene_bytes(black_box(&scene))
        });
    }
}

#[test]
#[ignore = "opt-in release rendering benchmark; requires native Vulkan"]
fn rendering_upload_baseline() {
    let RenderResources(device, queue, ..) = bevy::tasks::block_on(initialize_renderer(
        Backends::VULKAN,
        None,
        &WgpuSettings::default(),
    ));
    let sync = || {
        let submission = queue.submit([]);
        device
            .poll(PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .unwrap();
    };
    let settings = world::Settings::default();
    let (tiles, water) = chunk_fixture(&settings);
    let (tiles, water) = (tiles(), water());
    for (label, image) in [("tiles", &tiles), ("water", &water)] {
        let data = image.data.as_deref().unwrap();
        time(
            &format!("chunk {label} create + upload"),
            data.len(),
            || {
                let texture = device.create_texture_with_data(
                    &queue,
                    &image.texture_descriptor,
                    image.data_order,
                    black_box(data),
                );
                sync();
                texture
            },
        );
    }

    let mut snapshot = snapshot_fixture();
    time("empty submit + wait", 0, sync);
    for size in DOMAINS {
        let bytes = scene_bytes(&snapshot(size));
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("benchmark GI material buffer"),
            size: bytes.len() as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        time(&format!("GI buffer upload {size}"), bytes.len(), || {
            queue.write_buffer(&buffer, 0, black_box(&bytes));
            sync();
        });
    }
}
