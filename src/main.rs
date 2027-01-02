mod audio;
#[cfg(feature = "debug-tools")]
mod debug;
mod lifecycle;
mod lighting;
mod player;
mod rendering;
#[cfg(test)]
mod rendering_benchmarks;
mod save;
mod settings;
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
            synchronous_pipeline_compilation: std::env::var_os("MINICRAFT_TEST_ASYNC_PIPELINES")
                .is_none(),
            ..default()
        })
    } else {
        plugins
    };

    app.add_plugins(plugins)
        .init_state::<lifecycle::AppState>()
        .add_plugins((
            lighting::LightingPlugin,
            rendering::WaterPlugin,
            audio::GameAudioPlugin,
        ))
        .init_resource::<WorldConfig>()
        .init_resource::<Stream>()
        .insert_resource(save::SaveStore::from_current_exe())
        .insert_resource(settings::Store::from_current_exe())
        .init_resource::<settings::DisplayTest>()
        .add_systems(Startup, settings::apply)
        .add_systems(Startup, rendering::presentation::setup)
        .init_resource::<rendering::presentation::Zoom>()
        .add_systems(Last, settings::limit_frames)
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
    {
        if app.world().contains_resource::<debug::capture::Capture>()
            && !debug::capture::menu_replay()
        {
            app.insert_state(lifecycle::AppState::Gameplay);
        }
        app.add_plugins(debug::DebugPlugin);
    }
    rendering::install_particles(&mut app);
    rendering::readiness::install(&mut app);
    player::gameplay::install(&mut app);
    app.add_plugins(bevy::sprite_render::Material2dPlugin::<
        player::PlayerMaterial,
    >::default())
        .add_systems(PostStartup, player::spawn)
        .add_systems(
            Update,
            player::control
                .run_if(in_state(lifecycle::AppState::Gameplay))
                .before(stream_chunks),
        )
        .add_systems(Update, player::draw.after(stream_chunks));
    #[cfg(feature = "debug-tools")]
    app.add_systems(
        PostStartup,
        player::gameplay::startup_load
            .after(player::spawn)
            .run_if(debug::capture::gameplay_replay),
    );
    lifecycle::install(&mut app);
    app.run();
}
