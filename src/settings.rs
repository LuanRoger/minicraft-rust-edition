//! Portable player preferences, independent of world saves and debug controls.
use crate::{audio, save};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read},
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
}

impl Default for Preferences {
    fn default() -> Self {
        let audio = audio::Settings::default();
        Self {
            version: VERSION,
            master: audio.master,
            music: audio.music,
        }
    }
}

impl Preferences {
    fn validate(self) -> Result<Self, String> {
        if self.version != VERSION {
            return Err(format!("unsupported settings version {}", self.version));
        }
        for (name, value) in [("master", self.master), ("music", self.music)] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("invalid {name} volume"));
            }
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
        }
    }

    pub(crate) fn save(&mut self, preferences: Preferences) -> Result<(), String> {
        let path = self.path.as_ref().map_err(Clone::clone)?;
        let preferences = preferences.validate()?;
        // Never overwrite an invalid or unsupported file, including one changed externally.
        read(path)?;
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
    if restore {
        preferences = Preferences::default();
    } else {
        let value = match selected {
            0 => &mut preferences.master,
            1 => &mut preferences.music,
            _ => return Err("invalid volume control".into()),
        };
        *value = ((*value * 20.).round() + direction as f32).clamp(0., 20.) / 20.;
    }
    store.save(preferences)?;
    if restore || selected == 0 {
        audio.master = preferences.master;
    }
    if restore || selected == 1 {
        audio.music = preferences.music;
    }
    Ok(())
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
    fn invalid_or_unsupported_files_are_preserved() {
        let dir = TestDir::new();
        let path = dir.0.join("settings.ron");
        for bytes in [
            b"bad".as_slice(),
            b"(version: 999, master: 1.0, music: 0.5)",
            b"(version: 999, master: 1.0, music: 0.5, future: true)",
            b"(version: 1, master: 2.0, music: 0.5)",
        ] {
            fs::write(&path, bytes).unwrap();
            let mut store = Store::open(Ok(path.clone()));
            assert!(store.error.is_some());
            assert!(store.save(Preferences::default()).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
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
