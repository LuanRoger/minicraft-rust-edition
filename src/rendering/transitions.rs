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
        Terrain::Dirt => DIRT,
        Terrain::Ash => ASH,
        Terrain::Obsidian => OBSIDIAN,
        Terrain::Cloud => CLOUD,
        Terrain::Lava => LAVA,
        Terrain::Void => VOID,
        Terrain::Hole => HOLE,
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

pub(super) fn connects(kind: Structure, other: crate::world::Tile) -> bool {
    other.structure() == Some(kind)
        || (kind != Structure::Floor
            && matches!(
                other.structure(),
                Some(Structure::Door | Structure::OpenDoor)
            ))
        || (kind == Structure::Floor && matches!(other.feature, Some(Feature::OnFloor(_))))
}

fn building(chunk: &Chunk, x: i32, y: i32, dx: i32, dy: i32, kind: Structure) -> u16 {
    let mut index = built_layer(kind) + u16::from(dx > 0) + 2 * u16::from(dy < 0);
    if matches!(
        kind,
        Structure::Floor | Structure::Wall | Structure::StoneWall | Structure::Fence
    ) {
        let h = connects(kind, chunk.tile(x + dx, y));
        let v = connects(kind, chunk.tile(x, y + dy));
        let variant =
            if kind != Structure::Fence && h && v && !connects(kind, chunk.tile(x + dx, y + dy)) {
                4
            } else {
                u16::from(h) + 2 * u16::from(v)
            };
        index += variant * 4;
    }
    index
}

fn quadrant(chunk: &Chunk, x: i32, y: i32, dx: i32, dy: i32, rock_mask: u8) -> TileData {
    let cell = chunk.tile(x, y);
    if let Some(kind) = cell.structure() {
        return TileData::from_tileset_index(building(chunk, x, y, dx, dy, kind));
    }
    if let Some(feature) = cell.feature {
        return TileData::from_tileset_index(
            feature_layer(feature) + u16::from(dx > 0) + 2 * u16::from(dy < 0),
        );
    }
    ground(chunk, x, y, dx, dy, rock_mask)
}

