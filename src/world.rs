mod generation;
#[cfg(test)]
mod tests;
mod vegetation;

pub use generation::generate;
pub const SIDE: i32 = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub seed: i32,
    pub frequency: f32,
    pub warp_frequency: f32,
    pub warp_strength: f32,
    pub thresholds: [f32; 4],
    pub vegetation: f32,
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
pub enum Terrain {
    DeepWater,
    ShallowWater,
    Sand,
    Grass,
    Rock,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plant {
    Oak,
    Birch,
    Spruce,
    Fern,
    Daisy,
    Poppy,
    Cactus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub elevation: f32,
    pub terrain: Terrain,
    pub plant: Option<Plant>,
}

const STRIDE: usize = SIDE as usize + 2;

// Keep each field contiguous within a row, avoiding per-tile alignment gaps.
#[derive(Debug, PartialEq)]
struct Row {
    elevation: [f32; STRIDE],
    terrain: [Terrain; STRIDE],
    plants: [Option<Plant>; STRIDE],
}

#[derive(Debug, PartialEq)]
pub struct Chunk {
    rows: Vec<Row>,
}

impl Chunk {
    pub const BYTES_PER_CELL: usize = size_of::<Row>() / STRIDE;

    /// Heap payload reserved for terrain, elevation and plants, including padding.
    pub fn allocated_tile_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Row>()
    }

    /// Coordinates are local to the chunk, including one neighbor on each edge.
    #[inline]
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        let row = &self.rows[(y + 1) as usize];
        let col = (x + 1) as usize;
        Tile {
            elevation: row.elevation[col],
            terrain: row.terrain[col],
            plant: row.plants[col],
        }
    }
}

fn classify(elevation: f32, thresholds: [f32; 4]) -> Terrain {
    use Terrain::*;
    let index = thresholds.partition_point(|&limit| elevation >= limit);
    [DeepWater, ShallowWater, Sand, Grass, Rock][index]
}
