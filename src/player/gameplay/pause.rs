//! Pause menu, manual save and startup restore.
use super::*;
#[cfg(any(test, feature = "debug-tools"))]
use crate::rendering::TerrainCamera;
use crate::{
    lighting::{Clouds, Weather, WorldClock},
    save::{self, SaveError, SaveStore},
    streaming::{Stream, WorldConfig},
};

pub(super) const OPTIONS: usize = 5;
pub(super) const LABELS: [&str; OPTIONS] =
    ["RESUME", "SAVE", "SETTINGS", "HOW TO PLAY", "SAVE AND EXIT"];

#[derive(Resource)]
pub(crate) struct PauseMenu {
    pub(super) selected: usize,
    pub(super) feedback: String,
    pub(super) ok: bool,
    pub(super) feedback_time: f32,
    pub(crate) error_visible: bool,
    pub(super) error_page: usize,
    pub(super) load_error: Option<String>,
    pub(crate) settings: bool,
    pub(crate) help: bool,
    pub(super) help_page: usize,
    pub(super) settings_menu: super::settings_menu::Menu,
    was_paused: bool,
}

impl Default for PauseMenu {
    fn default() -> Self {
        Self {
            selected: 0,
            feedback: String::new(),
            ok: false,
            feedback_time: 0.,
            error_visible: false,
            error_page: 0,
            load_error: None,
            settings: false,
            help: false,
            help_page: 0,
            settings_menu: default(),
            was_paused: false,
        }
    }
}

impl PauseMenu {
    pub(crate) fn settings_context(&self) -> u8 {
        self.settings_menu.context()
    }

    pub(super) fn feedback(&mut self, ok: bool, message: impl Into<String>, seconds: f32) {
        self.ok = ok;
        self.feedback = message.into();
        self.feedback_time = if ok { seconds } else { f32::INFINITY };
        self.error_visible = !ok;
        self.error_page = 0;
    }
}

#[cfg(feature = "debug-tools")]
fn lock_error(
    error: impl ToString,
    pause: &mut PauseMenu,
    controls: &mut input::Controls,
    time: &mut Time<Virtual>,
) {
    let error = error.to_string();
    pause.load_error = Some(error.clone());
    pause.feedback(false, format!("LOAD FAILED: {error}"), 0.);
    pause.selected = 0;
    controls.paused = true;
    time.pause();
}