fn ground(chunk: &Chunk, x: i32, y: i32, dx: i32, dy: i32, rock_mask: u8) -> TileData {
    let terrain = chunk.tile(x, y).terrain;
    let base = material(terrain);
    let col = u16::from(dx > 0);
    let row = u16::from(dy < 0);
    if base == ROCK {
        return TileData::from_tileset_index(rock_layer(rock_mask, col, row));
    }
    if base == CLOUD || base == LAVA {
        let index = rock_layer(rock_mask, col, row) - ROCK;
        let layer = if base == CLOUD {
            CLOUD + index
        } else if (4..13).contains(&index) {
            LAVA + 28 + index
        } else {
            LAVA + row * 2 + col
        };
        return TileData::from_tileset_index(layer);
    }
    if base >= DIRT {
        return TileData::from_tileset_index(base + row * 2 + col);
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

// Two bits per corner: adjacent lava count, excluding the receiver.
pub(super) fn lava_heat(chunk: &Chunk, x: i32, y: i32) -> [u8; 4] {
    [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(dx, dy)| {
        [(x + dx, y), (x, y + dy), (x + dx, y + dy)]
            .map(|(u, v)| u8::from(chunk.tile(u, v).terrain == Terrain::Lava))
            .into_iter()
            .sum()
    })
}

// Low two bits: land palette or water receiver ID. Next two: grass mask.
// High nibble: one of five decorations at one of three in-cell offsets.
fn appearance(chunk: &Chunk, x: i32, y: i32) -> u8 {
    use Terrain::*;
    let tile = chunk.tile(x, y);
    if tile.terrain == Void {
        // Southern border of the cloud directly above, including its corners.
        if chunk.tile(x, y + 1).terrain != Cloud {
            return 0;
        }
        return 1
            | (u8::from(chunk.tile(x - 1, y + 1).terrain == Cloud) << 1)
            | (u8::from(chunk.tile(x + 1, y + 1).terrain == Cloud) << 2);
    }
    if matches!(tile.terrain, DeepWater | ShallowWater) {
        // Match particle surface pages even when the generator thresholds change.
        return 1 + tile.terrain as u8;
    }
    if chunk.layer.underground() {
        // Reuse the outdoor variation byte for four two-bit heat samples.
        let [sw, se, nw, ne] = lava_heat(chunk, x, y);
        return sw | (se << 2) | (nw << 4) | (ne << 6);
    }
    let field = chunk.surface(x, y);
    let mut shore = false;
    let mut canopy = false;
    let mut stone = false;
    let mut winner = matches!(tile.terrain, Grass | Sand) && bare(tile) && field.rank < 44;
    // Keep offsets in sync with ground_art. Even the closest candidate two
    // cells away is 26 pixels distant, outside both exclusion radii.
    let jitter = |variation: i8| (variation.unsigned_abs() % 3) as usize;
    let offsets = [IVec2::new(4, 6), IVec2::new(10, 10), IVec2::new(8, 5)];
    let index = jitter(field.variation);
    let radius = if tile.terrain == Sand { 16 } else { 21 };
    for (dx, dy) in NEIGHBORS {
        let other = chunk.tile(x + dx, y + dy);
        shore |= matches!(other.terrain, DeepWater | ShallowWater);
        canopy |= matches!(
            other.plant(),
            Some(Plant::Oak | Plant::Spruce | Plant::Birch)
        );
        stone |= other.terrain == Rock;
        if winner && bare(other) && matches!(other.terrain, Grass | Sand) {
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
        let mut colors = [Color::NONE; SIDE as usize];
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
                    // Reserve RG for the shared corner slopes packed below.
                    if dy == -1 {
                        colors[x as usize] = Color::srgba_u8(
                            0,
                            0,
                            appearance(chunk, x, y),
                            chunk.surface(x, y).rank.min(254),
                        );
                    }
                    let mask = &mut masks[x as usize];
                    let terrain = chunk.tile(x, y).terrain;
                    if dy == -1 && matches!(terrain, Terrain::Rock | Terrain::Cloud | Terrain::Lava)
                    {
                        let mut raw = 0;
                        for (bit, (sx, sy)) in NEIGHBORS.into_iter().enumerate() {
                            if chunk.tile(x + sx, y + sy).terrain == terrain {
                                raw |= 1 << bit;
                            }
                        }
                        *mask = blob(raw);
                    }
                    for dx in [-1, 1] {
                        let mut tile = quadrant(chunk, x, y, dx, dy, *mask);
                        // Opaque ground uses nine bits. The upper seven encode an
                        // unrotated overlay relative to the stone wall bank.
                        if (built_layer(Structure::Fence)..FIELDS).contains(&tile.tileset_index) {
                            let overlay = tile.tileset_index - (BUILDS + 40);
                            tile = if matches!(chunk.tile(x, y).feature, Some(Feature::OnFloor(_)))
                            {
                                TileData::from_tileset_index(building(
                                    chunk,
                                    x,
                                    y,
                                    dx,
                                    dy,
                                    Structure::Floor,
                                ))
                            } else {
                                ground(chunk, x, y, dx, dy, *mask)
                            };
                            tile.tileset_index |= overlay << 9;
                        }
                        tile.color = colors[x as usize];
                        emit(tile);
                    }
                }
            }
        }
    }
}

// Each corner uses the same four global samples, even across chunk boundaries.
fn corner(chunk: &Chunk, x: i32, y: i32) -> ([u8; 2], u8) {
    let tiles = [
        chunk.tile(x - 1, y - 1),
        chunk.tile(x, y - 1),
        chunk.tile(x - 1, y),
        chunk.tile(x, y),
    ];
    let [sw, se, nw, ne] = tiles.map(|tile| tile.elevation);
    let mean = (sw + se + nw + ne) * 0.25;
    let mist = if chunk.layer.underground() {
        tiles
            .iter()
            .filter(|t| t.terrain == Terrain::Rock)
            .count()
            .min(3) as u8
    } else if tiles
        .iter()
        .any(|t| matches!(t.terrain, Terrain::ShallowWater | Terrain::DeepWater))
    {
        3
    } else {
        u8::from(mean < 0.66) + u8::from(mean < 0.47)
    };
    // One tile of relief over the elevation range; average both parallel slopes.
    let gradient = [(se - sw) + (ne - nw), (nw - sw) + (ne - se)];
    (gradient.map(|v| (128. + 127.5 * v).round() as u8), mist)
}

// Low nibble belongs to Bevy. The next four bits store canopy interception
// and depression class. The high byte holds the four mist corners.
fn bare(tile: crate::world::Tile) -> bool {
    matches!(
        tile.feature,
        None | Some(Feature::Built(_) | Feature::OnFloor(_))
    )
}

