mod atlas;
pub(crate) mod particles;
pub mod presentation;
pub(crate) mod readiness;
pub mod reflection;
#[cfg(feature = "debug-tools")]
pub(crate) use particles::WindSettings;
pub(crate) use particles::install as install_particles;
pub(crate) use particles::{ParticleEmission, RippleMap, Sites};
pub use presentation::TerrainCamera;
#[cfg(test)]
mod tests;
mod transitions;
mod water;

use crate::world::{Feature, Plant, SIDE, Structure};
#[cfg(feature = "debug-tools")]
pub use atlas::Tileset;
pub use atlas::{ChunkRenderer, load_tileset};
pub use transitions::tile_image;
#[cfg(feature = "debug-tools")]
pub use water::WaterView;
pub use water::{FloorMaterial, WaterMaterial, WaterPlugin, WaterSettings, water_image};

pub(crate) const TILE_SIZE: u32 = 16;
pub(crate) const CHUNK_SIZE: f32 = SIDE as f32 * TILE_SIZE as f32;
const HALF: u32 = TILE_SIZE / 2;
// Physical heights in world pixels, shared by sprite receivers and ray proxies.
const TREE_HEIGHT: f32 = 44.0;
const TREE_RADIUS: f32 = 6.0;
const ROCK_HEIGHT: f32 = 19.0;
const GRID: u32 = SIDE as u32 * 2;
pub(crate) const CHUNK_TILE_TEXTURE: &str = "terrain chunk tile data";
// Each material has four interior quadrants followed by a 3x3 border sheet.
const WATER: u16 = 0;
const GRASS: u16 = 13;
const SAND: u16 = 26;
// Sand borders retain the first four cells of the 3×3 sheet.
const ROCK: u16 = SAND + 4 + 4;
const ROCK_CORNER: u16 = ROCK + 13;
const WATER_ON_SAND: u16 = ROCK_CORNER + 4;
const SAND_ON_GRASS: u16 = WATER_ON_SAND + 9;
const WATER_ON_GRASS: u16 = SAND_ON_GRASS + 4;
const PLANTS: u16 = WATER_ON_GRASS + 9;
const WHITE: u16 = PLANTS + 7 * 4;
// Frame zero stays at WATER so the existing packed shore indices stay valid.
const EXTRA_FRAMES: u16 = WHITE + 1;
const DETAILS: u16 = EXTRA_FRAMES + 7 * 4;
const LANDMARKS: u16 = DETAILS + 5;
const UP: u16 = LANDMARKS + 4 * 4;
const ORES: u16 = UP + 4;
const DIRT: u16 = ORES + 6 * 4;
const ASH: u16 = DIRT + 4;
const OBSIDIAN: u16 = ASH + 4;
const VOID: u16 = OBSIDIAN + 4;
const CLOUD: u16 = VOID + 4;
const LAVA: u16 = CLOUD + 17;
const BUILDS: u16 = 256;
const FURNITURE: u16 = BUILDS + 3 * 20 + 16;
const FIELDS: u16 = FURNITURE + 14 * 4;
const FIELD_BANK: u16 = (crate::world::Field::Tomato as u16 + 1) * 4;
const HOLE: u16 = FIELDS + FIELD_BANK * 2 + 8;
const ATLAS_LAYERS: u16 = HOLE + 4;
const _: () = assert!(
    ORES == 155
        && VOID == 191
        && LAVA == 212
        && LAVA + 41 <= BUILDS
        && FIELDS <= BUILDS + 40 + 128
        && ATLAS_LAYERS <= 512
);

const fn built_layer(kind: Structure) -> u16 {
    match kind {
        Structure::Floor => BUILDS,
        Structure::Wall => BUILDS + 20,
        Structure::StoneWall => BUILDS + 40,
        Structure::Fence => BUILDS + 60,
        _ => FURNITURE + (kind as u16 - Structure::Door as u16) * 4,
    }
}

const _: () =
    assert!(built_layer(Structure::Torch) == 376 && built_layer(Structure::Lantern) == 380);
const _: () = assert!(DETAILS == 130 && PLANTS == 73);

fn plant_layer(plant: Plant) -> u16 {
    PLANTS
        + 4 * match plant {
            Plant::Oak => 0,
            Plant::Birch => 1,
            Plant::Spruce => 2,
            Plant::Fern => 3,
            Plant::Daisy => 4,
            Plant::Poppy => 5,
            Plant::Cactus => 6,
        }
}

fn feature_layer(feature: Feature) -> u16 {
    match feature {
        Feature::Dry(stage) => FIELDS + stage as u16 * 4,
        Feature::Wet(stage) => FIELDS + FIELD_BANK + stage as u16 * 4,
        Feature::Sapling => FIELDS + FIELD_BANK * 2,
        Feature::CactusBud => FIELDS + FIELD_BANK * 2 + 4,
        Feature::Built(kind) | Feature::OnFloor(kind) => built_layer(kind),
        Feature::Plant(plant) => plant_layer(plant),
        Feature::StairsDown => LANDMARKS,
        Feature::StairsUp => UP,
        Feature::IronOre => ORES,
        Feature::GoldOre => ORES + 4,
        Feature::GemOre => ORES + 8,
        Feature::LapisOre => ORES + 12,
        Feature::CloudOre => ORES + 16,
        Feature::ObsidianOre => ORES + 20,
        Feature::RuinFloor => LANDMARKS + 4,
        Feature::RuinWall => LANDMARKS + 8,
        Feature::Chest => LANDMARKS + 12,
    }
}
