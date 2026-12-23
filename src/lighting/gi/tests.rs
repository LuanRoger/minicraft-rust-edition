use super::*;
use bevy::render::{
    renderer::initialize_renderer,
    settings::{Backends, RenderResources, WgpuSettings},
};

fn reference_scene() -> Vec<[f32; 4]> {
    let mut scene = vec![[0.; 4]; 128 * 128];
    for y in 0..128 {
        for x in 0..128 {
            scene[y * 128 + x] = match (x, y) {
                (38..=44, 59..=65) => [4., 0.65, 0.16, 2.],
                (79..=85, 82..=88) => [0.1, 1.4, 4., 2.],
                (53..=55, 42..=63 | 68..=88) => [0., 0., 0., 1.],
                (30..=58, 72..=74) => [0.08, 0.82, 0.18, 1.],
                (70..=94, 68..=70) => [0.75, 0.18, 0.1, 1.],
                _ => [0.; 4],
            };
        }
    }
    scene
}

// Independent full-range DDA, with no probe interpolation or cascade splits.
fn integrate(scene: &[[f32; 4]], q: IVec2, directions: usize, range: f32) -> Vec4 {
    let mut sum = Vec4::ZERO;
    for i in 0..directions {
        let ray = Vec2::from_angle(std::f32::consts::TAU * (i as f32 + 0.5) / directions as f32);
        let step = ray.signum().as_ivec2();
        let stride = ray.abs().recip();
        let mut next = stride * 0.5;
        let mut cell = q;
        let mut value = Vec4::W;
        while next.min_element() < range {
            let axis = usize::from(next.x >= next.y);
            cell[axis] += step[axis];
            next[axis] += stride[axis];
            if cell.min_element() < 0 || cell.max_element() >= 128 {
                break;
            }
            let m = Vec4::from_array(scene[(cell.y * 128 + cell.x) as usize]);
            if m.w > 0. {
                value = if m.w == 2. {
                    m.truncate().extend(0.)
                } else {
                    Vec4::ZERO
                };
                break;
            }
        }
        sum += value;
    }
    sum / directions as f32
}

fn diffuse_source(scene: &[[f32; 4]]) -> Vec<[f32; 4]> {
    scene
        .iter()
        .enumerate()
        .map(|(i, &m)| {
            let material = Vec4::from_array(m);
            if m[3] == 1. && material.truncate() != Vec3::ZERO {
                let q = IVec2::new((i % 128) as i32, (i / 128) as i32);
                let incoming = integrate(scene, q, 256, 32.);
                (material * incoming).truncate().extend(2.).to_array()
            } else {
                [0., 0., 0., m[3].min(1.)]
            }
        })
        .collect()
}

#[test]
fn reference_blocks_direct_light_and_reflects_color() {
    let scene = reference_scene();
    let receiver = IVec2::new(61, 55);
    assert_eq!(integrate(&scene, receiver, 256, 32.).x, 0.);
    assert!(integrate(&scene, IVec2::new(48, 61), 256, 32.).x > 0.3);
    let bounced = integrate(&diffuse_source(&scene), IVec2::new(41, 69), 256, 32.);
    assert!(bounced.y > bounced.x && bounced.y > 0.001, "{bounced}");
}

#[test]
#[ignore = "requires native Vulkan compute"]
fn compare_cascades_to_reference() {
    let RenderResources(device, queue, ..) = bevy::tasks::block_on(initialize_renderer(
        Backends::VULKAN,
        None,
        &WgpuSettings::default(),
    ));
    let raw = device.wgpu_device();
    let size = UVec2::splat(128);
    let texture = raw.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: 128,
            height: 128,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba16Float,
        usage: TextureUsages::STORAGE_BINDING,
        view_formats: &[],
    });
    let output = texture.create_view(&default());
    let scene = Arc::new(reference_scene());
    let bounce = diffuse_source(&scene);
    for directions in [4, 8] {
        let mut gpu = gpu::Cascades::new(&device, (size, directions));
        for mode in [1, 2] {
            let frame = Frame {
                size,
                scene: scene.clone(),
                settings: Settings {
                    directions,
                    mode,
                    ..default()
                },
                ..default()
            };
            let mut encoder = raw.create_command_encoder(&default());
            gpu.run(&device, &queue, &mut encoder, &frame, &output, None);
            let bytes = gpu.finest().size();
            let readback = raw.create_buffer(&BufferDescriptor {
                label: None,
                size: bytes,
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            encoder.copy_buffer_to_buffer(gpu.finest(), 0, &readback, 0, bytes);
            queue.submit([encoder.finish()]);
            let slice = readback.slice(..);
            slice.map_async(MapMode::Read, |r| r.unwrap());
            device
                .poll(PollType::Wait {
                    submission_index: None,
                    timeout: Some(std::time::Duration::from_secs(15)),
                })
                .unwrap();
            let data = slice.get_mapped_range().unwrap();
            let read = |x: usize, y: usize| {
                let mut sum = Vec4::ZERO;
                for d in 0..directions as usize {
                    let start = ((y * 128 + x) * directions as usize + d) * 16;
                    sum += Vec4::from_array(std::array::from_fn(|i| {
                        f32::from_ne_bytes(
                            data[start + 4 * i..start + 4 * i + 4].try_into().unwrap(),
                        )
                    }));
                }
                sum / directions as f32
            };
            let mut error = Vec4::ZERO;
            let mut n = 0;
            for y in (36..100).step_by(2) {
                for x in (16..112).step_by(2) {
                    if scene[y * 128 + x][3] != 0. {
                        continue;
                    }
                    let expected = integrate(
                        if mode == 1 { &scene } else { &bounce },
                        IVec2::new(x as i32, y as i32),
                        256,
                        32.,
                    );
                    let result = read(x, y);
                    assert!(result.is_finite() && result.min_element() >= 0. && result.w <= 1.);
                    error += (result - expected).abs();
                    n += 1;
                }
            }
            error /= n as f32;
            println!(
                "directions={directions} mode={mode} n={n} MAE={error} blocked={} lit={} reflector={}",
                read(61, 55),
                read(48, 61),
                read(41, 69)
            );
            assert!(error.truncate().max_element() < if mode == 1 { 0.06 } else { 0.01 });
            if mode == 1 {
                assert!(read(48, 61).x > 0.25 && read(61, 55).x < 0.1);
            } else {
                assert!(read(41, 69).y > 0.001);
            }
        }
    }
}
#[test]
fn domain_respects_support_margin_alignment_and_cap() {
    let mut settings = Settings::default();
    let viewport = UVec2::new(641, 4096);
    assert_eq!(domain_size(&settings, true, viewport), UVec2::ZERO);
    settings.mode = 2;
    assert_eq!(domain_size(&settings, false, viewport), UVec2::ZERO);
    assert_eq!(domain_size(&settings, true, viewport), UVec2::new(320, 768));
}