fn surface_flags(chunk: &Chunk, x: i32, y: i32) -> u8 {
    use Terrain::*;
    let tile = chunk.tile(x, y);
    let mut cover = 0u8;
    let mut mean = 0.;
    let mut relief = 0f32;
    for (dx, dy) in NEIGHBORS.into_iter().step_by(2) {
        let other = chunk.tile(x + dx, y + dy);
        cover += u8::from(matches!(
            other.plant(),
            Some(Plant::Oak | Plant::Birch | Plant::Spruce)
        ));
        let delta = other.elevation - tile.elevation;
        mean += delta * 0.25;
        relief = relief.max(delta.abs());
    }
    cover = if matches!(
        tile.plant(),
        Some(Plant::Oak | Plant::Birch | Plant::Spruce)
    ) {
        3
    } else {
        cover.min(2)
    };
    let capacity =
        if matches!(tile.terrain, Sand | Grass) && bare(tile) && relief < 0.036 && mean > 0.0025 {
            1 + u8::from(mean > 0.005) + u8::from(mean > 0.009)
        } else {
            0
        };
    cover << 4 | capacity << 6
}

pub fn tile_image(chunk: &Chunk, elevation_view: bool) -> Image {
    // Static chunks never need Bevy's editable TilemapChunkTileData component.
    // Pack on the worker and let extraction move the pixels to the renderer.
    let mut packed = Vec::<PackedTileData>::with_capacity((GRID * GRID) as usize);
    visit_tiles(chunk, elevation_view, |tile| packed.push(tile.into()));
    let mut image = make_chunk_tile_data_image(&UVec2::splat(GRID), &packed);
    if !elevation_view {
        let pixels = image.data.as_mut().unwrap().as_chunks_mut::<8>().0;
        let row =
            |y| std::array::from_fn::<_, { SIDE as usize + 1 }, _>(|x| corner(chunk, x as i32, y));
        let mut south = row(0);
        for y in 0..SIDE {
            let north = row(y + 1);
            for x in 0..SIDE {
                let start = ((y * GRID as i32 + x) * 2) as usize;
                let lo = surface_flags(chunk, x, y);
                let i = x as usize;
                let corners = [south[i], south[i + 1], north[i], north[i + 1]];
                let [sw, se, nw, ne] = corners.map(|(_, mist)| mist);
                let hi = sw | se << 2 | nw << 4 | ne << 6;
                for (offset, (slope, _)) in [0, 1, GRID as usize, GRID as usize + 1]
                    .into_iter()
                    .zip(corners)
                {
                    let pixel = &mut pixels[start + offset];
                    pixel[2..4].copy_from_slice(&slope);
                    debug_assert_eq!((pixel[6] & 0xf0, pixel[7]), (0, 0));
                    pixel[6] |= lo;
                    pixel[7] = hi;
                }
            }
            south = north;
        }
    }
    image.texture_descriptor.label = Some(CHUNK_TILE_TEXTURE);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image
}

#[test]
fn overlays_leave_packed_ground_and_neighbors_intact() {
    use Structure::*;
    let mut chunk = crate::world::generate(&default(), -1, 0).unwrap();
    let mut cells = Vec::new();
    for x in 0..SIDE {
        for y in 0..SIDE {
            let tile = chunk.tile(x, y);
            if tile.feature.is_none() && matches!(tile.terrain, Terrain::Grass | Terrain::Sand) {
                cells.push((x, y));
            }
        }
    }
    assert!(cells.len() > 100);
    for floor in [false, true] {
        for &(x, y) in &cells {
            chunk.set_structure(x, y, floor.then_some(Floor), false);
        }
        let before = tile_image(&chunk, false).data.unwrap();
        let objects = [Fence, Chest, Bench, Torch, Lantern, Bed, OpenDoor];
        for (i, &(x, y)) in cells.iter().enumerate() {
            chunk.set_structure(x, y, Some(objects[i % objects.len()]), floor);
        }
        let mut after = tile_image(&chunk, false).data.unwrap();
        let mut overlays = 0;
        for pixel in after.as_chunks_mut::<8>().0 {
            overlays += usize::from(pixel[1] > 1);
            pixel[1] &= 1;
        }
        assert_eq!(overlays, 4 * cells.len());
        assert!(before == after);
    }
}

