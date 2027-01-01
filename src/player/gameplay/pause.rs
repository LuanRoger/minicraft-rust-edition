//! Pause menu, manual save and startup restore.
use super::*;
use crate::{
    lighting::{Clouds, Weather, WorldClock},
    rendering::TerrainCamera,
    save::{self, SaveError, SaveStore},
    streaming::{Stream, WorldConfig},
};

pub(super) const OPTIONS: usize = 4;
pub(super) const LABELS: [&str; OPTIONS] = ["RESUME", "SAVE", "SAVE AND QUIT", "NEW WORLD"];

#[derive(Resource)]
pub(crate) struct PauseMenu {
    pub(super) selected: usize,
    pub(super) feedback: String,
    pub(super) ok: bool,
    pub(super) feedback_time: f32,
    pub(super) load_error: Option<String>,
    pub(super) confirm_new: bool,
    was_paused: bool,
}

impl Default for PauseMenu {
    fn default() -> Self {
        Self {
            selected: 0,
            feedback: String::new(),
            ok: false,
            feedback_time: 0.,
            load_error: None,
            confirm_new: false,
            was_paused: false,
        }
    }
}

impl PauseMenu {
    fn feedback(&mut self, ok: bool, message: impl Into<String>, seconds: f32) {
        self.ok = ok;
        self.feedback = message.into();
        self.feedback_time = seconds;
    }
}

