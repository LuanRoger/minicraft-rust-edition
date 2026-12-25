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
    // Only unlit grass and sand interiors are orientation-independent.
    // Transform quadrant addresses and their local UVs together.
    if matches!(base, GRASS | SAND)
        && [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .all(|(i, j)| chunk.tile(x + i, y + j).terrain == terrain)
    {
        let hash = chunk.surface(x, y).rank;
        let (h, v, d) = (hash & 4 != 0, hash & 2 != 0, hash & 1 != 0);
        let (mut u, mut w) = (col ^ u16::from(h), row ^ u16::from(v));
        if d {
            std::mem::swap(&mut u, &mut w);
        }
        let mut tile = TileData::from_tileset_index(base + w * 2 + u);
        tile.orientation = TileOrientation::from_bools(h, v, d);
        return tile;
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

// Low two bits: palette. Next two: grass mask. High nibble: one of five
// decorations at one of three in-cell offsets. Zero means no decoration.
fn appearance(chunk: &Chunk, x: i32, y: i32) -> u8 {
    use Terrain::*;
    let tile = chunk.tile(x, y);
    if matches!(tile.terrain, DeepWater | ShallowWater) {
        return 0;
    }
    let field = chunk.surface(x, y);
    let mut shore = false;
    let mut canopy = false;
    let mut stone = false;
    let mut winner =
        matches!(tile.terrain, Grass | Sand) && tile.plant.is_none() && field.rank < 44;
    // Keep offsets in sync with ground_art. Even the closest candidate two
    // cells away is 26 pixels distant, outside both exclusion radii.
    let jitter = |variation: i8| (variation.unsigned_abs() % 3) as usize;
    let offsets = [IVec2::new(4, 6), IVec2::new(10, 10), IVec2::new(8, 5)];
    let index = jitter(field.variation);
    let radius = if tile.terrain == Sand { 16 } else { 21 };
    for (dx, dy) in NEIGHBORS {
        let other = chunk.tile(x + dx, y + dy);
        shore |= matches!(other.terrain, DeepWater | ShallowWater);
        canopy |= matches!(other.plant, Some(Plant::Oak | Plant::Spruce | Plant::Birch));
        stone |= other.terrain == Rock;
        if winner && other.plant.is_none() && matches!(other.terrain, Grass | Sand) {
            let neighbor = chunk.surface(x + dx, y + dy);
            // Sheet Y runs down. Lexicographic offsets break ties by global cell.
            let delta = IVec2::new(dx, -dy) * TILE_SIZE as i32
                + offsets[jitter(neighbor.variation)]
                - offsets[index];
            let reach = if other.terrain == Grass { 21 } else { radius };
            if delta.length_squared() <= reach * reach {
                winner = (field.rank, 0, 0) < (neighbor.rank, dx, dy);
            }
        }
    }
    // Keep local palette jitter weaker than the broad moisture field.
    let wet = i16::from(field.moisture)
        + i16::from(field.variation) / 6
        + 64 * i16::from(shore)
        + ((0.5 - tile.elevation) * 48.) as i16
        + i16::from(field.rank >> 4)
        - 8;
    let tone = if wet < -28 {
        1
    } else if wet > 28 {
        2
    } else {
        0
    };
    let patch = i16::from(field.patch) + i16::from(field.variation) / 2;
    let density = if patch < -24 {
        0
    } else if patch > 32 {
        3
    } else {
        1 + (field.variation > 0) as u8
    };
    let kind = match tile.terrain {
        Grass | Sand if shore => 1,
        Grass if canopy => 2,
        Grass | Sand if stone => 3,
        Sand if patch > 0 => 4,
        Grass if patch > 20 => 5,
        _ => 0,
    };
    let detail = if winner && kind != 0 {
        1 + (kind - 1) * 3 + index as u8
    } else {
        0
    };
    tone | (density << 2) | (detail << 4)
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
                    // RG slopes, B appearance, A rank. Reserve 255 for elevation.
                    if dy == -1 {
                        let encode = |dx, dy| {
                            let delta = chunk.tile(x + dx, y + dy).elevation
                                - chunk.tile(x - dx, y - dy).elevation;
                            (128.0 + 127.5 * delta).round().clamp(0., 255.) as u8
                        };
                        slopes[x as usize] = Color::srgba_u8(
                            encode(1, 0),
                            encode(0, 1),
                            appearance(chunk, x, y),
                            chunk.surface(x, y).rank.min(254),
                        );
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