#[allow(clippy::too_many_arguments)]
#[cfg(feature = "debug-tools")]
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
    mut next: ResMut<NextState<crate::lifecycle::AppState>>,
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
                next.set(crate::lifecycle::AppState::Pause);
            } else if loaded.from_backup {
                pause.feedback(true, "LOADED BACKUP SAVE", 4.);
            }
        }
        Err(error) => {
            lock_error(error, &mut pause, &mut controls, &mut time);
            next.set(crate::lifecycle::AppState::Pause);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle(
    keys: Res<input::Buttons>,
    (mut controls, mut time, real): (
        ResMut<input::Controls>,
        ResMut<Time<Virtual>>,
        Res<Time<Real>>,
    ),
    mut pause: ResMut<PauseMenu>,
    store: Res<SaveStore>,
    config: Res<WorldConfig>,
    stream: Res<Stream>,
    player: Single<&Player>,
    mut game: ResMut<Game>,
    clock: Res<WorldClock>,
    weather: Res<Weather>,
    clouds: Res<Clouds>,
    mut next: ResMut<NextState<crate::lifecycle::AppState>>,
    (mut settings, mut audio_settings): (
        ResMut<crate::settings::Store>,
        ResMut<crate::audio::Settings>,
    ),
    mut display_test: ResMut<crate::settings::DisplayTest>,
) {
    if pause.feedback_time > 0. {
        pause.feedback_time = (pause.feedback_time - real.delta_secs()).max(0.);
        if pause.feedback_time == 0. {
            pause.feedback.clear();
        }
    }
    if controls.paused && !pause.was_paused {
        pause.selected = 0;
    }
    pause.was_paused = controls.paused;
    if !controls.paused {
        return;
    }
    if pause.error_visible {
        let pages = super::hud::wrap_text(&pause.feedback, 40, usize::MAX)
            .len()
            .div_ceil(7)
            .max(1);
        let change = i32::from(keys.just_pressed(input::Action::Right))
            - i32::from(keys.just_pressed(input::Action::Left));
        pause.error_page = (pause.error_page as i32 + change).clamp(0, pages as i32 - 1) as usize;
        if keys.just_pressed(input::Action::Confirm) || keys.just_pressed(input::Action::Cancel) {
            pause.error_visible = false;
            pause.feedback.clear();
            pause.feedback_time = 0.;
        }
        return;
    }
    if pause.help {
        if keys.just_pressed(input::Action::Cancel) {
            pause.help = false;
            return;
        }
        let change = i32::from(
            keys.just_pressed(input::Action::Right) || keys.just_pressed(input::Action::Down),
        ) - i32::from(
            keys.just_pressed(input::Action::Left) || keys.just_pressed(input::Action::Up),
        );
        if change != 0 {
            let count = super::text::pages(super::text::HELP, controls.device, 320, 11).len();
            pause.help_page = (pause.help_page as i32 + change).clamp(0, count as i32 - 1) as usize;
            game.sound(crate::audio::Sound::Select, None);
        }
        return;
    }
    if pause.settings {
        match pause.settings_menu.input(
            &keys,
            &mut settings,
            &mut audio_settings,
            &mut display_test,
        ) {
            Ok(super::settings_menu::Outcome::Close) => {
                pause.settings = false;
                pause.feedback.clear();
                pause.feedback_time = 0.;
            }
            Ok(super::settings_menu::Outcome::Changed) => {
                game.sound(crate::audio::Sound::Select, None)
            }
            Ok(super::settings_menu::Outcome::None) => {}
            Err(error) => pause.feedback(false, format!("SETTINGS FAILED: {error}"), 8.),
        }
        return;
    }
    if keys.just_pressed(input::Action::Up) {
        pause.selected = (pause.selected + OPTIONS - 1) % OPTIONS;
        game.sound(crate::audio::Sound::Select, None);
    }
    if keys.just_pressed(input::Action::Down) {
        pause.selected = (pause.selected + 1) % OPTIONS;
        game.sound(crate::audio::Sound::Select, None);
    }
    if keys.just_pressed(input::Action::Cancel) {
        controls.paused = false;
        time.unpause();
        next.set(crate::lifecycle::AppState::Gameplay);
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
            next.set(crate::lifecycle::AppState::Gameplay);
        }
        1 | 4 => {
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
                Ok(()) if pause.selected == 4 => next.set(crate::lifecycle::AppState::Title),
                Ok(()) => pause.feedback(true, "SAVED", 2.),
                Err(error) => pause.feedback(false, format!("SAVE FAILED: {error}"), 4.),
            }
        }
        2 => {
            pause.settings = true;
            pause.settings_menu = default();
            pause.feedback.clear();
            pause.feedback_time = 0.;
            if let Some(error) = &settings.error {
                pause.feedback(false, format!("SETTINGS FAILED: {error}"), 0.);
            }
        }
        3 => {
            pause.help = true;
            pause.help_page = 0;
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
            .init_resource::<NextState<crate::lifecycle::AppState>>()
            .init_resource::<Time<Real>>()
            .init_resource::<Time<Virtual>>()
            .init_resource::<WorldConfig>()
            .init_resource::<Stream>()
            .init_resource::<Game>()
            .init_resource::<WorldClock>()
            .init_resource::<Weather>()
            .init_resource::<Clouds>()
            .insert_resource(crate::settings::Store::open(Err(
                "test directory unavailable".into(),
            )))
            .init_resource::<crate::audio::Settings>()
            .init_resource::<crate::settings::DisplayTest>()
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
        app.world_mut().resource_mut::<PauseMenu>().selected = 4;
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
            pause.selected = 4;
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
    fn successful_save_and_exit_requests_title_without_quitting() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root =
            std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
        let dir = root.join(format!(
            "minicraft-pause-save-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        let paths = save::SavePaths::in_dir(dir.join("saves"));
        let mut app = app();
        app.insert_resource(SaveStore(Ok(paths.clone())));
        app.world_mut().resource_mut::<PauseMenu>().selected = 4;
        app.world_mut()
            .resource_mut::<input::Buttons>()
            .press(input::Action::Confirm);
        app.update();
        assert!(matches!(
            app.world()
                .resource::<NextState<crate::lifecycle::AppState>>(),
            NextState::Pending(crate::lifecycle::AppState::Title)
        ));
        assert!(app.world().resource::<input::Controls>().paused);
        assert!(save::load_from_paths(&paths).unwrap().is_some());
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_back_preserves_pause_and_failed_write_preserves_mixer() {
        let mut app = app();
        app.world_mut().resource_mut::<PauseMenu>().selected = 2;
        app.world_mut()
            .resource_mut::<input::Buttons>()
            .press(input::Action::Confirm);
        app.update();
        assert!(app.world().resource::<PauseMenu>().settings);
        assert!(app.world().resource::<PauseMenu>().error_visible);
        {
            let mut keys = app.world_mut().resource_mut::<input::Buttons>();
            keys.reset_all();
            keys.press(input::Action::Cancel);
        }
        app.update();
        assert!(!app.world().resource::<PauseMenu>().error_visible);
        for action in [
            input::Action::Down,
            input::Action::Down,
            input::Action::Confirm,
        ] {
            let mut keys = app.world_mut().resource_mut::<input::Buttons>();
            keys.reset_all();
            keys.press(action);
            app.update();
        }
        {
            let mut keys = app.world_mut().resource_mut::<input::Buttons>();
            keys.reset_all();
            keys.press(input::Action::Left);
        }
        app.update();
        assert!(
            app.world()
                .resource::<PauseMenu>()
                .feedback
                .starts_with("SETTINGS FAILED")
        );
        assert_eq!(app.world().resource::<crate::audio::Settings>().master, 1.);
        {
            let mut keys = app.world_mut().resource_mut::<input::Buttons>();
            keys.reset_all();
            keys.press(input::Action::Cancel);
        }
        app.update();
        assert!(app.world().resource::<PauseMenu>().settings);
        assert!(!app.world().resource::<PauseMenu>().error_visible);
        {
            let mut keys = app.world_mut().resource_mut::<input::Buttons>();
            keys.reset_all();
            keys.press(input::Action::Cancel);
        }
        app.update();
        assert!(app.world().resource::<PauseMenu>().settings);
        {
            let mut keys = app.world_mut().resource_mut::<input::Buttons>();
            keys.reset_all();
            keys.press(input::Action::Cancel);
        }
        app.update();
        let pause = app.world().resource::<PauseMenu>();
        assert!(!pause.settings);
        assert_eq!(pause.selected, 2);
        assert!(app.world().resource::<input::Controls>().paused);
    }

    #[test]
    fn long_errors_are_paginated_without_resuming() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<PauseMenu>()
            .feedback(false, "ERROR ".repeat(100), 0.);
        app.world_mut()
            .resource_mut::<input::Buttons>()
            .press(input::Action::Right);
        app.update();
        assert_eq!(app.world().resource::<PauseMenu>().error_page, 1);
        assert!(app.world().resource::<input::Controls>().paused);
        let mut keys = app.world_mut().resource_mut::<input::Buttons>();
        keys.reset_all();
        keys.press(input::Action::Cancel);
        app.update();
        assert!(!app.world().resource::<PauseMenu>().error_visible);
        assert!(app.world().resource::<input::Controls>().paused);
    }
}