fn lock_error(
    error: impl ToString,
    pause: &mut PauseMenu,
    controls: &mut input::Controls,
    time: &mut Time<Virtual>,
) {
    pause.load_error = Some(error.to_string());
    pause.selected = 0;
    controls.paused = true;
    time.pause();
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn startup_load(
    mut commands: Commands,
    store: Res<SaveStore>,
    mut config: ResMut<WorldConfig>,
    mut stream: ResMut<Stream>,
    mut player: Single<&mut Player>,
    mut game: ResMut<Game>,
    mut clock: ResMut<WorldClock>,
    mut weather: ResMut<Weather>,
    mut clouds: ResMut<Clouds>,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut controls: ResMut<input::Controls>,
    mut time: ResMut<Time<Virtual>>,
    mut pause: ResMut<PauseMenu>,
) {
    let loaded = match store.paths() {
        Ok(paths) => save::load_from_paths(paths),
        Err(error) => Err(error),
    };
    match loaded {
        Ok(None) => {}
        Ok(Some(loaded)) => {
            let result = save::apply_save(
                &loaded.data,
                &mut commands,
                &mut config,
                &mut stream,
                &mut player,
                &mut game,
                &mut clock,
                &mut weather,
                &mut clouds,
                &mut camera,
            );
            if let Err(error) = result {
                lock_error(error, &mut pause, &mut controls, &mut time);
            } else if loaded.from_backup {
                pause.feedback(true, "LOADED BACKUP SAVE", 4.);
            }
        }
        Err(error) => lock_error(error, &mut pause, &mut controls, &mut time),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle(
    keys: Res<input::Buttons>,
    mut controls: ResMut<input::Controls>,
    mut time: ResMut<Time<Virtual>>,
    real: Res<Time<Real>>,
    mut pause: ResMut<PauseMenu>,
    store: Res<SaveStore>,
    mut commands: Commands,
    mut config: ResMut<WorldConfig>,
    mut stream: ResMut<Stream>,
    mut player: Single<&mut Player>,
    mut game: ResMut<Game>,
    mut clock: ResMut<WorldClock>,
    mut weather: ResMut<Weather>,
    mut clouds: ResMut<Clouds>,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut exit: MessageWriter<AppExit>,
) {
    if pause.feedback_time > 0. {
        pause.feedback_time = (pause.feedback_time - real.delta_secs()).max(0.);
        if pause.feedback_time == 0. {
            pause.feedback.clear();
        }
    }
    if controls.paused && !pause.was_paused {
        pause.selected = 0;
        pause.confirm_new = false;
    }
    pause.was_paused = controls.paused;
    if !controls.paused {
        return;
    }
    if keys.just_pressed(input::Action::Up) {
        pause.selected = (pause.selected + OPTIONS - 1) % OPTIONS;
        pause.confirm_new = false;
        game.sound(crate::audio::Sound::Select, None);
    }
    if keys.just_pressed(input::Action::Down) {
        pause.selected = (pause.selected + 1) % OPTIONS;
        pause.confirm_new = false;
        game.sound(crate::audio::Sound::Select, None);
    }
    if keys.just_pressed(input::Action::Cancel) {
        if pause.confirm_new {
            pause.confirm_new = false;
            return;
        }
        controls.paused = false;
        time.unpause();
        return;
    }
    if !keys.just_pressed(input::Action::Confirm) {
        return;
    }
    game.sound(crate::audio::Sound::Confirm, None);
    match pause.selected {
        0 => {
            controls.paused = false;
            time.unpause();
        }
        1 | 2 => {
            let save = if pause.load_error.is_some() {
                Err(SaveError::Invalid(
                    "saving is disabled after a failed startup load".into(),
                ))
            } else {
                let data =
                    save::snapshot(&game, &player, &stream, &config, &clock, &weather, &clouds);
                store
                    .paths()
                    .and_then(|paths| save::save_to_paths(paths, &data))
            };
            match save {
                Ok(()) if pause.selected == 2 => {
                    exit.write(AppExit::Success);
                }
                Ok(()) => pause.feedback(true, "SAVED", 2.),
                Err(error) => pause.feedback(false, format!("SAVE FAILED: {error}"), 4.),
            }
        }
        3 => {
            if !pause.confirm_new {
                pause.confirm_new = true;
                return;
            }
            pause.confirm_new = false;
            let result = store.paths().and_then(save::archive_world).and_then(|()| {
                let data = save::snapshot(
                    &Game::default(),
                    &Player::default(),
                    &Stream::default(),
                    &WorldConfig::default(),
                    &WorldClock::default(),
                    &Weather::default(),
                    &Clouds::default(),
                );
                save::apply_save(
                    &data,
                    &mut commands,
                    &mut config,
                    &mut stream,
                    &mut player,
                    &mut game,
                    &mut clock,
                    &mut weather,
                    &mut clouds,
                    &mut camera,
                )
            });
            match result {
                Ok(()) => {
                    pause.load_error = None;
                    pause.feedback(true, "NEW WORLD - OLD SAVE ARCHIVED", 4.);
                    controls.paused = false;
                    time.unpause();
                }
                Err(error) => pause.feedback(false, format!("NEW WORLD FAILED: {error}"), 8.),
            }
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_message::<AppExit>()
            .init_resource::<input::Controls>()
            .init_resource::<input::Buttons>()
            .init_resource::<PauseMenu>()
            .init_resource::<Time<Real>>()
            .init_resource::<Time<Virtual>>()
            .init_resource::<WorldConfig>()
            .init_resource::<Stream>()
            .init_resource::<Game>()
            .init_resource::<WorldClock>()
            .init_resource::<Weather>()
            .init_resource::<Clouds>()
            .insert_resource(SaveStore(Err("test directory unavailable".into())))
            .add_systems(Update, handle);
        app.world_mut().spawn(Player::default());
        app.world_mut().spawn((TerrainCamera, Transform::default()));
        app.world_mut().resource_mut::<input::Controls>().paused = true;
        app.world_mut().resource_mut::<PauseMenu>().was_paused = true;
        app
    }

    #[test]
    fn failed_save_and_quit_keeps_session_running() {
        let mut app = app();
        app.world_mut().resource_mut::<PauseMenu>().selected = 2;
        app.world_mut()
            .resource_mut::<input::Buttons>()
            .press(input::Action::Confirm);
        app.update();
        let pause = app.world().resource::<PauseMenu>();
        assert!(pause.feedback.starts_with("SAVE FAILED"));
        assert!(app.world().resource::<input::Controls>().paused);
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
    }

    #[test]
    fn load_error_blocks_save_and_quit() {
        let mut app = app();
        {
            let mut pause = app.world_mut().resource_mut::<PauseMenu>();
            pause.selected = 2;
            pause.load_error = Some("corrupt".into());
        }
        app.world_mut()
            .resource_mut::<input::Buttons>()
            .press(input::Action::Confirm);
        app.update();
        assert!(
            app.world()
                .resource::<PauseMenu>()
                .feedback
                .contains("saving is disabled")
        );
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
    }

    #[test]
    fn new_world_requires_confirmation_and_failure_preserves_session() {
        let mut app = app();
        app.world_mut().resource_mut::<PauseMenu>().selected = 3;
        app.world_mut()
            .resource_mut::<input::Buttons>()
            .press(input::Action::Confirm);
        app.update();
        assert!(app.world().resource::<PauseMenu>().confirm_new);
        {
            let mut keys = app.world_mut().resource_mut::<input::Buttons>();
            keys.reset_all();
            keys.press(input::Action::Confirm);
        }
        app.update();
        assert!(
            app.world()
                .resource::<PauseMenu>()
                .feedback
                .starts_with("NEW WORLD FAILED")
        );
        assert!(app.world().resource::<input::Controls>().paused);
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
    }
}
