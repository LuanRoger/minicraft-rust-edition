//! Application states and the isolated decorative surface world.
use crate::{
    lighting::{Clouds, Weather, WorldClock},
    player::{Player, gameplay::Game},
    rendering::{
        TerrainCamera,
        presentation::{Canvas, Grid},
    },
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

#[derive(Resource, Default)]
struct PreviewMotion(f64);

pub(crate) fn install(app: &mut App) {
    app.init_resource::<PreviewMotion>()
        .add_systems(
            PostStartup,
            (preview, crate::player::reset_menu)
                .after(crate::player::spawn)
                .run_if(in_state(AppState::Title)),
        )
        .add_systems(
            OnEnter(AppState::Title),
            (preview, crate::player::reset_menu),
        )
        .add_systems(OnExit(AppState::Title), reset_canvas)
        .add_systems(
            Update,
            move_preview
                .run_if(in_state(AppState::Title))
                .before(crate::streaming::stream_chunks),
        );
}

fn move_preview(
    time: Res<Time<Real>>,
    mut motion: ResMut<PreviewMotion>,
    grid: Grid,
    mut camera: Single<&mut Transform, (With<TerrainCamera>, Without<Canvas>)>,
    mut canvas: Single<&mut Transform, (With<Canvas>, Without<TerrainCamera>)>,
) {
    motion.0 += time.delta_secs_f64().min(0.25) * 8.;
    let pixels = motion.0.floor();
    motion.0 -= pixels;
    camera.translation.x += pixels as f32;
    let scale = grid.layout().0;
    canvas.translation.x = -(motion.0 as f32 * scale).round() / scale;
}

fn reset_canvas(mut canvas: Single<&mut Transform, With<Canvas>>) {
    canvas.translation.x = 0.;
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
    mut motion: ResMut<PreviewMotion>,
) {
    *config = WorldConfig::default();
    stream.restore_edits(&mut commands, config.layer, config.settings, &[]);
    *game = Game::default();
    game.enabled = false;
    **player = Player::default();
    camera.translation = Vec3::ZERO;
    motion.0 = 0.;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn preview_motion_uses_physical_pixel_steps_and_resets() {
        use bevy::window::PrimaryWindow;
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<PreviewMotion>()
            .init_resource::<crate::rendering::presentation::Zoom>()
            .add_systems(Update, move_preview);
        let mut window = Window::default();
        window.resolution.set_physical_resolution(1920, 1080);
        app.world_mut().spawn((window, PrimaryWindow));
        let camera = app
            .world_mut()
            .spawn((TerrainCamera, Transform::default()))
            .id();
        let canvas = app.world_mut().spawn((Canvas, Transform::default())).id();
        let mut previous = 0.;
        for frame in 1..=120 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_nanos(16_666_667));
            app.update();
            let x = app.world().get::<Transform>(camera).unwrap().translation.x;
            let offset = app.world().get::<Transform>(canvas).unwrap().translation.x;
            let presented = x - offset;
            assert!((presented - frame as f32 * (8. / 60.)).abs() <= 0.1251);
            assert!((0. ..=0.25).contains(&(presented - previous)));
            assert_eq!((offset * 4.).fract(), 0.);
            previous = presented;
        }
        app.add_systems(Update, reset_canvas.after(move_preview));
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(25));
        app.update();
        assert_eq!(
            app.world().get::<Transform>(canvas).unwrap().translation.x,
            0.
        );
    }
}
