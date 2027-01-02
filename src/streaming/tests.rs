use super::*;
use crate::lighting::TerrainMaterial;
use crate::world::SIDE;
use bevy::asset::AssetPlugin;
use bevy::sprite_render::MeshMaterial2d;
use std::time::{Duration, Instant};

#[test]
fn save_rebuilds_chunk_edge_halos_on_negative_coordinates() {
    let mut stream = Stream::default();
    let cell = IVec2::new(-1, 0);
    stream.build(cell, Some(world::Structure::Torch));
    stream.cultivate(cell + IVec2::Y, Some(world::Feature::Sapling));
    stream.edit(cell + IVec2::X, Edit::Harvest);
    stream.set_terrain(cell + IVec2::new(0, 2), world::Terrain::Hole);
    let edits = stream.save_edits();
    Stream::validate_edits(&edits).unwrap();
    let mut world = World::new();
    let mut restored = Stream::default();
    restored.restore_edits(
        &mut world.commands(),
        world::Layer::Surface,
        default(),
        &edits,
    );
    assert_eq!(restored.cleared, stream.cleared);
    assert_eq!(restored.cultivated, stream.cultivated);
    assert_eq!(restored.terrain, stream.terrain);
    assert_eq!(restored.built.len(), stream.built.len());
    for (key, entries) in &stream.built {
        let other = &restored.built[key];
        assert_eq!(entries.len(), other.len());
        for (local, placement) in entries {
            assert_eq!(other[local].kind, placement.kind);
            assert_eq!(other[local].over_floor, placement.over_floor);
        }
    }
}

#[test]
fn old_edits_default_to_no_terrain_and_invalid_replacements_are_rejected() {
    let old = "(layer:Surface,chunk:(0,0),cleared:[],built:[],cultivated:[])";
    let edit: ChunkEditsSave = ron::from_str(old).unwrap();
    assert!(edit.terrain.is_empty());
    Stream::validate_edits(&[edit]).unwrap();
    let mut stream = Stream::default();
    stream.set_terrain(IVec2::ZERO, world::Terrain::Hole);
    let mut edits = stream.save_edits();
    edits[0].terrain[0].terrain = world::Terrain::Lava;
    assert!(Stream::validate_edits(&edits).is_err());
}

#[test]
fn terrain_edit_round_trips_and_survives_reconstruction() {
    let (mut app, camera) = streaming_app();
    update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
    let cell = IVec2::new(-1, 0);
    app.world_mut()
        .resource_mut::<Stream>()
        .set_terrain(cell, world::Terrain::Hole);
    let edits = app.world().resource::<Stream>().save_edits();
    let encoded = ron::to_string(&edits).unwrap();
    let edits: Vec<ChunkEditsSave> = ron::from_str(&encoded).unwrap();
    Stream::validate_edits(&edits).unwrap();
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x = 8. * CHUNK_SIZE;
    update_until(&mut app, |_, stream| {
        stream.loaded.len() == CAPACITY && stream.tile(cell).is_none()
    });
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x = 0.;
    update_until(&mut app, |_, stream| {
        stream.loaded.len() == CAPACITY && stream.tile(cell).is_some()
    });
    assert_eq!(
        app.world().resource::<Stream>().tile(cell).unwrap().terrain,
        world::Terrain::Hole
    );
    let settings = app.world().resource::<WorldConfig>().settings;
    app.world_mut()
        .resource_scope(|world, mut stream: Mut<Stream>| {
            stream.restore_edits(
                &mut world.commands(),
                world::Layer::Surface,
                settings,
                &edits,
            );
        });
    app.world_mut().flush();
    update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
    assert_eq!(
        app.world().resource::<Stream>().tile(cell).unwrap().terrain,
        world::Terrain::Hole
    );
}

