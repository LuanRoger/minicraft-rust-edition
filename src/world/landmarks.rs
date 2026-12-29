use super::{Feature, Row, SIDE, STRIDE, Terrain, vegetation::priority};
use std::ops::RangeInclusive;

const VILLAGE_REGION: i32 = 96;
const INSET: i32 = 12;
const HOUSE_BUFFER: i32 = 3;
const VILLAGE_REACH: i32 = 5 + HOUSE_BUFFER;

// The inset separates neighboring layouts and limits which regions can touch a
// chunk. Regions and candidates use signed global coordinates, including halos.
fn regions(first: i32, size: i32, reach: i32) -> RangeInclusive<i32> {
    let last = first + STRIDE as i32 - 1;
    (first + INSET - reach).div_euclid(size)..=(last - INSET + reach).div_euclid(size)
}

pub(super) fn candidate(seed: i32, rx: i32, ry: i32, size: i32) -> (i32, i32) {
    let rank = priority(seed, rx, ry);
    let width = (size - 2 * INSET) as u32;
    (
        rx * size + INSET + ((rank >> 32) as u32 % width) as i32,
        ry * size + INSET + (rank as u32 % width) as i32,
    )
}

pub(super) fn populate(
    rows: &mut [Row],
    seed: i32,
    left: i32,
    bottom: i32,
    ground: impl Fn(i32, i32) -> (f32, Terrain),
) -> [Option<(i32, i32)>; 2] {
    let index = |x: i32, y: i32| ((x - left) as usize, (y - bottom) as usize);
    let sample = |rows: &[Row], x, y| {
        let (col, row) = index(x, y);
        if col < STRIDE && row < STRIDE {
            (rows[row].elevation[col], rows[row].terrain[col])
        } else {
            ground(x, y)
        }
    };
    let stamp = |rows: &mut [Row], x, y, feature: Option<Feature>| {
        let (col, row) = index(x, y);
        if col < STRIDE && row < STRIDE {
            let cell = &mut rows[row].features[col];
            if feature.is_some() || matches!(cell, Some(Feature::Plant(_))) {
                *cell = feature;
            }
        }
    };
    // Stairs are inset by 12 tiles; their clearing never reaches a halo.
    let stairs = entrances(
        seed,
        (left + 1).div_euclid(SIDE),
        (bottom + 1).div_euclid(SIDE),
        |x, y| sample(rows, x, y),
    );
    for (pos, feature) in stairs
        .into_iter()
        .zip([Feature::StairsUp, Feature::StairsDown])
    {
        if let Some((x, y)) = pos {
            stamp(rows, x, y, Some(feature));
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                stamp(rows, x + dx, y + dy, None);
            }
        }
    }
    for ry in regions(bottom, VILLAGE_REGION, VILLAGE_REACH) {
        for rx in regions(left, VILLAGE_REGION, VILLAGE_REACH) {
            if let Some(houses) = village(seed, rx, ry, |x, y| sample(rows, x, y)) {
                for House {
                    x,
                    y,
                    open_side,
                    chest,
                } in houses.into_iter().flatten()
                {
                    for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            // Broken corners and a doorway leave each ruin open.
                            let wall = (dx.abs() == 2 && dy.abs() == 1)
                                || (dy.abs() == 2 && dx.abs() == 1)
                                || (dx.abs() == 2 && dy == 0 && dx.signum() != open_side)
                                || (dx == 0 && dy == 2);
                            let feature = if chest && dx == -open_side && dy == 0 {
                                Feature::Chest
                            } else if wall {
                                Feature::RuinWall
                            } else {
                                Feature::RuinFloor
                            };
                            stamp(rows, x + dx, y + dy, Some(feature));
                        }
                    }
                    stamp(rows, x + 3 * open_side, y, None);
                }
            }
        }
    }
    stairs
}

