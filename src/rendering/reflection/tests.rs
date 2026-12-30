use super::gpu::Tracer;
use super::*;
use crate::{
    lighting::TerrainMaterial,
    player::{Player, PlayerMaterial},
    rendering::WaterMaterial,
};

use bevy::render::{
    render_resource::*,
    renderer::initialize_renderer,
    settings::{Backends, RenderResources, WgpuSettings},
};

#[test]
fn lava_sources_follow_pool_coverage_and_leave_dungeon_gain_alone() {
    use crate::world::{Layer, generate_layer};
    let mut gains = Vec::new();
    for layer in [Layer::Lava, Layer::Dungeon] {
        let (chunk, _) = generate_layer(&default(), layer, -1, 0).unwrap();
        let shore = Shore::new(&chunk, IVec2::NEG_X);
        assert!(!shore.lava.is_empty());
        for (position, gain) in shore.lava_sources() {
            let tile = (position / 16.).floor().as_ivec2() + IVec2::X * SIDE;
            assert_eq!(chunk.tile(tile.x, tile.y).terrain, Terrain::Lava);
            if layer == Layer::Dungeon {
                assert_eq!(gain, 1.);
            } else {
                assert!((0.75..=1.5).contains(&gain));
                gains.push(gain);
            }
        }
    }
    assert!(gains.windows(2).any(|p| p[0] != p[1]));
}

#[test]
fn fallback_and_region_changes_control_texture_and_scene_lifetimes() {
    let mut app = App::new();
    app.init_resource::<Frame>()
        .init_resource::<WaterSettings>()
        .init_resource::<Time>()
        .init_resource::<FloorTarget>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<WaterMaterial>>()
        .init_resource::<Assets<TerrainMaterial>>()
        .init_resource::<Assets<PlayerMaterial>>()
        .add_systems(PostUpdate, update);
    let world = app.world_mut();
    world.resource_mut::<FloorTarget>().size = UVec2::new(534, 374);
    let camera = world
        .spawn((Transform::from_xyz(-1., 0., 0.), TerrainCamera))
        .id();
    let options = &mut world.resource_mut::<WaterSettings>().reflections;
    options.mode = Mode::Hardware;
    assert_eq!(options.effective(false), Mode::Environment);
    assert_eq!(options.effective(true), Mode::Hardware);
    app.update();
    assert!(app.world().resource::<Frame>().target.is_none());

    // Before the first task completes, the GPU still needs a valid dry mask.
    app.world_mut().resource_mut::<Frame>().supported = true;
    app.update();
    let empty = app.world().resource::<Frame>().clone();
    assert_eq!(empty.scene.mask, vec![0; 3200]);
    assert_eq!(empty.size, UVec2::new(264, 184));
    assert_eq!(empty.params.origin.x, -132);
    let mut shore = Shore {
        lamps: Vec::new(),
        lava: Vec::new(),
        chunk: IVec2::new(-1, 0),
        wet: [0; WORDS],
        objects: vec![Proxy {
            tile: IVec2::new(-1, 2),
            kind: Kind::Tree,
            edges: 0,
        }],
    };
    shore.wet[1] = 1 << 31;
    let id = app.world_mut().spawn(shore).id();
    app.update();
    let loaded = app.world().resource::<Frame>().clone();
    assert_eq!(loaded.scene.objects.len(), 1);
    assert_eq!(loaded.scene.mask[128 * 10 + 5], 1 << 31);
    assert_eq!(empty.target, loaded.target);

    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x = -54.;
    app.world_mut().resource_mut::<FloorTarget>().size.x += 2;
    app.update();
    let resized = app.world().resource::<Frame>();
    assert!(Arc::ptr_eq(&loaded.scene, &resized.scene));
    assert_ne!(loaded.target, resized.target);
    // Harvest replaces a component on the same entity. Invalidate both the
    // ray-query scene and shadow casters even when the camera stays still.
    let target = resized.target.clone();
    app.world_mut()
        .get_mut::<Shore>(id)
        .unwrap()
        .objects
        .clear();
    app.update();
    let edited = app.world().resource::<Frame>();
    assert!(!Arc::ptr_eq(&loaded.scene, &edited.scene));
    assert_eq!(edited.target, target);
    assert!(edited.scene.objects.is_empty());
    assert_eq!(loaded.scene.mask, edited.scene.mask);
    app.world_mut().despawn(id);
    app.update();
    assert!(app.world().resource::<Frame>().scene.objects.is_empty());
    app.world_mut()
        .resource_mut::<WaterSettings>()
        .reflections
        .mode = Mode::Off;
    app.update();
    assert!(app.world().resource::<Frame>().target.is_none());
}

