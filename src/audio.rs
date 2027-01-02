//! Game audio: embedded recordings are decoded by Bevy's asset tasks on demand.
use crate::{
    player::{Player, gameplay::Game},
    streaming::Stream,
    world::Layer,
};
use bevy::{
    asset::{LoadState, io::embedded::EmbeddedAssetRegistry},
    prelude::*,
};
use bevy_kira_audio::{DefaultSpatialRadius, prelude::*};
use std::{collections::VecDeque, path::Path, time::Duration};

const MAX_EFFECTS: usize = 24;
const HISTORY: usize = 64;
const DEFAULT_RADIUS: f32 = 192.0;
const MENU_TRACK: usize = 7;
const TRACKS: [(&str, Option<Layer>, &[u8]); 8] = [
    (
        "sky.mp3",
        Some(Layer::Sky),
        include_bytes!("../resources/assets/sound/musics/sky.mp3"),
    ),
    (
        "surface-home.mp3",
        Some(Layer::Surface),
        include_bytes!("../resources/assets/sound/musics/surface-home.mp3"),
    ),
    (
        "surface-remember.mp3",
        Some(Layer::Surface),
        include_bytes!("../resources/assets/sound/musics/surface-remember.mp3"),
    ),
    (
        "iron.mp3",
        Some(Layer::Iron),
        include_bytes!("../resources/assets/sound/musics/iron.mp3"),
    ),
    (
        "gold.mp3",
        Some(Layer::Gold),
        include_bytes!("../resources/assets/sound/musics/gold.mp3"),
    ),
    (
        "lava.mp3",
        Some(Layer::Lava),
        include_bytes!("../resources/assets/sound/musics/lava.mp3"),
    ),
    (
        "dungeon.mp3",
        Some(Layer::Dungeon),
        include_bytes!("../resources/assets/sound/musics/dungeon.mp3"),
    ),
    (
        "menu.mp3",
        None,
        include_bytes!("../resources/assets/sound/musics/menu.mp3"),
    ),
];
const SOUNDS: [(&str, &[u8]); 10] = [
    (
        "bossdeath.wav",
        include_bytes!("../resources/assets/sound/fx/bossdeath.wav"),
    ),
    (
        "confirm.wav",
        include_bytes!("../resources/assets/sound/fx/confirm.wav"),
    ),
    (
        "craft.wav",
        include_bytes!("../resources/assets/sound/fx/craft.wav"),
    ),
    (
        "death.wav",
        include_bytes!("../resources/assets/sound/fx/death.wav"),
    ),
    (
        "explode.wav",
        include_bytes!("../resources/assets/sound/fx/explode.wav"),
    ),
    (
        "fuse.wav",
        include_bytes!("../resources/assets/sound/fx/fuse.wav"),
    ),
    (
        "monsterhurt.wav",
        include_bytes!("../resources/assets/sound/fx/monsterhurt.wav"),
    ),
    (
        "pickup.wav",
        include_bytes!("../resources/assets/sound/fx/pickup.wav"),
    ),
    (
        "playerhurt.wav",
        include_bytes!("../resources/assets/sound/fx/playerhurt.wav"),
    ),
    (
        "select.wav",
        include_bytes!("../resources/assets/sound/fx/select.wav"),
    ),
];

#[derive(Clone, Copy, Debug)]
pub(crate) enum Sound {
    BossDeath,
    Confirm,
    Craft,
    Death,
    Explode,
    Fuse,
    MonsterHurt,
    Pickup,
    PlayerHurt,
    Select,
}

impl Sound {
    fn index(self) -> usize {
        self as usize
    }
    fn interface(self) -> bool {
        matches!(self, Self::Confirm | Self::Select)
    }
    pub(crate) fn important(self) -> bool {
        matches!(self, Self::BossDeath | Self::Death | Self::PlayerHurt)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SoundEvent {
    pub sound: Sound,
    pub position: Option<IVec2>,
    pub audition: bool,
}

#[derive(Resource, Clone, PartialEq)]
pub(crate) struct Settings {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub ambience: f32,
    pub interface: f32,
    pub mute: [bool; 4],
    pub spatial: bool,
    pub environment: bool,
    pub radius: f32,
    pub reverb: f32,
    pub initial_min: f32,
    pub initial_max: f32,
    pub silence_min: f32,
    pub silence_max: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub crossfade: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master: 1.0,
            music: 0.65,
            effects: 0.8,
            ambience: 0.6,
            interface: 0.75,
            mute: [false; 4],
            spatial: true,
            environment: true,
            radius: DEFAULT_RADIUS,
            reverb: 0.16,
            initial_min: 5.0,
            initial_max: 15.0,
            silence_min: 60.0,
            silence_max: 180.0,
            fade_in: 3.0,
            fade_out: 3.0,
            crossfade: 4.0,
        }
    }
}

