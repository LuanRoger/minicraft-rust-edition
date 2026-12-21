use super::*;
use bevy::sprite_render::{MeshMaterial2d, TilemapChunkMaterial};
use std::time::{Duration, Instant};

fn update_until(app: &mut App, done: impl Fn(&Stream) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.update();
        let stream = app.world().resource::<Stream>();
        assert!(stream.pending.len() <= MAX_PENDING);
        assert!(stream.loaded.len() + stream.pending.len() <= CAPACITY);
        if done(stream) {
            return;
        }
        assert!(Instant::now() < deadline, "chunk streaming did not settle");
        // Give the chunk workers time to finish before checking again.
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn crossing_zero_unloads_chunks_and_regeneration_rejects_old_results() {
    // Run the real streaming systems without a GPU or window.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<TilemapChunkMaterial>>()
        .init_resource::<WorldConfig>()
        .init_resource::<Stream>()
        .add_systems(Startup, rendering::load_tileset)
        .add_systems(Update, stream_chunks);
    let camera = app.world_mut().spawn(Camera2d).id();

    update_until(&mut app, |stream| stream.loaded.len() == CAPACITY);
    let retired = app.world().resource::<Stream>().loaded[&IVec2::new(2, 0)].0;
    // A camera move within this chunk must leave the settled region untouched.
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x = 20.0;
    app.update();
    let settled = app.world().resource::<Stream>();
    assert_eq!(settled.generated, CAPACITY as u64);
    assert_eq!(settled.loaded.len(), CAPACITY);
    assert!(settled.pending.is_empty());
    assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 1);

    // One pixel west of zero belongs to chunk -1, not chunk 0.
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x = -1.0;
    app.update();
    assert!(app.world().get_entity(retired).is_err());
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.loaded.len(), 20);
    assert_eq!(stream.pending.len(), MAX_PENDING);
    assert!(stream.pending.keys().all(|p| p.x == -3));
    let generated_before = stream.generated;
    let previous_entities: Vec<_> = stream.loaded.values().map(|(entity, _)| *entity).collect();

    // Let old tasks finish without running the system that would apply them.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !stream.pending.values().all(Task::is_finished) {
        assert!(Instant::now() < deadline, "old chunk tasks did not finish");
        std::thread::sleep(Duration::from_millis(1));
    }
    let settings = world::Settings {
        seed: -73,
        vegetation: 0.0,
        ..default()
    };
    *app.world_mut().resource_mut::<WorldConfig>() = WorldConfig {
        settings,
        elevation_view: true,
    };
    app.update();
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.generated, generated_before);
    assert!(stream.loaded.is_empty());
    assert!(
        previous_entities
            .iter()
            .all(|&entity| app.world().get_entity(entity).is_err())
    );

    update_until(&mut app, |stream| stream.loaded.len() == CAPACITY);
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.generated, generated_before + CAPACITY as u64);
    assert!(stream.pending.is_empty());
    for y in -RADIUS..=RADIUS {
        for x in -RADIUS - 1..=RADIUS - 1 {
            let (entity, chunk) = &stream.loaded[&IVec2::new(x, y)];
            assert_eq!(*chunk, world::generate(&settings, x, y).unwrap());
            assert!(
                app.world()
                    .get::<bevy::sprite_render::TilemapChunkTileData>(*entity)
                    .is_none()
            );
            let material = app
                .world()
                .get::<MeshMaterial2d<TilemapChunkMaterial>>(*entity)
                .unwrap();
            let material = app
                .world()
                .resource::<Assets<TilemapChunkMaterial>>()
                .get(&material.0)
                .unwrap();
            let image = app
                .world()
                .resource::<Assets<Image>>()
                .get(&material.tile_data)
                .unwrap();
            assert_eq!(
                image.asset_usage,
                bevy::asset::RenderAssetUsages::RENDER_WORLD
            );
            assert_eq!(image.data, rendering::tile_image(chunk, true).data);
        }
    }

    // A camera placed beyond an arithmetic edge still gets a full valid region.
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation = Vec3::new(-2.0 * CAMERA_LIMIT, 2.0 * CAMERA_LIMIT, 0.0);
    update_until(&mut app, |stream| stream.loaded.len() == CAPACITY);
    let stream = app.world().resource::<Stream>();
    let corner = IVec2::new(-world::CHUNK_LIMIT, world::CHUNK_LIMIT);
    assert!(stream.loaded.contains_key(&corner));
    assert!(stream.loaded.keys().all(|p| {
        p.x >= corner.x
            && p.x <= corner.x + 2 * RADIUS
            && p.y <= corner.y
            && p.y >= corner.y - 2 * RADIUS
    }));
}
