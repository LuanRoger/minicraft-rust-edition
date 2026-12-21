#[cfg(feature = "debug-tools")]
mod debug;
mod rendering;
mod world;

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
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
    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Minicraft Rust Edition".into(),
                    ..default()
                }),
                ..default()
            }),
    )
    .init_resource::<WorldConfig>()
    .init_resource::<Stream>()
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn((Camera2d, Msaa::Off));
    })
    .add_systems(Update, (move_camera, stream_chunks).chain());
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
    pending: HashMap<IVec2, Task<(world::Chunk, Image, Duration)>>,
    generated: u64,
    last_time: Duration,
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
    mut images: ResMut<Assets<Image>>,
) {
    let center = (camera.translation.truncate() / CHUNK_SIZE)
        .floor()
        .as_ivec2();
    let nearby = |p: IVec2| (p - center).abs().max_element() <= RADIUS;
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
        let Some((chunk, image, elapsed)) = check_ready(task) else {
            return true;
        };
        let mut sprite = Sprite::from_image(images.add(image));
        sprite.custom_size = Some(Vec2::splat(CHUNK_SIZE));
        let origin = (p.as_vec2() + 0.5) * CHUNK_SIZE;
        let entity = commands
            .spawn((sprite, Transform::from_translation(origin.extend(0.0))))
            .id();
        stream.loaded.insert(p, (entity, chunk));
        stream.generated += 1;
        stream.last_time = elapsed;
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
            let image = rendering::texture(&chunk, config.elevation_view);
            (chunk, image, elapsed)
        });
        stream.pending.insert(p, task);
    }
}
