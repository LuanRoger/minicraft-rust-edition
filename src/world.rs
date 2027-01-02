mod generation;
mod landmarks;
mod layers;
#[cfg(test)]
mod tests;
mod vegetation;

pub use generation::{generate, generate_layer, generate_with_neighbors};
pub use layers::Layer;
use std::{fmt, ops::RangeInclusive};

pub const SIDE: i32 = 64;
const OCTAVES: i32 = 4;
// FastNoiseLite increments the seed after every octave, including the last.
pub const SEEDS: RangeInclusive<i32> = i32::MIN..=i32::MAX - OCTAVES;
// Leave ample headroom for tile offsets and FastNoiseLite's signed lattice
// indices at the maximum frequencies, skew and octave scale.
pub const CHUNK_LIMIT: i32 = 1_000_000;
pub const GENERATION_VERSION: u32 = 1;
pub const NOISE_FREQUENCY: RangeInclusive<f32> = 0.0..=0.1;
pub const WARP_STRENGTH: RangeInclusive<f32> = 0.0..=64.0;
pub const VEGETATION_DENSITY: RangeInclusive<f32> = 0.0..=2.0;

#[derive(Debug, PartialEq, Eq)]
pub enum GenerationError {
    SeedOutOfRange(i32),
    ChunkOutOfRange { x: i32, y: i32 },
    InvalidSetting(&'static str),
}

impl fmt::Display for GenerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SeedOutOfRange(seed) => write!(f, "seed {seed} is outside {SEEDS:?}"),
            Self::ChunkOutOfRange { x, y } => {
                write!(
                    f,
                    "chunk ({x}, {y}) is outside ±{CHUNK_LIMIT} on either axis"
                )
            }
            Self::InvalidSetting(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for GenerationError {}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(serde::Serialize, serde::Deserialize))]
pub struct Settings {
    pub seed: i32,
    pub frequency: f32,
    pub warp_frequency: f32,
    pub warp_strength: f32,
    pub thresholds: [f32; 4],
    pub vegetation: f32,
}

impl Settings {
    pub fn validate(&self) -> Result<(), GenerationError> {
        if !SEEDS.contains(&self.seed) {
            return Err(GenerationError::SeedOutOfRange(self.seed));
        }
        for (value, range, message) in [
            (
                self.frequency,
                NOISE_FREQUENCY,
                "Frequency must be in 0–0.1.",
            ),
            (
                self.warp_frequency,
                NOISE_FREQUENCY,
                "Warp frequency must be in 0–0.1.",
            ),
            (
                self.warp_strength,
                WARP_STRENGTH,
                "Warp strength must be in 0–64.",
            ),
            (
                self.vegetation,
                VEGETATION_DENSITY,
                "Vegetation density must be in 0–2.",
            ),
        ] {
            if !range.contains(&value) {
                return Err(GenerationError::InvalidSetting(message));
            }
        }
        if self
            .thresholds
            .iter()
            .any(|value| !(0.0..=1.0).contains(value))
            || !self.thresholds.is_sorted()
        {
            return Err(GenerationError::InvalidSetting(
                "Thresholds must be in 0–1 and in ascending order.",
            ));
        }
        Ok(())
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seed: 42,
            frequency: 0.021,
            warp_frequency: 0.012,
            warp_strength: 12.0,
            thresholds: [0.28, 0.40, 0.46, 0.80],
            vegetation: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(serde::Serialize, serde::Deserialize))]
pub enum Terrain {
    DeepWater,
    ShallowWater,
    Sand,
    Grass,
    Rock,
    Dirt,
    Ash,
    Obsidian,
    Lava,
    Cloud,
    Void,
    Hole,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(serde::Serialize, serde::Deserialize))]
pub enum Plant {
    Oak,
    Birch,
    Spruce,
    Fern,
    Daisy,
    Poppy,
    Cactus,
}

/// An occupant, independent of the underlying terrain and elevation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "game", derive(serde::Serialize, serde::Deserialize))]
pub enum Structure {
    Floor,
    Wall,
    StoneWall,
    Fence,
    Door,
    OpenDoor,
    Chest,
    Bench,
    Furnace,
    Anvil,
    Oven,
    Loom,
    DyeVat,
    Bed,
    BlueBed,
    Torch,
    Lantern,
    Composter,
}

impl Structure {
    pub fn solid(self) -> bool {
        !matches!(
            self,
            Self::Floor | Self::OpenDoor | Self::Torch | Self::Lantern
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "game", derive(serde::Serialize, serde::Deserialize))]
pub enum Field {
    Empty,
    WheatSprout,
    WheatLeaf,
    WheatEar,
    Wheat,
    CarrotSprout,
    CarrotLeaf,
    Carrot,
    PotatoSprout,
    PotatoLeaf,
    Potato,
    TomatoSprout,
    TomatoLeaf,
    Tomato,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(serde::Serialize, serde::Deserialize))]