#[test]
fn shadows_toggle_without_water_reflections() {
    let mut app = App::new();
    app.init_resource::<Frame>()
        .init_resource::<WaterSettings>()
        .init_resource::<Time>()
        .init_resource::<FloorTarget>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<WaterMaterial>>()
        .init_resource::<Assets<TerrainMaterial>>()
        .init_resource::<Assets<PlayerMaterial>>()
        .init_resource::<shadows::Settings>()
        .init_resource::<Sky>()
        .init_resource::<Lighting>()
        .add_systems(PostUpdate, update);
    let world = app.world_mut();
    world.resource_mut::<FloorTarget>().size = UVec2::new(534, 374);
    world.spawn((Transform::from_xyz(-1., 0., 0.), TerrainCamera));
    let player = world
        .spawn((
            Player::default(),
            Transform::from_xyz(-3., 9., 2.),
            bevy::mesh::MeshTag::default(),
            Visibility::Inherited,
        ))
        .id();
    app.update();
    let frame = app.world().resource::<Frame>();
    assert!(frame.target.is_none());
    assert_eq!(frame.shadows.mode, shadows::Mode::Projected);
    assert_eq!(frame.shadows.size, UVec2::new(526, 366));
    assert!(frame.shadows.target.is_some());
    assert_eq!(frame.shadows.params.player, Vec4::new(-3., 9., 7., 7.));
    let scene = frame.scene.clone();
    app.world_mut()
        .get_mut::<bevy::mesh::MeshTag>(player)
        .unwrap()
        .value = 19;
    app.update();
    let frame = app.world().resource::<Frame>();
    assert!(Arc::ptr_eq(&scene, &frame.scene));
    assert_eq!(
        frame.shadows.params.player.w,
        shadows::assets::player_mask(19) as f32
    );
    *app.world_mut().get_mut::<Visibility>(player).unwrap() = Visibility::Hidden;
    app.world_mut().resource_mut::<Frame>().supported = true;
    app.update();
    let frame = app.world().resource::<Frame>();
    assert_eq!(frame.shadows.mode, shadows::Mode::Projected);
    assert_eq!(frame.shadows.size, UVec2::new(526, 366));
    assert!(Arc::ptr_eq(&scene, &frame.scene));
    assert_eq!(frame.shadows.params.player, Vec4::ZERO);
    app.world_mut().resource_mut::<shadows::Settings>().mode = shadows::Mode::Off;
    app.update();
    let frame = app.world().resource::<Frame>();
    assert!(frame.shadows.target.is_none());
    assert!(frame.scene.mask.is_empty());
    app.world_mut().resource_mut::<shadows::Settings>().mode = shadows::Mode::Projected;
    app.update();
    assert!(app.world().resource::<Frame>().shadows.target.is_some());
    app.world_mut()
        .resource_mut::<WaterSettings>()
        .reflections
        .mode = Mode::Hardware;
    app.world_mut().resource_mut::<shadows::Settings>().mode = shadows::Mode::Off;
    app.update();
    let frame = app.world().resource::<Frame>();
    assert!(frame.target.is_some());
    assert!(frame.shadows.target.is_none());
    assert!(!frame.scene.mask.is_empty());
}

#[test]
fn worker_mask_matches_terrain_at_negative_coordinates() {
    let chunk = crate::world::generate(&default(), -1, -1).unwrap();
    let shore = Shore::new(&chunk, IVec2::NEG_ONE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let index = (y * SIDE + x) as usize;
            assert_eq!(
                shore.wet[index / 32] & (1 << (index % 32)) != 0,
                matches!(
                    chunk.tile(x, y).terrain,
                    Terrain::DeepWater | Terrain::ShallowWater
                )
            );
        }
    }
    assert!(!shore.objects.is_empty());
    for proxy in shore.objects {
        assert!(proxy.tile.max_element() < 0);
        let p = proxy.tile + SIDE;
        assert!(!matches!(
            chunk.tile(p.x, p.y).terrain,
            Terrain::DeepWater | Terrain::ShallowWater
        ));
    }
}

