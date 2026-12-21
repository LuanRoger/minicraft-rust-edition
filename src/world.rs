use fastnoise_lite::{DomainWarpType, FastNoiseLite, FractalType, NoiseType};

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

#[derive(Debug, PartialEq)]
pub struct Tile {
    pub elevation: f32,
    pub terrain: Terrain,
    pub plant: Option<Plant>,
}

// The extra outer ring lets us check ground suitability for padding tiles too.
const STRIDE: i32 = SIDE + 4;

#[derive(Debug, PartialEq)]
pub struct Chunk {
    tiles: Vec<Tile>,
}

fn index(x: i32, y: i32) -> usize {
    debug_assert!((-2..SIDE + 2).contains(&x) && (-2..SIDE + 2).contains(&y));
    ((y + 2) * STRIDE + x + 2) as usize
}

impl Chunk {
    /// Heap payload reserved for terrain, elevation and plants, including padding.
    pub fn allocated_tile_bytes(&self) -> usize {
        self.tiles.capacity() * size_of::<Tile>()
    }

    pub fn tile(&self, x: i32, y: i32) -> &Tile {
        debug_assert!((-1..=SIDE).contains(&x) && (-1..=SIDE).contains(&y));
        &self.tiles[index(x, y)]
    }
}

pub fn generate(settings: &Settings, x: i32, y: i32) -> Chunk {
    let mut noise = FastNoiseLite::with_seed(settings.seed);
    noise.set_noise_type(Some(NoiseType::OpenSimplex2));
    noise.set_frequency(Some(settings.frequency));
    noise.set_fractal_type(Some(FractalType::FBm));
    noise.set_fractal_octaves(Some(4));
    noise.set_fractal_lacunarity(Some(2.0));
    noise.set_fractal_gain(Some(0.5));

    let mut warp = FastNoiseLite::with_seed(settings.seed ^ 0x571a);
    warp.set_domain_warp_type(Some(DomainWarpType::OpenSimplex2));
    warp.set_frequency(Some(settings.warp_frequency));
    warp.set_domain_warp_amp(Some(settings.warp_strength));

    let mut tiles = Vec::with_capacity(STRIDE.pow(2) as usize);
    for row in -2..SIDE + 2 {
        for col in -2..SIDE + 2 {
            let (u, v) = warp.domain_warp_2d((x * SIDE + col) as f32, (y * SIDE + row) as f32);
            let elevation = (noise.get_noise_2d(u, v) * 0.5 + 0.5).clamp(0.0, 1.0);
            let terrain = classify(elevation, settings.thresholds);
            tiles.push(Tile {
                elevation,
                terrain,
                plant: None,
            });
        }
    }
    if settings.vegetation > 0.0 {
        let mut forest = FastNoiseLite::with_seed(settings.seed ^ 0x4f21);
        forest.set_frequency(Some(0.035));
        for row in -1..=SIDE {
            for col in -1..=SIDE {
                let terrain = tiles[index(col, row)].terrain;
                // Keep shoreline and cliff sprites unobstructed.
                if matches!(terrain, Terrain::Grass | Terrain::Sand)
                    && [(0, 1), (0, -1), (1, 0), (-1, 0)]
                        .iter()
                        .all(|&(dx, dy)| tiles[index(col + dx, row + dy)].terrain == terrain)
                {
                    tiles[index(col, row)].plant =
                        plant_at(settings, &forest, terrain, x * SIDE + col, y * SIDE + row);
                }
            }
        }
    }
    Chunk { tiles }
}