#[derive(Resource)]
pub(crate) struct MusicChannel;
#[derive(Resource)]
pub(crate) struct WorldChannel;
#[derive(Resource)]
pub(crate) struct InterfaceChannel;
#[derive(Resource)]
struct AmbienceChannel;
#[derive(Resource)]
struct ProbeChannel;

#[derive(Resource)]
struct Mixer {
    music: VolumeControlHandle,
    world: VolumeControlHandle,
    interface: VolumeControlHandle,
    ambience: VolumeControlHandle,
    reverb: ReverbHandle,
}

pub(crate) struct GameAudioPlugin;
impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "debug-tools")]
        debug_memory("before_audio_plugin");
        let registry = app.world().resource::<EmbeddedAssetRegistry>();
        for (name, _, bytes) in TRACKS {
            registry.insert_asset(
                Default::default(),
                Path::new(&format!("minicraft-audio/{name}")),
                bytes,
            );
        }
        for (name, bytes) in SOUNDS {
            registry.insert_asset(
                Default::default(),
                Path::new(&format!("minicraft-audio/{name}")),
                bytes,
            );
        }
        let mut music = AudioTrack::new();
        let music_volume = music.add_effect(VolumeControlBuilder::new(0.0));
        let mut world = AudioTrack::new();
        let reverb = world.add_effect(
            ReverbBuilder::new()
                .feedback(0.65)
                .damping(0.55)
                .mix(0.0_f32),
        );
        world.add_effect(
            CompressorBuilder::new()
                .threshold(-9.0)
                .ratio(4.0)
                .attack_duration(Duration::from_millis(2)),
        );
        let world_volume = world.add_effect(VolumeControlBuilder::new(0.0));
        let mut interface = AudioTrack::new();
        let interface_volume = interface.add_effect(VolumeControlBuilder::new(0.0));
        let mut ambience = AudioTrack::new();
        let ambience_volume = ambience.add_effect(VolumeControlBuilder::new(0.0));
        app.add_plugins((AudioPlugin, SpatialAudioPlugin))
            .add_audio_channel_with_track::<MusicChannel>(music)
            .add_audio_channel_with_track::<WorldChannel>(world)
            .add_audio_channel_with_track::<InterfaceChannel>(interface)
            .add_audio_channel_with_track::<AmbienceChannel>(ambience)
            .add_audio_channel::<ProbeChannel>()
            .insert_resource(Mixer {
                music: music_volume,
                world: world_volume,
                interface: interface_volume,
                ambience: ambience_volume,
                reverb,
            })
            .init_resource::<Settings>()
            .init_resource::<Runtime>()
            .add_systems(Startup, setup)
            .add_systems(Update, update.after(crate::player::gameplay::play));
        #[cfg(feature = "debug-tools")]
        debug_memory("after_audio_plugin");
    }
}

#[cfg(feature = "debug-tools")]
fn debug_memory(label: &str) {
    if std::env::var("MINICRAFT_PLAY").as_deref() == Ok("audio") {
        let rss = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|status| {
                status
                    .lines()
                    .find(|line| line.starts_with("VmRSS:"))
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "VmRSS: unavailable".into());
        println!("audio,{label},{rss}");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Output {
    Loading,
    Testing,
    Available,
    Unavailable,
}

struct MusicInstance {
    #[cfg(feature = "debug-tools")]
    track: usize,
    #[cfg_attr(
        not(feature = "debug-tools"),
        expect(
            dead_code,
            reason = "The handle keeps decoded music alive during playback"
        )
    )]
    source: Handle<AudioSource>,
    instance: Handle<AudioInstance>,
    stopping: bool,
    pending_stop: Option<f32>,
}

struct EffectInstance {
    sound: Sound,
    instance: Handle<AudioInstance>,
    position: Option<IVec2>,
    emitter: Option<Entity>,
    stopping: bool,
}

#[derive(Component)]
struct EmitterPosition(IVec2);

#[derive(Resource)]
pub(crate) struct Runtime {
    pub output: Output,
    probe: Option<Handle<AudioInstance>>,
    probe_source: Option<(usize, Handle<AudioSource>)>,
    probe_time: f32,
    effects: Vec<Handle<AudioSource>>,
    music: Vec<MusicInstance>,
    loading: Option<(usize, Handle<AudioSource>)>,
    desired: Option<usize>,
    active_effects: Vec<EffectInstance>,
    layer: Option<Layer>,
    revision: Option<u32>,
    title_mode: Option<bool>,
    simulation_paused: bool,
    reverb_wait: f32,
    last_track: Option<usize>,
    countdown: f32,
    random: u64,
    failed: [bool; TRACKS.len()],
    pub automatic: bool,
    pub history: VecDeque<String>,
    #[cfg(feature = "debug-tools")]
    pub selected_track: usize,
    #[cfg(feature = "debug-tools")]
    pub selected_sound: usize,
    #[cfg(feature = "debug-tools")]
    pub action: Option<DebugAction>,
}

