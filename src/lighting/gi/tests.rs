use super::*;
use crate::{lighting::TerrainMaterial, player::PlayerMaterial, rendering::WaterMaterial};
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
                // One-cell cactus, with a short arm on either side.
                (72, 79..=86) | (71..=73, 82) => [0.1, 0.54, 0.16, 1.],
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
    assert!(integrate(&scene, IVec2::new(58, 67), 256, 32.).x > 0.08);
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
    if let Some(path) = std::env::var_os("ENVIRONMENT_CAPTURE_DIR") {
        let dir = std::path::Path::new(&path);
        std::fs::create_dir_all(dir).unwrap();
        for (name, tag) in [("emission", 2.), ("reflectance", 1.), ("occupancy", 0.)] {
            let field = image::RgbImage::from_fn(128, 128, |x, y| {
                let [r, g, b, material] = scene[(x + y * 128) as usize];
                let rgb = if tag == 0. {
                    [f32::from(material != 0.); 3]
                } else if tag == material {
                    [r, g, b]
                } else {
                    [0.; 3]
                };
                image::Rgb(rgb.map(|v| (v * 255.).round() as u8))
            });
            field.save(dir.join(format!("gi-{name}.png"))).unwrap();
        }
    }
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
                assert!(read(58, 67).x > read(61, 55).x);
            } else {
                assert!(read(41, 69).y > 0.001);
            }
        }
    }
}

#[test]
fn transport_skips_fireflies_and_invalidates_moved_or_disabled_cores() {
    let mut field = local::Field::default();
    field.data[0] = Vec4::new(2., 4., 0., 0.);
    for (i, radius) in [1., 2.].into_iter().enumerate() {
        let base = 1 + i * local::STRIDE;
        field.data[base] = Vec4::new(-24., 4., 0., 0.);
        field.data[base + 1] = Vec4::ONE;
        field.data[base + 2].x = radius;
    }
    let mut app = App::new();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<TerrainMaterial>>()
        .init_resource::<Assets<WaterMaterial>>()
        .init_resource::<Assets<PlayerMaterial>>()
        .init_resource::<FloorTarget>()
        .insert_resource(Frame {
            supported: true,
            ..default()
        })
        .insert_resource(Settings {
            mode: 2,
            ..default()
        })
        .insert_resource(field)
        .add_systems(Update, prepare);
    app.world_mut().spawn((TerrainCamera, Transform::default()));
    app.world_mut().resource_mut::<FloorTarget>().size = UVec2::splat(128);
    let scene = |app: &mut App| {
        app.update();
        app.world().resource::<Frame>().scene.clone()
    };
    let night = scene(&mut app);
    assert!(night.contains(&[4., 4., 4., 2.]));
    app.world_mut().resource_mut::<local::Field>().data[1].x += 1.;
    assert!(Arc::ptr_eq(&night, &scene(&mut app)));
    app.world_mut().resource_mut::<local::Field>().data[1 + local::STRIDE].x += 32.;
    let moved = scene(&mut app);
    assert_ne!(night, moved);
    app.world_mut().resource_mut::<local::Field>().data[0].y = 0.;
    let day = scene(&mut app);
    assert!(day.iter().all(|s| s[3] == 0.));

    let chunk = crate::world::generate(&default(), 0, 0).unwrap();
    let entity = app.world_mut().spawn(Shore::new(&chunk, IVec2::ZERO)).id();
    let occupied = scene(&mut app);
    assert!(occupied.iter().any(|s| s[3] == 1.));
    app.world_mut().despawn(entity);
    assert_eq!(day, scene(&mut app));
    app.world_mut().resource_mut::<Settings>().mode = 0;
    assert!(scene(&mut app).is_empty());
    assert!(app.world().resource::<Frame>().target.is_none());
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
