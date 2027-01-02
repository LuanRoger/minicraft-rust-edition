//! Exercise repeated title and gameplay transitions with isolated saves.
use super::*;
use crate::{
    lifecycle::AppState,
    player::{Player, gameplay::Game},
    rendering::presentation::{Screen, TerrainCamera},
    streaming::WorldConfig,
};
use bevy::input::{
    ButtonState,
    keyboard::{Key, KeyboardInput},
};
use bevy_kira_audio::prelude::{AudioSource, SpatialAudioEmitter};

type EntityKinds<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static Node>,
        Option<&'static Sprite>,
        Option<&'static Mesh2d>,
        Option<&'static SpatialAudioEmitter>,
        Option<&'static crate::player::gameplay::creatures::Actor>,
    ),
>;

#[derive(Clone, Copy, Debug)]
struct Counts {
    total: usize,
    nodes: usize,
    sprites: usize,
    meshes: usize,
    emitters: usize,
    actors: usize,
}

fn counts(entities: &EntityKinds) -> Counts {
    let mut counts = Counts {
        total: 0,
        nodes: 0,
        sprites: 0,
        meshes: 0,
        emitters: 0,
        actors: 0,
    };
    for (_, node, sprite, mesh, emitter, actor) in entities {
        counts.total += 1;
        counts.nodes += usize::from(node.is_some());
        counts.sprites += usize::from(sprite.is_some());
        counts.meshes += usize::from(mesh.is_some());
        counts.emitters += usize::from(emitter.is_some());
        counts.actors += usize::from(actor.is_some());
    }
    counts
}

fn rss_kib() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find(|line| line.starts_with("VmRSS:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn report_frames(name: &str, samples: &mut [f64]) {
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    println!(
        "menu benchmark {name}: n={n} frame_ms_p50={:.3} p95={:.3} max={:.3}",
        samples[n / 2],
        samples[(n * 95 / 100).min(n - 1)],
        samples[n - 1]
    );
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct AssetsUsed<'w> {
    images: Res<'w, Assets<Image>>,
    terrain: Res<'w, Assets<crate::lighting::TerrainMaterial>>,
    water: Res<'w, Assets<crate::rendering::WaterMaterial>>,
    floors: Res<'w, Assets<crate::rendering::FloorMaterial>>,
    sounds: Res<'w, Assets<AudioSource>>,
    audio: Res<'w, crate::audio::Runtime>,
}

impl AssetsUsed<'_> {
    fn report(&self) {
        println!(
            "assets: images={} terrain={} water={} floors={} audio_sources={} music={:?}",
            self.images.len(),
            self.terrain.len(),
            self.water.len(),
            self.floors.len(),
            self.sounds.len(),
            self.audio.music_inspection(&self.sounds),
        );
    }
}

#[derive(Resource, Default)]
pub(super) struct Run {
    phase: u8,
    frame: u32,
    loading_frames: u32,
    old_save: Vec<u8>,
    settings: Vec<u8>,
    gameplay_entities: Option<Counts>,
    previous: Option<std::time::Instant>,
    loading_start: Option<std::time::Instant>,
    title_ms: Vec<f64>,
    gameplay_ms: Vec<f64>,
}

