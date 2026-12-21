use super::*;
use crate::world::{Chunk, Terrain};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    sprite_render::{PackedTileData, TileData, make_chunk_tile_data_image},
};

fn material(terrain: Terrain) -> u16 {
    match terrain {
        Terrain::DeepWater | Terrain::ShallowWater => WATER,
        Terrain::Grass => GRASS,
        Terrain::Sand => SAND,
        Terrain::Rock => ROCK,
    }
}

fn quadrant(chunk: &Chunk, x: i32, y: i32, dx: i32, dy: i32) -> TileData {
    let cell = chunk.tile(x, y);
    let terrain = cell.terrain;
    let base = material(terrain);
    // World Y points up; sheet rows run down.
    let col = u16::from(dx > 0);
    let row = u16::from(dy < 0);
    if let Some(plant) = cell.plant {
        return TileData::from_tileset_index(plant_layer(plant) + row * 2 + col);
    }
    // Only one side draws each edge: water over land, sand over grass.
    let horizontal = material(chunk.tile(x + dx, y).terrain);
    let vertical = material(chunk.tile(x, y + dy).terrain);
    let joins =
        |other| other == base || matches!((base, other), (GRASS, SAND | WATER) | (SAND, WATER));
    let index = match (joins(horizontal), joins(vertical)) {
        (true, true) if base == ROCK && chunk.tile(x + dx, y + dy).terrain != Terrain::Rock => {
            ROCK_CORNER + row * 2 + col
        }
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
            border + by * 3 + bx
        }
    };
    let mut tile = TileData::from_tileset_index(index);
    if terrain == Terrain::DeepWater {
        tile.color = Color::srgb(0.72, 0.75, 0.82);
    }
    tile
}

pub(super) fn visit_tiles(chunk: &Chunk, elevation_view: bool, mut emit: impl FnMut(TileData)) {
    for y in 0..SIDE {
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
                    for dx in [-1, 1] {
                        emit(quadrant(chunk, x, y, dx, dy));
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
