use crate::world::{Chunk, Plant, SIDE, Terrain};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    sprite_render::{TileData, TilemapChunk, TilemapChunkTileData},
};
use image::RgbaImage;

const HALF: u32 = 8;
const GRID: u32 = SIDE as u32 * 2;
// Each material has four interior quadrants followed by a 3x3 border sheet.
const WATER: u16 = 0;
const GRASS: u16 = 13;
const SAND: u16 = 26;
const ROCK: u16 = 39;
const ROCK_CORNER: u16 = 52;
const WATER_ON_SAND: u16 = 56;
const SAND_ON_GRASS: u16 = WATER_ON_SAND + 9;
const WATER_ON_GRASS: u16 = SAND_ON_GRASS + 9;
const PLANTS: u16 = WATER_ON_GRASS + 9;
const WHITE: u16 = PLANTS + 7 * 4;

#[derive(Resource)]
pub struct Tileset {
    image: Handle<Image>,
    water_frames: Vec<Vec<u8>>,
    frame: usize,
}

impl Tileset {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn cpu_pixel_bytes(&self, images: &Assets<Image>) -> usize {
        let atlas = images
            .get(&self.image)
            .and_then(|image| image.data.as_ref())
            .map_or(0, Vec::capacity);
        atlas + self.water_frames.iter().map(Vec::capacity).sum::<usize>()
    }

    pub fn chunk(&self) -> TilemapChunk {
        TilemapChunk {
            chunk_size: UVec2::splat(GRID),
            tile_display_size: UVec2::splat(HALF),
            tileset: self.image.clone(),
            ..default()
        }
    }
}

macro_rules! sheet {
    ($name:literal, $width:literal, $height:literal) => {{
        let bytes = include_bytes!(concat!("../resources/assets/textures/tile/", $name, ".png"));
        let image = image::load_from_memory(bytes)?.into_rgba8();
        if image.dimensions() != ($width, $height) {
            return Err(concat!("Unexpected sheet size: ", $name).into());
        }
        image
    }};
}

// Store each 8x8 region as one texture array layer, filling border cutouts.
fn layers(sheet: &RgbaImage, ground: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in 0..sheet.height() / HALF {
        for col in 0..sheet.width() / HALF {
            for y in 0..HALF {
                for x in 0..HALF {
                    let pixel = sheet.get_pixel(col * HALF + x, row * HALF + y);
                    let pixel = if pixel[3] == 0 {
                        ground.get_pixel(
                            x + HALF * u32::from(col == 2),
                            y + HALF * u32::from(row == 2),
                        )
                    } else {
                        pixel
                    };
                    bytes.extend_from_slice(&pixel.0);
                }
            }
        }
    }
    bytes
}

