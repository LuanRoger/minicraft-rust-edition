use super::*;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    sprite_render::{MeshMaterial2d, TilemapChunkMaterial},
};
use image::RgbaImage;

#[derive(Resource)]
pub struct Tileset {
    mesh: Handle<Mesh>,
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
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ChunkRenderer<'w> {
    tileset: Res<'w, Tileset>,
    materials: ResMut<'w, Assets<TilemapChunkMaterial>>,
    images: ResMut<'w, Assets<Image>>,
}

impl ChunkRenderer<'_> {
    pub fn chunk(&mut self, tiles: Image) -> (Mesh2d, MeshMaterial2d<TilemapChunkMaterial>) {
        let material = self.materials.add(TilemapChunkMaterial {
            alpha_mode: default(),
            tileset: self.tileset.image.clone(),
            tile_data: self.images.add(tiles),
        });
        (Mesh2d(self.tileset.mesh.clone()), MeshMaterial2d(material))
    }
}

macro_rules! sheet {
    ($name:literal, $width:literal, $height:literal) => {{
        let bytes = include_bytes!(concat!(
            "../../resources/assets/textures/tile/",
            $name,
            ".png"
        ));
        let image = image::load_from_memory(bytes)?.into_rgba8();
        if image.dimensions() != ($width, $height) {
            return Err(concat!("Unexpected sheet size: ", $name).into());
        }
        image
    }};
}

// Store each 8x8 region as one texture array layer, filling border cutouts.
fn layers(sheet: &RgbaImage, ground: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(sheet.as_raw().len());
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

pub(super) fn build_tileset() -> Result<(Image, Vec<Vec<u8>>)> {
    let dirt = sheet!("dirt", 16, 16);
    let water = layers(&sheet!("water", 16, 128), &dirt);
    let water_frames: Vec<_> = water.chunks(16 * 16 * 4).map(<[u8]>::to_vec).collect();
    let layer_bytes = (HALF * HALF * 4) as usize;
    let mut data = Vec::with_capacity(usize::from(WHITE + 1) * layer_bytes);
    data.extend_from_slice(&water_frames[0]);
    for sheet in [
        sheet!("water_border", 24, 24),
        sheet!("grass", 16, 16),
        sheet!("grass_border", 24, 24),
        sheet!("sand", 16, 16),
    ] {
        data.extend(layers(&sheet, &dirt));
    }
    let sand_border = sheet!("sand_border", 24, 24);
    data.extend_from_slice(&layers(&sand_border, &dirt)[..4 * layer_bytes]);
    for sheet in [sheet!("rock", 16, 16), sheet!("rock_border", 24, 24)] {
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
    data.extend_from_slice(&layers(&sand_border, &grass)[..4 * layer_bytes]);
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
        debug_assert_eq!(data.len(), plant_layer(plant) as usize * layer_bytes);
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

#[test]
fn oriented_sand_matches_every_authored_border_pixel() -> Result {
    use bevy::sprite_render::TileOrientation;
    let (atlas, _) = build_tileset().unwrap();
    let pixels = atlas.data.unwrap();
    let sheet = sheet!("sand_border", 24, 24);
    for (base, ground) in [
        (SAND + 4, sheet!("dirt", 16, 16)),
        (SAND_ON_GRASS, sheet!("grass", 16, 16)),
    ] {
        let baked = layers(&sheet, &ground);
        for offset in [0, 1, 2, 3, 5, 6, 7, 8] {
            let tile = transitions::sand_border(base, offset);
            for i in 0..64 {
                let source = match tile.orientation {
                    TileOrientation::Default => i,
                    TileOrientation::MirrorH => i ^ 7,
                    TileOrientation::Rotate180 => 63 - i,
                    _ => unreachable!(),
                };
                let a = 4 * (64 * usize::from(tile.tileset_index) + source);
                let b = 4 * (64 * usize::from(offset) + i);
                assert_eq!(pixels[a..a + 4], baked[b..b + 4]);
            }
        }
    }
    Ok(())
}

pub fn load_tileset(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) -> Result {
    let (image, water_frames) = build_tileset()?;
    commands.insert_resource(Tileset {
        mesh: meshes.add(Rectangle::new(CHUNK_SIZE, CHUNK_SIZE)),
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