#[test]
fn grass_spreads_to_adjacent_resident_dirt() {
    let mut stream = Stream::default();
    let chunk = world::generate(&world::Settings::default(), 0, 0).unwrap();
    stream
        .loaded
        .insert(IVec2::ZERO, (Entity::PLACEHOLDER, chunk));
    let cell = (1..SIDE - 1)
        .flat_map(|y| (1..SIDE - 1).map(move |x| IVec2::new(x, y)))
        .find(|&cell| stream.tile(cell).unwrap().feature.is_none())
        .unwrap();
    stream.set_terrain(cell, world::Terrain::Dirt);
    stream.set_terrain(cell + IVec2::X, world::Terrain::Grass);
    for tick in 1..10_000 {
        stream.regrow_grass(tick);
        if stream.tile(cell).unwrap().terrain == world::Terrain::Grass {
            break;
        }
    }
    assert_eq!(stream.tile(cell).unwrap().terrain, world::Terrain::Grass);
    assert!(stream.save_edits().iter().any(|edit| {
        edit.terrain
            .iter()
            .any(|entry| entry.local == cell.to_array() && entry.terrain == world::Terrain::Grass)
    }));
}

fn update_until(app: &mut App, done: impl Fn(&World, &Stream) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.update();
        let stream = app.world().resource::<Stream>();
        assert!(stream.pending.len() <= MAX_PENDING);
        assert!(stream.loaded.len() + stream.pending.len() <= CAPACITY);
        if done(app.world(), stream) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "stream or render assets did not settle"
        );
        // Give the chunk workers time to finish before checking again.
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn streaming_app() -> (App, Entity) {
    // Install asset tracking and its deferred frees without starting a GPU or window.
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<TerrainMaterial>()
        .init_asset::<rendering::WaterMaterial>()
        .init_asset::<rendering::FloorMaterial>()
        .init_resource::<rendering::presentation::FloorTarget>()
        .init_resource::<rendering::reflection::Frame>()
        .init_resource::<rendering::WaterSettings>()
        .init_resource::<crate::lighting::LightMap>()
        .init_resource::<WorldConfig>()
        .init_resource::<Stream>()
        .add_systems(Startup, rendering::load_tileset)
        .add_systems(Update, stream_chunks);
    let camera = app
        .world_mut()
        .spawn((Camera2d, rendering::TerrainCamera))
        .id();
    (app, camera)
}

#[test]
fn repeated_restore_discards_old_chunk_entities_and_keeps_edits() {
    let (mut app, _) = streaming_app();
    app.init_resource::<rendering::ParticleEmission>();
    update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
    let cell = IVec2::new(-1, 0);
    app.world_mut()
        .resource_mut::<Stream>()
        .build(cell, Some(world::Structure::Torch));
    let edits = app.world().resource::<Stream>().save_edits();
    let settings = app.world().resource::<WorldConfig>().settings;
    for _ in 0..3 {
        let old: Vec<_> = app
            .world()
            .resource::<Stream>()
            .loaded
            .values()
            .map(|(entity, _)| *entity)
            .collect();
        app.world_mut()
            .resource_scope(|world, mut stream: Mut<Stream>| {
                stream.restore_edits(
                    &mut world.commands(),
                    world::Layer::Surface,
                    settings,
                    &edits,
                );
            });
        app.world_mut().flush();
        assert!(
            old.iter()
                .all(|entity| app.world().get_entity(*entity).is_err())
        );
        update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
        let stream = app.world().resource::<Stream>();
        assert_eq!(
            stream.tile(cell).unwrap().structure(),
            Some(world::Structure::Torch)
        );
        assert_eq!(stream.loaded.len(), CAPACITY);
    }
}

#[test]
#[ignore = "opt-in release streaming benchmark"]
fn streaming_crossings() {
    let (mut app, camera) = streaming_app();
    app.init_resource::<rendering::ParticleEmission>();
    update_until(&mut app, |_, s| s.loaded.len() == CAPACITY);
    let mut samples = Vec::new();
    for x in (1..=20).chain((0..20).rev()) {
        let previous = app.world().resource::<Stream>().generated;
        let start = Instant::now();
        app.world_mut()
            .get_mut::<Transform>(camera)
            .unwrap()
            .translation
            .x = x as f32 * CHUNK_SIZE;
        update_until(&mut app, |_, s| s.loaded.len() == CAPACITY);
        let stream = app.world().resource::<Stream>();
        assert_eq!(stream.generated - previous, 5);
        samples.push(start.elapsed().as_micros());
    }
    samples.sort_unstable();
    println!(
        "40 crossings, 5 chunks each: {} / {} µs (median / p95)",
        (samples[19] + samples[20]) / 2,
        samples[37]
    );
}