fn build_tileset() -> Result<(Image, Vec<Vec<u8>>)> {
    let dirt = sheet!("dirt", 16, 16);
    let water = layers(&sheet!("water", 16, 128), &dirt);
    let water_frames: Vec<_> = water.chunks(16 * 16 * 4).map(<[u8]>::to_vec).collect();
    let mut data = water_frames[0].clone();
    for sheet in [
        sheet!("water_border", 24, 24),
        sheet!("grass", 16, 16),
        sheet!("grass_border", 24, 24),
        sheet!("sand", 16, 16),
        sheet!("sand_border", 24, 24),
        sheet!("rock", 16, 16),
        sheet!("rock_border", 24, 24),
    ] {
        data.extend(layers(&sheet, &dirt));
    }
    // The sheet points each inside corner toward the center. Turn each
    // quadrant outward in place so its shading meets the adjacent borders.
    let rock_corners = sheet!("rock_corner", 16, 16);
    let rock_corners = RgbaImage::from_fn(2 * HALF, 2 * HALF, |x, y| {
        let mirror = |p| p / HALF * HALF + HALF - 1 - p % HALF;
        *rock_corners.get_pixel(mirror(x), mirror(y))
    });
    data.extend(layers(&rock_corners, &dirt));
    let sand = sheet!("sand", 16, 16);
    let grass = sheet!("grass", 16, 16);
    data.extend(layers(&sheet!("water_border", 24, 24), &sand));
    data.extend(layers(&sheet!("sand_border", 24, 24), &grass));
    data.extend(layers(&sheet!("water_border", 24, 24), &grass));
    for (plant, mut ground, sprite) in [
        (Plant::Oak, grass.clone(), sheet!("oak", 16, 16)),
        (Plant::Birch, grass.clone(), sheet!("birch", 16, 16)),
        (Plant::Spruce, grass.clone(), sheet!("spruce", 16, 16)),
        (Plant::Fern, grass.clone(), sheet!("fern", 16, 16)),
        (Plant::Daisy, grass.clone(), sheet!("oxeye_daisy", 16, 16)),
        (Plant::Poppy, grass, sheet!("poppy", 16, 16)),
        (Plant::Cactus, sand, sheet!("cactus", 16, 16)),
    ] {
        debug_assert_eq!(data.len(), plant_layer(plant) as usize * 8 * 8 * 4);
        image::imageops::overlay(&mut ground, &sprite, 0, 0);
        data.extend(layers(&ground, &dirt));
    }
    data.extend([255; (HALF * HALF * 4) as usize]);
    let image = Image::new(
        Extent3d {
            width: HALF,
            height: HALF,
            depth_or_array_layers: u32::from(WHITE + 1),
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    Ok((image, water_frames))
}

pub fn load_tileset(mut commands: Commands, mut images: ResMut<Assets<Image>>) -> Result {
    let (image, water_frames) = build_tileset()?;
    commands.insert_resource(Tileset {
        image: images.add(image),
        water_frames,
        frame: 0,
    });
    Ok(())
}

pub fn animate_water(
    time: Res<Time>,
    mut tileset: ResMut<Tileset>,
    mut images: ResMut<Assets<Image>>,
) {
    // water.png.json specifies 10 ticks per frame at 60 ticks per second.
    let frame = (time.elapsed_secs_f64() * 6.0) as usize % tileset.water_frames.len();
    if frame != tileset.frame {
        tileset.frame = frame;
        let pixels = &tileset.water_frames[frame];
        if let Some(mut image) = images.get_mut(&tileset.image)
            && let Some(data) = image.data.as_mut()
        {
            data[..pixels.len()].copy_from_slice(pixels);
        }
    }
}

fn material(terrain: Terrain) -> u16 {
    match terrain {
        Terrain::DeepWater | Terrain::ShallowWater => WATER,
        Terrain::Grass => GRASS,
        Terrain::Sand => SAND,
        Terrain::Rock => ROCK,
    }
}

fn plant_layer(plant: Plant) -> u16 {
    PLANTS
        + 4 * match plant {
            Plant::Oak => 0,
            Plant::Birch => 1,
            Plant::Spruce => 2,
            Plant::Fern => 3,
            Plant::Daisy => 4,
            Plant::Poppy => 5,
            Plant::Cactus => 6,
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

pub fn tile_data(chunk: &Chunk, elevation_view: bool) -> TilemapChunkTileData {
    let mut tiles = Vec::with_capacity((GRID * GRID) as usize);
    for y in 0..SIDE {
        for dy in [-1, 1] {
            for x in 0..SIDE {
                if elevation_view {
                    // TilemapChunk packs sRGB bytes but multiplies them in linear space.
                    let e = Srgba::gamma_function(chunk.tile(x, y).elevation);
                    let mut tile = TileData::from_tileset_index(WHITE);
                    tile.color = Color::srgb(e, e, e);
                    tiles.extend([Some(tile); 2]);
                } else {
                    for dx in [-1, 1] {
                        tiles.push(Some(quadrant(chunk, x, y, dx, dy)));
                    }
                }
            }
        }
    }
    TilemapChunkTileData(tiles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Settings, generate};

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
            );
            let tiles = tile_data(&chunk, false);
            for tile in tiles.iter().flatten() {
                assert!(!(WATER + 4..GRASS).contains(&tile.tileset_index));
                seen[i] |= (border..border + 9).contains(&tile.tileset_index);
            }
            assert!(
                tiles
                    .iter()
                    .flatten()
                    .any(|tile| tile.tileset_index >= PLANTS)
            );
            assert!(
                tile_data(&chunk, true)
                    .iter()
                    .flatten()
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
        let chunk = generate(&settings, -1, 0);
        let tiles = tile_data(&chunk, false);
        assert_eq!(tiles.len(), (GRID * GRID) as usize);
        assert!(tiles.iter().flatten().all(|tile| tile.tileset_index < 4));
        assert!(
            tiles
                .iter()
                .flatten()
                .any(|tile| tile.color != Color::WHITE)
        );
        assert!(
            tiles
                .iter()
                .flatten()
                .any(|tile| tile.color == Color::WHITE)
        );
    }
}
