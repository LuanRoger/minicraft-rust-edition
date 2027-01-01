//! Native audio replay using the existing capture runner.
use super::*;
use crate::{
    audio::{DebugAction, MusicChannel, Output, Runtime, Settings, Sound, SoundEvent},
    player::gameplay::Game,
    streaming::WorldConfig,
    world::Layer,
};
use bevy_kira_audio::{AudioSource, prelude::AudioChannel};

#[derive(Resource, Default)]
pub(super) struct Run {
    started: Option<Instant>,
    phase: usize,
}

fn report(
    label: &str,
    runtime: &Runtime,
    sources: &Assets<AudioSource>,
    music: &AudioChannel<MusicChannel>,
) {
    let (instances, bytes, next_silence) = runtime.music_inspection(sources);
    let rss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("VmRSS:"))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "VmRSS: unavailable".into());
    println!(
        "audio,{label},instances={instances},effects={},decoded_audio_bytes={bytes},next_silence={next_silence:.1},states={:?},{rss}",
        runtime.effect_count(),
        runtime.music_states(music)
    );
    assert!(instances <= 2);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut runtime: ResMut<Runtime>,
    sources: Res<Assets<AudioSource>>,
    music: Res<AudioChannel<MusicChannel>>,
    mut settings: ResMut<Settings>,
    mut config: ResMut<WorldConfig>,
    mut game: ResMut<Game>,
    player: Single<&Player>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    output: Res<Capture>,
    screen: Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
    mut exit: MessageWriter<AppExit>,
) {
    keys.reset_all();
    let silent_test = std::env::var("MINICRAFT_PLAY").as_deref() == Ok("audio-silent");
    if silent_test && runtime.output == Output::Unavailable {
        if let Some(start) = run.started {
            assert!(
                game.audio.is_empty(),
                "audio events accumulated without output"
            );
            if start.elapsed().as_secs_f32() >= 2.0 {
                println!("audio,unavailable_output,game_continued");
                exit.write(AppExit::Success);
                return;
            }
        } else {
            run.started = Some(Instant::now());
        }
        game.audio.push(SoundEvent {
            sound: Sound::Pickup,
            position: None,
            audition: false,
        });
        return;
    }
    if silent_test && runtime.output == Output::Available {
        println!("audio,unexpected_output");
        exit.write(AppExit::error());
        return;
    }
    if run.started.is_none() {
        if runtime.output == Output::Unavailable {
            println!("audio,output_unavailable");
            exit.write(AppExit::error());
            return;
        }
        if runtime.output != Output::Available {
            return;
        }
        run.started = Some(Instant::now());
        report("initialized", &runtime, &sources, &music);
    }
    let seconds = run.started.unwrap().elapsed().as_secs_f32();
    match run.phase {
        0 => {
            runtime.selected_track = 1;
            runtime.action = Some(DebugAction::PlayMusic);
            run.phase += 1;
        }
        1 if seconds >= 4.0 => {
            report("surface", &runtime, &sources, &music);
            runtime.selected_sound = 0;
            runtime.action = Some(DebugAction::PlaySound);
            run.phase += 1;
        }
        2 if seconds >= 4.3 => {
            runtime.selected_sound = 4;
            runtime.action = Some(DebugAction::PlaySound);
            run.phase += 1;
        }
        3 if seconds >= 4.32 => {
            report("simultaneous_effects", &runtime, &sources, &music);
            assert!(runtime.effect_count() >= 2, "effects did not overlap");
            settings.master = 0.0;
            run.phase += 1;
        }
        4 if seconds >= 5.32 => {
            report("muted", &runtime, &sources, &music);
            settings.master = 1.0;
            settings.music = 0.0;
            run.phase += 1;
        }
        5 if seconds >= 5.6 => {
            game.audio.push(SoundEvent {
                sound: Sound::BossDeath,
                position: Some(player.position() - IVec2::X * 32),
                audition: true,
            });
            println!("audio,spatial_left_near");
            run.phase += 1;
        }
        6 if seconds >= 6.9 => {
            game.audio.push(SoundEvent {
                sound: Sound::BossDeath,
                position: Some(player.position() + IVec2::X * 32),
                audition: true,
            });
            println!("audio,spatial_right_near");
            run.phase += 1;
        }
        7 if seconds >= 8.2 => {
            game.audio.push(SoundEvent {
                sound: Sound::BossDeath,
                position: Some(player.position() - IVec2::X * 160),
                audition: true,
            });
            println!("audio,spatial_left_far");
            run.phase += 1;
        }
        8 if seconds >= 9.5 => {
            settings.music = Settings::default().music;
            run.phase += 1;
        }
        9 if seconds >= 10.0 => {
            runtime.action = Some(DebugAction::PauseMusic);
            run.phase += 1;
        }
        10 if seconds >= 11.0 => {
            runtime.action = Some(DebugAction::ResumeMusic);
            run.phase += 1;
        }
        11 if seconds >= 12.0 => {
            runtime.automatic = true;
            config.layer = Layer::Iron;
            run.phase += 1;
        }
        12 if seconds >= 15.0 => {
            report("iron", &runtime, &sources, &music);
            config.layer = Layer::Gold;
            run.phase += 1;
        }
        13 if seconds >= 15.3 => {
            config.layer = Layer::Lava;
            run.phase += 1;
        }
        14 if seconds >= 15.6 => {
            config.layer = Layer::Dungeon;
            run.phase += 1;
        }
        15 if seconds >= 19.0 => {
            report("transitions", &runtime, &sources, &music);
            keys.press(KeyCode::F10);
            run.phase += 1;
        }
        16 if seconds >= 21.0 => {
            super::save_screen(
                &mut commands,
                &screen,
                output.0.join("audio-debug.png"),
                false,
            );
            run.phase += 1;
        }
        17 if seconds >= 23.0 => {
            runtime.action = Some(DebugAction::StopAll);
            run.phase += 1;
        }
        18 if seconds >= 27.0 => {
            report("stopped", &runtime, &sources, &music);
            exit.write(AppExit::Success);
            run.phase += 1;
        }
        _ => (),
    }
}
