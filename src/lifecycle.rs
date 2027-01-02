//! Application states and the isolated decorative surface world.
use crate::{
    lighting::{Clouds, Weather, WorldClock},
    player::{Player, gameplay::Game},
    rendering::TerrainCamera,
    streaming::{Stream, WorldConfig},
};
use bevy::prelude::*;

#[derive(States, Default, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum AppState {
    #[default]
    Title,
    Loading,
    Gameplay,
    Pause,
}

pub(crate) fn install(app: &mut App) {
    app.add_systems(
        PostStartup,
        (preview, crate::player::reset_menu)
            .after(crate::player::spawn)
            .run_if(in_state(AppState::Title)),
    )
    .add_systems(
        OnEnter(AppState::Title),
        (preview, crate::player::reset_menu),
    );
}

#[allow(clippy::too_many_arguments)]
fn preview(
    mut commands: Commands,
    mut config: ResMut<WorldConfig>,
    mut stream: ResMut<Stream>,
    mut game: ResMut<Game>,
    mut player: Single<&mut Player>,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    (mut clock, mut weather, mut clouds): (ResMut<WorldClock>, ResMut<Weather>, ResMut<Clouds>),
    mut time: ResMut<Time<Virtual>>,
) {
    *config = WorldConfig::default();
    stream.restore_edits(&mut commands, config.layer, config.settings, &[]);
    *game = Game::default();
    game.enabled = false;
    **player = Player::default();
    camera.translation = Vec3::ZERO;
    *clock = WorldClock::default();
    clock.paused = true;
    *weather = Weather::default();
    let mut clear = weather.current;
    clear.coverage = 0.3;
    weather.current = clear;
    weather.set_target(clear);
    *clouds = Clouds::default();
    time.unpause();
}