impl Run {
    fn next(&mut self, phase: u8) {
        self.phase = phase;
        self.frame = 0;
        self.loading_frames = 0;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut text: MessageWriter<KeyboardInput>,
    stream: Res<Stream>,
    config: Res<WorldConfig>,
    game: Res<Game>,
    players: Query<Entity, With<Player>>,
    cameras: Query<Entity, With<TerrainCamera>>,
    entities: EntityKinds,
    assets: AssetsUsed,
) {
    keys.reset_all();
    assert_eq!(players.iter().count(), 1);
    assert_eq!(cameras.iter().count(), 1);
    let mut capture = |name: &str, end| {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{name}.png")),
            end,
        );
    };
    match run.phase {
        0 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            assert!(!game.enabled, "gameplay enabled on the title");
            run.frame += 1;
            match run.frame {
                1 => {
                    println!(
                        "menu replay title 0: {:?}, rss_kib={:?}",
                        counts(&entities),
                        rss_kib()
                    );
                    assets.report();
                }
                8 => capture("main", false),
                12 | 28 | 44 => keys.press(KeyCode::ArrowDown),
                16 | 32 | 48 | 72 | 88 | 96 => keys.press(KeyCode::Enter),
                20 => capture("settings", false),
                22 => keys.press(KeyCode::ArrowLeft),
                24 | 40 | 56 => keys.press(KeyCode::Escape),
                36 => capture("help", false),
                52 => capture("credits", false),
                60 | 64 | 68 | 80 | 84 => keys.press(KeyCode::ArrowUp),
                76 => capture("new-world", false),
                92 => {
                    for (key_code, digit) in [(KeyCode::Digit4, "4"), (KeyCode::Digit2, "2")] {
                        text.write(KeyboardInput {
                            key_code,
                            logical_key: Key::Character(digit.into()),
                            state: ButtonState::Pressed,
                            text: Some(digit.into()),
                            repeat: false,
                            window: Entity::PLACEHOLDER,
                        });
                    }
                }
                100 | 104 => keys.press(KeyCode::ArrowDown),
                108 => {
                    keys.press(KeyCode::Enter);
                    run.next(1);
                }
                _ => {}
            }
        }
        1 | 4 | 7 => match state.get() {
            AppState::Loading => {
                run.loading_frames += 1;
                if run.loading_frames == 6 && run.phase == 1 {
                    capture("loading", false);
                }
            }
            AppState::Gameplay => {
                let next = match run.phase {
                    1 => 2,
                    4 => 5,
                    _ => 8,
                };
                run.next(next);
            }
            _ => {}
        },
        2 | 5
            if matches!(state.get(), AppState::Gameplay | AppState::Pause)
                && stream.loaded.len() == CAPACITY =>
        {
            run.frame += 1;
            if run.frame == 1 {
                assert_eq!(config.settings.seed, 42);
                assert!(game.bag.slots.iter().all(Option::is_none));
                let current = counts(&entities);
                println!("menu replay gameplay {}: {current:?}", run.phase);
                if let Some(count) = run.gameplay_entities {
                    assert_eq!(current.nodes, count.nodes);
                    assert_eq!(current.meshes, count.meshes);
                    assert_eq!(current.actors, count.actors);
                } else {
                    run.gameplay_entities = Some(current);
                }
            }
            match (run.phase, run.frame) {
                (2, 55) => capture("gameplay", false),
                (_, 60) => keys.press(KeyCode::Escape),
                (2, 68) => capture("pause", false),
                (2, 72 | 76) => keys.press(KeyCode::ArrowDown),
                (2, 80) => keys.press(KeyCode::Enter),
                (2, 86) => capture("pause-settings", false),
                (2, 90) => keys.press(KeyCode::Escape),
                (2, 94) => keys.press(KeyCode::ArrowDown),
                (2, 98) => keys.press(KeyCode::Enter),
                (2, 104) => capture("pause-help", false),
                (2, 108) => keys.press(KeyCode::Escape),
                (2, 112) => keys.press(KeyCode::ArrowDown),
                (2, 116) => {
                    keys.press(KeyCode::Enter);
                    run.next(3);
                }
                (5, 68) => keys.press(KeyCode::ArrowUp),
                (5, 72) => {
                    keys.press(KeyCode::Enter);
                    run.next(6);
                }
                _ => {}
            }
        }
        3 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            assert!(!game.enabled);
            run.frame += 1;
            match run.frame {
                1 => {
                    println!(
                        "menu replay title 3: {:?}, rss_kib={:?}",
                        counts(&entities),
                        rss_kib()
                    );
                    assets.report();
                    run.old_save = std::fs::read(output.0.join("saves/world.ron")).unwrap();
                    run.settings = std::fs::read(output.0.join("settings.ron")).unwrap();
                }
                5 => capture("continued-title", false),
                9 => keys.press(KeyCode::ArrowDown),
                13 | 17 => keys.press(KeyCode::Enter),
                23 => capture("confirmation", false),
                27 | 31 => keys.press(KeyCode::Escape),
                35 => keys.press(KeyCode::ArrowUp),
                39 => {
                    keys.press(KeyCode::Enter);
                    run.next(4);
                }
                _ => {}
            }
        }
        6 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            assert!(!game.enabled);
            run.frame += 1;
            match run.frame {
                1 => {
                    println!(
                        "menu replay title 6: {:?}, rss_kib={:?}",
                        counts(&entities),
                        rss_kib()
                    );
                    assets.report();
                    run.old_save = std::fs::read(output.0.join("saves/world.ron")).unwrap();
                    assert_eq!(
                        std::fs::read(output.0.join("settings.ron")).unwrap(),
                        run.settings
                    );
                }
                5 => keys.press(KeyCode::ArrowDown),
                9 | 13 => keys.press(KeyCode::Enter),
                17 => keys.press(KeyCode::ArrowUp),
                21 => {
                    keys.press(KeyCode::Enter);
                    run.next(7);
                }
                _ => {}
            }
        }
        8 if *state.get() == AppState::Gameplay && stream.loaded.len() == CAPACITY => {
            run.frame += 1;
            if run.frame == 55 {
                assert!(game.bag.slots.iter().all(Option::is_none));
                assert_eq!(
                    std::fs::read(output.0.join("saves/world.ron")).unwrap(),
                    run.old_save,
                    "unsaved world replaced the previous save"
                );
                assert!(output.0.join("saves/archive-000001/world.ron").exists());
                assert_eq!(
                    std::fs::read(output.0.join("settings.ron")).unwrap(),
                    run.settings
                );
                let current = counts(&entities);
                let baseline = run.gameplay_entities.unwrap();
                println!(
                    "menu replay gameplay 8: {current:?}; baseline: {baseline:?}; rss_kib={:?}",
                    rss_kib()
                );
                assets.report();
                assert_eq!(current.nodes, baseline.nodes);
                assert_eq!(current.meshes, baseline.meshes);
                assert_eq!(current.actors, baseline.actors);
                capture("new-world-gameplay", true);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn controller(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut pads: Query<(&Name, &mut Gamepad)>,
    stream: Res<Stream>,
    game: Res<Game>,
) {
    use GamepadButton::*;
    keys.reset_all();
    let mut press = |name: &str, button| {
        let (_, mut pad) = pads.iter_mut().find(|(n, _)| n.as_str() == name).unwrap();
        pad.digital_mut().reset_all();
        pad.digital_mut().press(button);
        pad.digital_mut().release(button);
    };
    let mut capture = |name: &str, end| {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{name}.png")),
            end,
        );
    };
    match run.phase {
        0 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            run.frame += 1;
            match run.frame {
                1 => {
                    commands.spawn((Name::new("Replay Xbox"), Gamepad::default()));
                    commands.spawn((Name::new("Replay DualSense"), Gamepad::default()));
                }
                5 => press("Replay DualSense", DPadDown),
                9 => capture("playstation-menu", false),
                12 => keys.press(KeyCode::ArrowUp),
                15 => capture("keyboard-menu", false),
                18 => press("Replay Xbox", DPadDown),
                22 => capture("xbox-menu", false),
                25 => press("Replay Xbox", South),
                28 => press("Replay Xbox", DPadLeft),
                31 => press("Replay Xbox", East),
                35 => press("Replay Xbox", DPadUp),
                39 => press("Replay Xbox", South),
                43 => capture("xbox-new-world", false),
                47 => {
                    press("Replay Xbox", South);
                    run.next(1);
                }
                _ => {}
            }
        }
        1 if *state.get() == AppState::Gameplay => run.next(2),
        2 if matches!(state.get(), AppState::Gameplay | AppState::Pause) => {
            run.frame += 1;
            match run.frame {
                35 => press("Replay Xbox", Start),
                42 => capture("xbox-pause", false),
                46 => press("Replay Xbox", DPadUp),
                50 => {
                    press("Replay Xbox", South);
                    run.next(3);
                }
                _ => {}
            }
        }
        3 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            assert!(!game.enabled);
            assert!(output.0.join("saves/world.ron").exists());
            run.frame += 1;
            if run.frame == 10 {
                capture("xbox-return-title", true);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn restart(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    stream: Res<Stream>,
    config: Res<WorldConfig>,
    settings: Res<crate::settings::Store>,
    audio: Res<crate::audio::Settings>,
    game: Res<Game>,
) {
    keys.reset_all();
    match run.phase {
        0 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            assert_eq!(settings.preferences.master, 0.95);
            assert_eq!(audio.master, 0.95);
            run.frame += 1;
            if run.frame == 10 {
                keys.press(KeyCode::Enter);
                run.next(1);
            }
        }
        1 if *state.get() == AppState::Gameplay && stream.loaded.len() == CAPACITY => {
            assert_eq!(config.settings.seed, 42);
            assert!(game.bag.slots.iter().all(Option::is_none));
            run.frame += 1;
            if run.frame == 55 {
                save_screen(
                    &mut commands,
                    &screen,
                    output.0.join("restart-continued.png"),
                    true,
                );
            }
        }
        _ => {}
    }
}

pub(super) fn video(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    stream: Res<Stream>,
) {
    keys.reset_all();
    let active = match run.phase {
        0 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            run.frame += 1;
            match run.frame {
                25 | 33 => keys.press(KeyCode::Enter),
                34 => run.phase = 1,
                _ => {}
            }
            true
        }
        1 if *state.get() == AppState::Loading => true,
        1 if *state.get() == AppState::Gameplay => {
            run.phase = 2;
            run.frame = 0;
            true
        }
        2 if *state.get() == AppState::Gameplay => {
            run.frame += 1;
            true
        }
        _ => false,
    };
    if !active {
        return;
    }
    run.loading_frames += 1;
    if run.loading_frames.is_multiple_of(4) {
        let end = run.phase == 2 && run.frame >= 80;
        save_screen(
            &mut commands,
            &screen,
            output
                .0
                .join(format!("frame-{:04}.png", run.loading_frames / 4)),
            end,
        );
        if end {
            run.phase = 3;
        }
    }
}

pub(super) fn measure(
    mut run: ResMut<Run>,
    state: Res<State<AppState>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut text: MessageWriter<KeyboardInput>,
    stream: Res<Stream>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = std::time::Instant::now();
    let elapsed = run
        .previous
        .replace(now)
        .map(|previous| now.duration_since(previous).as_secs_f64() * 1000.);
    keys.reset_all();
    match run.phase {
        0 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            run.frame += 1;
            if (46..=165).contains(&run.frame)
                && let Some(ms) = elapsed
            {
                run.title_ms.push(ms);
            }
            match run.frame {
                170 | 182 | 190 | 202 => keys.press(KeyCode::Enter),
                174 | 178 => keys.press(KeyCode::ArrowUp),
                186 => {
                    for (key_code, digit) in [(KeyCode::Digit4, "4"), (KeyCode::Digit2, "2")] {
                        text.write(KeyboardInput {
                            key_code,
                            logical_key: Key::Character(digit.into()),
                            state: ButtonState::Pressed,
                            text: Some(digit.into()),
                            repeat: false,
                            window: Entity::PLACEHOLDER,
                        });
                    }
                }
                194 | 198 => keys.press(KeyCode::ArrowDown),
                203 => run.phase = 1,
                _ => {}
            }
        }
        1 if *state.get() == AppState::Loading => {
            run.loading_start.get_or_insert(now);
        }
        1 if *state.get() == AppState::Gameplay => {
            if let Some(start) = run.loading_start.take() {
                println!(
                    "menu benchmark loading_ms={:.2}",
                    now.duration_since(start).as_secs_f64() * 1000.
                );
            }
            run.next(2);
        }
        2 if *state.get() == AppState::Gameplay => {
            run.frame += 1;
            if (46..=165).contains(&run.frame)
                && let Some(ms) = elapsed
            {
                run.gameplay_ms.push(ms);
            }
            if run.frame == 166 {
                report_frames("title", &mut run.title_ms);
                report_frames("gameplay", &mut run.gameplay_ms);
                println!("menu benchmark rss_kib={:?}", rss_kib());
                exit.write(AppExit::Success);
                run.phase = 3;
            }
        }
        _ => {}
    }
}

pub(super) fn error(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    stream: Res<Stream>,
) {
    keys.reset_all();
    match run.phase {
        0 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            run.frame += 1;
            if run.frame == 8 {
                keys.press(KeyCode::Enter);
                run.next(1);
            }
        }
        1 if *state.get() == AppState::Loading => run.loading_frames += 1,
        1 if *state.get() == AppState::Title && run.loading_frames > 0 => {
            run.next(2);
        }
        2 if *state.get() == AppState::Title && stream.loaded.len() == CAPACITY => {
            run.frame += 1;
            if run.frame == 8 {
                assert_eq!(
                    std::fs::read(output.0.join("saves/world.ron")).unwrap(),
                    b"corrupt replay save"
                );
                save_screen(
                    &mut commands,
                    &screen,
                    output.0.join("load-error.png"),
                    true,
                );
            }
        }
        _ => {}
    }
}