#[test]
fn layers_cancel_pending_work_and_restore_only_their_own_edits() {
    use world::{Layer, Terrain};
    let (mut app, _) = streaming_app();
    let switch = |app: &mut App, layer| {
        app.world_mut().resource_mut::<WorldConfig>().layer = layer;
        update_until(app, assets_settled);
        let s = app.world().resource::<Stream>();
        assert!(s.loaded.values().all(|(_, c)| c.layer == layer));
    };
    switch(&mut app, Layer::Iron);
    let s = app.world().resource::<Stream>();
    let gold = world::generate_layer(&default(), Layer::Gold, 0, 0)
        .unwrap()
        .0;
    let p = (0..SIDE * SIDE)
        .map(|i| IVec2::new(i % SIDE, i / SIDE))
        .find(|&p| {
            [s.tile(p).unwrap(), gold.tile(p.x, p.y)]
                .iter()
                .all(|t| t.terrain == Terrain::Rock && t.feature.is_none())
        })
        .unwrap();
    assert!(app.world_mut().resource_mut::<Stream>().harvest(p));
    app.world_mut()
        .resource_mut::<Stream>()
        .build(p, Some(world::Structure::Chest));
    for _ in 0..3 {
        app.world_mut().resource_mut::<WorldConfig>().layer = Layer::Lava;
        app.update();
        switch(&mut app, Layer::Gold);
        assert_eq!(
            app.world().resource::<Stream>().tile(p).unwrap().terrain,
            Terrain::Rock
        );
        switch(&mut app, Layer::Iron);
        let s = app.world().resource::<Stream>();
        assert_eq!(s.tile(p).unwrap().terrain, Terrain::Dirt);
        assert_eq!(
            s.tile(p).unwrap().feature,
            Some(world::Feature::Built(world::Structure::Chest))
        );
        assert_eq!(s.cleared.values().flatten().count(), s.cleared.len());
    }
}

