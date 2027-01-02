//! Load and prepare a new world while the decorative world remains displayed.
use super::*;
use crate::{
    lifecycle::AppState,
    lighting::{Clouds, Weather, WorldClock},
    rendering::{ChunkRenderer, TerrainCamera},
    save::{self, SaveData, SaveStore},
    streaming::{Preload, Stream, WorldConfig},
};
use bevy::tasks::{IoTaskPool, Task, futures::check_ready};

struct ReadySave {
    data: SaveData,
    backup: bool,
}

#[derive(Resource, Default)]
pub(super) struct Loading {
    task: Option<Task<Result<ReadySave, String>>>,
    data: Option<ReadySave>,
    preload: Option<Preload>,
    pub(super) progress: (usize, usize),
    pub(super) committed: bool,
}

#[derive(Resource, Default)]
pub(super) struct Fade(f32);

#[derive(Component)]
pub(super) struct FadeOverlay;

pub(super) fn setup_fade(
    mut commands: Commands,
    screen: Single<Entity, With<crate::rendering::presentation::Screen>>,
) {
    commands.spawn((
        FadeOverlay,
        UiTargetCamera(*screen),
        GlobalZIndex(100),
        BackgroundColor(Color::BLACK),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            display: Display::None,
            ..default()
        },
    ));
}

pub(super) fn fade(
    mut fade: ResMut<Fade>,
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    stream: Res<Stream>,
    loading: Res<Loading>,
    readiness: Option<Res<crate::rendering::readiness::Readiness>>,
    mut overlay: Single<(&mut Node, &mut BackgroundColor), With<FadeOverlay>>,
) {
    let (node, color) = &mut *overlay;
    let waiting = readiness.as_ref().is_some_and(|ready| {
        !ready.ready(stream.revision)
            && !ready.failed(stream.revision)
            && (*state.get() == AppState::Title
                || *state.get() == AppState::Loading && loading.committed)
    });
    if waiting {
        node.display = Display::Flex;
        color.0 = Color::BLACK;
    } else if fade.0 <= 0. {
        node.display = Display::None;
    } else {
        node.display = Display::Flex;
        color.0 = Color::BLACK.with_alpha((fade.0 / 0.4).clamp(0., 1.));
        fade.0 = (fade.0 - time.delta_secs()).max(0.);
    }
}

impl Loading {
    pub(super) fn continuing(&mut self, store: &SaveStore) -> Result<(), String> {
        let paths = store.paths().map_err(|error| error.to_string())?.clone();
        *self = Self {
            task: Some(IoTaskPool::get().spawn(async move {
                let loaded = save::load_from_paths(&paths)
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| "No save exists".to_owned())?;
                Ok(ReadySave {
                    data: loaded.data,
                    backup: loaded.from_backup,
                })
            })),
            ..default()
        };
        Ok(())
    }

    pub(super) fn new_world(
        &mut self,
        store: &SaveStore,
        seed: i32,
        confirmed: bool,
    ) -> Result<(), String> {
        let paths = store.paths().map_err(|error| error.to_string())?.clone();
        let mut config = WorldConfig::default();
        config.settings.seed = seed;
        config
            .settings
            .validate()
            .map_err(|error| error.to_string())?;
        let data = save::snapshot(
            &Game::default(),
            &Player::default(),
            &Stream::default(),
            &config,
            &WorldClock::default(),
            &Weather::default(),
            &Clouds::default(),
        );
        *self = Self {
            task: Some(IoTaskPool::get().spawn(async move {
                if confirmed {
                    save::archive_world(&paths).map_err(|error| error.to_string())?;
                } else {
                    for path in [&paths.save, &paths.backup] {
                        match path.try_exists() {
                            Ok(false) => {}
                            Ok(true) => {
                                return Err("A save exists; confirm before creating a world".into());
                            }
                            Err(error) => return Err(format!("Cannot inspect save: {error}")),
                        }
                    }
                }
                Ok(ReadySave {
                    data,
                    backup: false,
                })
            })),
            ..default()
        };
        Ok(())
    }
}