#[test]
fn exposed_rock_edges_use_neighbors_across_chunk_boundaries() {
    let mut boundaries = 0;
    for x in [6, 7, 8] {
        let chunk = crate::world::generate(&default(), x, 7).unwrap();
        let shore = Shore::new(&chunk, IVec2::new(x, 7));
        for proxy in shore.objects {
            if !matches!(proxy.kind, Kind::Rock | Kind::Ridge) {
                continue;
            }
            let p = proxy.tile - IVec2::new(x, 7) * SIDE;
            if p.x == 0 || p.x == SIDE - 1 {
                boundaries += 1;
            }
            for (i, offset) in [IVec2::NEG_X, IVec2::X, IVec2::NEG_Y, IVec2::Y]
                .into_iter()
                .enumerate()
            {
                let q = p + offset;
                assert_eq!(
                    proxy.edges & (1 << i) != 0,
                    chunk.tile(q.x, q.y).terrain != Terrain::Rock
                );
            }
            assert_eq!(proxy.kind == Kind::Rock, proxy.edges == 15);
        }
    }
    assert!(boundaries > 0);
}

#[test]
#[ignore = "requires native Vulkan ray queries"]
fn offscreen_tree_moves_and_disappears() {
    let RenderResources(device, queue, ..) = bevy::tasks::block_on(initialize_renderer(
        Backends::VULKAN,
        None,
        &WgpuSettings::default(),
    ));
    assert!(
        device
            .features()
            .contains(WgpuFeatures::EXPERIMENTAL_RAY_QUERY)
    );
    let raw = device.wgpu_device();
    let size = Extent3d {
        width: 8,
        height: 8,
        depth_or_array_layers: 1,
    };
    let texture = raw.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba16Float,
        usage: TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&default());
    let mut encoder = raw.create_command_encoder(&default());
    let mut tracer = Tracer::new(&device, &mut encoder);
    queue.submit([encoder.finish()]);
    let mut capture = |x: Option<i32>, angle: f32| {
        let scene = Arc::new(Scene {
            objects: x
                .map(|x| Proxy {
                    tile: IVec2::new(x, 2),
                    kind: Kind::Tree,
                    edges: 0,
                })
                .into_iter()
                .collect(),
            mask: vec![u32::MAX; 3200],
        });
        let params = Params {
            origin: IVec4::new(4, 0, 0, 0),
            view: Vec3::new(angle, 1., -0.6).normalize().extend(256.),
            ..default()
        };
        let mut encoder = raw.create_command_encoder(&default());
        tracer.prepare(&device, &mut encoder, &scene);
        tracer.trace(
            &device,
            &queue,
            &mut encoder,
            &params,
            &view,
            UVec2::splat(8),
        );
        // The high byte of the positive f16 distance is nonzero on hits.
        read_patch::<8>(&device, &queue, encoder, texture.as_image_copy(), 7)
    };
    let a = capture(Some(0), 0.);
    let b = capture(Some(1), 0.);
    // The patch spans X = 8..24, so the texture wraps from column 7 to 0.
    assert!(a[4] > 0 && a[3] == 0 && b[4] == 0 && b[3] > 0);
    assert_ne!(a, capture(Some(0), 0.3));
    assert_eq!(capture(None, 0.), vec![0; 64]);
}

