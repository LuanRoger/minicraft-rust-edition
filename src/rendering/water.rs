use super::SIDE;
use crate::world::{Chunk, Terrain, Tile};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
};

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(Material2dPlugin::<WaterMaterial>::default())
            .init_resource::<WaterSettings>()
            .add_systems(
                Update,
                sync_surface.run_if(resource_changed::<WaterSettings>),
            );
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WaterSettings {
    pub amplitude: f32,
    pub speed: f32,
    pub frequency: f32,
    pub direction: f32,
    pub updates_per_second: u32,
    pub light_direction: f32,
    pub intensity: f32,
    pub roughness: f32,
}

impl Default for WaterSettings {
    fn default() -> Self {
        Self {
            amplitude: 1.0,
            speed: 1.0,
            frequency: 1.0,
            direction: 18.0,
            updates_per_second: 0,
            light_direction: 125.0,
            intensity: 0.32,
            roughness: 0.35,
        }
    }
}

#[derive(Clone, Copy, Debug, ShaderType, PartialEq)]
pub(super) struct Surface {
    // Each wave stores spatial frequency (xy), angular speed and height.
    waves: [Vec4; 3],
    half_vector: Vec3,
    exponent: f32,
    intensity: f32,
    frame_rate: f32,
    time_steps: f32,
    sand_layer: u32,
}

impl WaterSettings {
    pub(super) fn uniform(&self) -> Surface {
        use std::f32::consts::TAU;
        let wave = |offset: f32, wavelength: f32, hz: f32, height: f32| {
            let direction = Vec2::from_angle((self.direction + offset).to_radians());
            let k = direction * (TAU * self.frequency / wavelength);
            // Complete whole cycles within Bevy's one-hour global time wrap.
            let cycles = (hz * self.speed * 3600.).round();
            Vec4::new(k.x, k.y, TAU * cycles / 3600., height * self.amplitude)
        };
        let light = Vec2::from_angle(self.light_direction.to_radians())
            .extend(2.4)
            .normalize();
        Surface {
            waves: [
                wave(0., 58., 0.21, 1.),
                wave(53., 33., 0.32, 0.48),
                wave(-69., 17., 0.46, 0.20),
            ],
            half_vector: (light + Vec3::Z).normalize(),
            exponent: 64. + 700. * (1. - self.roughness).powi(2),
            intensity: self.intensity,
            frame_rate: 6. * self.speed,
            time_steps: self.updates_per_second as f32,
            sand_layer: super::SAND.into(),
        }
    }
}

fn sync_surface(settings: Res<WaterSettings>, mut materials: ResMut<Assets<WaterMaterial>>) {
    let surface = settings.uniform();
    for (_, material) in materials.iter_mut() {
        material.surface = surface;
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct WaterMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub field: Handle<Image>,
    #[texture(2, sample_type = "u_int")]
    pub tiles: Handle<Image>,
    #[texture(3, dimension = "2d_array")]
    pub atlas: Handle<Image>,
    #[uniform(4)]
    pub(super) surface: Surface,
}

impl Material2d for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("water.wesl")).with_source("embedded"),
        )
    }
}

// Elevation units from the active water level to the darkest palette band.
const DEPTH_RANGE: f32 = 0.30;

fn sample(tile: Tile, level: f32) -> [u8; 2] {
    if matches!(tile.terrain, Terrain::ShallowWater | Terrain::DeepWater) {
        let depth = ((level - tile.elevation) / DEPTH_RANGE).clamp(0., 1.);
        [255, (depth * 255.).round() as u8]
    } else {
        [0, 0]
    }
}

