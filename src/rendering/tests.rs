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
fn ground_transforms_keep_quadrants_together_and_leave_directional_art_alone() {
    use crate::world::Terrain;
    let chunk = generate(&Settings::default(), -1, -1).unwrap();
    let tiles = tile_data(&chunk, false);
    let mut seen = [0u16; 2];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let cell = chunk.tile(x, y);
            let hash = chunk.surface(x, y).rank;
            let interior = cell.feature.is_none()
                && [(0, 1), (0, -1), (1, 0), (-1, 0)]
                    .into_iter()
                    .all(|(dx, dy)| chunk.tile(x + dx, y + dy).terrain == cell.terrain);
            for row in 0..2 {
                for col in 0..2 {
                    let t = &tiles[((2 * y + 1 - row) * GRID as i32 + 2 * x + col) as usize];
                    let flags = t.orientation as u8;
                    let (base, index) = match cell.terrain {
                        Terrain::Grass if interior => (GRASS, 0),
                        Terrain::Sand if interior => (SAND, 1),
                        Terrain::Sand if cell.feature.is_none() => continue, // authored borders
                        _ => {
                            assert_eq!(flags, 0);
                            continue;
                        }
                    };
                    assert_eq!(flags, hash & 7);
                    seen[index] |= 1 << flags;
                    let mut uv = [col, row];
                    if flags & 4 != 0 {
                        uv[0] = 1 - uv[0];
                    }
                    if flags & 2 != 0 {
                        uv[1] = 1 - uv[1];
                    }
                    if flags & 1 != 0 {
                        uv.reverse();
                    }
                    assert_eq!(t.tileset_index, base + (uv[0] + 2 * uv[1]) as u16);
                }
            }
        }
    }
    assert_eq!(seen, [255, 255]);
}

#[test]
fn signed_detail_placements_are_order_independent_and_clear_of_plants() {
    let settings = Settings::default();
    let placements = |order: [i32; 2]| {
        let mut ids = Vec::new();
        for cx in order {
            let chunk = generate(&settings, cx, -1).unwrap();
            let pixels = tile_image(&chunk, false).data.unwrap();
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let start = (2 * y * GRID as i32 + 2 * x) as usize * 8 + 4;
                    let code = pixels[start];
                    for offset in [8, GRID as usize * 8, GRID as usize * 8 + 8] {
                        assert_eq!(code, pixels[start + offset]);
                    }
                    if code >> 4 != 0 {
                        let tile = chunk.tile(x, y);
                        assert!(tile.feature.is_none());
                        assert!(matches!(
                            tile.terrain,
                            crate::world::Terrain::Grass | crate::world::Terrain::Sand
                        ));
                        ids.push((cx * SIDE + x, y - SIDE, code));
                    }
                }
            }
        }
        ids.sort_unstable();
        ids
    };
    let ids = placements([-1, 0]);
    assert!(!ids.is_empty());
    assert_eq!(ids, placements([0, -1]));
    let mut points = Vec::new();
    for (x, y, code) in ids {
        let index = ((code >> 4) - 1) % 3;
        let (dx, dy) = [(4, 6), (10, 10), (8, 5)][index as usize];
        let p = IVec2::new(x * 16 + dx, y * 16 - dy);
        assert!(points.iter().all(|&q| p.distance_squared(q) > 16 * 16));
        points.push(p);
    }
}

