//! Capture the graded logical canvas without egui or window scaling.
use crate::{
    lighting::{Clouds, Weather, WorldClock},
    player::Player,
    rendering::{TerrainCamera, particles},
    streaming::{CAPACITY, Stream},
};
use bevy::{
    camera::RenderTarget,
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{
        RenderApp,
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        renderer::{PendingCommandBuffers, RenderDevice, RenderGraph, RenderGraphSystems},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    time::TimeUpdateStrategy,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Resource)]
pub(crate) struct Capture(PathBuf, pub(crate) Option<UVec2>);

pub(crate) fn menu_replay() -> bool {
    std::env::var("MINICRAFT_PLAY").is_ok_and(|mode| mode.starts_with("menu"))
}

pub(crate) fn gameplay_replay(capture: Option<Res<Capture>>) -> bool {
    capture.is_some() && !menu_replay()
}

impl Capture {
    pub(crate) fn from_env() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("MINICRAFT_CAPTURE")?);
        std::fs::create_dir_all(&dir).expect("cannot create capture directory");
        assert!(
            dir.read_dir()
                .expect("cannot read capture directory")
                .next()
                .is_none(),
            "MINICRAFT_CAPTURE requires an empty directory"
        );
        let size = std::env::var("MINICRAFT_PLAY")
            .ok()
            .map(|mode| match mode.as_str() {
                "inventory-native"
                | "gamepad-native"
                | "progression-native"
                | "progression-early"
                | "progression-iron"
                | "progression-gold"
                | "menu-native"
                | "menu-settings-native" => UVec2::new(480, 270),
                "inventory-small" => UVec2::new(640, 360),
                "inventory-large"
                | "gamepad-large"
                | "progression-large"
                | "menu-large"
                | "menu-settings-large" => UVec2::new(1920, 1080),
                "small" | "build-small" => UVec2::new(640, 360),
                "large" | "build-large" => UVec2::new(1920, 1080),
                _ => UVec2::new(1280, 720),
            });
        Some(Self(dir, size))
    }
}

pub(super) fn install(app: &mut App) {
    if !app.world().contains_resource::<Capture>() {
        return;
    }
    app.sub_app_mut(RenderApp).add_systems(
        RenderGraph,
        (
            timestamp::<true>.in_set(RenderGraphSystems::Begin),
            timestamp::<false>
                .after(RenderGraphSystems::Render)
                .before(RenderGraphSystems::Submit),
        ),
    );
    if std::env::var("MINICRAFT_PLAY").as_deref() == Ok("field") {
        app.add_systems(PreUpdate, field::drive.after(bevy::input::InputSystems))
            .add_systems(Last, field::record);
        return;
    }
    app.add_systems(
        PostStartup,
        setup.before(crate::player::gameplay::frontend::enter),
    );
    if app.world().resource::<Capture>().1.is_some() {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(
            16_666_667,
        )));
        match std::env::var("MINICRAFT_PLAY").as_deref() {
            Ok(
                "progression" | "progression-native" | "progression-large" | "progression-early"
                | "progression-iron" | "progression-gold",
            ) => {
                app.add_systems(
                    PreUpdate,
                    progression::drive.after(bevy::input::InputSystems),
                );
            }
            Ok("gamepad" | "gamepad-native" | "gamepad-large") => {
                app.add_systems(PreUpdate, gamepad::drive.after(bevy::input::InputSystems));
            }
            Ok("farm") => {
                app.init_resource::<farm::Run>()
                    .add_systems(PreUpdate, farm::drive.after(bevy::input::InputSystems))
                    .add_systems(Last, farm::record);
            }
            Ok("save-write" | "save-read") => {
                app.init_resource::<save_replay::Run>().add_systems(
                    PreUpdate,
                    save_replay::drive.after(bevy::input::InputSystems),
                );
            }
            Ok("combat") => {
                app.add_systems(PreUpdate, combat::drive.after(bevy::input::InputSystems));
            }
            Ok("audio" | "audio-silent") => {
                app.init_resource::<audio::Run>()
                    .add_systems(PreUpdate, audio::drive.after(bevy::input::InputSystems));
            }
            Ok("motion") => {
                app.init_resource::<motion::Run>()
                    .add_systems(PreUpdate, motion::drive.after(bevy::input::InputSystems))
                    .add_systems(Last, motion::record);
            }
            Ok("inventory" | "inventory-small" | "inventory-large" | "inventory-native") => {
                app.add_systems(PreUpdate, build::inventory.after(bevy::input::InputSystems));
            }
            Ok("settings") => {
                app.add_systems(PreUpdate, build::settings.after(bevy::input::InputSystems));
            }
            Ok("menu" | "menu-native" | "menu-large") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::drive.after(bevy::input::InputSystems));
            }
            Ok("menu-gamepad") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::controller.after(bevy::input::InputSystems));
            }
            Ok("menu-music") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::music.after(bevy::input::InputSystems));
            }
            Ok("menu-settings" | "menu-settings-native" | "menu-settings-large") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::settings.after(bevy::input::InputSystems));
            }
            Ok("menu-restart") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::restart.after(bevy::input::InputSystems));
            }
            Ok("menu-settings-restart") => {
                app.init_resource::<menu::Run>().add_systems(
                    PreUpdate,
                    menu::settings_restart.after(bevy::input::InputSystems),
                );
            }
            Ok("menu-video") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::video.after(bevy::input::InputSystems));
            }
            Ok("menu-bench" | "menu-quality-bench") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::measure.after(bevy::input::InputSystems));
            }
            Ok("menu-error") => {
                app.init_resource::<menu::Run>()
                    .add_systems(PreUpdate, menu::error.after(bevy::input::InputSystems));
            }
            Ok("construction") => {
                app.init_resource::<construction::Run>()
                    .add_systems(
                        PreUpdate,
                        construction::drive.after(bevy::input::InputSystems),
                    )
                    .add_systems(Last, construction::record);
            }
            Ok("build" | "build-small" | "build-large") => {
                app.init_resource::<build::Run>()
                    .add_systems(PreUpdate, build::drive.after(bevy::input::InputSystems))
                    .add_systems(Last, build::record);
            }
            Ok("materials") => {
                app.add_systems(PreUpdate, materials::drive.after(bevy::input::InputSystems))
                    .add_systems(Last, materials::record);
            }
            Ok(mode @ ("layers" | "soak")) => {
                let soak = mode == "soak";
                app.insert_resource(layers::Run::new(soak))
                    .add_systems(PreUpdate, layers::drive.after(bevy::input::InputSystems));
                if soak {
                    app.add_systems(Last, layers::soak);
                } else {
                    app.add_systems(Last, layers::record);
                }
            }
            _ => {
                app.init_resource::<play::Run>()
                    .add_systems(PreUpdate, play::drive.after(bevy::input::InputSystems))
                    .add_systems(Last, play::record);
            }
        }
    } else {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(
            66_666_667,
        )))
        .add_systems(
            PreUpdate,
            (|mut keys: ResMut<ButtonInput<KeyCode>>| keys.reset_all())
                .after(bevy::input::InputSystems),
        )
        .add_systems(Last, (capture, measure));
    }
}