#[test]
fn every_building_quadrant_joins_across_margins_and_separates_materials() {
    use Structure::*;
    let mut chunk = crate::world::generate(&Default::default(), -1, -1).unwrap();
    let p = SIDE - 1;
    let (color, relief) = atlas::build_tileset().unwrap();
    let pixel = |layer: u16, x: usize, y: usize| {
        let start = usize::from(layer) * 256 + 4 * (y * 8 + x);
        (
            color.data.as_ref().unwrap()[start + 3],
            relief.data.as_ref().unwrap()[start + 3],
        )
    };
    for y in p - 1..=p + 1 {
        for x in p - 1..=p + 1 {
            chunk.clear_resource(x, y);
        }
    }
    for kind in [Wall, StoneWall, Floor, Fence] {
        chunk.set_structure(p, p, Some(kind), false);
        for raw in 0u8..=255 {
            for (bit, (x, y)) in NEIGHBORS.into_iter().enumerate() {
                chunk.set_structure(p + x, p + y, (raw & (1 << bit) != 0).then_some(kind), false);
            }
            for (q, (dx, dy, h, v, d)) in [
                (-1, 1, 16, 4, 8),
                (1, 1, 1, 4, 2),
                (-1, -1, 16, 64, 32),
                (1, -1, 1, 64, 128),
            ]
            .into_iter()
            .enumerate()
            {
                let variant = match (raw & h != 0, raw & v != 0, raw & d != 0) {
                    (true, true, false) if kind != Fence => 4,
                    (true, true, _) => 3,
                    (false, true, _) => 2,
                    (true, false, _) => 1,
                    _ => 0,
                };
                let actual = quadrant(&chunk, p, p, dx, dy, 0).tileset_index;
                assert_eq!(actual, built_layer(kind) + variant * 4 + q as u16);
                for y in 0..8 {
                    for x in 0..8 {
                        let (alpha, height) = pixel(actual, x, y);
                        assert_eq!(height > 0, alpha != 0 && kind != Floor);
                        if kind != Fence {
                            assert_eq!(alpha, 255);
                        } else if x == if dx < 0 { 0 } else { 7 } && y == if dy > 0 { 6 } else { 2 }
                        {
                            assert_eq!(alpha != 0, raw & h != 0);
                        } else if y == if dy > 0 { 0 } else { 7 } && x == if dx < 0 { 7 } else { 0 }
                        {
                            assert_eq!(alpha != 0, raw & v != 0);
                        }
                    }
                }
            }
        }
    }
    chunk.set_structure(p, p, Some(Wall), false);
    chunk.set_structure(p + 1, p, Some(StoneWall), false);
    assert_eq!(
        quadrant(&chunk, p, p, 1, 1, 0).tileset_index,
        built_layer(Wall) + 1
    );
    chunk.set_structure(p + 1, p, Some(Door), false);
    assert_eq!(
        quadrant(&chunk, p, p, 1, 1, 0).tileset_index,
        built_layer(Wall) + 5
    );
    chunk.set_structure(p + 1, p, None, false);
    assert_eq!(
        quadrant(&chunk, p, p, 1, 1, 0).tileset_index,
        built_layer(Wall) + 1
    );
}

#[test]
fn cloud_undersides_read_the_next_chunk_across_zero() {
    use crate::world::{Layer, generate_layer};
    let make = |y| generate_layer(&default(), Layer::Sky, 0, y).unwrap().0;
    let south = make(-1);
    let north = make(0);
    let mut faces = 0;
    for x in 0..SIDE {
        if south.tile(x, SIDE - 1).terrain != Terrain::Void {
            continue;
        }
        let code = appearance(&south, x, SIDE - 1);
        let cloud = |x| north.tile(x, 0).terrain == Terrain::Cloud;
        assert_eq!(code & 1 != 0, cloud(x));
        if cloud(x) {
            faces += 1;
            assert_eq!(code & 2 != 0, cloud(x - 1));
            assert_eq!(code & 4 != 0, cloud(x + 1));
        }
    }
    assert!(faces > 0);
}

#[test]
fn relief_and_mist_match_across_signed_chunk_edges() {
    let make = |x, y| crate::world::generate(&default(), x, y).unwrap();
    let chunk = make(-2, 0);
    let east = make(-1, 0);
    let south = make(-2, -1);
    for i in 0..=SIDE {
        assert_eq!(corner(&chunk, SIDE, i), corner(&east, 0, i));
        assert_eq!(corner(&chunk, i, 0), corner(&south, i, SIDE));
    }
}
