#[cfg(feature = "debug-tools")]
mod debug;
mod rendering;
#[cfg(test)]
mod stream_tests;

use bevy::{
    prelude::*,
    sprite_render::TilemapChunkTileData,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use minicraft_rust_edition::world;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const CHUNK_SIZE: f32 = world::SIDE as f32 * 16.0;
const MAX_PENDING: usize = 4;
const RADIUS: i32 = 2;
const CAPACITY: usize = (2 * RADIUS + 1).pow(2) as usize;

fn main() {
    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(ImagePlugin::default_nearest())
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: "Minicraft Rust Edition".into(),
                ..default()
            }),
            ..default()
        });
    #[cfg(feature = "debug-tools")]
    let plugins = plugins.set(debug::log_plugin());

    app.add_plugins(plugins)
        .init_resource::<WorldConfig>()
        .init_resource::<Stream>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Camera2d, Msaa::Off));
        })
        .add_systems(Startup, rendering::load_tileset)
        .add_systems(Update, (move_camera, stream_chunks).chain())
        .add_systems(Update, rendering::animate_water);
    #[cfg(feature = "debug-tools")]
    app.add_plugins(debug::DebugPlugin);
    app.run();
}

#[derive(Resource, Default, Clone, Copy)]
struct WorldConfig {
    settings: world::Settings,
    elevation_view: bool,
}

#[derive(Resource, Default)]
struct Stream {
    loaded: HashMap<IVec2, (Entity, world::Chunk)>,
    pending: HashMap<IVec2, Task<(world::Chunk, TilemapChunkTileData, Duration)>>,
    generated: u64,
    #[cfg(feature = "debug-tools")]
    chunk_timings: debug::ChunkTimings,
}

fn move_camera(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut position: Local<Vec2>,
    mut camera: Single<&mut Transform, With<Camera2d>>,
    #[cfg(feature = "debug-tools")] input: Res<bevy_egui::input::EguiWantsInput>,
) {
    #[cfg(feature = "debug-tools")]
    if input.wants_any_keyboard_input() {
        return;
    }
    use KeyCode::*;
    let held = |key| f32::from(keys.pressed(key));
    let direction = Vec2::new(held(KeyD) - held(KeyA), held(KeyW) - held(KeyS));
    *position += direction.normalize_or_zero() * 480.0 * time.delta_secs();
    camera.translation = position.round().extend(0.0);
}

fn stream_chunks(
    mut commands: Commands,
    camera: Single<&Transform, With<Camera2d>>,
    config: Res<WorldConfig>,
    mut stream: ResMut<Stream>,
    tileset: Res<rendering::Tileset>,
) {
    let center = (camera.translation.truncate() / CHUNK_SIZE)
        .floor()
        .as_ivec2();
    let nearby = |p: IVec2| (p - center).abs().max_element() <= RADIUS;
    #[cfg(feature = "debug-tools")]
    if config.is_changed() {
        stream.chunk_timings = debug::ChunkTimings::default();
        tracing::info!(
            target: "minicraft::terrain",
            settings = ?config.settings,
            elevation_view = config.elevation_view,
            "Applying world settings"
        );
    }
    // Dropping the task handles also prevents stale results from being applied.
    stream
        .pending
        .retain(|&p, _| !config.is_changed() && nearby(p));
    stream.loaded.retain(|&p, (entity, _)| {
        if !config.is_changed() && nearby(p) {
            return true;
        }
        commands.entity(*entity).despawn();
        false
    });

    let stream = &mut *stream;
    stream.pending.retain(|&p, task| {
        let Some((chunk, tiles, _elapsed)) = check_ready(task) else {
            return true;
        };
        let origin = (p.as_vec2() + 0.5) * CHUNK_SIZE;
        let entity = commands
            .spawn((
                tileset.chunk(),
                tiles,
                Transform::from_translation(origin.extend(0.0)),
            ))
            .id();
        stream.loaded.insert(p, (entity, chunk));
        stream.generated += 1;
        #[cfg(feature = "debug-tools")]
        {
            stream.chunk_timings.record(_elapsed);
            tracing::debug!(
                target: "minicraft::terrain",
                x = p.x,
                y = p.y,
                generation_ms = _elapsed.as_secs_f64() * 1000.0,
                "Loaded terrain chunk"
            );
        }
        false
    });

    if stream.loaded.len() + stream.pending.len() == CAPACITY {
        return;
    }
    let mut missing = Vec::new();
    for y in -RADIUS..=RADIUS {
        for x in -RADIUS..=RADIUS {
            let p = center + IVec2::new(x, y);
            if !stream.loaded.contains_key(&p) && !stream.pending.contains_key(&p) {
                missing.push(p);
            }
        }
    }
    let focus = camera.translation.truncate() / CHUNK_SIZE;
    missing.sort_by_key(|p| ((p.as_vec2() + 0.5).distance_squared(focus) * 1000.0) as u32);
    for p in missing.into_iter().take(MAX_PENDING - stream.pending.len()) {
        let config = *config;
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let start = Instant::now();
            let chunk = world::generate(&config.settings, p.x, p.y);
            let elapsed = start.elapsed();
            let tiles = rendering::tile_data(&chunk, config.elevation_view);
            (chunk, tiles, elapsed)
        });
        stream.pending.insert(p, task);
    }
}
