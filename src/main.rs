#[cfg(feature = "debug-tools")]
mod debug;
#[cfg(feature = "debug-tools")]
mod environment;
mod lighting;
#[cfg(feature = "debug-tools")]
mod particle_baseline;
mod player;
mod rendering;
#[cfg(test)]
mod rendering_benchmarks;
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
    #[cfg(feature = "debug-tools")]
    let interactive = !app.world().contains_resource::<environment::Capture>()
        && !app.world().contains_resource::<particle_baseline::Site>();
    #[cfg(not(feature = "debug-tools"))]
    let interactive = true;
    if interactive {
        app.add_systems(Startup, player::spawn)
            .add_systems(Update, player::control.before(stream_chunks))
            .add_systems(Update, player::draw.after(stream_chunks));
    }
    app.run();
}
