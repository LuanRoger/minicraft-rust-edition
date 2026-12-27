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
        .init_resource::<rendering::presentation::Zoom>()
        .add_systems(Startup, rendering::load_tileset)
        .add_systems(
            Update,
            (
                camera_input,
                stream_chunks,
                rendering::presentation::fit_canvas,
                rendering::presentation::fit_floor,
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
    #[cfg(not(feature = "debug-tools"))] time: Res<Time>,
    #[cfg(feature = "debug-tools")] time: Res<Time<Real>>,
    mut position: Local<bevy::math::DVec2>,
    stream: Res<Stream>,
    mut zoom: ResMut<rendering::presentation::Zoom>,
    mut camera: Single<&mut Transform, With<rendering::TerrainCamera>>,
    #[cfg(feature = "debug-tools")] input: Res<bevy_egui::input::EguiWantsInput>,
) {
    #[cfg(feature = "debug-tools")]
    if input.wants_any_keyboard_input() {
        return;
    }
    use KeyCode::*;
    if keys.just_pressed(Minus) {
        zoom.0 = (zoom.0 - 1).max(-1);
    } else if keys.just_pressed(Equal) {
        zoom.0 = (zoom.0 + 1).min(2);
    } else if keys.just_pressed(Digit0) {
        zoom.0 = 0;
    }
    let held = |key| f32::from(keys.pressed(key));
    let direction = Vec2::new(held(KeyD) - held(KeyA), held(KeyW) - held(KeyS));
    *position += direction.as_dvec2().normalize_or_zero() * 480.0 * time.delta_secs_f64();
    let limit = bevy::math::DVec2::splat(f64::from(CAMERA_LIMIT));
    *position = position.clamp(-limit, limit);
    camera.translation = (position.round().as_ivec2() - stream.origin_pixels())
        .as_vec2()
        .extend(0.);
}
