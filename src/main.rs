mod audio;
#[cfg(feature = "debug-tools")]
mod debug;
mod lighting;
mod player;
mod rendering;
#[cfg(test)]
mod rendering_benchmarks;
mod save;
mod shaders;
mod streaming;

use bevy::prelude::*;
use minicraft_rust_edition::world;
use streaming::{Stream, WorldConfig, stream_chunks};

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
    let plugins = if let Some(output) = debug::capture::Capture::from_env() {
        app.insert_resource(output);
        plugins.set(bevy::render::RenderPlugin {
            synchronous_pipeline_compilation: true,
            ..default()
        })
    } else {
        plugins
    };

    app.add_plugins(plugins)
        .add_plugins((
            lighting::LightingPlugin,
            rendering::WaterPlugin,
            audio::GameAudioPlugin,
        ))
        .init_resource::<WorldConfig>()
        .init_resource::<Stream>()
        .insert_resource(save::SaveStore::from_current_exe())
        .add_systems(Startup, rendering::presentation::setup)
        .init_resource::<rendering::presentation::Zoom>()
        .add_systems(Startup, rendering::load_tileset)
        .add_systems(
            Update,
            (
                stream_chunks,
                rendering::presentation::fit_canvas,
                rendering::presentation::fit_floor,
            )
                .chain(),
        );
    #[cfg(feature = "debug-tools")]
    app.add_plugins(debug::DebugPlugin);
    rendering::install_particles(&mut app);
    player::gameplay::install(&mut app);
    app.add_plugins(bevy::sprite_render::Material2dPlugin::<
        player::PlayerMaterial,
    >::default())
        .add_systems(
            PostStartup,
            (player::spawn, player::gameplay::startup_load).chain(),
        )
        .add_systems(Update, player::control.before(stream_chunks))
        .add_systems(Update, player::draw.after(stream_chunks));
    app.run();
}
