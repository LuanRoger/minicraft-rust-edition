use super::*;
use crate::world::{Chunk, Terrain};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    sprite_render::{PackedTileData, TileData, TileOrientation, make_chunk_tile_data_image},
};

fn material(terrain: Terrain) -> u16 {
    match terrain {
        Terrain::DeepWater | Terrain::ShallowWater => WATER,
        Terrain::Grass => GRASS,
        Terrain::Sand => SAND,
        Terrain::Rock => ROCK,
    }
}

pub(super) fn sand_border(base: u16, offset: u16) -> TileData {
    let (index, orientation) = match offset {
        0..=3 => (offset, TileOrientation::Default),
        5 => (3, TileOrientation::MirrorH),
        6..=8 => (8 - offset, TileOrientation::Rotate180),
        _ => unreachable!("sand interior uses its own sheet"),
    };
    let mut tile = TileData::from_tileset_index(base + index);
    tile.orientation = orientation;
    tile
}

// Counterclockwise from east. Only keep diagonals flanked by two connections.
const NEIGHBORS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

fn blob(raw: u8) -> u8 {
    let sides = raw & 0x55;
    sides | (raw & sides.rotate_left(1) & sides.rotate_right(1))
}

fn rock_layer(mask: u8, col: u16, row: u16) -> u16 {
    let horizontal = if col == 0 { 1 << 4 } else { 1 };
    let vertical = if row == 0 { 1 << 2 } else { 1 << 6 };
    let diagonal = 1 << [3, 1, 5, 7][usize::from(row * 2 + col)];
    if mask & (horizontal | vertical) == (horizontal | vertical) {
        let layer = if mask & diagonal == 0 {
            ROCK_CORNER
        } else {
            ROCK
        };
        return layer + row * 2 + col;
    }
    let bx = if mask & horizontal != 0 { 1 } else { col * 2 };
    let by = if mask & vertical != 0 { 1 } else { row * 2 };
    ROCK + 4 + by * 3 + bx
}

#[test]
fn all_blob_masks_match_the_original_rock_quadrants() {
    let mut masks = std::collections::HashSet::new();
    for raw in 0..=u8::MAX {
        let mask = blob(raw);
        masks.insert(mask);
        for (q, (x, y, corner)) in [(16, 4, 8), (1, 4, 2), (16, 64, 32), (1, 64, 128)]
            .into_iter()
            .enumerate()
        {
            let q = q as u16;
            let col = q % 2;
            let row = q / 2;
            let expected = match (raw & x != 0, raw & y != 0) {
                (true, true) if raw & corner == 0 => ROCK_CORNER + q,
                (true, true) => ROCK + q,
                (true, false) => ROCK + 4 + row * 6 + 1,
                (false, true) => ROCK + 4 + 3 + col * 2,
                (false, false) => ROCK + 4 + row * 6 + col * 2,
            };
            assert_eq!(rock_layer(mask, col, row), expected);
        }
    }
    assert_eq!(masks.len(), 47);
}

fn quadrant(chunk: &Chunk, x: i32, y: i32, dx: i32, dy: i32, rock_mask: u8) -> TileData {
    let cell = chunk.tile(x, y);
    let terrain = cell.terrain;
    let base = material(terrain);
    // World Y points up; sheet rows run down.
    let col = u16::from(dx > 0);
    let row = u16::from(dy < 0);
    if let Some(plant) = cell.plant {
        return TileData::from_tileset_index(plant_layer(plant) + row * 2 + col);
    }
    if base == ROCK {
        return TileData::from_tileset_index(rock_layer(rock_mask, col, row));
    }
    // Only one side draws each edge: water over land, sand over grass.
    let horizontal = material(chunk.tile(x + dx, y).terrain);
    let vertical = material(chunk.tile(x, y + dy).terrain);
    let joins =
        |other| other == base || matches!((base, other), (GRASS, SAND | WATER) | (SAND, WATER));
    let index = match (joins(horizontal), joins(vertical)) {
        (true, true) => base + row * 2 + col,
        (joined_x, joined_y) => {
            let border = match base {
                WATER if horizontal == SAND || vertical == SAND => WATER_ON_SAND,
                WATER if horizontal == GRASS || vertical == GRASS => WATER_ON_GRASS,
                SAND if horizontal == GRASS || vertical == GRASS => SAND_ON_GRASS,
                _ => base + 4,
            };
            let bx = if joined_x { 1 } else { col * 2 };
            let by = if joined_y { 1 } else { row * 2 };
            let offset = by * 3 + bx;
            if base == SAND {
                return sand_border(border, offset);
            }
            border + offset
        }
    };
    let mut tile = TileData::from_tileset_index(index);
    // The water pass reads the same packed layer index, including shore cutouts.
    tile.visible = base != WATER;
    tile
}

pub(super) fn visit_tiles(chunk: &Chunk, elevation_view: bool, mut emit: impl FnMut(TileData)) {
    for y in 0..SIDE {
        let mut masks = [0; SIDE as usize];
        let mut slopes = [Color::NONE; SIDE as usize];
        for dy in [-1, 1] {
            for x in 0..SIDE {
                if elevation_view {
                    // TilemapChunk packs sRGB bytes but multiplies them in linear space.
                    let e = Srgba::gamma_function(chunk.tile(x, y).elevation);
                    let mut tile = TileData::from_tileset_index(WHITE);
                    tile.color = Color::srgb(e, e, e);
                    emit(tile);
                    emit(tile);
                } else {
                    // One tile of artistic relief over the full elevation range.
                    // Central differences use the generator halo on both axes.
                    // Pack signed slopes in the unused tint bytes; alpha zero
                    // distinguishes these from elevation-view grayscale.
                    if dy == -1 {
                        let encode = |dx, dy| {
                            let delta = chunk.tile(x + dx, y + dy).elevation
                                - chunk.tile(x - dx, y - dy).elevation;
                            (128.0 + 127.5 * delta).round().clamp(0., 255.) as u8
                        };
                        slopes[x as usize] = Color::srgba_u8(encode(1, 0), encode(0, 1), 0, 0);
                    }
                    let mask = &mut masks[x as usize];
                    if dy == -1 && chunk.tile(x, y).terrain == Terrain::Rock {
                        let mut raw = 0;
                        for (bit, (sx, sy)) in NEIGHBORS.into_iter().enumerate() {
                            if chunk.tile(x + sx, y + sy).terrain == Terrain::Rock {
                                raw |= 1 << bit;
                            }
                        }
                        *mask = blob(raw);
                    }
                    for dx in [-1, 1] {
                        let mut tile = quadrant(chunk, x, y, dx, dy, *mask);
                        tile.color = slopes[x as usize];
                        emit(tile);
                    }
                }
            }
        }
    }
}

pub fn tile_image(chunk: &Chunk, elevation_view: bool) -> Image {
    // Static chunks never need Bevy's editable TilemapChunkTileData component.
    // Pack on the worker and let extraction move the pixels to the renderer.
    let mut packed = Vec::<PackedTileData>::with_capacity((GRID * GRID) as usize);
    visit_tiles(chunk, elevation_view, |tile| packed.push(tile.into()));
    let mut image = make_chunk_tile_data_image(&UVec2::splat(GRID), &packed);
    image.texture_descriptor.label = Some(CHUNK_TILE_TEXTURE);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image
}