pub(super) fn activate(
    mut loading: ResMut<Loading>,
    mut game: ResMut<Game>,
    mut controls: ResMut<Controls>,
    mut time: ResMut<Time<Virtual>>,
    mut fade: ResMut<Fade>,
) {
    if loading.committed {
        loading.committed = false;
        game.enabled = true;
        controls.paused = false;
        time.unpause();
        fade.0 = 0.4;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn poll(
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    mut loading: ResMut<Loading>,
    mut menu: ResMut<super::frontend::Menu>,
    mut commands: Commands,
    (mut config, mut stream): (ResMut<WorldConfig>, ResMut<Stream>),
    mut renderer: ChunkRenderer,
    (mut player, mut game): (Single<&mut Player>, ResMut<Game>),
    (mut clock, mut weather, mut clouds): (ResMut<WorldClock>, ResMut<Weather>, ResMut<Clouds>),
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut pause: ResMut<super::pause::PauseMenu>,
    readiness: Option<Res<crate::rendering::readiness::Readiness>>,
    keys: Option<Res<Buttons>>,
) {
    if *state.get() != AppState::Loading {
        return;
    }
    if loading.committed {
        if keys
            .as_ref()
            .is_some_and(|keys| keys.just_pressed(Action::Cancel))
        {
            loading.committed = false;
            menu.fail("World loading cancelled");
            next.set(AppState::Title);
        } else if readiness
            .as_ref()
            .is_some_and(|ready| ready.failed(stream.revision))
        {
            loading.committed = false;
            menu.fail("Cannot initialize the renderer");
            next.set(AppState::Title);
        } else if readiness
            .as_ref()
            .is_none_or(|ready| ready.ready(stream.revision))
        {
            next.set(AppState::Gameplay);
        }
        return;
    }
    if let Some(task) = &mut loading.task {
        let Some(result) = check_ready(task) else {
            return;
        };
        loading.task = None;
        match result {
            Ok(data) => loading.data = Some(data),
            Err(error) => {
                menu.fail(error);
                next.set(AppState::Title);
                return;
            }
        }
    }
    if loading.preload.is_none()
        || loading
            .preload
            .as_ref()
            .is_some_and(|preload| preload.preview_revision() != stream.revision)
    {
        let Some(data) = &loading.data else {
            return;
        };
        loading.preload = Some(Preload::new(&mut commands, &data.data, stream.revision));
    }
    let preload = loading.preload.as_mut().unwrap();
    let ready = match preload.poll() {
        Ok(ready) => ready,
        Err(error) => {
            menu.fail(format!("Cannot generate terrain: {error}"));
            loading.preload = None;
            loading.data = None;
            next.set(AppState::Title);
            return;
        }
    };
    loading.progress = loading.preload.as_ref().unwrap().progress();
    if !ready {
        return;
    }
    let data = loading.data.take().unwrap();
    let result = save::apply_save(
        &data.data,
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
        menu.fail(error.to_string());
        loading.preload = None;
        next.set(AppState::Title);
        return;
    }
    config.elevation_view = false;
    let feet = bevy::math::DVec2::from_array(data.data.player.feet)
        .round()
        .as_ivec2();
    loading.preload.take().unwrap().install(
        &mut commands,
        &mut stream,
        &mut renderer,
        &mut camera,
        &mut clouds,
        feet,
    );
    *pause = super::pause::PauseMenu::default();
    if data.backup {
        pause.feedback(true, "LOADED BACKUP SAVE", 4.);
    }
    loading.committed = true;
    if readiness.is_none() {
        next.set(AppState::Gameplay);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{app::TaskPoolPlugin, asset::AssetPlugin, state::app::StatesPlugin};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{Duration, Instant},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let root = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
            let path = root.join(format!(
                "minicraft-loading-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl std::ops::Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(seed: i32) -> SaveData {
        let mut config = WorldConfig::default();
        config.settings.seed = seed;
        save::snapshot(
            &Game::default(),
            &Player::default(),
            &Stream::default(),
            &config,
            &WorldClock::default(),
            &Weather::default(),
            &Clouds::default(),
        )
    }

    fn finish(mut task: Task<Result<ReadySave, String>>) -> Result<ReadySave, String> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(result) = check_ready(&mut task) {
                return result;
            }
            assert!(Instant::now() < deadline, "I/O task did not finish");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn continue_recovers_backup_and_reports_corrupt_or_unsupported_saves() {
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default());
        app.update();
        let dir = TestDir::new();
        let paths = save::SavePaths::in_dir(dir.0.join("saves"));
        let store = SaveStore(Ok(paths.clone()));
        let mut loading = Loading::default();
        loading.continuing(&store).unwrap();
        assert!(finish(loading.task.take().unwrap()).is_err());
        save::save_to_paths(&paths, &fixture(11)).unwrap();
        save::save_to_paths(&paths, &fixture(12)).unwrap();
        let good = fs::read_to_string(&paths.save).unwrap();
        fs::write(&paths.save, b"corrupt").unwrap();
        loading.continuing(&store).unwrap();
        let recovered = finish(loading.task.take().unwrap()).unwrap();
        assert!(recovered.backup);
        assert_eq!(recovered.data.settings.seed, 11);
        fs::write(&paths.backup, b"also corrupt").unwrap();
        loading.continuing(&store).unwrap();
        assert!(finish(loading.task.take().unwrap()).is_err());
        assert_eq!(fs::read(&paths.save).unwrap(), b"corrupt");
        fs::write(&paths.save, good.replacen("schema=1", "schema=999", 1)).unwrap();
        loading.continuing(&store).unwrap();
        assert!(
            finish(loading.task.take().unwrap())
                .err()
                .unwrap()
                .contains("schema 999")
        );
    }

    #[test]
    fn archive_failure_and_unconfirmed_save_preserve_original() {
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default());
        app.update();
        let dir = TestDir::new();
        let paths = save::SavePaths::in_dir(dir.0.join("saves"));
        save::save_to_paths(&paths, &fixture(42)).unwrap();
        let original = fs::read(&paths.save).unwrap();
        let settings_path = dir.0.join("settings.ron");
        fs::write(&settings_path, b"unchanged settings").unwrap();
        let store = SaveStore(Ok(paths.clone()));
        let mut loading = Loading::default();
        loading.new_world(&store, -17, false).unwrap();
        assert!(finish(loading.task.take().unwrap()).is_err());
        assert_eq!(fs::read(&paths.save).unwrap(), original);
        fs::create_dir(&paths.backup).unwrap();
        loading.new_world(&store, -17, true).unwrap();
        assert!(finish(loading.task.take().unwrap()).is_err());
        assert_eq!(fs::read(&paths.save).unwrap(), original);
        fs::remove_dir(&paths.backup).unwrap();
        loading.new_world(&store, -17, true).unwrap();
        let fresh = finish(loading.task.take().unwrap()).unwrap();
        assert_eq!(fresh.data.settings.seed, -17);
        assert_eq!(
            fresh.data.settings.frequency,
            crate::world::Settings::default().frequency
        );
        assert!(fresh.data.game.bag.slots.iter().all(Option::is_none));
        assert_eq!(fs::read(&paths.save).unwrap(), original);
        assert!(fs::read_dir(&paths.dir).unwrap().flatten().any(|entry| {
            entry.file_name().to_string_lossy().starts_with("archive-")
                && fs::read(entry.path().join("world.ron")).is_ok_and(|bytes| bytes == original)
        }));
        assert_eq!(fs::read(settings_path).unwrap(), b"unchanged settings");
    }

    #[test]
    fn preview_remains_until_prepared_world_commits() {
        let dir = TestDir::new();
        let paths = save::SavePaths::in_dir(dir.0.join("saves"));
        save::save_to_paths(&paths, &fixture(-117)).unwrap();
        let preferences = dir.0.join("settings.ron");
        fs::write(&preferences, b"unchanged preferences").unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), StatesPlugin))
            .insert_state(AppState::Title)
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<crate::lighting::TerrainMaterial>()
            .init_asset::<crate::rendering::WaterMaterial>()
            .init_asset::<crate::rendering::FloorMaterial>()
            .init_resource::<crate::rendering::presentation::FloorTarget>()
            .init_resource::<crate::rendering::reflection::Frame>()
            .init_resource::<crate::rendering::WaterSettings>()
            .init_resource::<crate::lighting::LightMap>()
            .init_resource::<WorldConfig>()
            .init_resource::<Stream>()
            .init_resource::<Game>()
            .init_resource::<WorldClock>()
            .init_resource::<Weather>()
            .init_resource::<Clouds>()
            .init_resource::<Controls>()
            .init_resource::<super::super::frontend::Menu>()
            .init_resource::<super::super::pause::PauseMenu>()
            .init_resource::<Loading>()
            .init_resource::<Fade>()
            .init_resource::<crate::rendering::readiness::Readiness>()
            .add_systems(Startup, crate::rendering::load_tileset)
            .add_systems(Update, (crate::streaming::stream_chunks, poll).chain())
            .add_systems(OnEnter(AppState::Gameplay), activate);
        app.world_mut().resource_mut::<Game>().enabled = false;
        app.world_mut().spawn(Player::default());
        app.world_mut().spawn((Camera2d, TerrainCamera));
        let deadline = Instant::now() + Duration::from_secs(20);
        while app.world().resource::<Stream>().loaded.len() != crate::streaming::CAPACITY {
            app.update();
            assert!(Instant::now() < deadline, "preview did not load");
            std::thread::sleep(Duration::from_millis(1));
        }
        let old: Vec<_> = app
            .world()
            .resource::<Stream>()
            .loaded
            .values()
            .map(|(entity, _)| *entity)
            .collect();
        app.world_mut()
            .resource_mut::<Loading>()
            .continuing(&SaveStore(Ok(paths.clone())))
            .unwrap();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Loading);
        let mut saw_progress = false;
        let mut saw_render_wait = false;
        while *app.world().resource::<State<AppState>>().get() != AppState::Gameplay {
            app.update();
            let loading = app.world().resource::<Loading>();
            if *app.world().resource::<State<AppState>>().get() == AppState::Loading
                && loading.progress.0 > 0
                && !loading.committed
            {
                saw_progress = true;
                assert_eq!(app.world().resource::<WorldConfig>().settings.seed, 42);
                assert!(
                    old.iter()
                        .all(|entity| app.world().get_entity(*entity).is_ok())
                );
                assert!(!app.world().resource::<Game>().enabled);
            }
            if loading.committed {
                assert_eq!(
                    *app.world().resource::<State<AppState>>().get(),
                    AppState::Loading
                );
                assert!(!app.world().resource::<Game>().enabled);
                if saw_render_wait {
                    let revision = app.world().resource::<Stream>().revision;
                    app.world()
                        .resource::<crate::rendering::readiness::Readiness>()
                        .mark_ready(revision);
                }
                saw_render_wait = true;
            }
            assert!(Instant::now() < deadline, "world did not load");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(saw_progress);
        assert!(saw_render_wait);
        assert_eq!(app.world().resource::<WorldConfig>().settings.seed, -117);
        assert!(app.world().resource::<Game>().enabled);
        assert_eq!(
            app.world().resource::<Stream>().loaded.len(),
            crate::streaming::CAPACITY
        );
        assert!(
            old.iter()
                .all(|entity| app.world().get_entity(*entity).is_err())
        );
        assert_eq!(fs::read(preferences).unwrap(), b"unchanged preferences");
        let revision = app.world().resource::<Stream>().revision;
        app.update();
        assert_eq!(app.world().resource::<Stream>().revision, revision);
        assert_eq!(
            app.world().resource::<Stream>().loaded.len(),
            crate::streaming::CAPACITY
        );

        app.world_mut().resource_mut::<Game>().enabled = false;
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Title);
        app.world_mut()
            .resource_mut::<Loading>()
            .continuing(&SaveStore(Ok(paths.clone())))
            .unwrap();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Loading);
        let deadline = Instant::now() + Duration::from_secs(20);
        while app.world().resource::<Loading>().progress.0 == 0 {
            app.update();
            assert!(Instant::now() < deadline, "second load did not start");
            std::thread::sleep(Duration::from_millis(1));
        }
        let old_revision = app.world().resource::<Stream>().revision;
        app.world_mut().resource_mut::<WorldConfig>().settings.seed = 17;
        app.update();
        let revision = app.world().resource::<Stream>().revision;
        assert_ne!(revision, old_revision);
        assert_eq!(
            app.world()
                .resource::<Loading>()
                .preload
                .as_ref()
                .unwrap()
                .preview_revision(),
            revision
        );
        while *app.world().resource::<State<AppState>>().get() != AppState::Gameplay {
            app.update();
            if app.world().resource::<Loading>().committed {
                let revision = app.world().resource::<Stream>().revision;
                app.world()
                    .resource::<crate::rendering::readiness::Readiness>()
                    .mark_ready(revision);
            }
            assert!(Instant::now() < deadline, "restarted load did not finish");
            std::thread::sleep(Duration::from_millis(1));
        }
        let config = app.world().resource::<WorldConfig>();
        assert_eq!(config.settings.seed, -117);
        let expected = crate::world::generate_layer(&config.settings, config.layer, 0, 0)
            .unwrap()
            .0;
        let stream = app.world().resource::<Stream>();
        let actual = &stream.loaded[&IVec2::ZERO].1;
        for cell in [IVec2::ZERO, IVec2::new(17, 23), IVec2::new(63, 63)] {
            assert_eq!(actual.tile(cell.x, cell.y), expected.tile(cell.x, cell.y));
        }

        fs::write(&paths.save, b"broken save").unwrap();
        app.world_mut().resource_mut::<Game>().enabled = false;
        app.world_mut()
            .resource_mut::<Loading>()
            .continuing(&SaveStore(Ok(paths.clone())))
            .unwrap();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Loading);
        let mut entered_loading = false;
        loop {
            app.update();
            let state = *app.world().resource::<State<AppState>>().get();
            entered_loading |= state == AppState::Loading;
            if entered_loading && state == AppState::Title {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "failed load did not return to title"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            !app.world()
                .resource::<super::super::frontend::Menu>()
                .error
                .is_empty()
        );
        assert_eq!(fs::read(&paths.save).unwrap(), b"broken save");
    }
}