pub fn water_image(chunk: &Chunk, level: f32) -> Option<Image> {
    // Store south-to-north like the packed terrain. The halo supplies the
    // same four depth samples on both sides of every chunk boundary.
    let width = (SIDE + 2) as u32;
    let mut data = Vec::with_capacity((width * width * 2) as usize);
    let mut wet = false;
    for y in -1..=SIDE {
        for x in -1..=SIDE {
            let pixel = sample(chunk.tile(x, y), level);
            wet |= pixel[0] != 0 && (0..SIDE).contains(&x) && (0..SIDE).contains(&y);
            data.extend_from_slice(&pixel);
        }
    }
    if !wet {
        return None;
    }
    let mut image = Image::new(
        Extent3d {
            width,
            height: width,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rg8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    // Only depth uses this sampler; the categorical mask uses textureLoad.
    image.sampler = ImageSampler::linear();
    image.texture_descriptor.label = Some("terrain water mask and depth");
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Settings, generate};

    #[test]
    fn waves_have_distinct_scales_and_join_at_the_global_time_wrap() {
        let settings = WaterSettings::default();
        let surface = settings.uniform();
        for wave in surface.waves {
            let cycles = wave.z * 3600. / std::f32::consts::TAU;
            assert!((cycles - cycles.round()).abs() < 0.001);
        }
        for [a, b] in surface.waves.array_windows() {
            assert_ne!(
                a.truncate().truncate().length(),
                b.truncate().truncate().length()
            );
            assert_ne!(a.z, b.z);
        }
        let stopped = WaterSettings {
            speed: 0.,
            ..settings
        }
        .uniform();
        assert!(stopped.waves.iter().all(|wave| wave.z == 0.));
        assert_eq!(stopped.frame_rate, 0.);
    }

    #[test]
    fn controls_update_existing_materials_without_changing_textures() {
        let mut app = App::new();
        app.init_resource::<WaterSettings>()
            .init_resource::<Assets<WaterMaterial>>()
            .add_systems(
                Update,
                sync_surface.run_if(resource_changed::<WaterSettings>),
            );
        let material = WaterMaterial {
            field: default(),
            tiles: default(),
            atlas: default(),
            surface: WaterSettings::default().uniform(),
        };
        let handle = app
            .world_mut()
            .resource_mut::<Assets<WaterMaterial>>()
            .add(material.clone());
        app.update();
        let changed = WaterSettings {
            amplitude: 0.5,
            direction: 90.,
            updates_per_second: 12,
            roughness: 0.8,
            ..default()
        };
        app.world_mut().insert_resource(changed);
        app.update();
        let current = app
            .world()
            .resource::<Assets<WaterMaterial>>()
            .get(&handle)
            .unwrap();
        assert_ne!(current.surface, material.surface);
        assert_eq!(current.surface, changed.uniform());
        assert_eq!(current.field, material.field);
        assert_eq!(current.tiles, material.tiles);
        assert_eq!(current.atlas, material.atlas);
    }

    #[test]
    fn depth_is_clamped_and_independent_of_the_mask() {
        let wet = Tile {
            terrain: Terrain::ShallowWater,
            elevation: 0.4,
            plant: None,
        };
        assert_eq!(sample(wet, 0.4), [255, 0]);
        assert_eq!(sample(wet, 0.55), [255, 128]);
        assert_eq!(
            sample(
                Tile {
                    terrain: Terrain::DeepWater,
                    ..wet
                },
                0.9
            ),
            [255, 255]
        );
        assert_eq!(
            sample(
                Tile {
                    terrain: Terrain::Grass,
                    ..wet
                },
                0.9
            ),
            [0, 0]
        );
    }

    #[test]
    fn dry_chunks_need_no_image() {
        let settings = Settings {
            thresholds: [0.; 4],
            ..default()
        };
        assert!(water_image(&generate(&settings, 0, 0).unwrap(), 0.).is_none());
    }

    fn pixel(image: &Image, x: i32, y: i32) -> &[u8] {
        let offset = 2 * ((y + 1) * (SIDE + 2) + x + 1) as usize;
        &image.data.as_ref().unwrap()[offset..offset + 2]
    }

    #[test]
    fn mask_matches_packed_visibility_and_depth_halos_match_across_zero() {
        let settings = Settings {
            thresholds: [0.36, 0.55, 0.6, 0.8],
            ..default()
        };
        let build = |x, y| {
            let chunk = generate(&settings, x, y).unwrap();
            let image = water_image(&chunk, settings.thresholds[1]).unwrap();
            let mut i = 0;
            crate::rendering::transitions::visit_tiles(&chunk, false, |tile| {
                let x = i % (SIDE * 2) / 2;
                let y = i / (SIDE * 4);
                let wet = matches!(
                    chunk.tile(x, y).terrain,
                    Terrain::DeepWater | Terrain::ShallowWater
                );
                assert_eq!(pixel(&image, x, y)[0] == 255, wet);
                assert_eq!(tile.visible, !wet);
                i += 1;
            });
            image
        };
        let east = build(0, -1);
        let north = build(-1, 0);
        let sw = build(-1, -1);
        let ne = build(0, 0);
        for i in -1..=SIDE {
            for edge in [-1, 0] {
                assert_eq!(pixel(&sw, SIDE + edge, i), pixel(&east, edge, i));
                assert_eq!(pixel(&sw, i, SIDE + edge), pixel(&north, i, edge));
                assert_eq!(pixel(&north, SIDE + edge, i), pixel(&ne, edge, i));
                assert_eq!(pixel(&east, i, SIDE + edge), pixel(&ne, i, edge));
            }
        }
        assert_eq!(sw.data, build(-1, -1).data);
    }
}
