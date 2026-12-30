use super::*;
use crate::lighting::{LightMap, TerrainMaterial};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    sprite_render::MeshMaterial2d,
};
use image::RgbaImage;
mod relief;

#[derive(Resource)]
pub struct Tileset {
    mesh: Handle<Mesh>,
    image: Handle<Image>,
    pub(super) relief: Handle<Image>,
}

impl Tileset {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn cpu_pixel_bytes(&self, images: &Assets<Image>) -> usize {
        [&self.image, &self.relief]
            .into_iter()
            .filter_map(|handle| {
                images
                    .get(handle)
                    .and_then(|image| image.data.as_ref())
                    .map(Vec::capacity)
            })
            .sum()
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ChunkRenderer<'w> {
    tileset: Res<'w, Tileset>,
    materials: ResMut<'w, Assets<TerrainMaterial>>,
    light: Res<'w, LightMap>,
    ripples: Option<Res<'w, RippleMap>>,
    gi: Option<Res<'w, crate::lighting::gi::Frame>>,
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
            indirect: self.gi.as_ref().and_then(|g| g.target.clone()),
            light: self.light.0.clone(),
            shadow: self.reflections.shadows.target.clone(),
            tileset: self.tileset.image.clone(),
            relief: self.tileset.relief.clone(),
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
                ripples: self.ripples.as_ref().map(|map| map.0.clone()),
                indirect: self.gi.as_ref().and_then(|g| g.target.clone()),
                light: self.light.0.clone(),
                shadow: self.reflections.shadows.target.clone(),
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
// Inside corners point toward the sheet center. Turn each quadrant
// outward in place so its shading meets the adjacent borders.
fn inside_corners(sheet: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(2 * HALF, 2 * HALF, |x, y| {
        let mirror = |p| p / HALF * HALF + HALF - 1 - p % HALF;
        *sheet.get_pixel(mirror(x), mirror(y))
    })
}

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

pub(super) fn build_tileset() -> Result<(Image, Image)> {
    let mut relief = relief::Atlas::new();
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
        relief.rock((data.len() / layer_bytes) as u16, &sheet);
        data.extend(layers(&sheet, &dirt));
    }
    let rock_corners = inside_corners(&sheet!("rock_corner", 16, 16));
    relief.rock(ROCK_CORNER, &rock_corners);
    data.extend(layers(&rock_corners, &dirt));
    let sand = sheet!("sand", 16, 16);
    let grass = sheet!("grass", 16, 16);
    data.extend(composite(&water_border, &sand, true));
    relief.sand_border(&sand_border);
    data.extend_from_slice(&layers(&sand_border, &grass)[..4 * layer_bytes]);
    data.extend(composite(&water_border, &grass, true));
    for (plant, mut ground, mut sprite) in [
        (Plant::Oak, grass.clone(), sheet!("oak", 16, 16)),
        (Plant::Birch, grass.clone(), sheet!("birch", 16, 16)),
        (Plant::Spruce, grass.clone(), sheet!("spruce", 16, 16)),
        (Plant::Fern, grass.clone(), sheet!("fern", 16, 16)),
        (Plant::Daisy, grass.clone(), sheet!("oxeye_daisy", 16, 16)),
        (Plant::Poppy, grass, sheet!("poppy", 16, 16)),
        (Plant::Cactus, sand, sheet!("cactus", 16, 16)),
    ] {
        debug_assert_eq!(data.len(), plant_layer(plant) as usize * layer_bytes);
        relief.plant(plant, &sprite);
        // Leave headroom for moving light on the sun-facing baked highlights.
        for pixel in sprite.pixels_mut() {
            match (plant, pixel.0) {
                (Plant::Cactus, [77, 192, 77, 255]) => pixel.0 = [70, 172, 70, 255],
                (Plant::Oak, [110, 202, 110, 255]) => pixel.0 = [94, 174, 94, 255],
                (Plant::Birch, [100, 187, 84, 255]) => pixel.0 = [85, 161, 72, 255],
                (Plant::Spruce, [69, 147, 97, 255]) => pixel.0 = [61, 136, 88, 255],
                _ => {}
            }
        }
        image::imageops::overlay(&mut ground, &sprite, 0, 0);
        data.extend(layers(&ground, &dirt));
    }
    data.extend([255; (HALF * HALF * 4) as usize]);
    data.extend_from_slice(extra_frames);
    // One 8x8 atlas layer per ground detail, anchored at (3,4).
    // Existing fern, oak, rock, dirt and sand swatches (sRGB).
    for (kind, (color, highlight)) in [
        ([50, 119, 50], [99, 167, 99]),
        ([126, 103, 57], [169, 147, 77]),
        ([148, 148, 148], [194, 194, 194]),
        ([129, 105, 83], [183, 183, 91]),
        ([50, 119, 50], [110, 202, 110]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut layer = RgbaImage::new(HALF, HALF);
        if kind == 0 || kind == 4 {
            let height = if kind == 0 { 4 } else { 2 };
            for y in 0..=height {
                let [r, g, b] = if y > 1 { highlight } else { color };
                layer.put_pixel(3, 4 - y, image::Rgba([r, g, b, 255]));
                if y + 1 < height {
                    layer.put_pixel(1, 4 - y, image::Rgba([r, g, b, 255]));
                }
            }
        } else {
            let [r, g, b] = color;
            for x in 2..=4 {
                layer.put_pixel(x, 4, image::Rgba([r, g, b, 255]));
            }
            let [r, g, b] = highlight;
            layer.put_pixel(4, 3, image::Rgba([r, g, b, 255]));
        }
        data.extend(layer.into_raw());
    }
    let floor = sheet!("wood_floor", 16, 16);
    let ash = sheet!("ashed_dirt", 16, 16);
    let obsidian = sheet!("obsidian_floor", 16, 16);
    let cloud = sheet!("cloud", 16, 16);
    let chest = image::load_from_memory(include_bytes!(
        "../../resources/assets/textures/entity/chest.png"
    ))?
    .into_rgba8();
    for (feature, sprite, ground, height) in [
        (
            Feature::StairsDown,
            sheet!("stairs_down", 16, 16),
            &dirt,
            0.,
        ),
        (Feature::RuinFloor, floor.clone(), &floor, 0.),
        (Feature::RuinWall, sheet!("wood_wall", 16, 16), &floor, 16.),
        (Feature::Chest, chest, &floor, 8.),
        (Feature::StairsUp, sheet!("stairs_up", 16, 16), &dirt, 5.),
        (Feature::IronOre, sheet!("iron_ore", 16, 16), &dirt, 8.),
        (Feature::GoldOre, sheet!("gold_ore", 16, 16), &dirt, 8.),
        (Feature::GemOre, sheet!("gem_ore", 16, 16), &ash, 8.),
        (Feature::LapisOre, sheet!("lapis_ore", 16, 16), &dirt, 8.),
        (Feature::CloudOre, sheet!("cloud_ore", 16, 16), &cloud, 8.),
        (
            Feature::ObsidianOre,
            sheet!("obsidian", 16, 16),
            &obsidian,
            8.,
        ),
    ] {
        let first = feature_layer(feature);
        debug_assert_eq!(data.len(), first as usize * layer_bytes);
        relief.landmark(first, &sprite, height);
        data.extend(layers(&sprite, ground));
    }
    for sheet in [
        &dirt,
        &ash,
        &obsidian,
        &sheet!("cloud_background", 16, 16),
        &cloud,
    ] {
        data.extend(layers(sheet, &dirt));
    }
    data.extend(composite(&sheet!("cloud_border", 24, 24), &cloud, true));
    let cloud_corners = inside_corners(&sheet!("cloud_corner", 16, 16));
    data.extend(layers(&cloud_corners, &cloud));
    data.extend(layers(&sheet!("lava", 16, 128), &ash));
    data.extend(composite(&sheet!("lava_border", 24, 24), &ash, true));
    debug_assert_eq!(data.len(), ATLAS_LAYERS as usize * layer_bytes);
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
    Ok((image, relief.image()))
}

#[test]
fn cloud_inside_corners_meet_both_straight_borders() -> Result {
    let bytes = build_tileset()?.0.data.unwrap();
    let pixels = bytes.as_chunks::<4>().0;
    let pixel =
        |layer: usize, x: usize, y: usize| pixels[(CLOUD as usize + layer) * 64 + y * 8 + x];
    for row in 0..2 {
        for col in 0..2 {
            let corner = 13 + row * 2 + col;
            // The hand-drawn rim can shift by one pixel at a join.
            let top_bottom = (0..8)
                .filter(|&x| pixel(corner, x, row * 7) != pixel(7 + col * 2, x, 7 - row * 7))
                .count();
            let left_right = (0..8)
                .filter(|&y| pixel(corner, col * 7, y) != pixel(5 + row * 6, 7 - col * 7, y))
                .count();
            assert!(top_bottom <= 1 && left_right <= 1, "corner {col},{row}");
        }
    }
    Ok(())
}

#[test]
fn decorative_pixels_reuse_existing_opaque_swatches() -> Result {
    let sources = [
        sheet!("fern", 16, 16),
        sheet!("oak", 16, 16),
        sheet!("rock", 16, 16),
        sheet!("dirt", 16, 16),
        sheet!("sand", 16, 16),
    ];
    let bytes = build_tileset()?.0.data.unwrap();
    let layer = (HALF * HALF) as usize;
    for pixel in &bytes.as_chunks::<4>().0[DETAILS as usize * layer..LANDMARKS as usize * layer] {
        assert!(pixel[3] == 0 || sources.iter().any(|s| s.pixels().any(|p| p.0 == *pixel)));
    }
    Ok(())
}

#[test]
fn animated_water_layers_match_all_eight_source_frames() -> Result {
    let (atlas, _) = build_tileset()?;
    let pixels = atlas.data.unwrap();
    let source = layers(&sheet!("water", 16, 128), &sheet!("dirt", 16, 16));
    let frame_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let extra = WaterSettings::default().uniform().extra_frames as usize;
    for frame in 0..8 {
        let layer = if frame == 0 {
            0
        } else {
            extra + (frame - 1) * 4
        };
        let start = layer * frame_bytes / 4;
        assert!(
            pixels[start..start + frame_bytes]
                == source[frame * frame_bytes..(frame + 1) * frame_bytes],
            "water frame {frame} sampled the wrong layers starting at {layer}"
        );
    }
    Ok(())
}

#[test]
fn sprite_relief_matches_source_masks_and_world_axes() -> Result {
    let (color, relief) = build_tileset()?;
    assert_eq!(
        color.texture_descriptor.size,
        relief.texture_descriptor.size
    );
    assert_eq!(relief.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    assert_eq!(relief.asset_usage, RenderAssetUsages::RENDER_WORLD);
    let data = relief.data.unwrap();
    let texel = |base: u16, width: u32, x: u32, y: u32| {
        let layer = u32::from(base) + y / 8 * (width / 8) + x / 8;
        let i = (layer * 64 + (y % 8) * 8 + x % 8) as usize * 4;
        &data[i..i + 4]
    };
    let oak = plant_layer(Plant::Oak);
    for (base, sprite) in [
        (oak, sheet!("oak", 16, 16)),
        (plant_layer(Plant::Fern), sheet!("fern", 16, 16)),
        (ROCK + 4, sheet!("rock_border", 24, 24)),
    ] {
        for (x, y, pixel) in sprite.enumerate_pixels() {
            let map = texel(base, sprite.width(), x, y);
            assert_eq!(map[3] > 0, pixel[3] > 0);
            if map[3] > 0 {
                let n = Vec3::new(map[0] as f32, map[1] as f32, map[2] as f32) / 127.5 - Vec3::ONE;
                assert!((n.length() - 1.).abs() < 0.008 && n.z > 0.);
            }
        }
    }
    assert!(texel(oak, 16, 7, 7)[0] < 128 && texel(oak, 16, 8, 7)[0] > 128);
    assert!(texel(oak, 16, 7, 7)[1] > 128 && texel(oak, 16, 7, 8)[1] < 128);
    assert_eq!(texel(oak, 16, 7, 7)[3], 44);
    assert!(texel(oak, 16, 7, 14)[3] < 10);
    let cactus = plant_layer(Plant::Cactus);
    assert!(texel(cactus, 16, 3, 8)[0] < 64 && texel(cactus, 16, 12, 8)[0] > 191);
    assert_eq!(texel(cactus, 16, 2, 8)[3], 0);
    assert_eq!(&texel(cactus, 16, 2, 8)[..3], &texel(cactus, 16, 3, 8)[..3]);
    assert_eq!(texel(cactus, 16, 0, 0), [128, 128, 255, 0]);
    let daisy = sheet!("oxeye_daisy", 16, 16);
    let (x, y, _) = daisy.enumerate_pixels().find(|(_, _, p)| p[3] > 0).unwrap();
    assert_eq!(
        texel(plant_layer(Plant::Daisy), 16, x, y),
        [128, 128, 255, 3]
    );
    Ok(())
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
    let (image, relief) = build_tileset()?;
    commands.insert_resource(Tileset {
        mesh: meshes.add(Rectangle::new(CHUNK_SIZE, CHUNK_SIZE)),
        image: images.add(image),
        relief: images.add(relief),
    });
    Ok(())
}
