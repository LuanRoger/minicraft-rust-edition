//! Portable player preferences, independent of world saves and debug controls.
use crate::{audio, save};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 16 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preferences {
    version: u32,
    pub(crate) master: f32,
    pub(crate) music: f32,
    #[serde(default = "default_effects")]
    pub(crate) effects: f32,
    #[serde(default = "default_ambience")]
    pub(crate) ambience: f32,
    #[serde(default = "default_interface")]
    pub(crate) interface: f32,
    #[serde(default)]
    pub(crate) display: Display,
    #[serde(default)]
    pub(crate) graphics: Graphics,
    #[serde(default)]
    pub(crate) controls: Controls,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum WindowMode {
    #[default]
    Windowed,
    Borderless,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum Resolution {
    Small,
    #[default]
    Medium,
    Large,
}

impl Resolution {
    pub(crate) fn size(self) -> (u32, u32) {
        match self {
            Self::Small => (480, 270),
            Self::Medium => (1280, 720),
            Self::Large => (1920, 1080),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum FrameLimit {
    Fps30,
    Fps60,
    Fps120,
    #[default]
    Unlimited,
}

impl FrameLimit {
    pub(crate) fn fps(self) -> Option<u32> {
        match self {
            Self::Fps30 => Some(30),
            Self::Fps60 => Some(60),
            Self::Fps120 => Some(120),
            Self::Unlimited => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Display {
    pub mode: WindowMode,
    pub resolution: Resolution,
    pub vsync: bool,
    pub frame_limit: FrameLimit,
    pub zoom: i32,
    pub hud_scale: u8,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            mode: WindowMode::Windowed,
            resolution: Resolution::Medium,
            vsync: true,
            frame_limit: FrameLimit::Unlimited,
            zoom: 0,
            hud_scale: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum Glyphs {
    #[default]
    Automatic,
    Xbox,
    PlayStation,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Controls {
    pub movement_deadzone: u8,
    pub aim_deadzone: u8,
    pub glyphs: Glyphs,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            movement_deadzone: 22,
            aim_deadzone: 30,
            glyphs: Glyphs::Automatic,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum Reflection {
    Environment,
    Hardware,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum Illumination {
    Direct,
    OneBounce,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum Shadows {
    Contact,
    Projected,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum Waves {
    Simplified,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Preset {
    Low,
    Medium,
    High,
    Custom,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Graphics {
    pub reflection: Reflection,
    pub refraction: bool,
    pub caustics: bool,
    pub waves: Waves,
    pub illumination: Illumination,
    pub cloud_shadows: bool,
    pub shadows: Shadows,
    pub normals: bool,
    pub local_occlusion: bool,
    pub mist: bool,
    pub scattering: bool,
    pub bloom: bool,
    pub grading: bool,
    pub particle_capacity: u32,
    pub particle_density: u8,
}

impl Default for Graphics {
    fn default() -> Self {
        Self::preset(Preset::High)
    }
}

impl Graphics {
    pub(crate) fn preset(preset: Preset) -> Self {
        match preset {
            Preset::Low => Self {
                reflection: Reflection::Environment,
                refraction: false,
                caustics: false,
                waves: Waves::Simplified,
                illumination: Illumination::Direct,
                cloud_shadows: false,
                shadows: Shadows::Contact,
                normals: false,
                local_occlusion: false,
                mist: false,
                scattering: false,
                bloom: false,
                grading: true,
                particle_capacity: 8_192,
                particle_density: 25,
            },
            Preset::Medium => Self {
                reflection: Reflection::Environment,
                refraction: true,
                caustics: false,
                waves: Waves::Full,
                illumination: Illumination::Direct,
                cloud_shadows: true,
                shadows: Shadows::Projected,
                normals: true,
                local_occlusion: true,
                mist: true,
                scattering: false,
                bloom: true,
                grading: true,
                particle_capacity: 32_768,
                particle_density: 60,
            },
            Preset::High | Preset::Custom => Self {
                reflection: Reflection::Hardware,
                refraction: true,
                caustics: true,
                waves: Waves::Full,
                illumination: Illumination::OneBounce,
                cloud_shadows: true,
                shadows: Shadows::Projected,
                normals: true,
                local_occlusion: true,
                mist: true,
                scattering: true,
                bloom: true,
                grading: true,
                particle_capacity: 65_536,
                particle_density: 100,
            },
        }
    }

    pub(crate) fn named(self) -> Preset {
        [Preset::Low, Preset::Medium, Preset::High]
            .into_iter()
            .find(|preset| self == Self::preset(*preset))
            .unwrap_or(Preset::Custom)
    }
}

fn default_effects() -> f32 {
    audio::Settings::default().effects
}

fn default_ambience() -> f32 {
    audio::Settings::default().ambience
}

fn default_interface() -> f32 {
    audio::Settings::default().interface
}

impl Default for Preferences {
    fn default() -> Self {
        let audio = audio::Settings::default();
        Self {
            version: VERSION,
            master: audio.master,
            music: audio.music,
            effects: audio.effects,
            ambience: audio.ambience,
            interface: audio.interface,
            display: Display::default(),
            graphics: Graphics::default(),
            controls: Controls::default(),
        }
    }
}

impl Preferences {
    fn validate(self) -> Result<Self, String> {
        if self.version != VERSION {
            return Err(format!("unsupported settings version {}", self.version));
        }
        for (name, value) in [
            ("master", self.master),
            ("music", self.music),
            ("effects", self.effects),
            ("ambience", self.ambience),
            ("interface", self.interface),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("invalid {name} volume"));
            }
        }
        if !(-1..=2).contains(&self.display.zoom)
            || !(1..=2).contains(&self.display.hud_scale)
            || self.controls.movement_deadzone > 80
            || self.controls.aim_deadzone > 80
            || ![8_192, 32_768, 65_536].contains(&self.graphics.particle_capacity)
            || self.graphics.particle_density > 100
        {
            return Err("invalid display, graphics or controls settings".into());
        }
        Ok(self)
    }
}

fn read(path: &Path) -> Result<Preferences, String> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Preferences::default()),
        Err(error) => return Err(format!("cannot open settings: {error}")),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read settings: {error}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("settings file is too large".into());
    }
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    let version: Version =
        ron::de::from_bytes(&bytes).map_err(|error| format!("invalid settings: {error}"))?;
    if version.version != VERSION {
        return Err(format!("unsupported settings version {}", version.version));
    }
    let settings: Preferences =
        ron::de::from_bytes(&bytes).map_err(|error| format!("invalid settings: {error}"))?;
    settings.validate()
}

#[derive(Resource)]
pub(crate) struct Store {
    path: Result<PathBuf, String>,
    pub(crate) preferences: Preferences,
    pub(crate) error: Option<String>,
    force_apply: u64,
}

impl Store {
    pub(crate) fn from_current_exe() -> Self {
        let path = std::env::current_exe()
            .map_err(|error| format!("cannot locate executable: {error}"))
            .and_then(|exe| {
                exe.parent()
                    .map(|parent| parent.join("settings.ron"))
                    .ok_or_else(|| "executable has no parent directory".into())
            });
        Self::open(path)
    }

    pub(crate) fn open(path: Result<PathBuf, String>) -> Self {
        let loaded = path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| read(path));
        let (preferences, error) = match loaded {
            Ok(preferences) => (preferences, None),
            Err(error) => (Preferences::default(), Some(error)),
        };
        Self {
            path,
            preferences,
            error,
            force_apply: 0,
        }
    }

    pub(crate) fn save(&mut self, preferences: Preferences) -> Result<(), String> {
        let path = self.path.as_ref().map_err(Clone::clone)?;
        let preferences = preferences.validate()?;
        // Never overwrite an invalid or unsupported file, including one changed externally.
        read(path)?;
        self.commit(preferences)
    }

    pub(crate) fn save_preset(&mut self, preferences: Preferences) -> Result<(), String> {
        self.save(preferences)?;
        self.force_apply = self.force_apply.wrapping_add(1);
        Ok(())
    }

    fn restore(&mut self) -> Result<Preferences, String> {
        let path = self.path.as_ref().map_err(Clone::clone)?;
        if read(path).is_err() {
            let original =
                fs::read(path).map_err(|error| format!("cannot preserve settings: {error}"))?;
            if original.len() as u64 > MAX_BYTES {
                return Err("settings file is too large to restore automatically".into());
            }
            let mut backup = None;
            for index in 1..=1000 {
                let candidate = path.with_extension(format!("ron.invalid-{index}"));
                match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&candidate)
                {
                    Ok(mut file) => {
                        if let Err(error) = file.write_all(&original).and_then(|()| file.sync_all())
                        {
                            let _ = fs::remove_file(&candidate);
                            return Err(format!("cannot preserve settings: {error}"));
                        }
                        backup = Some(candidate);
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(format!("cannot preserve settings: {error}")),
                }
            }
            if backup.is_none() {
                return Err("cannot preserve settings: too many backups".into());
            }
            if let Some(parent) = path.parent() {
                save::sync_dir_best_effort(parent);
            }
            if fs::read(path).map_err(|error| format!("cannot recheck settings: {error}"))?
                != original
            {
                return Err("settings changed while restoring; original was preserved".into());
            }
        }
        let preferences = Preferences::default();
        self.commit(preferences)?;
        Ok(preferences)
    }

    fn commit(&mut self, preferences: Preferences) -> Result<(), String> {
        let path = self.path.as_ref().map_err(Clone::clone)?;
        let bytes = ron::ser::to_string_pretty(&preferences, ron::ser::PrettyConfig::default())
            .map_err(|error| format!("cannot encode settings: {error}"))?;
        let temp = path.with_extension("ron.tmp");
        save::write_synced(&temp, bytes.as_bytes()).map_err(|error| error.to_string())?;
        if let Err(error) = read(&temp) {
            let _ = fs::remove_file(&temp);
            return Err(format!("cannot verify settings: {error}"));
        }
        if let Err(error) = save::replace_file(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(format!("cannot replace settings: {error}"));
        }
        if let Some(parent) = path.parent() {
            save::sync_dir_best_effort(parent);
        }
        self.preferences = preferences;
        self.error = None;
        Ok(())
    }
}

pub(crate) fn apply(store: Res<Store>, mut audio: ResMut<audio::Settings>) {
    audio.master = store.preferences.master;
    audio.music = store.preferences.music;
    audio.effects = store.preferences.effects;
    audio.ambience = store.preferences.ambience;
    audio.interface = store.preferences.interface;
    if let Some(error) = &store.error {
        warn!("Settings not loaded: {error}");
    }
}

pub(crate) fn change_audio(
    store: &mut Store,
    audio: &mut audio::Settings,
    selected: usize,
    direction: i32,
    restore: bool,
) -> Result<(), String> {
    let mut preferences = store.preferences;
    if !restore {
        let value = match selected {
            0 => &mut preferences.master,
            1 => &mut preferences.music,
            2 => &mut preferences.effects,
            3 => &mut preferences.ambience,
            4 => &mut preferences.interface,
            _ => return Err("invalid volume control".into()),
        };
        *value = ((*value * 20.).round() + direction as f32).clamp(0., 20.) / 20.;
    }
    if restore {
        preferences = store.restore()?;
    } else {
        store.save(preferences)?;
    }
    if restore {
        store.force_apply = store.force_apply.wrapping_add(1);
    }
    if restore || selected == 0 {
        audio.master = preferences.master;
    }
    if restore || selected == 1 {
        audio.music = preferences.music;
    }
    if restore || selected == 2 {
        audio.effects = preferences.effects;
    }
    if restore || selected == 3 {
        audio.ambience = preferences.ambience;
    }
    if restore || selected == 4 {
        audio.interface = preferences.interface;
    }
    Ok(())
}

#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub(crate) struct DisplayTest {
    pub pending: Option<Display>,
    pub seconds: f32,
}

pub(crate) fn sync_display(
    store: Res<Store>,
    time: Res<Time<Real>>,
    mut test: ResMut<DisplayTest>,
    mut window: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut zoom: ResMut<crate::rendering::presentation::Zoom>,
    mut last: Local<Option<Display>>,
) {
    if test.pending.is_some() {
        test.seconds -= time.delta_secs();
        if test.seconds <= 0. {
            test.pending = None;
        }
    }
    let display = test.pending.unwrap_or(store.preferences.display);
    if *last == Some(display) {
        return;
    }
    if let Ok(mut window) = window.single_mut() {
        if last.is_none_or(|old| old.mode != display.mode || old.resolution != display.resolution) {
            window.mode = match display.mode {
                WindowMode::Windowed => bevy::window::WindowMode::Windowed,
                WindowMode::Borderless => bevy::window::WindowMode::BorderlessFullscreen(
                    bevy::window::MonitorSelection::Current,
                ),
            };
            if display.mode == WindowMode::Windowed {
                let (width, height) = display.resolution.size();
                window.resolution.set_physical_resolution(width, height);
            }
        }
        if last.is_none_or(|old| old.vsync != display.vsync) {
            window.present_mode = if display.vsync {
                bevy::window::PresentMode::AutoVsync
            } else {
                bevy::window::PresentMode::AutoNoVsync
            };
        }
    }
    if last.is_none_or(|old| old.zoom != display.zoom) {
        zoom.0 = display.zoom;
    }
    *last = Some(display);
}

pub(crate) fn limit_frames(store: Res<Store>, mut previous: Local<Option<std::time::Instant>>) {
    let Some(fps) = store.preferences.display.frame_limit.fps() else {
        *previous = None;
        return;
    };
    let now = std::time::Instant::now();
    if let Some(last) = *previous {
        let period = std::time::Duration::from_secs_f64(1. / f64::from(fps));
        if let Some(wait) = period.checked_sub(now.saturating_duration_since(last)) {
            std::thread::sleep(wait);
        }
    }
    *previous = Some(std::time::Instant::now());
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_graphics(
    store: Res<Store>,
    mut last: Local<Option<(Graphics, u64, bool)>>,
    mut water: ResMut<crate::rendering::WaterSettings>,
    mut lighting: ResMut<crate::lighting::Lighting>,
    mut local: ResMut<crate::lighting::local::Settings>,
    mut gi: ResMut<crate::lighting::gi::Settings>,
    gi_frame: Res<crate::lighting::gi::Frame>,
    mut shadows: ResMut<crate::rendering::reflection::shadows::Settings>,
    mut particles: ResMut<crate::rendering::particles::Settings>,
    device: Option<Res<bevy::render::renderer::RenderDevice>>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapter>>,
) {
    let next = store.preferences.graphics;
    let previous = last.map(|(graphics, _, _)| graphics);
    let forced = last.is_none_or(|(_, generation, _)| generation != store.force_apply);
    macro_rules! changed {
        ($field:ident) => {
            forced || previous.is_none_or(|old| old.$field != next.$field)
        };
    }
    if changed!(reflection) {
        water.reflections.mode = match next.reflection {
            Reflection::Environment => crate::rendering::reflection::Mode::Environment,
            Reflection::Hardware => crate::rendering::reflection::Mode::Hardware,
        };
    }
    if changed!(refraction) {
        water.refract = next.refraction;
    }
    if changed!(caustics) {
        water.caustics = next.caustics;
    }
    if changed!(waves) {
        water.waves = true;
        water.coastal_waves = next.waves == Waves::Full;
        water.foam = next.waves == Waves::Full;
    }
    if changed!(illumination)
        || last.is_none_or(|(_, _, supported)| supported != gi_frame.supported)
    {
        gi.mode = if next.illumination == Illumination::OneBounce && gi_frame.supported {
            2
        } else {
            0
        };
    }
    if changed!(cloud_shadows) {
        lighting.cloud_shadows = next.cloud_shadows;
    }
    if changed!(shadows) {
        shadows.mode = crate::rendering::reflection::shadows::Mode::Projected;
        shadows.projection = next.shadows == Shadows::Projected;
        shadows.contacts = true;
    }
    if changed!(normals) {
        lighting.sprite_normals = next.normals;
    }
    if changed!(local_occlusion) {
        local.shadows = next.local_occlusion;
    }
    if changed!(mist) {
        lighting.mist = next.mist;
    }
    if changed!(scattering) {
        lighting.scattering = next.scattering;
    }
    if changed!(bloom) {
        local.bloom = next.bloom;
    }
    if changed!(grading) {
        lighting.grading = next.grading;
    }
    if changed!(particle_capacity) {
        particles.set_capacity(
            next.particle_capacity,
            device.as_deref().zip(adapter.as_deref()),
        );
    }
    if changed!(particle_density) {
        particles.density = [f32::from(next.particle_density) / 100.; 4];
    }
    *last = Some((next, store.force_apply, gi_frame.supported));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let root = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
            let path = root.join(format!(
                "minicraft-settings-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn round_trip_defaults_and_validation() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        let mut store = Store::open(Ok(path.clone()));
        assert_eq!(store.preferences, Preferences::default());
        let settings = Preferences {
            master: 0.3,
            music: 0.7,
            ..Preferences::default()
        };
        store.save(settings).unwrap();
        assert_eq!(read(&path).unwrap(), settings);
        let before = fs::read(&path).unwrap();
        for value in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
            assert!(
                store
                    .save(Preferences {
                        master: value,
                        ..settings
                    })
                    .is_err()
            );
            assert_eq!(fs::read(&path).unwrap(), before);
        }
    }

    #[test]
    fn old_audio_preferences_load_with_mixer_defaults() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        fs::write(&path, "(version: 1, master: 0.3, music: 0.7)").unwrap();
        let mut store = Store::open(Ok(path.clone()));
        assert!(store.error.is_none());
        assert_eq!(
            store.preferences,
            Preferences {
                master: 0.3,
                music: 0.7,
                ..Preferences::default()
            }
        );
        let mut audio = audio::Settings {
            music: 0.1,
            ..Default::default()
        };
        change_audio(&mut store, &mut audio, 2, -1, false).unwrap();
        assert_eq!(read(&path).unwrap().effects, 0.75);
        assert_eq!(read(&path).unwrap().music, 0.7);
        assert_eq!(audio.music, 0.1);
        assert_eq!(Store::open(Ok(path)).preferences, store.preferences);
    }

    #[test]
    fn old_graphics_preferences_enable_grading_by_default() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        fs::write(
            &path,
            "(version: 1, master: 1.0, music: 0.5, graphics: (bloom: false))",
        )
        .unwrap();
        let preferences = read(&path).unwrap();
        assert!(!preferences.graphics.bloom);
        assert!(preferences.graphics.grading);
    }

    #[test]
    fn every_audio_channel_validates_and_reaches_silence() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        let mut store = Store::open(Ok(path.clone()));
        let mut audio = audio::Settings::default();
        for selected in 0..5 {
            for _ in 0..20 {
                change_audio(&mut store, &mut audio, selected, -1, false).unwrap();
            }
        }
        assert_eq!(
            [
                audio.master,
                audio.music,
                audio.effects,
                audio.ambience,
                audio.interface
            ],
            [0.; 5]
        );
        assert_eq!(read(&path).unwrap(), store.preferences);
        for invalid in [
            Preferences {
                effects: -1.,
                ..store.preferences
            },
            Preferences {
                ambience: 2.,
                ..store.preferences
            },
            Preferences {
                interface: f32::NAN,
                ..store.preferences
            },
        ] {
            assert!(store.save(invalid).is_err());
        }
    }

    #[test]
    fn presets_and_fallbacks_do_not_persist_debug_overrides() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        let mut app = App::new();
        app.insert_resource(Store::open(Ok(path.clone())))
            .init_resource::<crate::rendering::WaterSettings>()
            .init_resource::<crate::lighting::Lighting>()
            .init_resource::<crate::lighting::local::Settings>()
            .init_resource::<crate::lighting::gi::Settings>()
            .init_resource::<crate::lighting::gi::Frame>()
            .init_resource::<crate::rendering::reflection::shadows::Settings>()
            .init_resource::<crate::rendering::particles::Settings>()
            .init_resource::<crate::lighting::Weather>()
            .add_systems(Update, sync_graphics);
        let weather = ron::to_string(
            &app.world()
                .resource::<crate::lighting::Weather>()
                .save_state(),
        )
        .unwrap();
        app.update();
        assert_eq!(
            app.world().resource::<crate::lighting::gi::Settings>().mode,
            0
        );
        assert_eq!(
            app.world()
                .resource::<crate::rendering::WaterSettings>()
                .reflections
                .effective(false),
            crate::rendering::reflection::Mode::Environment
        );
        assert_eq!(
            app.world().resource::<Store>().preferences.graphics.named(),
            Preset::High
        );
        app.world_mut()
            .resource_mut::<crate::lighting::gi::Frame>()
            .supported = true;
        app.update();
        assert_eq!(
            app.world().resource::<crate::lighting::gi::Settings>().mode,
            2
        );

        let mut next = app.world().resource::<Store>().preferences;
        next.graphics = Graphics::preset(Preset::Low);
        app.world_mut().resource_mut::<Store>().save(next).unwrap();
        app.update();
        assert_eq!(
            app.world().resource::<crate::lighting::gi::Settings>().mode,
            0
        );
        assert!(
            !app.world()
                .resource::<crate::rendering::WaterSettings>()
                .refract
        );
        assert_eq!(
            app.world()
                .resource::<crate::rendering::particles::Settings>()
                .capacity(),
            8_192
        );
        assert_eq!(
            app.world()
                .resource::<crate::rendering::particles::Settings>()
                .density,
            [0.25; 4]
        );
        app.world_mut()
            .resource_mut::<crate::rendering::WaterSettings>()
            .caustics = true;
        next.music = 0.2;
        app.world_mut().resource_mut::<Store>().save(next).unwrap();
        app.update();
        assert!(
            app.world()
                .resource::<crate::rendering::WaterSettings>()
                .caustics
        );
        assert!(!read(&path).unwrap().graphics.caustics);
        next.graphics = Graphics::preset(Preset::Medium);
        app.world_mut()
            .resource_mut::<Store>()
            .save_preset(next)
            .unwrap();
        app.update();
        assert!(
            !app.world()
                .resource::<crate::rendering::WaterSettings>()
                .caustics
        );
        next.graphics.grading = false;
        app.world_mut().resource_mut::<Store>().save(next).unwrap();
        app.update();
        assert!(!app.world().resource::<crate::lighting::Lighting>().grading);
        assert!(!read(&path).unwrap().graphics.grading);
        next.graphics = Graphics::preset(Preset::Medium);
        app.world_mut()
            .resource_mut::<Store>()
            .save_preset(next)
            .unwrap();
        app.update();
        assert!(app.world().resource::<crate::lighting::Lighting>().grading);
        next.graphics.refraction = false;
        assert_eq!(next.graphics.named(), Preset::Custom);
        app.world_mut().resource_mut::<Store>().save(next).unwrap();
        app.update();
        assert!(
            app.world()
                .resource::<crate::lighting::local::Settings>()
                .bloom
        );
        assert_eq!(Store::open(Ok(path)).preferences, next);
        assert_eq!(
            ron::to_string(
                &app.world()
                    .resource::<crate::lighting::Weather>()
                    .save_state()
            )
            .unwrap(),
            weather
        );
    }

    #[test]
    fn display_preview_reverts_without_writing_on_timeout() {
        use std::time::Duration;
        let dir = TestDir::new();
        let mut app = App::new();
        app.insert_resource(Store::open(Ok(dir.0.join("settings.ron"))))
            .init_resource::<DisplayTest>()
            .init_resource::<Time<Real>>()
            .init_resource::<crate::rendering::presentation::Zoom>()
            .add_systems(Update, sync_display);
        let window = app
            .world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow))
            .id();
        app.update();
        {
            let mut test = app.world_mut().resource_mut::<DisplayTest>();
            test.pending = Some(Display {
                resolution: Resolution::Small,
                ..Display::default()
            });
            test.seconds = 15.;
        }
        app.update();
        assert_eq!(
            app.world().get::<Window>(window).unwrap().physical_width(),
            480
        );
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(16));
        app.update();
        assert_eq!(
            app.world().get::<Window>(window).unwrap().physical_width(),
            1280
        );
        assert!(app.world().resource::<DisplayTest>().pending.is_none());
        assert!(!dir.0.join("settings.ron").exists());
    }

    #[test]
    fn invalid_or_unsupported_files_are_preserved() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        for bytes in [
            b"bad".as_slice(),
            b"(version: 999, master: 1.0, music: 0.5)",
            b"(version: 999, master: 1.0, music: 0.5, future: true)",
            b"(version: 1, master: 2.0, music: 0.5)",
            b"(version: 1, master: 1.0, music: 0.5, display: (mode: Exclusive))",
            b"(version: 1, master: 1.0, music: 0.5, controls: (movement_deadzone: 81))",
            b"(version: 1, master: 1.0, music: 0.5, graphics: (particle_capacity: 123))",
        ] {
            fs::write(&path, bytes).unwrap();
            let mut store = Store::open(Ok(path.clone()));
            assert!(store.error.is_some());
            assert!(store.save(Preferences::default()).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn explicit_restore_archives_corrupt_settings_before_replacement() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        fs::write(&path, b"invalid saved settings").unwrap();
        let mut store = Store::open(Ok(path.clone()));
        let mut audio = audio::Settings::default();
        assert!(store.error.is_some());
        change_audio(&mut store, &mut audio, 0, 0, true).unwrap();
        assert_eq!(
            fs::read(dir.0.join("settings.ron.invalid-1")).unwrap(),
            b"invalid saved settings"
        );
        assert_eq!(read(&path).unwrap(), Preferences::default());
        assert!(store.error.is_none());
    }

    #[test]
    fn runtime_audio_changes_do_not_write_preferences() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        let mut store = Store::open(Ok(path.clone()));
        let preferences = Preferences {
            master: 0.4,
            music: 0.2,
            ..Preferences::default()
        };
        store.save(preferences).unwrap();
        let before = fs::read(&path).unwrap();
        let mut app = App::new();
        app.insert_resource(store)
            .init_resource::<audio::Settings>()
            .add_systems(Startup, apply);
        app.update();
        app.world_mut().resource_mut::<audio::Settings>().master = 0.9;
        app.update();
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(app.world().resource::<Store>().preferences, preferences);
    }

    #[test]
    fn changing_one_preference_does_not_persist_other_debug_values() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        let mut store = Store::open(Ok(path.clone()));
        let mut audio = audio::Settings {
            music: 0.13,
            ..Default::default()
        };
        change_audio(&mut store, &mut audio, 0, -1, false).unwrap();
        assert_eq!(audio.master, 0.95);
        assert_eq!(audio.music, 0.13);
        assert_eq!(read(&path).unwrap().music, Preferences::default().music);
        change_audio(&mut store, &mut audio, 2, 0, true).unwrap();
        assert_eq!(read(&path).unwrap(), Preferences::default());
        assert_eq!(audio.music, Preferences::default().music);
    }
}
