use super::*;
use crate::lighting::{LightMap, TerrainMaterial};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    sprite_render::MeshMaterial2d,
};
use image::RgbaImage;

#[derive(Resource)]
pub struct Tileset {
    mesh: Handle<Mesh>,
    image: Handle<Image>,
}

impl Tileset {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn cpu_pixel_bytes(&self, images: &Assets<Image>) -> usize {
        images
            .get(&self.image)
            .and_then(|image| image.data.as_ref())
            .map_or(0, Vec::capacity)
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ChunkRenderer<'w> {
    tileset: Res<'w, Tileset>,
    materials: ResMut<'w, Assets<TerrainMaterial>>,
    light: Res<'w, LightMap>,
    water: ResMut<'w, Assets<WaterMaterial>>,
    floors: ResMut<'w, Assets<FloorMaterial>>,
    target: Res<'w, presentation::FloorTarget>,
    reflections: Res<'w, reflection::Frame>,
    settings: Res<'w, WaterSettings>,
    images: ResMut<'w, Assets<Image>>,
}

impl ChunkRenderer<'_> {
    pub fn spawn(
        &mut self,
        commands: &mut Commands,
        origin: Vec2,
        tiles: Image,
        field: Option<Image>,
    ) -> Entity {
        let tile_data = self.images.add(tiles);
        let material = self.materials.add(TerrainMaterial {
            light: self.light.0.clone(),
            tileset: self.tileset.image.clone(),
            tile_data: tile_data.clone(),
        });
        let mesh = Mesh2d(self.tileset.mesh.clone());
        let mut chunk = commands.spawn((
            mesh.clone(),
            MeshMaterial2d(material),
            Transform::from_translation(origin.extend(0.)),
        ));
        if let Some(field) = field {
            let field = self.images.add(field);
            let floor = self.floors.add(FloorMaterial {
                field: field.clone(),
                tiles: tile_data.clone(),
                atlas: self.tileset.image.clone(),
                sand: SAND.into(),
            });
            let water = self.water.add(WaterMaterial {
                light: self.light.0.clone(),
                reflection: self.reflections.target.clone(),
                field,
                floor: self.target.image.clone(),
                tiles: tile_data,
                atlas: self.tileset.image.clone(),
                surface: self.settings.uniform(),
            });
            chunk.with_child((mesh.clone(), MeshMaterial2d(water), Transform::default()));
            chunk.with_child((
                mesh,
                MeshMaterial2d(floor),
                bevy::camera::visibility::RenderLayers::layer(presentation::FLOOR_LAYER),
            ));
        }
        chunk.id()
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
    composite(sheet, ground, false)
}

fn composite(sheet: &RgbaImage, ground: &RgbaImage, mark_land: bool) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(sheet.as_raw().len());
    for row in 0..sheet.height() / HALF {
        for col in 0..sheet.width() / HALF {
            for y in 0..HALF {
                for x in 0..HALF {
                    let mut pixel = *sheet.get_pixel(col * HALF + x, row * HALF + y);
                    if pixel[3] == 0 {
                        pixel = *ground.get_pixel(
                            x + HALF * u32::from(col == 2),
                            y + HALF * u32::from(row == 2),
                        );
                        if mark_land {
                            pixel[3] = 0;
                        }
                    }
                    bytes.extend_from_slice(&pixel.0);
                }
            }
        }
    }
    bytes
}

pub(super) fn build_tileset() -> Result<Image> {
    let dirt = sheet!("dirt", 16, 16);
    let water = layers(&sheet!("water", 16, 128), &dirt);
    let layer_bytes = (HALF * HALF * 4) as usize;
    let (first_frame, extra_frames) = water.split_at(4 * layer_bytes);
    let mut data = Vec::with_capacity(usize::from(ATLAS_LAYERS) * layer_bytes);
    data.extend_from_slice(first_frame);
    let water_border = sheet!("water_border", 24, 24);
    data.extend(composite(&water_border, &dirt, true));
    for sheet in [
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
    data.extend(composite(&water_border, &sand, true));
    data.extend_from_slice(&layers(&sand_border, &grass)[..4 * layer_bytes]);
    data.extend(composite(&water_border, &grass, true));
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
    data.extend_from_slice(extra_frames);
    let image = Image::new(
        Extent3d {
            width: HALF,
            height: HALF,
            depth_or_array_layers: u32::from(ATLAS_LAYERS),
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    Ok(image)
}

#[test]
fn oriented_sand_matches_every_authored_border_pixel() -> Result {
    use bevy::sprite_render::TileOrientation;
    let atlas = build_tileset().unwrap();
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
    let image = build_tileset()?;
    commands.insert_resource(Tileset {
        mesh: meshes.add(Rectangle::new(CHUNK_SIZE, CHUNK_SIZE)),
        image: images.add(image),
    });
    Ok(())
}