mod audio;
mod build;
mod combat;
mod construction;
mod early_journey;
mod farm;
mod field;
mod gamepad;
mod layers;
mod materials;
mod menu;
mod motion;
mod play;
mod progression;
mod save_replay;

fn save_screen(commands: &mut Commands, screen: &RenderTarget, path: PathBuf, end: bool) {
    commands.spawn(Screenshot(screen.clone())).observe(
        move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            shot.image
                .clone()
                .try_into_dynamic()
                .unwrap()
                .into_rgb8()
                .save(&path)
                .expect("cannot write game capture");
            if end {
                exit.write(AppExit::Success);
            }
        },
    );
}

// Individual Bevy pass diagnostics reuse names across cameras. Time their
// command buffers together, excluding swap-chain presentation and readback.
// Spans are thread-local: both endpoints must run on the render thread.
fn timestamp<const START: bool>(world: &mut World) {
    let recorder = world.resource::<DiagnosticsRecorder>();
    let mut encoder = world
        .resource::<RenderDevice>()
        .create_command_encoder(&default());
    if START {
        recorder.begin_time_span(&mut encoder, "cameras".into());
    } else {
        recorder.end_time_span(&mut encoder);
    }
    world
        .resource_mut::<PendingCommandBuffers>()
        .push_encoder(encoder, "capture_timing");
}

fn measure(
    diagnostics: Res<DiagnosticsStore>,
    weather: Res<Weather>,
    mut last: Local<Option<Instant>>,
) {
    let now = Instant::now();
    let Some(prev) = last.replace(now) else {
        return;
    };
    // Avoid readbacks, teleports and the first frames after lighting changes.
    if matches!(weather.tick, 128..=336 | 472..=556 | 2180..=2676 | 2724..=3220) {
        sample(&diagnostics, weather.tick, now - prev);
    }
}