fn read_patch<const TEXEL_BYTES: usize>(
    device: &RenderDevice,
    queue: &bevy::render::renderer::RenderQueue,
    mut encoder: CommandEncoder,
    texture: TexelCopyTextureInfo<'_>,
    channel: usize,
) -> Vec<u8> {
    let buffer = device.wgpu_device().create_buffer(&BufferDescriptor {
        label: None,
        size: 2048,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture,
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        Extent3d {
            width: 8,
            height: 8,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(MapMode::Read, |r| r.unwrap());
    device
        .poll(PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        })
        .unwrap();
    let data = slice.get_mapped_range().unwrap();
    data.as_chunks::<256>()
        .0
        .iter()
        .flat_map(|row| {
            row[..8 * TEXEL_BYTES]
                .as_chunks::<TEXEL_BYTES>()
                .0
                .iter()
                .map(move |p| p[channel])
        })
        .collect::<Vec<_>>()
}

#[test]
#[ignore = "requires native Vulkan ray queries"]
fn offscreen_shadow_occludes_land_only_toward_the_light() {
    let RenderResources(device, queue, ..) = bevy::tasks::block_on(initialize_renderer(
        Backends::VULKAN,
        None,
        &WgpuSettings::default(),
    ));
    let raw = device.wgpu_device();
    let texture = raw.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: 8,
            height: 8,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::STORAGE_BINDING
            | TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let output = texture.create_view(&default());
    let scene = Arc::new(Scene {
        objects: vec![Proxy {
            tile: IVec2::ONE,
            kind: Kind::Tree,
            edges: 0,
        }],
        mask: vec![0; 3200], // All receivers are dry.
    });
    let mut pass = shadows::gpu::Pass::new(&device, &queue);
    let mut capture = |mode, x: f32, channel| {
        let mut frame = shadows::Frame::default();
        frame.update(
            &mut default(),
            shadows::Settings { mode, ..default() },
            (&Sky::default(), true),
            (UVec2::splat(8), IVec2::new(12, 17)),
        );
        frame.params.sun = Vec3::new(x, 0., 1.).normalize().extend(1.);
        frame.params.moon = Vec4::ZERO;
        let mut encoder = raw.create_command_encoder(&default());
        pass.draw(&device, &queue, &mut encoder, &frame, &output, &scene);
        read_patch::<4>(&device, &queue, encoder, texture.as_image_copy(), channel)
    };
    let mode = shadows::Mode::Projected;
    let east = capture(mode, 1., 0);
    assert!(east.iter().any(|v| *v > 128));
    assert_eq!(capture(mode, -1., 0), vec![0; 64]);
    assert_eq!(capture(mode, 1., 1), vec![0; 64]);

    // Compare all packed air slices to a 1/8-pixel march toward a flat,
    // opaque ridge. Respect the same artistic limit on the cast distance.
    let ridge = Arc::new(Scene {
        objects: vec![Proxy {
            tile: IVec2::new(-1, 0),
            kind: Kind::Ridge,
            edges: 15,
        }],
        mask: vec![],
    });
    let mut slab = shadows::Frame::default();
    slab.update(
        &mut default(),
        default(),
        (&Sky::default(), true),
        (UVec2::splat(8), IVec2::new(-24, 8)),
    );
    slab.params.sun = Vec3::new(1., 0., 1.).normalize().extend(1.);
    slab.params.moon = Vec4::ZERO;
    slab.params.scattering = 1;
    let shape = slab.params.shapes[Kind::Ridge as usize].pivot_height;
    let length = shape.w * (shape.z / shape.w).tanh();
    let mut encoder = raw.create_command_encoder(&default());
    pass.draw(&device, &queue, &mut encoder, &slab, &output, &ridge);
    let slices = read_patch::<4>(&device, &queue, encoder, texture.as_image_copy(), 3);
    let mut blocked = 0;
    for (i, value) in slices.into_iter().enumerate() {
        let (x, y) = (i % 8, 7 - i / 8);
        let height = 2. + 4. * ((x % 2) + 2 * (y % 2)) as f32;
        let distance = 12. - ((x & !1) as f32 + 1.);
        let hit = (0..=128).any(|step| {
            let d = step as f32 / 8.;
            d >= distance && height + d * shape.z / length <= shape.z
        });
        assert_eq!(value > 0, hit, "height={height} distance={distance}");
        blocked += usize::from(hit);
    }
    assert!((1..64).contains(&blocked));

    // Center an 8×8 receiver patch on each pivot. Crossing the zenith
    // or losing both direct lights must never move ambient contact.
    for kind in [
        Kind::Tree,
        Kind::Birch,
        Kind::Spruce,
        Kind::Cactus,
        Kind::Fern,
        Kind::Rock,
        Kind::Ridge,
    ] {
        let settings = shadows::Settings::default();
        let pivot = settings.definitions[kind as usize].pivot;
        let tile = IVec2::new(-65, -1);
        let anchor = tile * 16
            + Vec2::new(pivot.x * 16., 16. - pivot.y * 16.)
                .floor()
                .as_ivec2();
        let center = if kind == Kind::Ridge {
            anchor + IVec2::X * 8
        } else {
            anchor
        };
        let casters = Arc::new(Scene {
            objects: vec![Proxy {
                tile,
                kind,
                edges: 2,
            }],
            mask: vec![],
        });
        let mut frame = shadows::Frame::default();
        frame.update(
            &mut default(),
            settings,
            (&Sky::default(), true),
            (UVec2::splat(8), center),
        );
        let mut sample = |sun: Vec4, channel| {
            frame.params.sun = sun;
            frame.params.moon = Vec4::ZERO;
            let mut encoder = raw.create_command_encoder(&default());
            pass.draw(&device, &queue, &mut encoder, &frame, &output, &casters);
            read_patch::<4>(&device, &queue, encoder, texture.as_image_copy(), channel)
        };
        let night = sample(Vec4::ZERO, 2);
        assert!(night[3 * 8 + 4] > 0, "{kind:?}");
        for x in [-8., -1., 0., 1., 8.] {
            let sun = Vec3::new(x, 0., 1.).normalize().extend(1.);
            assert_eq!(night, sample(sun, 2));
            if kind != Kind::Ridge || x < 0. {
                assert!(sample(sun, 0)[3 * 8 + 4] > 0, "{kind:?} {x}");
            }
        }
        if !matches!(kind, Kind::Tree | Kind::Birch | Kind::Cactus | Kind::Rock) {
            continue;
        }
        // Compare raw projection at the same support pixel with all ambient
        // terms off. The shifted view straddles the negative tile boundary.
        for (offset, transmission) in [(IVec2::ZERO, 1.), (IVec2::new(2, -1), 0.35)] {
            frame.update(
                &mut default(),
                shadows::Settings {
                    contact: 0.,
                    proximity: 0.,
                    ..settings
                },
                (&Sky::default(), true),
                (UVec2::splat(8), center + offset),
            );
            let index = ((3 + offset.y) * 8 + 4 - offset.x) as usize;
            for degrees in [3_f32, 10., 30., 60., 89.] {
                let (z, horizontal) = degrees.to_radians().sin_cos();
                for angle in 0..360 {
                    let xy = Vec2::from_angle((angle as f32).to_radians()) * horizontal;
                    frame.params.sun = xy.extend(z).extend(transmission);
                    frame.params.moon = Vec4::ZERO;
                    let mut encoder = raw.create_command_encoder(&default());
                    pass.draw(&device, &queue, &mut encoder, &frame, &output, &casters);
                    let patch =
                        read_patch::<4>(&device, &queue, encoder, texture.as_image_copy(), 0);
                    assert!(
                        patch[index] > 0,
                        "detached {kind:?} el={degrees} az={angle}, offset={offset}"
                    );
                    if kind != Kind::Rock && degrees <= 60. {
                        // The upright silhouette must cover two pixels down-light
                        // and leave the opposite point clear, including axis crossings.
                        let delta = (xy.normalize() * 2.).round().as_ivec2();
                        let step = delta.x - 8 * delta.y;
                        assert!(
                            patch[(index as i32 - step) as usize] > 0,
                            "missing projection {kind:?} el={degrees} az={angle}"
                        );
                        assert_eq!(
                            patch[(index as i32 + step) as usize],
                            0,
                            "reversed projection {kind:?} el={degrees} az={angle}"
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn built_doors_block_light_only_when_closed_and_lamps_rebase() {
    use crate::world::Structure::*;
    let mut chunk = crate::world::generate(&default(), -1, 0).unwrap();
    for x in 0..2 {
        chunk.clear_resource(x, 0);
    }
    chunk.set_structure(0, 0, Some(Lantern), true);
    for door in [Door, OpenDoor] {
        chunk.set_structure(1, 0, Some(door), true);
        let mut shore = Shore::new(&chunk, IVec2::NEG_X);
        let pos = Vec2::new(-1016., 8.);
        assert_eq!(shore.lamps().next(), Some((pos, true)));
        assert_eq!(
            shore
                .local_blockers()
                .any(|(_, p)| p.xy() == pos + Vec2::X * 16.),
            door == Door
        );
        shore.shift(IVec2::NEG_X);
        assert_eq!(shore.lamps().next(), Some((Vec2::splat(8.), true)));
    }
}