#[cfg(feature = "debug-tools")]
#[derive(Clone, Copy)]
pub(crate) enum DebugAction {
    PlayMusic,
    PauseMusic,
    ResumeMusic,
    StopMusic,
    Skip,
    PlaySound,
    StopEffects,
    StopAll,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            output: Output::Loading,
            probe: None,
            probe_source: None,
            probe_time: 0.0,
            effects: Vec::new(),
            music: Vec::new(),
            loading: None,
            desired: None,
            active_effects: Vec::new(),
            layer: None,
            revision: None,
            title_mode: None,
            simulation_paused: false,
            reverb_wait: 0.0,
            last_track: None,
            countdown: 0.0,
            random: 0x8523_6a4b_1f97_31ab,
            failed: [false; TRACKS.len()],
            automatic: true,
            history: VecDeque::with_capacity(HISTORY),
            #[cfg(feature = "debug-tools")]
            selected_track: 0,
            #[cfg(feature = "debug-tools")]
            selected_sound: 0,
            #[cfg(feature = "debug-tools")]
            action: None,
        }
    }
}

impl Runtime {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn music_inspection(&self, sources: &Assets<AudioSource>) -> (usize, usize, f32) {
        (
            self.music.len(),
            sources
                .iter()
                .map(|(_, source)| source.sound.frames.len() * std::mem::size_of::<Frame>())
                .sum(),
            self.countdown,
        )
    }

