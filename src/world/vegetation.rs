use super::{Plant, Settings, Terrain};
use fastnoise_lite::FastNoiseLite;

// SplitMix64 finalizer over a signed coordinate pair, with a separate seed
// stream for plant placement. No mutable RNG or chunk-local state.
pub(super) fn priority(seed: i32, x: i32, y: i32) -> u64 {
    let xy = (u64::from(x as u32) << 32) | u64::from(y as u32);
    let mut n = xy
        ^ (seed as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9e3779b97f4a7c15);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

pub(super) fn plant_at(
    settings: &Settings,
    forest: &FastNoiseLite,
    terrain: Terrain,
    x: i32,
    y: i32,
) -> Option<Plant> {
    let rank = priority(settings.seed, x, y);
    let roll = (rank >> 40) as f32 / 16_777_216.0;
    // Reject non-minima before paying for the forest noise sample.
    let spaced =
        || (-1..=1).all(|dy| (-1..=1).all(|dx| rank <= priority(settings.seed, x + dx, y + dy)));
    if terrain == Terrain::Sand {
        return (roll < 0.055 * settings.vegetation && spaced()).then_some(Plant::Cactus);
    }
    if spaced() {
        let density = forest.get_noise_2d(x as f32, y as f32);
        if roll < (density + 0.2).max(0.0) * 0.42 * settings.vegetation {
            return Some(if density > 0.55 {
                Plant::Spruce
            } else if rank & 3 == 0 {
                Plant::Birch
            } else {
                Plant::Oak
            });
        }
    }
    let ground_cover = ((rank >> 16) & 0xffff) as f32 / 65536.0;
    if ground_cover < 0.065 * settings.vegetation {
        return Some(match rank & 3 {
            0 => Plant::Daisy,
            1 => Plant::Poppy,
            _ => Plant::Fern,
        });
    }
    None
}
