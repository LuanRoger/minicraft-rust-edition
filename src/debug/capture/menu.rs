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
        "menu benchmark {name}: n={n} ms_p50={:.3} p95={:.3} p99={:.3} max={:.3}",
        samples[n / 2],
        samples[(n * 95 / 100).min(n - 1)],
        samples[(n * 99 / 100).min(n - 1)],
        samples[n - 1]
    );
}

fn report_optional(name: &str, samples: &mut [f64]) {
    if samples.is_empty() {
        println!("menu benchmark {name}: unavailable");
    } else {
        report_frames(name, samples);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn settings(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    stream: Res<Stream>,
    ready: Res<crate::rendering::readiness::Readiness>,
    preferences: Res<crate::settings::Store>,
    audio: Res<crate::audio::Settings>,
    particles: Res<crate::rendering::particles::Settings>,
    reflection: Res<crate::rendering::reflection::Frame>,
    gi: Res<crate::lighting::gi::Frame>,
    assets: AssetsUsed,
) {
    use crate::settings::Preset;
    keys.reset_all();
    if *state.get() != AppState::Title
        || stream.loaded.len() != CAPACITY
        || !ready.ready(stream.revision)
    {
        return;
    }
    run.frame += 1;
    let mut capture = |name: &str, end| {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{name}.png")),
            end,
        )
    };
    match run.frame {
        1 | 37 | 69 | 105 | 109 | 125 | 129 | 133 | 149 | 153 | 157 | 161 | 177 | 181 | 185
        | 189 | 193 | 213 | 217 | 221 | 237 | 241 | 251 | 269 | 273 => {
            keys.press(KeyCode::ArrowDown)
        }
        5 | 13 | 41 | 73 | 113 | 137 | 165 | 197 | 225 | 253 | 277 => keys.press(KeyCode::Enter),
        9 => capture("settings", false),
        17 => capture("display", false),
        21 | 49 | 57 | 65 | 81 | 93 | 97 | 101 | 233 | 245 => keys.press(KeyCode::ArrowRight),
        25 => capture("display-confirmation", false),
        29 | 33 | 85 | 121 | 145 | 173 | 205 | 209 | 261 | 265 | 373 | 377 => {
            keys.press(KeyCode::Escape)
        }
        45 => capture("graphics-high", false),
        53 => {
            assert_eq!(preferences.preferences.graphics.named(), Preset::Low);
            assert_eq!(particles.capacity(), 8_192);
            println!(
                "preset low: reflection_target={} gi_target={} rss_kib={:?}",
                reflection.reflection_active(),
                gi.target.is_some(),
                rss_kib()
            );
            assets.report();
            capture("graphics-low", false);
        }
        61 => {
            assert_eq!(preferences.preferences.graphics.named(), Preset::Medium);
            assert_eq!(particles.capacity(), 32_768);
            println!(
                "preset medium: reflection_target={} gi_target={} rss_kib={:?}",
                reflection.reflection_active(),
                gi.target.is_some(),
                rss_kib()
            );
            assets.report();
        }
        67 => {
            assert_eq!(preferences.preferences.graphics.named(), Preset::High);
            assert_eq!(particles.capacity(), 65_536);
            println!(
                "preset high: reflection_target={} gi_target={} rss_kib={:?}",
                reflection.reflection_active(),
                gi.target.is_some(),
                rss_kib()
            );
            assets.report();
        }
        77 => capture("water", false),
        89 => {
            assert_eq!(preferences.preferences.graphics.named(), Preset::Custom);
            capture("graphics-custom", false);
        }
        104 => {
            assert_eq!(particles.capacity(), 65_536);
            assert_eq!(reflection.reflection_active(), reflection.supported);
            assert_eq!(gi.target.is_some(), gi.supported);
            assert!(
                assets.images.len() <= 145,
                "preset switches retained obsolete images"
            );
            println!(
                "second preset cycle: reflection_target={} gi_target={} rss_kib={:?}",
                reflection.reflection_active(),
                gi.target.is_some(),
                rss_kib()
            );
            assets.report();
        }
        117 => capture("lighting", false),
        141 => capture("environment", false),
        169 => capture("particles", false),
        201 => capture("post", false),
        229 => capture("controls", false),
        249 => capture("controls-custom", false),
        257 => capture("bindings", false),
        281 => capture("audio", false),
        frame if (285..=361).contains(&frame) && (frame - 285).is_multiple_of(4) => {
            keys.press(KeyCode::ArrowLeft)
        }
        369 => {
            assert_eq!(preferences.preferences.master, 0.);
            assert_eq!(audio.master, 0.);
            assert_eq!(preferences.preferences.graphics.named(), Preset::High);
            assert_eq!(preferences.preferences.controls.movement_deadzone, 27);
        }
        381 => capture("returned", true),
        _ => {}
    }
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
    gpu_ms: Vec<f64>,
    cpu_ms: Vec<f64>,
    water_ms: Vec<f64>,
    shadow_ms: Vec<f64>,
    gi_ms: Vec<f64>,
    diagnostic_times: [Option<bevy::platform::time::Instant>; 5],
    menu_music: Option<bevy::asset::AssetId<bevy_kira_audio::AudioInstance>>,
    music_start: Option<std::time::Instant>,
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
    world_screen: Single<&RenderTarget, With<TerrainCamera>>,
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
            if name.starts_with("first-world") {
                &world_screen
            } else {
                &screen
            },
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
                12 | 24 | 28 | 52 | 68 | 124 | 128 => keys.press(KeyCode::ArrowDown),
                16 | 32 | 56 | 72 | 96 | 112 | 120 => keys.press(KeyCode::Enter),
                20 => capture("settings", false),
                36 => capture("audio-settings", false),
                40 => keys.press(KeyCode::ArrowLeft),
                44 | 48 | 64 | 80 => keys.press(KeyCode::Escape),
                60 => capture("help", false),
                76 => capture("credits", false),
                84 | 88 | 92 | 104 | 108 => keys.press(KeyCode::ArrowUp),
                100 => capture("new-world", false),
                116 => {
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
                132 => {
                    keys.press(KeyCode::Enter);
                    run.next(1);
                }
                _ => {}
            }
        }
        1 | 4 | 7 => match state.get() {
            AppState::Loading => {
                run.loading_start
                    .get_or_insert_with(std::time::Instant::now);
                run.loading_frames += 1;
                if run.loading_frames == 6 && run.phase == 1 {
                    capture("loading", false);
                }
            }
            AppState::Gameplay => {
                if let Some(start) = run.loading_start.take() {
                    println!(
                        "menu replay entry {} loading_ms={:.2}",
                        run.phase,
                        start.elapsed().as_secs_f64() * 1000.
                    );
                }
                capture(&format!("first-world-{}", run.phase), false);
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
    settings: Res<crate::settings::Store>,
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
                28 => press("Replay Xbox", DPadDown),
                31 => press("Replay Xbox", South),
                34 => press("Replay Xbox", DPadRight),
                37 => {
                    assert_eq!(
                        settings.preferences.graphics.named(),
                        crate::settings::Preset::Low
                    );
                    capture("xbox-graphics", false);
                }
                40 | 43 => press("Replay Xbox", East),
                47 => press("Replay Xbox", DPadUp),
                51 => press("Replay Xbox", South),
                55 => capture("xbox-new-world", false),
                59 => {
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
                46 | 50 | 62 | 86 | 90 => press("Replay Xbox", DPadDown),
                54 | 66 => press("Replay Xbox", South),
                58 => capture("xbox-pause-settings", false),
                70 => press("Replay Xbox", DPadRight),
                74 => {
                    assert_eq!(
                        settings.preferences.graphics.named(),
                        crate::settings::Preset::Medium
                    );
                    capture("xbox-pause-graphics", false);
                }
                78 | 82 => press("Replay Xbox", East),
                94 => {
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
pub(super) fn music(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    stream: Res<Stream>,
    ready: Res<crate::rendering::readiness::Readiness>,
    runtime: Res<crate::audio::Runtime>,
    channel: Res<bevy_kira_audio::AudioChannel<crate::audio::MusicChannel>>,
    sources: Res<Assets<AudioSource>>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy_kira_audio::PlaybackState;
    keys.reset_all();
    let (instances, _, _) = runtime.music_inspection(&sources);
    assert!(instances <= 2);
    if runtime.output == crate::audio::Output::Unavailable {
        println!("menu music replay: output unavailable");
        exit.write(AppExit::Success);
        return;
    }
    match run.phase {
        0 if *state.get() == AppState::Title && ready.ready(stream.revision) => {
            if let Some((id, PlaybackState::Playing { .. })) = runtime.menu_instance(&channel) {
                run.menu_music = Some(id);
                println!(
                    "menu music replay: title playing {:?}",
                    runtime.music_states(&channel)
                );
                run.next(1);
            }
        }
        1 if *state.get() == AppState::Title => {
            run.frame += 1;
            assert_eq!(
                runtime.menu_instance(&channel).map(|(id, _)| id),
                run.menu_music
            );
            match run.frame {
                4 => keys.press(KeyCode::ArrowDown),
                8 | 24 => keys.press(KeyCode::Enter),
                16 => keys.press(KeyCode::Escape),
                20 => keys.press(KeyCode::ArrowUp),
                28 => {
                    keys.press(KeyCode::Enter);
                    run.next(2);
                }
                _ => {}
            }
        }
        2 if *state.get() == AppState::Loading => {
            run.loading_frames += 1;
            assert_eq!(
                runtime.menu_instance(&channel).map(|(id, _)| id),
                run.menu_music
            );
        }
        2 if *state.get() == AppState::Gameplay => {
            assert!(run.loading_frames > 0);
            println!(
                "menu music replay: gameplay transition {:?}",
                runtime.music_states(&channel)
            );
            run.next(3);
            run.music_start = Some(std::time::Instant::now());
        }
        3 if *state.get() == AppState::Gameplay => {
            if run.music_start.unwrap().elapsed().as_secs_f32() >= 4. {
                assert!(runtime.menu_instance(&channel).is_none());
                assert!(
                    runtime
                        .music_states(&channel)
                        .iter()
                        .all(|(name, _)| *name != "menu.mp3")
                );
                keys.press(KeyCode::Escape);
                run.next(4);
            }
        }
        4 if *state.get() == AppState::Pause => {
            run.frame += 1;
            match run.frame {
                4 => keys.press(KeyCode::ArrowUp),
                8 => {
                    keys.press(KeyCode::Enter);
                    run.next(5);
                }
                _ => {}
            }
        }
        5 if *state.get() == AppState::Title && ready.ready(stream.revision) => {
            if let Some((id, PlaybackState::Playing { .. })) = runtime.menu_instance(&channel) {
                assert_ne!(Some(id), run.menu_music);
                println!(
                    "menu music replay: restored {:?}",
                    runtime.music_states(&channel)
                );
                save_screen(
                    &mut commands,
                    &screen,
                    output.0.join("menu-music-return.png"),
                    true,
                );
                run.next(6);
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

#[allow(clippy::too_many_arguments)]
pub(super) fn settings_restart(
    mut run: ResMut<Run>,
    mut commands: Commands,
    state: Res<State<AppState>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<Screen>>,
    stream: Res<Stream>,
    ready: Res<crate::rendering::readiness::Readiness>,
    settings: Res<crate::settings::Store>,
    audio: Res<crate::audio::Settings>,
    water: Res<crate::rendering::WaterSettings>,
    gi: Res<crate::lighting::gi::Settings>,
    gi_frame: Res<crate::lighting::gi::Frame>,
) {
    if *state.get() != AppState::Title || !ready.ready(stream.revision) {
        return;
    }
    assert_eq!(settings.preferences.master, 0.);
    assert_eq!(audio.master, 0.);
    assert_eq!(settings.preferences.controls.movement_deadzone, 27);
    assert_eq!(
        settings.preferences.controls.glyphs,
        crate::settings::Glyphs::Xbox
    );
    assert_eq!(
        settings.preferences.graphics.named(),
        crate::settings::Preset::High
    );
    assert_eq!(
        water.reflections.mode,
        crate::rendering::reflection::Mode::Hardware
    );
    assert_eq!(gi.mode, if gi_frame.supported { 2 } else { 0 });
    run.frame += 1;
    if run.frame == 10 {
        save_screen(
            &mut commands,
            &screen,
            output.0.join("restart-title.png"),
            true,
        );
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

#[allow(clippy::too_many_arguments)]
pub(super) fn measure(
    mut run: ResMut<Run>,
    mut commands: Commands,
    (output, screen): (Res<Capture>, Single<&RenderTarget, With<Screen>>),
    state: Res<State<AppState>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut text: MessageWriter<KeyboardInput>,
    stream: Res<Stream>,
    mut weather: ResMut<Weather>,
    mut clouds: ResMut<Clouds>,
    mut clock: ResMut<WorldClock>,
    diagnostics: Res<DiagnosticsStore>,
    particles: Res<crate::rendering::particles::Settings>,
    reflection: Res<crate::rendering::reflection::Frame>,
    gi: Res<crate::lighting::gi::Frame>,
    assets: AssetsUsed,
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
            if run.frame == 1
                && std::env::var("MINICRAFT_PLAY").as_deref() == Ok("menu-quality-bench")
            {
                let mut conditions = weather.current;
                conditions.coverage = 0.6;
                conditions.thickness = 0.9;
                conditions.wind = 7.;
                conditions.rain = 0.4;
                conditions.humidity = 0.75;
                weather.current = conditions;
                weather.set_target(conditions);
                weather.paused = true;
                clouds.coverage = conditions.coverage;
                clouds.paused = true;
                clock.seek(13.);
                clock.paused = true;
                println!(
                    "quality fixture: seed=42 time=13:00 rain=0.4 camera=spawn resolution=1280x720 zoom=0 particles={} ray_query={} gi_supported={}",
                    particles.capacity(),
                    reflection.supported,
                    gi.supported
                );
            }
            if (46..=165).contains(&run.frame)
                && let Some(ms) = elapsed
            {
                run.gameplay_ms.push(ms);
                let run = &mut *run;
                for (index, (path, samples)) in [
                    ("render/cameras/elapsed_cpu", &mut run.cpu_ms),
                    ("render/cameras/elapsed_gpu", &mut run.gpu_ms),
                    ("render/water_trace/elapsed_gpu", &mut run.water_ms),
                    ("render/object_shadows/elapsed_gpu", &mut run.shadow_ms),
                    ("render/gi_bounce/elapsed_gpu", &mut run.gi_ms),
                ]
                .into_iter()
                .enumerate()
                {
                    if let Some(measurement) = diagnostics
                        .iter()
                        .find(|d| d.path().as_str() == path)
                        .and_then(|d| d.measurement())
                        .filter(|m| {
                            m.value.is_finite() && Some(m.time) != run.diagnostic_times[index]
                        })
                    {
                        run.diagnostic_times[index] = Some(measurement.time);
                        samples.push(measurement.value);
                    }
                }
            }
            if run.frame == 166 {
                report_frames("title", &mut run.title_ms);
                report_frames("gameplay", &mut run.gameplay_ms);
                report_optional("camera_cpu", &mut run.cpu_ms);
                report_optional("camera_gpu", &mut run.gpu_ms);
                report_optional("water_trace_gpu", &mut run.water_ms);
                report_optional("object_shadows_gpu", &mut run.shadow_ms);
                report_optional("gi_bounce_gpu", &mut run.gi_ms);
                println!("menu benchmark rss_kib={:?}", rss_kib());
                assets.report();
                if std::env::var("MINICRAFT_PLAY").as_deref() == Ok("menu-quality-bench") {
                    save_screen(&mut commands, &screen, output.0.join("scene.png"), true);
                } else {
                    exit.write(AppExit::Success);
                }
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
