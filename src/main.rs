#[cfg(feature = "debug-tools")]
mod debug;
#[cfg(feature = "debug-tools")]
mod environment;
mod lighting;
#[cfg(feature = "debug-tools")]
mod particle_baseline;
mod rendering;
#[cfg(test)]
mod rendering_benchmarks;
mod shaders;
mod streaming;

use bevy::prelude::*;
use minicraft_rust_edition::world;
use streaming::{CAMERA_LIMIT, Stream, WorldConfig, stream_chunks};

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
    #[cfg(feature = "debug-tools")]
    let camera_input = move_camera
        .run_if(not(resource_exists::<particle_baseline::Site>))
        .run_if(not(resource_exists::<environment::Capture>));
    #[cfg(not(feature = "debug-tools"))]
    let camera_input = move_camera;

    app.add_plugins(plugins)
        .add_plugins((lighting::LightingPlugin, rendering::WaterPlugin))
        .init_resource::<WorldConfig>()
        .init_resource::<Stream>()
        .add_systems(Startup, rendering::presentation::setup)
        .add_systems(Update, rendering::presentation::fit_canvas)
        .add_systems(Startup, rendering::load_tileset)
        .add_systems(
            Update,
            (
                camera_input,
                rendering::presentation::fit_floor,
                stream_chunks,
            )
                .chain(),
        );
    #[cfg(feature = "debug-tools")]
    app.add_plugins(debug::DebugPlugin);
    #[cfg(feature = "debug-tools")]
    particle_baseline::install(&mut app);
    rendering::install_particles(&mut app);
    #[cfg(feature = "debug-tools")]
    environment::install(&mut app);
    app.run();
}

fn move_camera(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut position: Local<Vec2>,
    mut camera: Single<&mut Transform, With<rendering::TerrainCamera>>,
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
    let limit = Vec2::splat(CAMERA_LIMIT);
    *position = position.clamp(-limit, limit);
    camera.translation = position.round().extend(0.0);
}
