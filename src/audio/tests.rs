use super::*;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::transform::TransformPlugin,
        GameAudioPlugin,
    ))
    .init_resource::<Stream>()
    .init_resource::<Game>();
    app.world_mut().spawn(Player::default());
    app
}

#[test]
fn every_layer_has_a_track_and_surface_has_alternatives() {
    for layer in Layer::ALL {
        assert!(
            TRACKS
                .iter()
                .any(|(_, track_layer, _)| *track_layer == Some(layer))
        );
    }
    assert_eq!(
        TRACKS
            .iter()
            .filter(|(_, layer, _)| *layer == Some(Layer::Surface))
            .count(),
        2
    );
    assert_eq!(TRACKS[MENU_TRACK].0, "menu.mp3");
    assert_eq!(TRACKS[MENU_TRACK].1, None);
}

#[test]
fn selection_avoids_repeat_and_skips_failed_assets() {
    let mut runtime = Runtime::default();
    for _ in 0..100 {
        let selected = runtime.select_track(Layer::Surface).unwrap();
        assert_ne!(Some(selected), runtime.last_track);
        runtime.last_track = Some(selected);
    }
    runtime.failed[1] = true;
    assert_eq!(runtime.select_track(Layer::Surface), Some(2));
    runtime.failed[2] = true;
    assert_eq!(runtime.select_track(Layer::Surface), None);
}

#[test]
fn delays_stay_within_adjustable_bounds() {
    let mut runtime = Runtime::default();
    for _ in 0..100 {
        assert!((5.0..=15.0).contains(&runtime.delay(5.0, 15.0)));
        assert!((60.0..=180.0).contains(&runtime.delay(60.0, 180.0)));
    }
    assert_eq!(runtime.delay(5.0, 3.0), 5.0);
    assert!((0.0..=15.0).contains(&runtime.delay(-5.0, 15.0)));
    assert_eq!(duration(f32::NAN), Duration::ZERO);
    runtime.music_started(1, &Settings::default());
    assert!((60.0..=180.0).contains(&runtime.countdown));
}

#[test]
fn zero_volume_is_silence_and_history_is_bounded() {
    assert_eq!(decibels(0.0), -60.0);
    assert_eq!(decibels(1.0), 0.0);
    let mut runtime = Runtime::default();
    for i in 0..100 {
        runtime.record(i.to_string());
    }
    assert_eq!(runtime.history.len(), HISTORY);
    assert_eq!(runtime.history.front().unwrap(), "36");
}

#[test]
fn master_and_channel_mutes_silence_the_expected_mix() {
    let mut settings = Settings::default();
    let normal = levels(&settings);
    assert!(normal.iter().all(|level| *level > -60.0));
    settings.mute[1] = true;
    let muted = levels(&settings);
    assert_eq!(muted[1], -60.0);
    assert_eq!(muted[0], normal[0]);
    settings.master = 0.0;
    assert_eq!(levels(&settings), [-60.0; 4]);
    settings.master = f32::NAN;
    assert_eq!(levels(&settings), [-60.0; 4]);
}

#[test]
fn important_and_nearby_events_take_priority_at_extreme_coordinates() {
    let listener = IVec2::new(i32::MIN, i32::MIN);
    let mut events = [
        SoundEvent {
            sound: Sound::Pickup,
            position: Some(IVec2::MAX),
            audition: false,
        },
        SoundEvent {
            sound: Sound::Pickup,
            position: Some(listener + IVec2::X),
            audition: false,
        },
        SoundEvent {
            sound: Sound::Death,
            position: None,
            audition: false,
        },
    ];
    prioritize(&mut events, listener);
    assert!(matches!(events[0].sound, Sound::Death));
    assert_eq!(events[1].position, Some(listener + IVec2::X));
    assert_eq!(relative(listener + IVec2::X, listener), Vec2::X);
}

#[test]
fn initial_spatial_levels_match_kiras_distance_and_stereo_positioning() {
    assert_eq!(initial_spatial(Vec2::ZERO, 100.0), (0.0, 0.0));
    assert_eq!(initial_spatial(Vec2::new(-50.0, 0.0), 100.0), (-30.0, -1.0));
    assert_eq!(initial_spatial(Vec2::new(50.0, 0.0), 100.0), (-30.0, 1.0));
    assert_eq!(initial_spatial(Vec2::new(0.0, 200.0), 100.0), (-60.0, 0.0));
    let (volume, pan) = initial_spatial(Vec2::new(3.0, 4.0), 10.0);
    assert_eq!(volume, -30.0);
    assert!((pan - 0.6).abs() < 1e-6);
}

#[test]
fn unavailable_output_discards_gameplay_events_without_backlog() {
    let mut app = app();
    app.world_mut().resource_mut::<Runtime>().output = Output::Unavailable;
    for _ in 0..3 {
        app.world_mut()
            .resource_mut::<Game>()
            .audio
            .push(SoundEvent {
                sound: Sound::Pickup,
                position: Some(IVec2::ZERO),
                audition: false,
            });
        app.update();
        assert!(app.world().resource::<Game>().audio.is_empty());
        assert!(app.world().resource::<Runtime>().active_effects.is_empty());
    }
}