// SplitMix64 finalizer over a signed coordinate pair, with a separate seed
// stream for plant placement. No mutable RNG or chunk-local state.
fn priority(seed: i32, x: i32, y: i32) -> u64 {
    let xy = (u64::from(x as u32) << 32) | u64::from(y as u32);
    let mut n = xy
        ^ (seed as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9e3779b97f4a7c15);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

fn plant_at(
    settings: &Settings,
    forest: &FastNoiseLite,
    terrain: Terrain,
    x: i32,
    y: i32,
) -> Option<Plant> {
    let rank = priority(settings.seed, x, y);
    let roll = (rank >> 40) as f32 / 16_777_216.0;
    let density = forest.get_noise_2d(x as f32, y as f32);
    let chance = if terrain == Terrain::Sand {
        0.055
    } else {
        (density + 0.2).max(0.0) * 0.42
    };
    // Only local minima can become trees or cacti, even across chunk seams.
    if roll < chance * settings.vegetation
        && (-1..=1).all(|dy| (-1..=1).all(|dx| rank <= priority(settings.seed, x + dx, y + dy)))
    {
        return Some(match terrain {
            Terrain::Sand => Plant::Cactus,
            _ if density > 0.55 => Plant::Spruce,
            _ if rank & 3 == 0 => Plant::Birch,
            _ => Plant::Oak,
        });
    }
    let ground_cover = ((rank >> 16) & 0xffff) as f32 / 65536.0;
    if terrain == Terrain::Grass && ground_cover < 0.065 * settings.vegetation {
        return Some(match rank & 3 {
            0 => Plant::Daisy,
            1 => Plant::Poppy,
            _ => Plant::Fern,
        });
    }
    None
}

fn classify(elevation: f32, thresholds: [f32; 4]) -> Terrain {
    use Terrain::*;
    let index = thresholds.partition_point(|&limit| elevation >= limit);
    [DeepWater, ShallowWater, Sand, Grass, Rock][index]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_respect_terrain_and_spacing_including_chunk_edges() {
        let tall = |tile: &Tile| {
            matches!(
                tile.plant,
                Some(Plant::Oak | Plant::Birch | Plant::Spruce | Plant::Cactus)
            )
        };
        for (limits, ground) in [
            ([0.0, 0.0, 0.0, 1.0], Terrain::Grass),
            ([0.0, 0.0, 1.0, 1.0], Terrain::Sand),
        ] {
            let settings = Settings {
                thresholds: limits,
                ..Default::default()
            };
            let chunk = generate(&settings, -1, -1);
            let east = generate(&settings, 0, -1);
            let mut count = 0;
            for y in 0..SIDE {
                assert_eq!(chunk.tile(SIDE, y), east.tile(0, y));
                for x in 0..SIDE {
                    let tile = chunk.tile(x, y);
                    if !tall(tile) {
                        continue;
                    }
                    count += 1;
                    assert_eq!(tile.plant == Some(Plant::Cactus), ground == Terrain::Sand);
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            if dx != 0 || dy != 0 {
                                assert!(!tall(chunk.tile(x + dx, y + dy)));
                            }
                        }
                    }
                }
            }
            assert!(count > 0);
        }
    }

    #[test]
    fn vegetation_does_not_change_the_ground_or_cover_edges() {
        let settings = Settings::default();
        let plants = generate(&settings, 0, 0);
        let bare = generate(
            &Settings {
                vegetation: 0.0,
                ..settings
            },
            0,
            0,
        );
        assert_ne!(plants, bare);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let tile = plants.tile(x, y);
                let original = bare.tile(x, y);
                assert_eq!(original.plant, None);
                assert_eq!(tile.elevation, original.elevation);
                assert_eq!(tile.terrain, original.terrain);
                if tile.plant.is_some() {
                    assert!(matches!(tile.terrain, Terrain::Grass | Terrain::Sand));
                    for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                        assert_eq!(plants.tile(x + dx, y + dy).terrain, tile.terrain);
                    }
                }
            }
        }
    }

    #[test]
    fn padding_matches_neighbors_across_both_axes_at_zero() {
        let settings = Settings::default();
        let sw = generate(&settings, -1, -1);
        let east = generate(&settings, 0, -1);
        let north = generate(&settings, -1, 0);
        let northeast = generate(&settings, 0, 0);
        for i in 0..SIDE {
            assert_eq!(sw.tile(SIDE, i), east.tile(0, i));
            assert_eq!(sw.tile(SIDE - 1, i), east.tile(-1, i));
            assert_eq!(sw.tile(i, SIDE), north.tile(i, 0));
            assert_eq!(sw.tile(i, SIDE - 1), north.tile(i, -1));
        }
        assert_eq!(sw.tile(SIDE, SIDE), northeast.tile(0, 0));
        assert_eq!(sw.tile(SIDE - 1, SIDE - 1), northeast.tile(-1, -1));
    }

    #[test]
    fn generation_is_independent_of_order() {
        let settings = Settings::default();
        let a = generate(&settings, -1, 0);
        let b = generate(&settings, 0, -1);
        assert_ne!(a, b);
        assert_eq!(b, generate(&settings, 0, -1));
        assert_eq!(a, generate(&settings, -1, 0));
    }

    #[test]
    fn thresholds_are_lower_inclusive() {
        let limits = Settings::default().thresholds;
        assert_eq!(classify(0.28, limits), Terrain::ShallowWater);
        assert_eq!(classify(0.46, limits), Terrain::Grass);
        assert_eq!(classify(0.80, limits), Terrain::Rock);
    }

    #[test]
    fn changing_seed_changes_elevation_but_reclassifying_preserves_it() {
        let mut settings = Settings::default();
        let original = generate(&settings, 0, 0);
        settings.thresholds = [0.0; 4];
        let rock = generate(&settings, 0, 0);
        for (a, b) in original.tiles.iter().zip(&rock.tiles) {
            assert_eq!(a.elevation, b.elevation);
            assert_eq!(b.terrain, Terrain::Rock);
        }
        settings.seed += 1;
        assert_ne!(rock, generate(&settings, 0, 0));
    }

    #[test]
    fn changing_noise_parameters_resamples_a_normalized_field() {
        let settings = Settings {
            seed: -73,
            ..Default::default()
        };
        let original = generate(&settings, -3, 2);
        for changed in [
            Settings {
                frequency: 0.045,
                ..settings
            },
            Settings {
                warp_strength: 0.0,
                ..settings
            },
            Settings {
                warp_frequency: 0.035,
                ..settings
            },
        ] {
            let chunk = generate(&changed, -3, 2);
            assert!(
                chunk
                    .tiles
                    .iter()
                    .all(|tile| (0.0..=1.0).contains(&tile.elevation))
            );
            assert!(
                chunk
                    .tiles
                    .iter()
                    .zip(&original.tiles)
                    .any(|(a, b)| a.elevation != b.elevation)
            );
        }
    }
}
