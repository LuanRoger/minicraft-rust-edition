use super::atlas::build_tileset;
use super::*;
use crate::world::{Settings, generate};
use bevy::prelude::*;
use bevy::sprite_render::TileData;

fn tile_data(chunk: &crate::world::Chunk, elevation: bool) -> Vec<TileData> {
    let mut tiles = Vec::new();
    transitions::visit_tiles(chunk, elevation, |tile| tiles.push(tile));
    tiles
}

#[test]
fn shorelines_use_land_under_water_and_elevation_hides_plants() {
    let mut seen = [false; 2];
    for (i, (thresholds, border)) in [
        ([0.0, 0.5, 1.0, 1.0], WATER_ON_SAND),
        ([0.0, 0.5, 0.5, 1.0], WATER_ON_GRASS),
    ]
    .into_iter()
    .enumerate()
    {
        let chunk = generate(
            &Settings {
                thresholds,
                ..default()
            },
            0,
            0,
        )
        .unwrap();
        let tiles = tile_data(&chunk, false);
        for tile in &tiles {
            assert!(!(WATER + 4..GRASS).contains(&tile.tileset_index));
            seen[i] |= (border..border + 9).contains(&tile.tileset_index);
        }
        assert!(tiles.iter().any(|tile| tile.tileset_index >= PLANTS));
        assert!(
            tile_data(&chunk, true)
                .iter()
                .all(|tile| tile.tileset_index == WHITE)
        );
    }
    assert_eq!(seen, [true, true]);
}

#[test]
fn pack_has_opaque_layers_and_eight_water_frames() {
    let (image, frames) = build_tileset().unwrap();
    let pixels = image.data.unwrap();
    assert_eq!(pixels.len(), (WHITE as usize + 1) * 8 * 8 * 4);
    assert!(pixels.iter().skip(3).step_by(4).all(|&a| a == 255));
    assert_eq!(frames.len(), 8);
    assert_ne!(frames[0], frames[1]);
}

#[test]
fn rock_inside_corners_face_outward_and_join_border_shading() {
    let (image, _) = build_tileset().unwrap();
    let pixels = image.data.unwrap();
    let row = |layer, y| {
        let start = (u32::from(layer) * HALF * HALF + y * HALF) as usize * 4;
        &pixels[start..start + HALF as usize * 4]
    };
    // The top and bottom of each inside corner meet the left or right
    // vertical border of the rock tile immediately above or below it.
    let left = ROCK + 4 + 3;
    let right = left + 2;
    assert_eq!(row(ROCK_CORNER, 0), row(left, HALF - 1));
    assert_eq!(row(ROCK_CORNER + 1, 0), row(right, HALF - 1));
    assert_eq!(row(ROCK_CORNER + 2, HALF - 1), row(left, 0));
    assert_eq!(row(ROCK_CORNER + 3, HALF - 1), row(right, 0));
}

#[test]
fn water_depth_changes_tint_without_creating_a_shoreline() {
    let settings = Settings {
        thresholds: [0.5, 1.0, 1.0, 1.0],
        ..default()
    };
    let chunk = generate(&settings, -1, 0).unwrap();
    let tiles = tile_data(&chunk, false);
    assert_eq!(tiles.len(), (GRID * GRID) as usize);
    assert!(tiles.iter().all(|tile| tile.tileset_index < 4));
    assert!(tiles.iter().any(|tile| tile.color != Color::WHITE));
    assert!(tiles.iter().any(|tile| tile.color == Color::WHITE));
}

#[test]
fn rock_quadrants_sample_adjacent_chunks_across_zero() {
    let settings = Settings {
        thresholds: [0., 0., 0., 0.5],
        ..default()
    };
    let chunks = [-1, 0].map(|y| [-1, 0].map(|x| generate(&settings, x, y).unwrap()));
    // Read the neighbor's interior independently of the packed chunk's padding.
    let rock = |x: i32, y: i32| {
        chunks[(y.div_euclid(SIDE) + 1) as usize][(x.div_euclid(SIDE) + 1) as usize]
            .tile(x.rem_euclid(SIDE), y.rem_euclid(SIDE))
            .terrain
            == crate::world::Terrain::Rock
    };
    let mut checked = 0;
    for cy in [-1, 0] {
        for cx in [-1, 0] {
            let tiles = tile_data(&chunks[(cy + 1) as usize][(cx + 1) as usize], false);
            for i in 1..SIDE - 1 {
                for (x, y) in [
                    (if cx < 0 { -1 } else { 0 }, cy * SIDE + i),
                    (cx * SIDE + i, if cy < 0 { -1 } else { 0 }),
                ] {
                    if !rock(x, y) {
                        continue;
                    }
                    for (row, dy) in [(0, 1), (1, -1)] {
                        for (col, dx) in [(0, -1), (1, 1)] {
                            let expected = match (rock(x + dx, y), rock(x, y + dy)) {
                                (true, true) => {
                                    (if rock(x + dx, y + dy) {
                                        ROCK
                                    } else {
                                        ROCK_CORNER
                                    }) + row * 2
                                        + col
                                }
                                (true, false) => ROCK + 5 + row * 6,
                                (false, true) => ROCK + 7 + col * 2,
                                (false, false) => ROCK + 4 + row * 6 + col * 2,
                            };
                            let tx = 2 * x.rem_euclid(SIDE) + i32::from(col);
                            let ty = 2 * y.rem_euclid(SIDE) + 1 - i32::from(row);
                            assert_eq!(
                                tiles[(ty * GRID as i32 + tx) as usize].tileset_index,
                                expected
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 0);
}
