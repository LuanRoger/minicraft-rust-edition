use super::*;
use bevy::render::{
    renderer::initialize_renderer,
    settings::{Backends, RenderResources, WgpuSettings},
};

#[test]
fn fallback_and_region_changes_control_texture_and_scene_lifetimes() {
    let mut app = App::new();
    app.init_resource::<Frame>()
        .init_resource::<WaterSettings>()
        .init_resource::<Time>()
        .init_resource::<FloorTarget>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<WaterMaterial>>()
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
        chunk: IVec2::new(-1, 0),
        wet: [0; WORDS],
        objects: vec![Proxy {
            tile: IVec2::new(-1, 2),
            kind: Kind::Tree,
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
    app.world_mut()
        .resource_mut::<WaterSettings>()
        .reflections
        .divisor = 4;
    app.update();
    let resized = app.world().resource::<Frame>();
    assert!(Arc::ptr_eq(&loaded.scene, &resized.scene));
    assert_ne!(loaded.target, resized.target);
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
        width: 16,
        height: 16,
        depth_or_array_layers: 1,
    };
    let texture = raw.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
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
                })
                .into_iter()
                .collect(),
            mask: vec![u32::MAX; 3200],
        });
        let params = Params {
            origin: IVec4::new(8, 0, 0, 0),
            motion: Vec4::W,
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
            UVec2::splat(16),
        );
        let buffer = raw.create_buffer(&BufferDescriptor {
            label: None,
            size: 4096,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            size,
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
            .flat_map(|row| row[..64].as_chunks::<4>().0.iter().map(|p| p[3]))
            .collect::<Vec<_>>()
    };
    let a = capture(Some(0), 0.);
    let b = capture(Some(1), 0.);
    // The patch spans X = 8..24, so the texture wraps from column 15 to 0.
    assert!(a[8] > 0 && a[7] == 0 && b[8] == 0 && b[7] > 0);
    assert_ne!(a, capture(Some(0), 0.3));
    assert_eq!(capture(None, 0.), vec![0; 256]);
}