    fn music_started(&mut self, track: usize, settings: &Settings) {
        self.last_track = Some(track);
        self.countdown = self.delay(settings.silence_min, settings.silence_max);
        self.record(format!("Music: {}", TRACKS[track].0));
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn music_states(
        &self,
        channel: &AudioChannel<MusicChannel>,
    ) -> Vec<(&'static str, PlaybackState)> {
        self.music
            .iter()
            .map(|music| (TRACKS[music.track].0, channel.state(&music.instance)))
            .collect()
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn menu_instance(
        &self,
        channel: &AudioChannel<MusicChannel>,
    ) -> Option<(bevy::asset::AssetId<AudioInstance>, PlaybackState)> {
        self.music
            .iter()
            .find(|music| music.track == MENU_TRACK && !music.stopping)
            .map(|music| (music.instance.id(), channel.state(&music.instance)))
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn effect_count(&self) -> usize {
        self.active_effects.len()
    }

    fn record(&mut self, event: String) {
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(event);
    }
    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random >> 40) as f32 / (1_u32 << 24) as f32
    }
    fn delay(&mut self, min: f32, max: f32) -> f32 {
        let min = if min.is_finite() { min.max(0.0) } else { 0.0 };
        let max = if max.is_finite() { max.max(min) } else { min };
        min + self.random() * (max - min)
    }
    fn select_track(&mut self, layer: Layer) -> Option<usize> {
        let mut choices = [0; TRACKS.len()];
        let mut count = 0;
        for (i, (_, track_layer, _)) in TRACKS.iter().enumerate() {
            if *track_layer == Some(layer) && !self.failed[i] {
                choices[count] = i;
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        if count > 1
            && let Some(last) = self.last_track
            && let Some(i) = choices[..count].iter().position(|&track| track == last)
        {
            choices.swap(i, count - 1);
            count -= 1;
        }
        Some(choices[((self.random() * count as f32) as usize).min(count - 1)])
    }
}

fn path(name: &str) -> String {
    format!("embedded://minicraft-audio/{name}")
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, mut runtime: ResMut<Runtime>) {
    runtime.effects = SOUNDS
        .iter()
        .map(|(name, _)| assets.load(path(name)))
        .collect();
    commands.spawn((SpatialAudioReceiver, Transform::default()));
}

fn decibels(volume: f32) -> f32 {
    if !volume.is_finite() || volume <= 0.0 {
        -60.0
    } else {
        (20.0 * volume.clamp(0.0, 1.0).log10()).max(-60.0)
    }
}

fn duration(seconds: f32) -> Duration {
    Duration::from_secs_f32(if seconds.is_finite() {
        seconds.clamp(0.0, 60.0)
    } else {
        0.0
    })
}

fn levels(settings: &Settings) -> [f32; 4] {
    let channels = [
        settings.music,
        settings.effects,
        settings.ambience,
        settings.interface,
    ];
    std::array::from_fn(|index| {
        decibels(if settings.mute[index] {
            0.0
        } else {
            settings.master * channels[index] * 0.7
        })
    })
}

fn relative(position: IVec2, listener: IVec2) -> Vec2 {
    (position.as_i64vec2() - listener.as_i64vec2()).as_vec2()
}

fn initial_spatial(delta: Vec2, radius: f32) -> (f32, f32) {
    let distance = delta.length();
    let volume = -60.0 * (distance / radius).clamp(0.0, 1.0);
    let pan = if distance > 0.0 {
        delta.x / distance
    } else {
        0.0
    };
    (volume, pan)
}

fn prioritize(events: &mut [SoundEvent], listener: IVec2) {
    events.sort_by(|a, b| {
        let distance = |event: &SoundEvent| {
            event.position.map_or(0.0, |position| {
                relative(position, listener).length_squared()
            })
        };
        (!a.sound.important())
            .cmp(&(!b.sound.important()))
            .then_with(|| distance(a).total_cmp(&distance(b)))
    });
}

fn mix(settings: &Settings, mixer: &mut Mixer, layer: Layer, reverb_ready: bool) {
    let [music, world, ambience, interface] = levels(settings);
    let tween = AudioTween::default();
    mixer.music.set_volume(music, tween);
    mixer.world.set_volume(world, tween);
    mixer.ambience.set_volume(ambience, tween);
    mixer.interface.set_volume(interface, tween);
    mixer.reverb.set_mix(
        if settings.environment
            && reverb_ready
            && layer.underground()
            && settings.reverb.is_finite()
        {
            settings.reverb.clamp(0.0, 0.5)
        } else {
            0.0
        },
        tween,
    );
}

fn stop_music(runtime: &mut Runtime, instances: &mut Assets<AudioInstance>, fade: f32) {
    runtime.desired = None;
    for music in &mut runtime.music {
        music.stopping = true;
        if let Some(mut instance) = instances.get_mut(&music.instance) {
            instance.stop(AudioTween::linear(duration(fade)));
            music.pending_stop = None;
        } else {
            music.pending_stop = Some(fade);
        }
    }
}

fn request_music(runtime: &mut Runtime, assets: &AssetServer, track: usize) {
    runtime.desired = Some(track);
    if runtime.loading.is_none() {
        runtime.loading = Some((track, assets.load(path(TRACKS[track].0))));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut instances: ResMut<Assets<AudioInstance>>,
    source_assets: Res<Assets<AudioSource>>,
    (music_channel, world_channel, interface_channel, probe_channel): (
        Res<AudioChannel<MusicChannel>>,
        Res<AudioChannel<WorldChannel>>,
        Res<AudioChannel<InterfaceChannel>>,
        Res<AudioChannel<ProbeChannel>>,
    ),
    #[cfg(feature = "debug-tools")] ambience_channel: Res<AudioChannel<AmbienceChannel>>,
    mut runtime: ResMut<Runtime>,
    settings: Res<Settings>,
    mut mixer: ResMut<Mixer>,
    mut radius: ResMut<DefaultSpatialRadius>,
    (real, virtual_time): (Res<Time<Real>>, Res<Time<Virtual>>),
    (stream, app_state): (Res<Stream>, Option<Res<State<crate::lifecycle::AppState>>>),
    readiness: Option<Res<crate::rendering::readiness::Readiness>>,
    mut game: ResMut<Game>,
    player: Option<Single<&Player>>,
    mut emitters: Query<(&EmitterPosition, &mut Transform)>,
) {
    let dt = real.delta_secs().min(1.0);
    let player_pos = player
        .as_ref()
        .map_or(IVec2::ZERO, |player| player.position());
    for (position, mut transform) in &mut emitters {
        transform.translation = if settings.spatial {
            relative(position.0, player_pos).extend(0.0)
        } else {
            Vec3::ZERO
        };
    }
    let audible_radius = if settings.radius.is_finite() {
        settings.radius.max(1.0)
    } else {
        DEFAULT_RADIUS
    };
    radius.radius = if settings.spatial {
        audible_radius
    } else {
        f32::MAX
    };

    // A silent, loaded one-shot detects a nonfunctional Kira manager without
    // accumulating commands when no output device exists.
    match runtime.output {
        Output::Loading => {
            if let Some(source) = runtime
                .effects
                .iter()
                .find(|source| matches!(assets.load_state(source.id()), LoadState::Loaded))
            {
                runtime.probe = Some(
                    probe_channel
                        .play(source.clone())
                        .with_volume(-60.0)
                        .handle(),
                );
                runtime.output = Output::Testing;
            } else if runtime
                .effects
                .iter()
                .all(|source| matches!(assets.load_state(source.id()), LoadState::Failed(_)))
            {
                if let Some((track, source)) = runtime.probe_source.clone() {
                    match assets.load_state(source.id()) {
                        LoadState::Loaded => {
                            runtime.probe =
                                Some(probe_channel.play(source).with_volume(-60.0).handle());
                            runtime.output = Output::Testing;
                        }
                        LoadState::Failed(_) => {
                            runtime.failed[track] = true;
                            runtime.probe_source = None;
                        }
                        _ => {}
                    }
                } else if let Some(track) = runtime.failed.iter().position(|failed| !failed) {
                    runtime.probe_source = Some((track, assets.load(path(TRACKS[track].0))));
                } else {
                    runtime.output = Output::Unavailable;
                }
            }
        }
        Output::Testing => {
            runtime.probe_time += dt;
            if runtime
                .probe
                .as_ref()
                .is_some_and(|probe| instances.get(probe).is_some())
            {
                runtime.output = Output::Available;
                if let Some(probe) = runtime.probe.take() {
                    if let Some(mut instance) = instances.get_mut(&probe) {
                        instance.stop(AudioTween::default());
                    }
                    instances.remove(&probe);
                }
                runtime.probe_source = None;
            } else if runtime.probe_time > 3.0 {
                runtime.output = Output::Unavailable;
                runtime.record("Audio output unavailable".into());
            }
        }
        _ => {}
    }

    if runtime.output != Output::Available {
        game.audio.clear();
        return;
    }
    runtime.active_effects.retain_mut(|effect| {
        if matches!(effect.sound, Sound::Fuse)
            && effect
                .position
                .is_some_and(|position| !game.active_fuse(position))
            && !effect.stopping
            && let Some(mut instance) = instances.get_mut(&effect.instance)
        {
            instance.stop(AudioTween::default());
            effect.stopping = true;
        }
        let state = if effect.sound.interface() {
            interface_channel.state(&effect.instance)
        } else {
            world_channel.state(&effect.instance)
        };
        if matches!(state, PlaybackState::Stopped) {
            instances.remove(&effect.instance);
            if let Some(entity) = effect.emitter {
                commands.entity(entity).despawn();
            }
            false
        } else {
            true
        }
    });
    runtime.music.retain_mut(|music| {
        if let Some(fade) = music.pending_stop
            && let Some(mut instance) = instances.get_mut(&music.instance)
        {
            instance.stop(AudioTween::linear(duration(fade)));
            music.pending_stop = None;
        }
        if matches!(music_channel.state(&music.instance), PlaybackState::Stopped) {
            instances.remove(&music.instance);
            false
        } else {
            true
        }
    });

    let changed_layer = runtime.layer.is_some_and(|layer| layer != stream.layer);
    let reset = runtime
        .revision
        .is_some_and(|revision| revision != stream.revision);
    let title = app_state.as_ref().is_some_and(|state| {
        matches!(
            state.get(),
            crate::lifecycle::AppState::Title | crate::lifecycle::AppState::Loading
        )
    });
    let title_ready = readiness
        .as_ref()
        .is_none_or(|ready| ready.ready(stream.revision) || ready.failed(stream.revision));
    let mode_changed = if app_state.is_some() {
        let previous = runtime.title_mode.replace(title);
        previous.is_some_and(|previous| previous != title) || previous.is_none() && title
    } else {
        false
    };
    let paused = virtual_time.is_paused() || game.modal();
    let reverb_was_ready = runtime.reverb_wait <= 0.0 && !runtime.simulation_paused;
    if changed_layer || reset || paused {
        runtime.reverb_wait = 2.0;
    } else {
        runtime.reverb_wait = (runtime.reverb_wait - dt).max(0.0);
    }
    let reverb_ready = runtime.reverb_wait <= 0.0 && !paused;
    if settings.is_changed()
        || runtime.layer != Some(stream.layer)
        || reset
        || reverb_was_ready != reverb_ready
    {
        mix(&settings, &mut mixer, stream.layer, reverb_ready);
    }
    if changed_layer || reset {
        world_channel.stop();
        for effect in &mut runtime.active_effects {
            if !effect.sound.interface()
                && let Some(entity) = effect.emitter.take()
            {
                commands.entity(entity).despawn();
            }
        }
        game.audio.clear();
        if changed_layer && !title && !mode_changed {
            let was_playing = !runtime.music.is_empty() || runtime.loading.is_some();
            stop_music(&mut runtime, &mut instances, settings.crossfade.min(4.0));
            if runtime.automatic
                && was_playing
                && let Some(track) = runtime.select_track(stream.layer)
            {
                request_music(&mut runtime, &assets, track);
            } else if !was_playing {
                runtime.countdown = runtime.delay(settings.initial_min, settings.initial_max);
            }
        } else if reset && !title && !mode_changed {
            stop_music(&mut runtime, &mut instances, settings.fade_out);
            runtime.countdown = runtime.delay(settings.initial_min, settings.initial_max);
        }
    }
    if runtime.layer.is_none() {
        runtime.countdown = runtime.delay(settings.initial_min, settings.initial_max);
    }
    runtime.layer = Some(stream.layer);
    runtime.revision = Some(stream.revision);
    if mode_changed {
        world_channel.stop();
        stop_music(&mut runtime, &mut instances, 3.0);
        if runtime.automatic {
            let track = if title && title_ready {
                (!runtime.failed[MENU_TRACK]).then_some(MENU_TRACK)
            } else if title {
                None
            } else {
                runtime.select_track(stream.layer)
            };
            if let Some(track) = track {
                request_music(&mut runtime, &assets, track);
            }
        }
    }

    if paused && !runtime.simulation_paused {
        world_channel.stop();
    }
    runtime.simulation_paused = paused;

    #[cfg(feature = "debug-tools")]
    if let Some(action) = runtime.action.take() {
        match action {
            DebugAction::PlayMusic => {
                runtime.automatic = false;
                stop_music(&mut runtime, &mut instances, settings.fade_out);
                let track = runtime.selected_track.min(TRACKS.len() - 1);
                request_music(&mut runtime, &assets, track);
            }
            DebugAction::PauseMusic => {
                music_channel.pause();
            }
            DebugAction::ResumeMusic => {
                music_channel.resume();
            }
            DebugAction::StopMusic => {
                runtime.automatic = false;
                stop_music(&mut runtime, &mut instances, settings.fade_out);
            }
            DebugAction::Skip => {
                stop_music(&mut runtime, &mut instances, settings.crossfade.min(4.0));
                if let Some(track) = runtime.select_track(stream.layer) {
                    request_music(&mut runtime, &assets, track);
                }
            }
            DebugAction::PlaySound => {
                let sound = ALL_SOUNDS[runtime.selected_sound.min(SOUNDS.len() - 1)];
                if game.audio.len() < 32 {
                    game.audio.push(SoundEvent {
                        sound,
                        position: None,
                        audition: true,
                    });
                }
            }
            DebugAction::StopEffects => {
                world_channel.stop();
                interface_channel.stop();
                runtime.reverb_wait = 2.0;
                mixer.reverb.set_mix(0.0, AudioTween::default());
            }
            DebugAction::StopAll => {
                runtime.automatic = false;
                stop_music(&mut runtime, &mut instances, 0.0);
                music_channel.stop();
                world_channel.stop();
                interface_channel.stop();
                ambience_channel.stop();
                runtime.reverb_wait = 2.0;
                mixer.reverb.set_mix(0.0, AudioTween::default());
            }
        }
    }

    if let Some((track, source)) = runtime.loading.clone() {
        match assets.load_state(source.id()) {
            LoadState::Loaded if runtime.desired != Some(track) => {
                runtime.loading = None;
            }
            LoadState::Loaded if runtime.music.len() < 2 => {
                let mut playback = music_channel.play(source.clone());
                if track == MENU_TRACK {
                    playback.looped();
                }
                let instance = playback
                    .fade_in(AudioTween::linear(duration(if track == MENU_TRACK {
                        3.0
                    } else {
                        settings.fade_in
                    })))
                    .handle();
                runtime.music.push(MusicInstance {
                    #[cfg(feature = "debug-tools")]
                    track,
                    source,
                    instance,
                    stopping: false,
                    pending_stop: None,
                });
                runtime.loading = None;
                runtime.desired = None;
                runtime.music_started(track, &settings);
            }
            LoadState::Failed(_) => {
                runtime.failed[track] = true;
                runtime.loading = None;
                if runtime.desired == Some(track) {
                    runtime.desired = None;
                    runtime.countdown = runtime.delay(settings.silence_min, settings.silence_max);
                }
                runtime.record(format!("Failed to load {}", TRACKS[track].0));
            }
            _ => {}
        }
    }
    if runtime.loading.is_none()
        && let Some(track) = runtime.desired
    {
        request_music(&mut runtime, &assets, track);
    }
    if title
        && title_ready
        && runtime.automatic
        && !runtime.failed[MENU_TRACK]
        && runtime.loading.is_none()
        && runtime.desired.is_none()
        && runtime.music.is_empty()
    {
        request_music(&mut runtime, &assets, MENU_TRACK);
    } else if !title
        && runtime.automatic
        && runtime.loading.is_none()
        && runtime.desired.is_none()
        && runtime.music.is_empty()
    {
        runtime.countdown -= dt;
        if runtime.countdown <= 0.0
            && let Some(track) = runtime.select_track(stream.layer)
        {
            request_music(&mut runtime, &assets, track);
        }
    }

    prioritize(&mut game.audio, player_pos);
    for event in game.audio.drain(..) {
        if paused
            && !event.sound.interface()
            && !matches!(event.sound, Sound::Craft)
            && !event.audition
        {
            continue;
        }
        let source = runtime.effects[event.sound.index()].clone();
        if source_assets.get(&source).is_none() {
            continue;
        }
        let distance = event
            .position
            .map_or(0.0, |position| relative(position, player_pos).length());
        if settings.spatial && distance >= audible_radius && !event.sound.interface() {
            continue;
        }
        if runtime.active_effects.len() >= MAX_EFFECTS {
            let victim = runtime
                .active_effects
                .iter()
                .enumerate()
                .filter(|(_, effect)| instances.get(&effect.instance).is_some())
                .max_by(|(_, a), (_, b)| {
                    let distance = |effect: &EffectInstance| {
                        effect.position.map_or(0.0, |position| {
                            relative(position, player_pos).length_squared()
                        })
                    };
                    (!a.sound.important())
                        .cmp(&(!b.sound.important()))
                        .then_with(|| distance(a).total_cmp(&distance(b)))
                });
            let Some((index, victim)) = victim else {
                continue;
            };
            let victim_distance = victim
                .position
                .map_or(0.0, |position| relative(position, player_pos).length());
            if !event.sound.important() && victim.sound.important()
                || event.sound.important() == victim.sound.important()
                    && distance >= victim_distance
            {
                continue;
            }
            let victim = runtime.active_effects.swap_remove(index);
            if let Some(mut instance) = instances.get_mut(&victim.instance) {
                instance.stop(AudioTween::default());
            }
            instances.remove(&victim.instance);
            if let Some(entity) = victim.emitter {
                commands.entity(entity).despawn();
            }
        }
        let rate = if event.sound.interface() || event.sound.important() {
            1.0
        } else {
            0.96 + f64::from(runtime.random()) * 0.08
        };
        let instance = if event.sound.interface() {
            interface_channel.play(source).handle()
        } else {
            // Match Kira's spatial update before the first audio buffer is rendered.
            let (volume, pan) = event
                .position
                .filter(|_| settings.spatial)
                .map_or((0.0, 0.0), |position| {
                    initial_spatial(relative(position, player_pos), audible_radius)
                });
            world_channel
                .play(source)
                .with_volume(volume)
                .with_panning(pan)
                .with_playback_rate(rate)
                .handle()
        };
        let emitter = event
            .position
            .filter(|_| !event.sound.interface())
            .map(|position| {
                commands
                    .spawn((
                        EmitterPosition(position),
                        Transform::from_translation(if settings.spatial {
                            relative(position, player_pos).extend(0.0)
                        } else {
                            Vec3::ZERO
                        }),
                        SpatialAudioEmitter {
                            instances: vec![instance.clone()],
                        },
                    ))
                    .id()
            });
        runtime.record(format!("{:?} ({distance:.0}px)", event.sound));
        runtime.active_effects.push(EffectInstance {
            sound: event.sound,
            instance,
            position: event.position,
            emitter,
            stopping: false,
        });
    }
}

#[cfg(feature = "debug-tools")]
const ALL_SOUNDS: [Sound; 10] = [
    Sound::BossDeath,
    Sound::Confirm,
    Sound::Craft,
    Sound::Death,
    Sound::Explode,
    Sound::Fuse,
    Sound::MonsterHurt,
    Sound::Pickup,
    Sound::PlayerHurt,
    Sound::Select,
];

#[cfg(feature = "debug-tools")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn panel(
    mut contexts: bevy_egui::EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    mut settings: ResMut<Settings>,
    mut runtime: ResMut<Runtime>,
    assets: Res<AssetServer>,
    sources: Res<Assets<AudioSource>>,
    music: Res<AudioChannel<MusicChannel>>,
    world: Res<AudioChannel<WorldChannel>>,
    interface: Res<AudioChannel<InterfaceChannel>>,
    player: Option<Single<&Player>>,
) -> Result {
    use bevy_egui::egui;
    if !crate::debug::toggle(&keys, KeyCode::F10, &mut open) {
        return Ok(());
    }
    let mut edited = settings.clone();
    egui::Window::new("Audio (F10)")
        .open(&mut open)
        .vscroll(true)
        .show(contexts.ctx_mut()?, |ui| {
            ui.label(format!(
                "Backend: {:?} (device route not verified) · Layer: {:?}",
                runtime.output, runtime.layer
            ));
            ui.label(format!(
                "Music instances: {} / 2 · Effects: {} / {MAX_EFFECTS}",
                runtime.music.len(),
                runtime.active_effects.len()
            ));
            if !runtime.automatic {
                ui.label("Automatic scheduling disabled");
            } else if runtime.music.is_empty() {
                ui.label(format!(
                    "Next automatic track in {:.1} s",
                    runtime.countdown.max(0.0)
                ));
            } else {
                ui.label(format!(
                    "Silence after playback: {:.1} s",
                    runtime.countdown.max(0.0)
                ));
            }
            if let Some((track, source)) = &runtime.loading {
                ui.label(format!(
                    "Loading {}: {:?}",
                    TRACKS[*track].0,
                    assets.load_state(source.id())
                ));
            }
            let mut decoded = 0;
            for item in &runtime.music {
                if let Some(source) = sources.get(&item.source) {
                    decoded += source.sound.frames.len() * std::mem::size_of::<Frame>();
                }
                ui.label(format!(
                    "{} · {:?}{}",
                    TRACKS[item.track].0,
                    music.state(&item.instance),
                    if item.stopping { " · fading out" } else { "" }
                ));
            }
            ui.label(format!(
                "Music decoded: {:.1} MiB",
                decoded as f64 / 1_048_576.0
            ));
            ui.label("Ambience: none (no supplied assets)");
            ui.collapsing("Music assets", |ui| {
                for (index, (name, _, _)) in TRACKS.iter().enumerate() {
                    let status = if runtime.failed[index] {
                        "failed"
                    } else if runtime
                        .loading
                        .as_ref()
                        .is_some_and(|(track, _)| *track == index)
                    {
                        "loading"
                    } else if runtime.music.iter().any(|music| music.track == index) {
                        "loaded"
                    } else {
                        "not loaded"
                    };
                    ui.label(format!("{name}: {status}"));
                }
            });
            ui.collapsing("Sound assets", |ui| {
                for ((name, _), handle) in SOUNDS.iter().zip(&runtime.effects) {
                    ui.label(format!("{name}: {:?}", assets.load_state(handle.id())));
                }
            });
            for effect in &runtime.active_effects {
                let state = if effect.sound.interface() {
                    interface.state(&effect.instance)
                } else {
                    world.state(&effect.instance)
                };
                let distance = effect.position.and_then(|pos| {
                    player
                        .as_ref()
                        .map(|player| relative(pos, player.position()).length())
                });
                ui.label(format!(
                    "{:?} · {:?} · {:?} · distance {:?}",
                    effect.sound, state, effect.position, distance
                ));
            }
            ui.separator();
            ui.checkbox(&mut runtime.automatic, "Automatic music");
            egui::ComboBox::from_label("Music")
                .selected_text(TRACKS[runtime.selected_track].0)
                .show_ui(ui, |ui| {
                    for (index, (name, _, _)) in TRACKS.iter().enumerate() {
                        ui.selectable_value(&mut runtime.selected_track, index, *name);
                    }
                });
            ui.horizontal(|ui| {
                for (label, action) in [
                    ("Play", DebugAction::PlayMusic),
                    ("Pause", DebugAction::PauseMusic),
                    ("Resume", DebugAction::ResumeMusic),
                    ("Stop", DebugAction::StopMusic),
                    ("Skip", DebugAction::Skip),
                ] {
                    if ui.button(label).clicked() {
                        runtime.action = Some(action);
                    }
                }
            });
            egui::ComboBox::from_label("Sound")
                .selected_text(SOUNDS[runtime.selected_sound].0)
                .show_ui(ui, |ui| {
                    for (index, (name, _)) in SOUNDS.iter().enumerate() {
                        ui.selectable_value(&mut runtime.selected_sound, index, *name);
                    }
                });
            ui.horizontal(|ui| {
                if ui.button("Audition").clicked() {
                    runtime.action = Some(DebugAction::PlaySound);
                }
                if ui.button("Stop effects").clicked() {
                    runtime.action = Some(DebugAction::StopEffects);
                }
                if ui.button("Stop all").clicked() {
                    runtime.action = Some(DebugAction::StopAll);
                }
            });
            ui.separator();
            ui.add(egui::Slider::new(&mut edited.master, 0.0..=1.0).text("Master"));
            ui.add(egui::Slider::new(&mut edited.music, 0.0..=1.0).text("Music"));
            ui.add(egui::Slider::new(&mut edited.effects, 0.0..=1.0).text("Effects"));
            ui.add(egui::Slider::new(&mut edited.ambience, 0.0..=1.0).text("Ambience"));
            ui.add(egui::Slider::new(&mut edited.interface, 0.0..=1.0).text("Interface"));
            ui.horizontal(|ui| {
                for (index, label) in [
                    "Mute music",
                    "Mute effects",
                    "Mute ambience",
                    "Mute interface",
                ]
                .iter()
                .enumerate()
                {
                    ui.checkbox(&mut edited.mute[index], *label);
                }
            });
            ui.checkbox(&mut edited.spatial, "Spatial audio");
            ui.checkbox(&mut edited.environment, "Environmental effects");
            ui.add(
                egui::Slider::new(&mut edited.radius, 16.0..=1024.0)
                    .text("Audible radius (pixels)"),
            );
            ui.add(egui::Slider::new(&mut edited.reverb, 0.0..=0.5).text("Cave reverb"));
            ui.add(
                egui::Slider::new(&mut edited.initial_min, 0.0..=30.0).text("Initial minimum (s)"),
            );
            ui.add(
                egui::Slider::new(&mut edited.initial_max, 0.0..=60.0).text("Initial maximum (s)"),
            );
            ui.add(
                egui::Slider::new(&mut edited.silence_min, 0.0..=180.0).text("Silence minimum (s)"),
            );
            ui.add(
                egui::Slider::new(&mut edited.silence_max, 0.0..=300.0).text("Silence maximum (s)"),
            );
            ui.add(egui::Slider::new(&mut edited.fade_in, 0.0..=10.0).text("Fade in (s)"));
            ui.add(egui::Slider::new(&mut edited.fade_out, 0.0..=10.0).text("Fade out (s)"));
            ui.add(egui::Slider::new(&mut edited.crossfade, 0.0..=4.0).text("Crossfade (s)"));
            if ui.button("Reset defaults").clicked() {
                edited = Settings::default();
            }
            ui.collapsing("Recent audio", |ui| {
                for event in runtime.history.iter().rev() {
                    ui.label(event);
                }
            });
        });
    if edited != *settings {
        *settings = edited;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
