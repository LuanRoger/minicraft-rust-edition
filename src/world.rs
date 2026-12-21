use fastnoise_lite::{DomainWarpType, FastNoiseLite, FractalType, NoiseType};

pub const SIDE: i32 = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub seed: i32,
    pub frequency: f32,
    pub warp_frequency: f32,
    pub warp_strength: f32,
    pub thresholds: [f32; 4],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seed: 42,
            frequency: 0.021,
            warp_frequency: 0.012,
            warp_strength: 12.0,
            thresholds: [0.28, 0.40, 0.46, 0.80],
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

#[derive(Debug, PartialEq)]
pub struct Tile {
    pub elevation: f32,
    pub terrain: Terrain,
}

#[derive(Debug, PartialEq)]
pub struct Chunk {
    // One tile of padding on each side for transitions across unloaded neighbors.
    tiles: Vec<Tile>,
}

impl Chunk {
    pub fn tile(&self, x: i32, y: i32) -> &Tile {
        debug_assert!((-1..=SIDE).contains(&x) && (-1..=SIDE).contains(&y));
        &self.tiles[((y + 1) * (SIDE + 2) + x + 1) as usize]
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

    let mut tiles = Vec::with_capacity((SIDE + 2).pow(2) as usize);
    for row in -1..=SIDE {
        for col in -1..=SIDE {
            let (u, v) = warp.domain_warp_2d((x * SIDE + col) as f32, (y * SIDE + row) as f32);
            let elevation = (noise.get_noise_2d(u, v) * 0.5 + 0.5).clamp(0.0, 1.0);
            let terrain = classify(elevation, settings.thresholds);
            tiles.push(Tile { elevation, terrain });
        }
    }
    Chunk { tiles }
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
    fn padding_matches_neighbors_across_both_axes_at_zero() {
        let settings = Settings::default();
        let sw = generate(&settings, -1, -1);
        let east = generate(&settings, 0, -1);
        let north = generate(&settings, -1, 0);
        for i in 0..SIDE {
            assert_eq!(sw.tile(SIDE, i), east.tile(0, i));
            assert_eq!(sw.tile(SIDE - 1, i), east.tile(-1, i));
            assert_eq!(sw.tile(i, SIDE), north.tile(i, 0));
            assert_eq!(sw.tile(i, SIDE - 1), north.tile(i, -1));
        }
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
}