fn sample(diagnostics: &DiagnosticsStore, tick: u64, elapsed: Duration) {
    let ms = |path| {
        diagnostics
            .iter()
            .find(|d| d.path().as_str() == path)
            .and_then(|d| d.value())
            .unwrap_or(f64::NAN)
    };
    println!(
        "sample,{},{:.6},{:.6},{:.6},{:.6}",
        tick,
        elapsed.as_secs_f64() * 1000.,
        ms("render/cameras/elapsed_cpu"),
        ms("render/cameras/elapsed_gpu"),
        ms("render/object_shadows/elapsed_gpu")
    );
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    output: Res<Capture>,
    mut game: ResMut<crate::player::gameplay::Game>,
    mut time: ResMut<Time<Virtual>>,
    mut clock: ResMut<WorldClock>,
    mut weather: ResMut<Weather>,
    mut clouds: ResMut<Clouds>,
    mut particles: ResMut<particles::Settings>,
) {
    if menu_replay() {
        if !matches!(
            std::env::var("MINICRAFT_PLAY").as_deref(),
            Ok("menu-restart" | "menu-settings-restart")
        ) {
            if std::env::var("MINICRAFT_PLAY").as_deref() == Ok("menu-error") {
                std::fs::create_dir_all(output.0.join("saves")).unwrap();
                std::fs::write(output.0.join("saves/world.ron"), b"corrupt replay save").unwrap();
            }
            commands.insert_resource(crate::save::SaveStore(Ok(crate::save::SavePaths::in_dir(
                output.0.join("saves"),
            ))));
            let mut settings = crate::settings::Store::open(Ok(output.0.join("settings.ron")));
            if std::env::var("MINICRAFT_PLAY").as_deref() == Ok("menu-quality-bench") {
                settings.preferences.display.vsync = false;
                settings.preferences.graphics = crate::settings::Graphics::preset(
                    match std::env::var("MINICRAFT_PRESET").as_deref() {
                        Ok("low") => crate::settings::Preset::Low,
                        Ok("medium") => crate::settings::Preset::Medium,
                        _ => crate::settings::Preset::High,
                    },
                );
                if std::env::var("MINICRAFT_REFLECTION").as_deref() == Ok("environment") {
                    settings.preferences.graphics.reflection =
                        crate::settings::Reflection::Environment;
                }
            }
            commands.insert_resource(settings);
        }
        return;
    }
    game.enabled = output.1.is_some();
    if !game.enabled {
        time.pause();
    }
    clock.paused = !matches!(
        std::env::var("MINICRAFT_PLAY").as_deref(),
        Ok("save-write"
            | "save-read"
            | "progression-early"
            | "progression-iron"
            | "progression-gold")
    );
    particles.seed = Some(42);
    if !matches!(
        std::env::var("MINICRAFT_PLAY").as_deref(),
        Ok("progression-early" | "progression-iron" | "progression-gold")
    ) {
        weather.replay(&mut clouds);
    }
}

fn capture(
    mut commands: Commands,
    output: Res<Capture>,
    camera: Single<(&RenderTarget, &Transform), With<TerrainCamera>>,
    mut player: Single<&mut Player>,
    (stream, weather): (Res<Stream>, Res<Weather>),
    (mut time, mut clock): (ResMut<Time<Virtual>>, ResMut<WorldClock>),
    mut warmup: Local<u32>,
) {
    let tick = weather.tick;
    let name = if time.is_paused() {
        if stream.loaded.len() != CAPACITY {
            *warmup = 0;
            return;
        }
        *warmup += 1;
        if *warmup < 80 {
            return;
        }
        *warmup = 0;
        if tick == 60 && player.scouting() {
            player.toggle_scout();
            "crossing"
        } else {
            time.unpause();
            if tick != 60 {
                return;
            }
            "return"
        }
    } else {
        match tick {
            60 => {
                // Hold the player and simulation fixed across the x=0 chunk boundary.
                time.pause();
                player.preview_camera(IVec2::new(-1, 8));
                "start"
            }
            360 => "shore",
            380 => return clock.seek(17.25),
            420 => "sunset",
            440 => return clock.seek(0.),
            580 => "night",
            600 => return clock.seek(12.),
            1500 => "overcast",
            2700 => "rain",
            5100 => "recovery",
            80 | 6300 | 6700 | 6900 => {
                let feet = match weather.tick {
                    80 => IVec2::new(-1544, 1336),
                    6300 => IVec2::new(648, 1640),
                    6700 => IVec2::new(2520, -328),
                    _ => IVec2::new(8, 8),
                };
                player.preview_at(feet);
                time.pause();
                return;
            }
            6600 => "clearing",
            6800 => "mountain",
            7140 => "spawn",
            7200.. => panic!("capture did not finish before the end of the replay"),
            _ => return,
        }
    };
    let (target, transform) = *camera;
    let center = transform.translation.xy().as_ivec2() + stream.origin_pixels();
    println!(
        "capture,{name},{tick},{},{},{:.2}",
        center.x,
        center.y,
        clock.fraction * 24.
    );
    let path = output.0.join(format!("{name}.png"));
    commands.spawn(Screenshot(target.clone())).observe(
        move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            assert_eq!(shot.image.size(), UVec2::new(480, 270));
            shot.image
                .clone()
                .try_into_dynamic()
                .unwrap()
                .to_rgb8()
                .save(&path)
                .expect("cannot write capture");
            if name == "spawn" {
                exit.write(AppExit::Success);
            }
        },
    );
}