pub enum Feature {
    Dry(Field),
    Wet(Field),
    Sapling,
    CactusBud,
    Built(Structure),
    OnFloor(Structure),
    Plant(Plant),
    StairsDown,
    StairsUp,
    IronOre,
    GoldOre,
    GemOre,
    LapisOre,
    CloudOre,
    ObsidianOre,
    RuinFloor,
    RuinWall,
    Chest,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub elevation: f32,
    pub terrain: Terrain,
    pub feature: Option<Feature>,
}

impl Tile {
    pub fn structure(self) -> Option<Structure> {
        match self.feature {
            Some(Feature::Built(kind) | Feature::OnFloor(kind)) => Some(kind),
            _ => None,
        }
    }

    pub fn plant(self) -> Option<Plant> {
        match self.feature {
            Some(Feature::Plant(plant)) => Some(plant),
            _ => None,
        }
    }
}

const STRIDE: usize = SIDE as usize + 2;

// Keep each field contiguous within a row, avoiding per-tile alignment gaps.
#[derive(Debug, PartialEq)]
struct Row {
    elevation: [f32; STRIDE],
    terrain: [Terrain; STRIDE],
    features: [Option<Feature>; STRIDE],
    surface: [Surface; STRIDE],
}

/// Independent signed-cell fields shared by the chunk and its halo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    pub moisture: i8,
    pub patch: i8,
    pub variation: i8,
    pub rank: u8,
}

#[derive(Debug, PartialEq)]
pub struct Chunk {
    pub layer: Layer,
    stairs: [Option<(i32, i32)>; 2],
    rows: Vec<Row>,
}

impl Chunk {
    /// Replace ground while preserving its elevation, features and surface fields.
    pub fn set_terrain(&mut self, x: i32, y: i32, terrain: Terrain) {
        self.rows[(y + 1) as usize].terrain[(x + 1) as usize] = terrain;
    }

    /// Apply a cultivated feature to the owner or its one-cell margin.
    pub fn cultivate(&mut self, x: i32, y: i32, feature: Option<Feature>) {
        let slot = &mut self.rows[(y + 1) as usize].features[(x + 1) as usize];
        let valid = |f| {
            matches!(
                f,
                None | Some(
                    Feature::Dry(_)
                        | Feature::Wet(_)
                        | Feature::Sapling
                        | Feature::CactusBud
                        | Feature::Plant(_)
                )
            )
        };
        assert!(valid(*slot) && valid(feature));
        *slot = feature;
    }

    /// Global tile coordinates. Neither kind of staircase can be mined.
    pub fn stair(&self, feature: Feature) -> Option<(i32, i32)> {
        match feature {
            Feature::StairsUp => self.stairs[0],
            Feature::StairsDown => self.stairs[1],
            _ => None,
        }
    }

    /// Remove a resource, preserving elevation and the original soil fields.
    /// Applies equally to a cell and its copies in neighboring margins.
    pub fn clear_resource(&mut self, x: i32, y: i32) -> bool {
        let row = &mut self.rows[(y + 1) as usize];
        let col = (x + 1) as usize;
        match row.features[col] {
            Some(
                Feature::Plant(_)
                | Feature::IronOre
                | Feature::GoldOre
                | Feature::GemOre
                | Feature::LapisOre
                | Feature::CloudOre
                | Feature::ObsidianOre,
            ) => row.features[col] = None,
            None if row.terrain[col] == Terrain::Rock => row.terrain[col] = self.layer.floor(),
            _ => return false,
        }
        true
    }

    /// Apply a session edit to a free tile or replace its previous construction.
    pub fn set_structure(
        &mut self,
        x: i32,
        y: i32,
        structure: Option<Structure>,
        over_floor: bool,
    ) {
        let row = &mut self.rows[(y + 1) as usize];
        let feature = &mut row.features[(x + 1) as usize];
        assert!(matches!(
            feature,
            None | Some(Feature::Built(_) | Feature::OnFloor(_))
        ));
        *feature = structure.map(if over_floor {
            Feature::OnFloor
        } else {
            Feature::Built
        });
    }

    pub const BYTES_PER_CELL: usize = size_of::<Row>() / STRIDE;

    /// Heap payload reserved for all cell fields, including padding.
    pub fn allocated_tile_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Row>()
    }

    pub fn surface(&self, x: i32, y: i32) -> Surface {
        self.rows[(y + 1) as usize].surface[(x + 1) as usize]
    }

    /// Coordinates are local to the chunk, including one neighbor on each edge.
    #[inline]
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        let row = &self.rows[(y + 1) as usize];
        let col = (x + 1) as usize;
        Tile {
            elevation: row.elevation[col],
            terrain: row.terrain[col],
            feature: row.features[col],
        }
    }
}

fn classify(elevation: f32, thresholds: [f32; 4]) -> Terrain {
    use Terrain::*;
    let index = thresholds.partition_point(|&limit| elevation >= limit);
    [DeepWater, ShallowWater, Sand, Grass, Rock][index]
}