#[test]
fn packed_slopes_use_neighbor_elevations_across_zero() {
    let settings = Settings::default();
    let center = generate(&settings, 0, 0).unwrap();
    let west = generate(&settings, -1, 0).unwrap();
    let south = generate(&settings, 0, -1).unwrap();
    let pixels = tile_image(&center, false).data.unwrap();
    let elevation = tile_image(&center, true).data.unwrap();
    for i in 0..SIDE {
        for (x, y) in [(0, i), (i, 0)] {
            for row in 0..2 {
                for col in 0..2 {
                    let index = ((2 * y + row) * GRID as i32 + 2 * x + col) as usize * 8;
                    let check = |byte, delta: f32| {
                        let slope = (f32::from(byte) - 128.) / 255.;
                        assert!((slope - delta * 0.5).abs() <= 0.5 / 255. + f32::EPSILON);
                    };
                    if x + col == 0 {
                        let dx = |j| center.tile(0, j).elevation - west.tile(SIDE - 1, j).elevation;
                        check(pixels[index + 2], dx(y + row - 1) + dx(y + row));
                    }
                    if y + row == 0 {
                        let dy =
                            |j| center.tile(j, 0).elevation - south.tile(j, SIDE - 1).elevation;
                        check(pixels[index + 3], dy(x + col - 1) + dy(x + col));
                    }
                    assert_eq!(pixels[index + 5], center.surface(x, y).rank.min(254));
                    assert_eq!(elevation[index + 5], 255);
                }
            }
        }
    }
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
fn only_water_border_layers_mark_land_cutouts() {
    let (image, _) = build_tileset().unwrap();
    assert_eq!(
        image.asset_usage,
        bevy::asset::RenderAssetUsages::RENDER_WORLD
    );
    let pixels = image.data.unwrap();
    assert_eq!(pixels.len(), ATLAS_LAYERS as usize * 8 * 8 * 4);
    let layer_bytes = (HALF * HALF * 4) as usize;
    let mut cutouts = [0; 3];
    let (pixels, overlays) = pixels.split_at(DETAILS as usize * layer_bytes);
    let (details, landmarks) = overlays.split_at((LANDMARKS - DETAILS) as usize * layer_bytes);
    for layer in details.as_chunks::<{ (HALF * HALF * 4) as usize }>().0 {
        assert!(layer[3..].iter().step_by(4).any(|&a| a == 255));
        assert!(layer[3..].iter().step_by(4).any(|&a| a == 0));
    }
    let ground = &landmarks[..(CLOUD + 4 - LANDMARKS) as usize * layer_bytes];
    assert!(ground[3..].iter().step_by(4).all(|&a| a == 255));
    for first in [CLOUD + 4, LAVA + 32] {
        let start = (first - LANDMARKS) as usize * layer_bytes;
        assert!(
            landmarks[start + 3..start + 9 * layer_bytes]
                .iter()
                .step_by(4)
                .any(|&a| a == 0)
        );
    }
    for (i, &alpha) in pixels.iter().skip(3).step_by(4).enumerate() {
        if alpha == 255 {
            continue;
        }
        assert_eq!(alpha, 0);
        let layer = (i / (HALF * HALF) as usize) as u16;
        let background = [WATER + 4, WATER_ON_SAND, WATER_ON_GRASS]
            .into_iter()
            .position(|base| (base..base + 9).contains(&layer))
            .unwrap();
        cutouts[background] += 1;
    }
    assert!(cutouts[0] > 0);
    assert_eq!(cutouts, [cutouts[0]; 3]);
    let frame_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let extra = &pixels[EXTRA_FRAMES as usize * frame_bytes / 4..];
    assert_eq!(extra.len(), 7 * frame_bytes);
    assert_ne!(pixels[..frame_bytes], extra[..frame_bytes]);
}

#[test]
fn surface_landmarks_use_their_own_atlas_quadrants() {
    let settings = Settings::default();
    let mut seen = [false; 5];
    for cy in -1..=1 {
        for cx in -1..=1 {
            let chunk = generate(&settings, cx, cy).unwrap();
            let tiles = tile_data(&chunk, false);
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let Some(feature) = chunk.tile(x, y).feature else {
                        continue;
                    };
                    let first = feature_layer(feature);
                    if first < LANDMARKS {
                        continue;
                    }
                    seen[((first - LANDMARKS) / 4) as usize] = true;
                    let bottom_left = (2 * y * GRID as i32 + 2 * x) as usize;
                    for (offset, quadrant) in
                        [(0, 2), (1, 3), (GRID as usize, 0), (GRID as usize + 1, 1)].into_iter()
                    {
                        assert_eq!(tiles[bottom_left + offset].tileset_index, first + quadrant);
                    }
                }
            }
        }
    }
    assert_eq!(seen, [true; 5]);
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
fn both_water_classes_are_hidden_in_the_terrain_pass_without_an_internal_shoreline() {
    let settings = Settings {
        thresholds: [0.5, 1.0, 1.0, 1.0],
        ..default()
    };
    let chunk = generate(&settings, -1, 0).unwrap();
    let tiles = tile_data(&chunk, false);
    assert_eq!(tiles.len(), (GRID * GRID) as usize);
    assert!(tiles.iter().all(|tile| tile.tileset_index < 4));
    assert!(tiles.iter().all(|tile| !tile.visible));
    let pixels = tile_image(&chunk, false).data.unwrap();
    for (i, tile) in pixels.as_chunks::<8>().0.iter().enumerate() {
        let x = (i as i32 % GRID as i32) / 2;
        let y = i as i32 / GRID as i32 / 2;
        assert_eq!(tile[4], 1 + chunk.tile(x, y).terrain as u8);
    }
    assert!(tile_data(&chunk, true).iter().all(|tile| tile.visible));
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
