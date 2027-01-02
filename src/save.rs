//! Portable save files beside the executable: schema header, validated RON
//! payload, atomic replacement and previous-valid backup.
use crate::{
    lighting::{Clouds, Weather, WorldClock},
    player::Player,
    player::gameplay::{self, Game},
    rendering::TILE_SIZE,
    streaming::{Stream, WorldConfig},
    world,
};
use bevy::{math::DVec2, prelude::*};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(crate) const SAVE_SCHEMA_VERSION: u32 = 1;
const HEADER_MAGIC: &str = "MINICRAFT_RUST_EDITION_SAVE";
const MAX_SAVE_BYTES: u64 = 64 * 1024 * 1024;
const SAVE_FILE: &str = "world.ron";
const BACKUP_FILE: &str = "world.ron.bak";
const TEMP_FILE: &str = "world.ron.tmp";
const BACKUP_TEMP_FILE: &str = "world.ron.bak.tmp";

const PIXEL_LIMIT: f64 = crate::streaming::CAMERA_LIMIT as f64;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SaveData {
    pub(crate) world_id: u64,
    pub(crate) settings: world::Settings,
    pub(crate) layer: world::Layer,
    pub(crate) player: PlayerSave,
    pub(crate) game: GameSave,
    pub(crate) clock: ClockSave,
    pub(crate) weather: WeatherSave,
    pub(crate) clouds: CloudsSave,
    pub(crate) edits: Vec<ChunkEditsSave>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayerSave {
    pub(crate) feet: [f64; 2],
    pub(crate) facing: [i32; 2],
    pub(crate) swimming: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GameSave {
    pub(crate) vitals: VitalsSave,
    pub(crate) armor: Option<StackSave>,
    pub(crate) bag: InventorySave,
    pub(crate) seen: [u64; 2],
    pub(crate) sky_defeated: bool,
    pub(crate) grace: f32,
    pub(crate) chests: Vec<ChestSave>,
    pub(crate) farm: FarmSave,
    pub(crate) drops: Vec<DropSave>,
    pub(crate) livestock: LivestockSave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VitalsSave {
    pub(crate) health: u8,
    pub(crate) stamina: f32,
    pub(crate) hunger: f32,
    pub(crate) exhausted: bool,
    pub(crate) rest: f32,
    pub(crate) recovery: f32,
    pub(crate) injury: f32,
    pub(crate) meal: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StackSave {
    pub(crate) item: gameplay::Item,
    pub(crate) count: u8,
    pub(crate) uses: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InventorySave {
    pub(crate) slots: Vec<Option<StackSave>>,
    pub(crate) selected: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChestSave {
    pub(crate) layer: world::Layer,
    pub(crate) cell: [i32; 2],
    pub(crate) inventory: InventorySave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FarmSave {
    pub(crate) now: f64,
    pub(crate) rain_until: f64,
    pub(crate) wet_seconds: f64,
    pub(crate) cast: Option<CastSave>,
    pub(crate) plots: Vec<PlotSave>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CastSave {
    pub(crate) cell: [i32; 2],
    pub(crate) rod: gameplay::Item,
    pub(crate) bite: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlotSave {
    pub(crate) cell: [i32; 2],
    pub(crate) crop: Option<gameplay::Item>,
    pub(crate) planted: f64,
    pub(crate) rain_at_planting: f64,
    pub(crate) watered_until: f64,
    pub(crate) watered_seconds: f64,
    pub(crate) irrigated: bool,
    pub(crate) fertilized: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DropSave {
    pub(crate) layer: world::Layer,
    pub(crate) stack: StackSave,
    pub(crate) pos: [i32; 2],
    pub(crate) age: f32,
    pub(crate) manual: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LivestockSave {
    pub(crate) next_id: u64,
    pub(crate) elapsed: f64,
    pub(crate) animals: Vec<AnimalSave>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnimalSave {
    pub(crate) layer: world::Layer,
    pub(crate) kind: gameplay::creatures::Kind,
    pub(crate) pos: [f64; 2],
    pub(crate) hp: u8,
    pub(crate) rank: u8,
    pub(crate) home: [i32; 2],
    pub(crate) roll: u32,
    pub(crate) care: CareSave,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CareSave {
    pub(crate) id: u64,
    pub(crate) anchor: [i32; 2],
    pub(crate) fed_until: f64,
    pub(crate) ready: f64,
    pub(crate) adult: f64,
    pub(crate) fleece: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChunkEditsSave {
    pub(crate) layer: world::Layer,
    pub(crate) chunk: [i32; 2],
    pub(crate) cleared: Vec<[i32; 2]>,
    pub(crate) built: Vec<BuiltSave>,
    pub(crate) cultivated: Vec<CultivatedSave>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) terrain: Vec<TerrainSave>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TerrainSave {
    pub(crate) local: [i32; 2],
    pub(crate) terrain: world::Terrain,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BuiltSave {
    pub(crate) local: [i32; 2],
    pub(crate) kind: world::Structure,
    pub(crate) over_floor: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CultivatedSave {
    pub(crate) local: [i32; 2],
    pub(crate) feature: world::Feature,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClockSave {
    pub(crate) fraction: f64,
    pub(crate) day: u64,
    pub(crate) day_seconds: f64,
    pub(crate) speed: f64,
    pub(crate) orbit_azimuth: f64,
    pub(crate) orbit_tilt: f64,
    pub(crate) moon_offset_hours: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WeatherSave {
    pub(crate) seed: u64,
    pub(crate) tick: u64,
    pub(crate) remainder: u64,
    pub(crate) front: Option<FrontSave>,
    pub(crate) current: ConditionsSave,
    pub(crate) target: ConditionsSave,
    pub(crate) sway: bool,
    pub(crate) wave_wind: bool,
    pub(crate) moisture: bool,
    pub(crate) pools: bool,
    pub(crate) mist: bool,
    pub(crate) scattering: bool,
    pub(crate) soil: SoilSave,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrontSave {
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) from: f32,
    pub(crate) to: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConditionsSave {
    pub(crate) coverage: f32,
    pub(crate) thickness: f32,
    pub(crate) wind: f32,
    pub(crate) rain: f32,
    pub(crate) humidity: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SoilSave {
    pub(crate) water: Vec<[f32; 4]>,
    pub(crate) visible: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CloudsSave {
    pub(crate) wind_angle: f32,
    pub(crate) displacement: [f64; 2],
}

pub(crate) fn pixel_finite_in_bounds(p: [f64; 2]) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() <= PIXEL_LIMIT)
}

pub(crate) fn pixel_in_bounds(p: [i32; 2]) -> bool {
    p.iter().all(|v| i64::from(*v).abs() <= PIXEL_LIMIT as i64)
}

pub(crate) fn cell_in_bounds(cell: [i32; 2]) -> bool {
    let tile = i64::from(TILE_SIZE);
    cell.iter()
        .all(|v| (i64::from(*v) * tile).abs() <= PIXEL_LIMIT as i64 + tile)
}

fn validate_data(data: &SaveData) -> Result<(), SaveError> {
    data.settings
        .validate()
        .map_err(|e| SaveError::Invalid(e.to_string()))?;
    if data.world_id != world_id(&data.settings) {
        return Err(SaveError::Invalid("world identity mismatch".into()));
    }
    Player::validate_state(&data.player).map_err(SaveError::Invalid)?;
    Game::validate_state(&data.game).map_err(SaveError::Invalid)?;
    Stream::validate_edits(&data.edits).map_err(SaveError::Invalid)?;
    WorldClock::validate_save(&data.clock).map_err(SaveError::Invalid)?;
    Weather::validate_save(&data.weather).map_err(SaveError::Invalid)?;
    Clouds::validate_save(&data.clouds).map_err(SaveError::Invalid)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SaveError {
    Directory(String),
    Io(String),
    Encode(String),
    Decode(String),
    UnsupportedSchema(u32),
    UnsupportedGeneration(u32),
    Invalid(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Directory(message) => write!(f, "save directory unavailable: {message}"),
            Self::Io(message) => write!(f, "save I/O error: {message}"),
            Self::Encode(message) => write!(f, "cannot encode save: {message}"),
            Self::Decode(message) => write!(f, "save file is corrupt: {message}"),
            Self::UnsupportedSchema(version) => write!(
                f,
                "save schema {version} is not supported (this build reads schema {SAVE_SCHEMA_VERSION})"
            ),
            Self::UnsupportedGeneration(version) => write!(
                f,
                "world generation version {version} is not supported (this build uses {})",
                world::GENERATION_VERSION
            ),
            Self::Invalid(message) => write!(f, "save content is invalid: {message}"),
        }
    }
}

impl std::error::Error for SaveError {}

#[derive(Clone, Debug)]
pub(crate) struct SavePaths {
    pub(crate) dir: PathBuf,
    pub(crate) save: PathBuf,
    pub(crate) backup: PathBuf,
    temp: PathBuf,
    backup_temp: PathBuf,
}

impl SavePaths {
    pub(crate) fn beside_exe(exe: &Path) -> Result<Self, SaveError> {
        let parent = exe
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .ok_or_else(|| {
                SaveError::Directory(format!("{} has no parent directory", exe.display()))
            })?;
        Ok(Self::in_dir(parent.join("saves")))
    }

    pub(crate) fn from_current_exe() -> Result<Self, SaveError> {
        let exe = std::env::current_exe()
            .map_err(|error| SaveError::Directory(format!("cannot locate executable: {error}")))?;
        Self::beside_exe(&exe)
    }

    pub(crate) fn in_dir(dir: PathBuf) -> Self {
        Self {
            save: dir.join(SAVE_FILE),
            backup: dir.join(BACKUP_FILE),
            temp: dir.join(TEMP_FILE),
            backup_temp: dir.join(BACKUP_TEMP_FILE),
            dir,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct LoadedSave {
    pub(crate) data: SaveData,
    pub(crate) from_backup: bool,
}

fn encode(data: &SaveData) -> Result<Vec<u8>, SaveError> {
    let body = ron::ser::to_string_pretty(data, ron::ser::PrettyConfig::default())
        .map_err(|error| SaveError::Encode(error.to_string()))?;
    let header = format!(
        "{HEADER_MAGIC}\nschema={SAVE_SCHEMA_VERSION}\ngeneration={}\ngame={}\n---\n",
        world::GENERATION_VERSION,
        env!("CARGO_PKG_VERSION")
    );
    let mut bytes = header.into_bytes();
    bytes.extend_from_slice(body.as_bytes());
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<SaveData, SaveError> {
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        return Err(SaveError::Invalid("save file is too large".into()));
    }
    let text = std::str::from_utf8(bytes).map_err(|error| SaveError::Decode(error.to_string()))?;
    let (header, body) = text
        .split_once("\n---\n")
        .ok_or_else(|| SaveError::Decode("missing header separator".into()))?;
    let mut lines = header.lines();
    if lines.next() != Some(HEADER_MAGIC) {
        return Err(SaveError::Decode("unrecognized save header".into()));
    }
    let mut schema = None;
    let mut generation = None;
    let mut game = None;
    for line in lines {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| SaveError::Decode("malformed header field".into()))?;
        match key {
            "schema" => {
                schema = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| SaveError::Decode("invalid schema number".into()))?,
                )
            }
            "generation" => {
                generation = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| SaveError::Decode("invalid generation number".into()))?,
                )
            }
            "game" if !value.is_empty() => game = Some(value),
            _ => return Err(SaveError::Decode("unknown header field".into())),
        }
    }
    if schema != Some(SAVE_SCHEMA_VERSION) {
        return Err(match schema {
            Some(version) => SaveError::UnsupportedSchema(version),
            None => SaveError::Decode("missing schema version".into()),
        });
    }
    if generation != Some(world::GENERATION_VERSION) {
        return Err(match generation {
            Some(version) => SaveError::UnsupportedGeneration(version),
            None => SaveError::Decode("missing generation version".into()),
        });
    }
    if game.is_none() {
        return Err(SaveError::Decode("missing game version".into()));
    }
    let data: SaveData =
        ron::from_str(body).map_err(|error| SaveError::Decode(error.to_string()))?;
    validate_data(&data)?;
    Ok(data)
}

fn read_limited(path: &Path) -> Result<Vec<u8>, SaveError> {
    let metadata = fs::metadata(path).map_err(|error| SaveError::Io(error.to_string()))?;
    if metadata.len() > MAX_SAVE_BYTES {
        return Err(SaveError::Invalid("save file is too large".into()));
    }
    fs::read(path).map_err(|error| SaveError::Io(error.to_string()))
}

fn decode_file(path: &Path) -> Result<SaveData, SaveError> {
    let bytes = read_limited(path)?;
    decode(&bytes)
}

pub(crate) fn load_from_paths(paths: &SavePaths) -> Result<Option<LoadedSave>, SaveError> {
    let primary = decode_file(&paths.save);
    match primary {
        Ok(data) => Ok(Some(LoadedSave {
            data,
            from_backup: false,
        })),
        Err(SaveError::UnsupportedSchema(version)) => Err(SaveError::UnsupportedSchema(version)),
        Err(SaveError::UnsupportedGeneration(version)) => {
            Err(SaveError::UnsupportedGeneration(version))
        }
        Err(primary_error) => {
            let missing = |path: &Path| {
                fs::metadata(path).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
            };
            let primary_missing = missing(&paths.save);
            let backup_missing = missing(&paths.backup);
            if primary_missing && backup_missing {
                return Ok(None);
            }
            if backup_missing {
                return if primary_missing {
                    Ok(None)
                } else {
                    Err(primary_error)
                };
            }
            match decode_file(&paths.backup) {
                Ok(data) => Ok(Some(LoadedSave {
                    data,
                    from_backup: true,
                })),
                Err(SaveError::UnsupportedSchema(version)) => {
                    Err(SaveError::UnsupportedSchema(version))
                }
                Err(SaveError::UnsupportedGeneration(version)) => {
                    Err(SaveError::UnsupportedGeneration(version))
                }
                Err(backup_error) => Err(match primary_error {
                    SaveError::Io(_) if primary_missing => backup_error,
                    other => SaveError::Decode(format!("primary: {other}; backup: {backup_error}")),
                }),
            }
        }
    }
}

pub(crate) fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let result = (|| -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    result.map_err(|error| {
        let _ = fs::remove_file(path);
        SaveError::Io(error.to_string())
    })
}

#[cfg(unix)]
pub(crate) fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(windows)]
pub(crate) fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(existing: *const u16, replacement: *const u16, flags: u32) -> i32;
    }
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    match fs::metadata(to) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "atomic replacement is not supported on this platform",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::rename(from, to),
        Err(error) => Err(error),
    }
}

pub(crate) fn sync_dir_best_effort(dir: &Path) {
    #[cfg(unix)]
    if let Ok(handle) = File::open(dir) {
        let _ = handle.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Preserve both files, including unreadable-format saves, before starting over.
pub(crate) fn archive_world(paths: &SavePaths) -> Result<(), SaveError> {
    fs::create_dir_all(&paths.dir).map_err(|error| SaveError::Io(error.to_string()))?;
    let mut sources = Vec::new();
    for path in [&paths.save, &paths.backup] {
        match File::open(path) {
            Ok(file) => sources.push((path, file)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(SaveError::Io(error.to_string())),
        }
    }
    if sources.is_empty() {
        return Ok(());
    }
    for index in 1..=999_999 {
        let archive = paths.dir.join(format!("archive-{index:06}"));
        match fs::create_dir(&archive) {
            Ok(()) => {
                for (path, mut source) in sources {
                    let name = path
                        .file_name()
                        .ok_or_else(|| SaveError::Directory("save path has no filename".into()))?;
                    let mut destination = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(archive.join(name))
                        .map_err(|error| SaveError::Io(error.to_string()))?;
                    io::copy(&mut source, &mut destination)
                        .and_then(|_| destination.sync_all())
                        .map_err(|error| SaveError::Io(error.to_string()))?;
                }
                sync_dir_best_effort(&archive);
                sync_dir_best_effort(&paths.dir);
                return Ok(());
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(SaveError::Io(error.to_string())),
        }
    }
    Err(SaveError::Directory("no archive name available".into()))
}

pub(crate) fn save_to_paths(paths: &SavePaths, data: &SaveData) -> Result<(), SaveError> {
    validate_data(data)?;
    let bytes = encode(data)?;
    fs::create_dir_all(&paths.dir).map_err(|error| SaveError::Io(error.to_string()))?;
    if !paths.dir.is_dir() {
        return Err(SaveError::Directory(format!(
            "{} is not a directory",
            paths.dir.display()
        )));
    }
    write_synced(&paths.temp, &bytes)?;
    let written = read_limited(&paths.temp)?;
    decode(&written)?;
    let result = (|| -> Result<(), SaveError> {
        match fs::read(&paths.save) {
            Ok(primary_bytes) => {
                if decode(&primary_bytes).is_ok() {
                    write_synced(&paths.backup_temp, &primary_bytes)?;
                    replace_file(&paths.backup_temp, &paths.backup)
                        .map_err(|error| SaveError::Io(error.to_string()))?;
                    sync_dir_best_effort(&paths.dir);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(SaveError::Io(error.to_string())),
        }
        replace_file(&paths.temp, &paths.save).map_err(|error| SaveError::Io(error.to_string()))
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&paths.temp);
        let _ = fs::remove_file(&paths.backup_temp);
        return Err(error);
    }
    sync_dir_best_effort(&paths.dir);
    Ok(())
}

/// Resolved save locations; tests inject isolated temporary paths here.
#[derive(Resource, Clone, Debug)]
pub(crate) struct SaveStore(pub(crate) Result<SavePaths, String>);

impl SaveStore {
    pub(crate) fn from_current_exe() -> Self {
        Self(SavePaths::from_current_exe().map_err(|error| error.to_string()))
    }

    pub(crate) fn paths(&self) -> Result<&SavePaths, SaveError> {
        self.0
            .as_ref()
            .map_err(|message| SaveError::Directory(message.clone()))
    }
}

pub(crate) fn world_id(settings: &world::Settings) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(&settings.seed.to_le_bytes());
    for value in [
        settings.frequency,
        settings.warp_frequency,
        settings.warp_strength,
        settings.vegetation,
    ] {
        mix(&value.to_bits().to_le_bytes());
    }
    for threshold in settings.thresholds {
        mix(&threshold.to_bits().to_le_bytes());
    }
    hash
}

pub(crate) fn snapshot(
    game: &Game,
    player: &Player,
    stream: &Stream,
    config: &WorldConfig,
    clock: &WorldClock,
    weather: &Weather,
    clouds: &Clouds,
) -> SaveData {
    SaveData {
        world_id: world_id(&config.settings),
        settings: config.settings,
        layer: stream.layer,
        player: player.save_state(),
        game: game.save_state(stream.layer),
        clock: clock.save_state(),
        weather: weather.save_state(),
        clouds: clouds.save_state(),
        edits: stream.save_edits(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_save(
    data: &SaveData,
    commands: &mut Commands,
    config: &mut WorldConfig,
    stream: &mut Stream,
    player: &mut Player,
    game: &mut Game,
    clock: &mut WorldClock,
    weather: &mut Weather,
    clouds: &mut Clouds,
    camera: &mut Transform,
) -> Result<(), SaveError> {
    validate_data(data)?;
    config.settings = data.settings;
    config.layer = data.layer;
    stream.restore_edits(commands, data.layer, data.settings, &data.edits);
    player.restore_state(&data.player);
    let feet = DVec2::from_array(data.player.feet).round().as_ivec2() - stream.origin_pixels();
    camera.translation = feet.as_vec2().extend(0.);
    game.restore_state(&data.game, data.settings, data.layer);
    clock.restore_state(&data.clock);
    clouds.restore_state(&data.clouds);
    weather.restore_state(&data.weather, clouds);
    Ok(())
}

#[cfg(test)]
mod tests;