#[test]
fn edits_update_live_assets_halos_and_survive_eviction() {
    let (mut app, camera) = streaming_app();
    app.init_resource::<rendering::ParticleEmission>()
        .add_systems(Update, refresh.after(stream_chunks));
    update_until(&mut app, |_, s| s.loaded.len() == CAPACITY);
    let at = |app: &App, p| app.world().resource::<Stream>().tile(p).unwrap();
    let edge = (-SIDE..SIDE)
        .map(|y| IVec2::new(-1, y))
        .find(|&p| {
            let t = at(&app, p);
            t.plant().is_some() || (t.terrain == world::Terrain::Rock && t.feature.is_none())
        })
        .unwrap();
    let tree = (0..SIDE * SIDE)
        .map(|i| IVec2::new(i % SIDE, i / SIDE))
        .find(|&p| {
            matches!(
                at(&app, p).plant(),
                Some(world::Plant::Oak | world::Plant::Birch | world::Plant::Spruce)
            )
        })
        .unwrap();
    let stream = app.world().resource::<Stream>();
    let old = stream.loaded[&IVec2::ZERO].0;
    let generated = stream.generated;
    let blocker = |w: &World, id| {
        w.get::<rendering::reflection::Shore>(id)
            .unwrap()
            .local_blockers()
            .any(|(_, b)| b.xy() == (tree * 16 + 8).as_vec2())
    };
    assert!(blocker(app.world(), old));
    let tiles = |w: &World| {
        let material = w.get::<MeshMaterial2d<TerrainMaterial>>(old).unwrap();
        let handle = &w
            .resource::<Assets<TerrainMaterial>>()
            .get(&material.0)
            .unwrap()
            .tile_data;
        let image = w.resource::<Assets<Image>>().get(handle).unwrap();
        (handle.id(), image.data.clone())
    };
    let before = tiles(app.world());
    let original = at(&app, edge);
    let mut stream = app.world_mut().resource_mut::<Stream>();
    for p in [edge, tree] {
        assert!(stream.harvest(p));
        assert!(!stream.harvest(p));
    }
    app.update();
    assert!(!blocker(app.world(), old));
    let after = tiles(app.world());
    assert_eq!(before.0, after.0);
    assert_ne!(before.1, after.1);
    assert_eq!(app.world().resource::<Stream>().generated, generated);
    let verify = |app: &App| {
        let t = at(app, edge);
        assert_eq!(t.elevation, original.elevation);
        assert!(t.feature.is_none() && t.terrain != world::Terrain::Rock);
        assert!(at(app, tree).feature.is_none());
        let s = app.world().resource::<Stream>();
        let halo = &s.loaded[&IVec2::new(0, edge.y.div_euclid(SIDE))].1;
        assert_eq!(halo.tile(-1, edge.y.rem_euclid(SIDE)), t);
    };
    verify(&app);
    // One dirty owner despite multiple stages. Reuse the same material and
    // regenerate particle sites and the projected tree blocker on maturity.
    {
        let mut stream = app.world_mut().resource_mut::<Stream>();
        stream.cultivate(tree, Some(world::Feature::Sapling));
        stream.cultivate(tree, Some(world::Feature::Plant(world::Plant::Oak)));
        assert_eq!(
            stream.dirty.iter().filter(|&&k| k == IVec2::ZERO).count(),
            1
        );
    }
    app.update();
    assert!(blocker(app.world(), old));
    assert_eq!(tiles(app.world()).0, before.0);
    let mut stream = app.world_mut().resource_mut::<Stream>();
    assert!(stream.harvest(tree));
    let crop = Some(world::Feature::Wet(world::Field::Carrot));
    stream.cultivate(edge, crop);
    app.update();
    for layer in [world::Layer::Iron, world::Layer::Surface] {
        app.world_mut().resource_mut::<WorldConfig>().layer = layer;
        update_until(&mut app, |_, s| s.loaded.len() == CAPACITY);
        assert_eq!(
            at(&app, edge).feature == crop,
            layer == world::Layer::Surface
        );
    }
    let mut stream = app.world_mut().resource_mut::<Stream>();
    let halo = &stream.loaded[&IVec2::new(0, edge.y.div_euclid(SIDE))].1;
    assert_eq!(halo.tile(-1, edge.y.rem_euclid(SIDE)).feature, crop);
    stream.cultivate(edge, None);
    assert!(stream.cultivated.is_empty());
    let door = Some(world::Structure::OpenDoor);
    app.world_mut().resource_mut::<Stream>().build(edge, door);
    for x in [8. * CHUNK_SIZE, 0.] {
        app.world_mut()
            .get_mut::<Transform>(camera)
            .unwrap()
            .translation
            .x = x;
        update_until(&mut app, |_, s| s.loaded.len() == CAPACITY);
        assert!(app.world().get_entity(old).is_err());
    }
    let s = app.world().resource::<Stream>();
    let halo = &s.loaded[&IVec2::new(0, edge.y.div_euclid(SIDE))].1;
    assert_eq!(
        halo.tile(-1, edge.y.rem_euclid(SIDE)).feature,
        door.map(world::Feature::Built)
    );
    assert_eq!(at(&app, edge).feature, door.map(world::Feature::Built));
    app.world_mut().resource_mut::<WorldConfig>().elevation_view = true;
    update_until(&mut app, |_, s| s.loaded.len() == CAPACITY);
    assert_eq!(at(&app, edge).structure(), door);
    app.world_mut().resource_mut::<WorldConfig>().elevation_view = false;
    update_until(&mut app, |_, s| s.loaded.len() == CAPACITY);
    assert_eq!(at(&app, edge).structure(), door);
    app.world_mut().resource_mut::<Stream>().build(edge, None);
    verify(&app);
    assert!(!blocker(
        app.world(),
        app.world().resource::<Stream>().loaded[&IVec2::ZERO].0
    ));
    app.world_mut().resource_mut::<Stream>().build(edge, door);
    assert!(!app.world().resource::<Stream>().built.is_empty());
    app.world_mut().resource_mut::<WorldConfig>().settings.seed += 1;
    app.update();
    assert!(app.world().resource::<Stream>().cleared.is_empty());
    assert!(app.world().resource::<Stream>().built.is_empty());
}