pub(super) fn entrances(
    seed: i32,
    rx: i32,
    ry: i32,
    sample: impl Fn(i32, i32) -> (f32, Terrain),
) -> [Option<(i32, i32)>; 2] {
    let down = stairs(seed, rx, ry, &sample, None);
    let up = stairs(seed ^ 0x51f0, rx, ry, sample, down);
    [up, down]
}

fn stairs(
    seed: i32,
    rx: i32,
    ry: i32,
    sample: impl Fn(i32, i32) -> (f32, Terrain),
    avoid: Option<(i32, i32)>,
) -> Option<(i32, i32)> {
    let mut fallback = None;
    let mut highest = f32::NEG_INFINITY;
    for attempt in 0i32..16 {
        let (x, y) = candidate(seed ^ 0x7161 ^ attempt, rx, ry, SIDE);
        if avoid.is_some_and(|(a, b)| (x - a).abs().max((y - b).abs()) < 10) {
            continue;
        }
        let (height, terrain) = sample(x, y);
        if terrain != Terrain::Rock && (terrain != Terrain::Grass || height <= highest) {
            continue;
        }
        let land = |terrain| matches!(terrain, Terrain::Grass | Terrain::Sand);
        // Approach from at least one horizontal and one vertical neighbor.
        if (land(sample(x - 1, y).1) || land(sample(x + 1, y).1))
            && (land(sample(x, y - 1).1) || land(sample(x, y + 1).1))
        {
            if terrain == Terrain::Rock {
                return Some((x, y));
            }
            highest = height;
            fallback = Some((x, y));
        }
    }
    fallback
}

#[derive(Clone, Copy)]
struct House {
    x: i32,
    y: i32,
    open_side: i32,
    chest: bool,
}

fn village(
    seed: i32,
    rx: i32,
    ry: i32,
    sample: impl Fn(i32, i32) -> (f32, Terrain),
) -> Option<[Option<House>; 4]> {
    for attempt in 0i32..8 {
        let (x, y) = candidate(seed ^ 0x7162 ^ attempt, rx, ry, VILLAGE_REGION);
        if sample(x, y).1 != Terrain::Grass {
            continue;
        }
        let style = priority(seed ^ 0x7163, x, y);
        let count = 2 + (style % 3) as usize;
        let mut houses = [None; 4];
        for (i, house) in houses.iter_mut().take(count).enumerate() {
            let bits = style >> (8 * i + 8);
            let hx = x + if i % 2 == 0 { -4 } else { 4 } + (bits % 3) as i32 - 1;
            let hy = y + if i < 2 { -4 } else { 4 } + ((bits >> 2) % 3) as i32 - 1;
            if !(-HOUSE_BUFFER..=HOUSE_BUFFER).all(|dy| {
                (-HOUSE_BUFFER..=HOUSE_BUFFER)
                    .all(|dx| sample(hx + dx, hy + dy).1 == Terrain::Grass)
            }) {
                break;
            }
            *house = Some(House {
                x: hx,
                y: hy,
                open_side: if bits & 16 == 0 { -1 } else { 1 },
                chest: i == 0 || bits & 32 != 0,
            });
        }
        let overlaps_stairs = || {
            let reach = VILLAGE_REACH;
            for sy in (y - reach + INSET).div_euclid(SIDE)..=(y + reach - INSET).div_euclid(SIDE) {
                for sx in
                    (x - reach + INSET).div_euclid(SIDE)..=(x + reach - INSET).div_euclid(SIDE)
                {
                    if entrances(seed, sx, sy, &sample)
                        .into_iter()
                        .flatten()
                        .any(|(sx, sy)| {
                            houses.into_iter().flatten().any(|house| {
                                (sx - house.x).abs() <= HOUSE_BUFFER
                                    && (sy - house.y).abs() <= HOUSE_BUFFER
                            })
                        })
                    {
                        return true;
                    }
                }
            }
            false
        };
        if houses[count - 1].is_some() && !overlaps_stairs() {
            return Some(houses);
        }
    }
    None
}