#[test]
fn paused_events_are_discarded_before_resume() {
    let mut app = app();
    app.world_mut().resource_mut::<Runtime>().output = Output::Available;
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.world_mut()
        .resource_mut::<Game>()
        .audio
        .push(SoundEvent {
            sound: Sound::Pickup,
            position: Some(IVec2::ZERO),
            audition: false,
        });
    app.update();
    assert!(app.world().resource::<Game>().audio.is_empty());
    assert!(app.world().resource::<Runtime>().active_effects.is_empty());
    app.world_mut().resource_mut::<Time<Virtual>>().unpause();
    app.update();
    assert!(app.world().resource::<Runtime>().active_effects.is_empty());
}

#[test]
fn rapid_layer_changes_and_same_layer_reset_cancel_obsolete_requests() {
    let mut app = app();
    let missing = app
        .world()
        .resource::<AssetServer>()
        .load("missing-test-track.mp3");
    {
        let mut runtime = app.world_mut().resource_mut::<Runtime>();
        runtime.output = Output::Available;
        runtime.layer = Some(Layer::Surface);
        runtime.revision = Some(0);
        runtime.loading = Some((1, missing));
        runtime.desired = Some(1);
    }
    for (layer, expected) in [
        (Layer::Iron, 3),
        (Layer::Gold, 4),
        (Layer::Lava, 5),
        (Layer::Dungeon, 6),
    ] {
        {
            let mut stream = app.world_mut().resource_mut::<Stream>();
            stream.layer = layer;
            stream.revision += 1;
        }
        app.update();
        let runtime = app.world().resource::<Runtime>();
        assert_eq!(runtime.layer, Some(layer));
        assert!(runtime.desired == Some(expected) || runtime.last_track == Some(expected));
        assert!(runtime.music.len() <= 2);
    }
    app.world_mut().resource_mut::<Stream>().revision += 1;
    app.world_mut()
        .resource_mut::<Game>()
        .audio
        .push(SoundEvent {
            sound: Sound::Pickup,
            position: None,
            audition: false,
        });
    app.update();
    assert!(app.world().resource::<Runtime>().desired.is_none());
    assert!(app.world().resource::<Game>().audio.is_empty());
}

#[test]
fn rapid_requests_keep_only_one_decode_in_flight() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        GameAudioPlugin,
    ));
    let assets = app.world().resource::<AssetServer>().clone();
    let mut runtime = Runtime::default();
    request_music(&mut runtime, &assets, 1);
    let first = runtime.loading.as_ref().unwrap().1.id();
    for track in 2..TRACKS.len() {
        request_music(&mut runtime, &assets, track);
        assert_eq!(runtime.loading.as_ref().unwrap().1.id(), first);
    }
    assert_eq!(runtime.desired, Some(TRACKS.len() - 1));
    stop_music(&mut runtime, &mut Assets::default(), 0.0);
    assert!(runtime.desired.is_none());
    assert_eq!(runtime.loading.as_ref().unwrap().1.id(), first);
}

#[test]
fn title_music_and_gameplay_scheduler_do_not_compete() {
    use crate::lifecycle::AppState;
    let mut app = app();
    app.insert_resource(State::new(AppState::Title));
    app.world_mut().resource_mut::<Runtime>().output = Output::Available;
    app.update();
    {
        let runtime = app.world().resource::<Runtime>();
        assert_eq!(runtime.title_mode, Some(true));
        assert!(runtime.desired == Some(MENU_TRACK) || runtime.last_track == Some(MENU_TRACK));
        assert!(runtime.music.len() <= 2);
    }
    app.insert_resource(State::new(AppState::Loading));
    app.update();
    {
        let runtime = app.world().resource::<Runtime>();
        assert_eq!(runtime.title_mode, Some(true));
        assert!(runtime.desired == Some(MENU_TRACK) || runtime.last_track == Some(MENU_TRACK));
    }
    app.insert_resource(State::new(AppState::Gameplay));
    app.update();
    {
        let runtime = app.world().resource::<Runtime>();
        assert_eq!(runtime.title_mode, Some(false));
        assert!(runtime.desired.is_some() || runtime.last_track.is_some());
        assert!(runtime.music.len() <= 2);
    }
    app.insert_resource(State::new(AppState::Pause));
    app.update();
    assert_eq!(app.world().resource::<Runtime>().title_mode, Some(false));
    app.insert_resource(State::new(AppState::Title));
    app.update();
    let runtime = app.world().resource::<Runtime>();
    assert_eq!(runtime.title_mode, Some(true));
    assert!(runtime.desired == Some(MENU_TRACK) || runtime.last_track == Some(MENU_TRACK));
    assert!(runtime.music.len() <= 2);
}

#[test]
fn queued_music_stop_is_remembered_until_instance_arrives() {
    let mut runtime = Runtime::default();
    runtime.music.push(MusicInstance {
        #[cfg(feature = "debug-tools")]
        track: 1,
        source: Handle::default(),
        instance: Handle::default(),
        stopping: false,
        pending_stop: None,
    });
    let mut instances = Assets::default();
    stop_music(&mut runtime, &mut instances, 0.5);
    assert!(runtime.music[0].stopping);
    assert_eq!(runtime.music[0].pending_stop, Some(0.5));
}