#[test]
fn rebasing_preserves_loaded_geometry_and_one_pixel_camera_steps() {
    let (mut app, camera) = streaming_app();
    let edge = 63 * CHUNK_SIZE as i32;
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x = (edge - 1) as f32;
    update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
    let key = IVec2::new(62, 0);
    let entity = app.world().resource::<Stream>().loaded[&key].0;
    let relative = |app: &App| {
        app.world().get::<Transform>(entity).unwrap().translation.x
            - app.world().get::<Transform>(camera).unwrap().translation.x
    };
    let before = relative(&app);
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x += 1.;
    app.update();
    assert_eq!(relative(&app), before - 1.);
    assert_eq!(app.world().resource::<Stream>().origin.x, 125);
    app.world_mut()
        .get_mut::<Transform>(camera)
        .unwrap()
        .translation
        .x -= 1.;
    app.update();
    assert_eq!(relative(&app), before);
    assert_eq!(app.world().resource::<Stream>().origin.x, 0);
}

#[test]
fn crossing_zero_unloads_chunks_and_regeneration_rejects_old_results() {
    let (mut app, camera) = streaming_app();
    app.init_resource::<rendering::ParticleEmission>();
    update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
    let stream = app.world().resource::<Stream>();
    let revision = stream.revision;
    let retained = stream.loaded[&IVec2::ZERO].0;
    assert!(app.world().get::<rendering::Sites>(retained).is_some());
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
    assert_eq!(stream.revision, revision);
    assert_eq!(stream.loaded[&IVec2::ZERO].0, retained);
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
        ..default()
    };
    app.update();
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.generated, generated_before);
    assert_ne!(stream.revision, revision);
    assert!(stream.loaded.is_empty());
    assert!(
        previous_entities
            .iter()
            .all(|&entity| app.world().get_entity(entity).is_err())
    );

    update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.generated, generated_before + CAPACITY as u64);
    assert!(stream.pending.is_empty());
    for y in -RADIUS..=RADIUS {
        for x in -RADIUS - 1..=RADIUS - 1 {
            let (entity, chunk) = &stream.loaded[&IVec2::new(x, y)];
            assert!(app.world().get::<rendering::Sites>(*entity).is_none());
            assert_eq!(*chunk, world::generate(&settings, x, y).unwrap());
            assert!(
                app.world()
                    .get::<bevy::sprite_render::TilemapChunkTileData>(*entity)
                    .is_none()
            );
            let material = app
                .world()
                .get::<MeshMaterial2d<TerrainMaterial>>(*entity)
                .unwrap();
            let material = app
                .world()
                .resource::<Assets<TerrainMaterial>>()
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
    update_until(&mut app, |_, stream| stream.loaded.len() == CAPACITY);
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

fn assets_settled(world: &World, stream: &Stream) -> bool {
    let water = world.resource::<Assets<rendering::WaterMaterial>>().len();
    stream.loaded.len() == CAPACITY
        && stream.pending.is_empty()
        && world.resource::<Assets<rendering::FloorMaterial>>().len() == water
        && world.resource::<Assets<Image>>().len() == CAPACITY + 2 + water
        && stream
            .loaded
            .values()
            .filter(|(entity, _)| world.get::<Children>(*entity).is_some())
            .count()
            == water
        && world.resource::<Assets<TerrainMaterial>>().len() == CAPACITY
        && world.resource::<Assets<Mesh>>().len() == 1
}

#[test]
fn water_uses_the_chunk_mesh_and_is_released_on_dry_or_elevation_regeneration() {
    let (mut app, _) = streaming_app();
    for (level, elevation_view) in [(1., false), (0., false), (1., false), (1., true)] {
        *app.world_mut().resource_mut::<WorldConfig>() = WorldConfig {
            settings: world::Settings {
                thresholds: [0., level, 1., 1.],
                ..default()
            },
            elevation_view,
            ..default()
        };
        update_until(&mut app, assets_settled);
        let world = app.world();
        let water = world.resource::<Assets<rendering::WaterMaterial>>();
        let wet = level == 1. && !elevation_view;
        assert_eq!(water.len(), if wet { CAPACITY } else { 0 });
        for (entity, chunk) in world.resource::<Stream>().loaded.values() {
            let children = world.get::<Children>(*entity);
            if !wet {
                assert!(children.is_none());
                continue;
            }
            let children = children.unwrap();
            assert_eq!(children.len(), 2);
            let child = children[0];
            assert_eq!(
                world.get::<Mesh2d>(child).unwrap().0,
                world.get::<Mesh2d>(*entity).unwrap().0
            );
            let handle = world
                .get::<MeshMaterial2d<rendering::WaterMaterial>>(child)
                .unwrap();
            let material = water.get(&handle.0).unwrap();
            let floor = world
                .get::<MeshMaterial2d<rendering::FloorMaterial>>(children[1])
                .unwrap();
            let floor = world
                .resource::<Assets<rendering::FloorMaterial>>()
                .get(&floor.0)
                .unwrap();
            assert_eq!(floor.field, material.field);
            assert_eq!(floor.tiles, material.tiles);
            assert_eq!(floor.atlas, material.atlas);
            let ground = world
                .get::<MeshMaterial2d<TerrainMaterial>>(*entity)
                .unwrap();
            let ground = world
                .resource::<Assets<TerrainMaterial>>()
                .get(&ground.0)
                .unwrap();
            assert_eq!(ground.tile_data, material.tiles);
            assert_eq!(ground.tileset, material.atlas);
            assert_eq!(ground.light, material.light);
            let image = world
                .resource::<Assets<Image>>()
                .get(&material.field)
                .unwrap();
            assert_eq!(
                image.asset_usage,
                bevy::asset::RenderAssetUsages::RENDER_WORLD
            );
            assert_eq!(
                image.data,
                rendering::water_image(chunk, level, |_, _| world::Terrain::ShallowWater)
                    .unwrap()
                    .data
            );
        }
    }
}

#[test]
fn chunk_assets_are_reclaimed_after_travel_and_regeneration() {
    let (mut app, camera) = streaming_app();
    update_until(&mut app, assets_settled);

    // Record IDs without retaining any strong handles to the old assets.
    let world = app.world();
    let original_mesh = world.resource::<Assets<Mesh>>().ids().next().unwrap();
    let original_images: Vec<_> = world.resource::<Assets<Image>>().ids().collect();
    let original_water: Vec<_> = world
        .resource::<Assets<rendering::WaterMaterial>>()
        .ids()
        .collect();
    assert!(!original_water.is_empty());
    let original_materials: Vec<_> = world.resource::<Assets<TerrainMaterial>>().ids().collect();
    let ground = world
        .resource::<Assets<TerrainMaterial>>()
        .iter()
        .next()
        .unwrap()
        .1;
    let atlas_id = ground.tileset.id();
    let relief_id = ground.relief.id();

    // Cross eight chunk boundaries outbound and the same eight on the way back.
    for x in (1..=8).chain((0..8).rev()) {
        app.world_mut()
            .get_mut::<Transform>(camera)
            .unwrap()
            .translation
            .x = -x as f32 * CHUNK_SIZE;
        update_until(&mut app, assets_settled);
    }
    for seed in [-73, world::Settings::default().seed] {
        app.world_mut().resource_mut::<WorldConfig>().settings.seed = seed;
        update_until(&mut app, assets_settled);
    }

    let world = app.world();
    let images = world.resource::<Assets<Image>>();
    assert!(original_water.into_iter().all(|id| {
        world
            .resource::<Assets<rendering::WaterMaterial>>()
            .get(id)
            .is_none()
    }));
    let materials = world.resource::<Assets<TerrainMaterial>>();
    assert!(images.get(atlas_id).is_some());
    assert!(images.get(relief_id).is_some());
    assert!(
        world
            .resource::<Assets<Mesh>>()
            .get(original_mesh)
            .is_some()
    );
    assert!(
        original_images
            .into_iter()
            .filter(|&id| id != atlas_id && id != relief_id)
            .all(|id| images.get(id).is_none())
    );
    assert!(
        original_materials
            .into_iter()
            .all(|id| materials.get(id).is_none())
    );
    assert_eq!(
        images
            .iter()
            .filter(
                |(_, image)| image.texture_descriptor.label == Some(rendering::CHUNK_TILE_TEXTURE)
            )
            .count(),
        CAPACITY
    );
}
