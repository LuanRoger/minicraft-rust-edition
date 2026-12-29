mod shore;
use super::{SIDE, TILE_SIZE};
use crate::world::{Chunk, Terrain, Tile};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
};

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        crate::shaders::install_water(app);
        super::reflection::install(app);
        app.add_plugins(Material2dPlugin::<WaterMaterial>::default())
            .add_plugins(Material2dPlugin::<FloorMaterial>::default())
            .init_resource::<super::presentation::FloorTarget>()
            .init_resource::<WaterSettings>()
            .add_systems(
                PostUpdate,
                sync_surface
                    .run_if(resource_changed::<WaterSettings>)
                    .before(bevy::asset::AssetEventSystems),
            );
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WaterSettings {
    pub(crate) ripple_strength: f32,
    pub(super) rain_ripples_active: bool,
    pub reflections: super::reflection::Options,
    pub floor_visible: bool,
    pub refract: bool,
    pub refraction: f32,
    pub falloff: f32,
    pub caustics: bool,
    pub caustic_strength: f32,
    pub animate_atlas: bool,
    pub highlights: bool,
    pub view: WaterView,
    pub waves: bool,
    pub foam: bool,
    pub coastal_waves: bool,
    pub absorption_enabled: bool,
    pub absorption: Vec3,
    pub depth_range: f32,
    pub variation: f32,
    // Running: offset from globals.time. Paused: frozen procedural time.
    clock_offset: f32,
    atlas_offset: f32,
    paused: bool,
    pub amplitude: f32,
    pub speed: f32,
    pub frequency: f32,
    pub direction: f32,
    pub intensity: f32,
    pub roughness: f32,
    pub foam_width: f32,
    pub foam_intensity: f32,
    pub pulse_speed: f32,
    pub coast_radius: f32,
    pub coast_strength: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum WaterView {
    #[default]
    Composite = 0,
    #[cfg(feature = "debug-tools")]
    Mask = 1,
    #[cfg(feature = "debug-tools")]
    Depth = 2,
    #[cfg(feature = "debug-tools")]
    Shore = 3,
    #[cfg(any(test, feature = "debug-tools"))]
    Normals = 4,
}

impl Default for WaterSettings {
    fn default() -> Self {
        Self {
            ripple_strength: 1.,
            rain_ripples_active: false,
            reflections: default(),
            animate_atlas: true,
            floor_visible: true,
            refract: true,
            refraction: 18.,
            falloff: 2.,
            caustics: true,
            caustic_strength: 0.18,
            highlights: true,
            view: WaterView::Composite,
            waves: true,
            foam: true,
            coastal_waves: true,
            absorption_enabled: true,
            absorption: Vec3::new(3.8, 2.8, 2.0),
            depth_range: DEPTH_RANGE,
            variation: 1.,
            clock_offset: 0.,
            atlas_offset: 0.,
            paused: false,
            amplitude: 0.42,
            speed: 1.0,
            frequency: 1.0,
            direction: 18.0,
            intensity: 0.08,
            roughness: 0.8,
            foam_width: 2.0,
            foam_intensity: 0.32,
            pulse_speed: 1.0,
            coast_radius: 2.75,
            coast_strength: 0.11,
        }
    }
}

#[derive(Clone, Copy, Debug, ShaderType, PartialEq)]
pub(super) struct Surface {
    ripple_strength: f32,
    atlas_offset: f32,
    // Each wave stores spatial frequency (xy), angular speed and height.
    pub(super) waves: [Vec4; 3],
    glint_cosines: Vec2,
    intensity: f32,
    frame_rate: f32,
    sand_layer: u32,
    pub(super) extra_frames: u32,
    foam: Vec4,
    coast: Vec4,
    absorption: Vec3,
    depth_scale: f32,
    pub(super) clock: Vec2,
    pub(super) drift: f32,
    pub(super) variation: f32,
    view: u32,
    // Refraction, falloff, caustics and guard pixels.
    optics: Vec4,
    floor_visibility: f32,
    reflections: Vec3,
    incident: Vec4,
}

impl WaterSettings {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn replay(&mut self, start: f32) {
        self.atlas_offset = (-start).rem_euclid(3600.);
        self.clock_offset = if self.paused { 0. } else { self.atlas_offset };
    }

    #[cfg(any(feature = "debug-tools", test))]
    pub fn paused(&self) -> bool {
        self.paused
    }

    #[cfg(any(feature = "debug-tools", test))]
    pub fn toggle_pause(&mut self, now: f32) {
        self.clock_offset =
            (self.clock_offset + if self.paused { -now } else { now }).rem_euclid(3600.);
        self.paused = !self.paused;
    }

    pub(super) fn uniform(&self) -> Surface {
        use std::f32::consts::TAU;
        let wave = |offset: f32, wavelength: f32, hz: f32, height: f32| {
            let direction = Vec2::from_angle((self.direction + offset).to_radians());
            let k = direction * (TAU * self.frequency / wavelength);
            // Complete whole cycles within Bevy's one-hour global time wrap.
            let cycles = (hz * self.speed * 3600.).round();
            let amplitude = if self.waves { self.amplitude } else { 0. };
            Vec4::new(k.x, k.y, TAU * cycles / 3600., height * amplitude)
        };
        let glint_radius = (5.0 + 15.0 * self.roughness).to_radians();
        let floor_visible = self.floor_visible;
        Surface {
            atlas_offset: self.atlas_offset,
            ripple_strength: if self.rain_ripples_active {
                self.ripple_strength
            } else {
                0.
            },
            reflections: self.reflections.uniform(),
            incident: self.reflections.incident(),
            waves: [
                wave(0., 58., 0.21, 1.),
                wave(53., 33., 0.32, 0.48),
                wave(-69., 17., 0.46, 0.20),
            ],
            glint_cosines: Vec2::new(glint_radius.cos(), (glint_radius * 0.25).cos()),
            intensity: if self.highlights { self.intensity } else { 0. },
            frame_rate: if self.animate_atlas {
                6. * self.speed
            } else {
                0.
            },
            absorption: if self.absorption_enabled {
                self.absorption
            } else {
                Vec3::ZERO
            },
            depth_scale: DEPTH_RANGE / self.depth_range,
            clock: Vec2::new(f32::from(!self.paused), self.clock_offset),
            drift: (self.speed * 360.).round() * TAU / 3600.,
            variation: self.variation,
            view: self.view as u32,
            floor_visibility: f32::from(floor_visible),
            optics: Vec4::new(
                if self.refract && floor_visible {
                    self.refraction
                } else {
                    0.
                },
                self.falloff,
                if self.caustics && floor_visible {
                    self.caustic_strength
                } else {
                    0.
                },
                super::presentation::FLOOR_PADDING as f32,
            ),
            sand_layer: super::SAND.into(),
            extra_frames: super::EXTRA_FRAMES.into(),
            foam: Vec4::new(
                self.foam_width,
                if self.foam { self.foam_intensity } else { 0. },
                (self.pulse_speed * self.speed * 0.38 * 3600.).round() / 3600.,
                TILE_SIZE as f32,
            ),
            coast: Vec4::new(
                self.coast_radius,
                if self.coastal_waves {
                    self.coast_strength
                } else {
                    0.
                },
                shore::RADIUS as f32,
                0.,
            ),
        }
    }
}

pub(super) fn sync_surface(
    settings: Res<WaterSettings>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    let surface = settings.uniform();
    for (_, material) in materials.iter_mut() {
        material.surface = surface;
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FloorMaterial {
    #[texture(0)]
    pub field: Handle<Image>,
    #[texture(1, sample_type = "u_int")]
    pub tiles: Handle<Image>,
    #[texture(2, dimension = "2d_array")]
    pub atlas: Handle<Image>,
    #[uniform(3)]
    pub sand: u32,
}

impl Material2d for FloorMaterial {
    fn fragment_shader() -> ShaderRef {
        crate::shaders::floor()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct WaterMaterial {
    #[texture(10, filterable = false)]
    pub ripples: Option<Handle<Image>>,
    #[texture(9)]
    pub indirect: Option<Handle<Image>>,
    #[texture(8)]
    pub shadow: Option<Handle<Image>>,
    #[texture(7, filterable = false)]
    pub light: Handle<Image>,
    #[texture(6)]
    pub reflection: Option<Handle<Image>>,
    #[texture(5)]
    pub floor: Handle<Image>,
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
        crate::shaders::water()
    }
}

// Elevation units from the active water level to the darkest palette band.
const DEPTH_RANGE: f32 = 0.30;

fn wet(terrain: Terrain) -> bool {
    matches!(terrain, Terrain::ShallowWater | Terrain::DeepWater)
}

fn sample(tile: Tile, level: f32) -> [u8; 2] {
    if wet(tile.terrain) {
        let depth = ((level - tile.elevation) / DEPTH_RANGE).clamp(0., 1.);
        [255, (depth * 255.).round() as u8]
    } else {
        [0, 0]
    }
}

pub fn water_image(
    chunk: &Chunk,
    level: f32,
    neighbor: impl Fn(i16, i16) -> Terrain,
) -> Option<Image> {
    let level = match chunk.layer {
        crate::world::Layer::Iron => 0.43,
        crate::world::Layer::Gold => 0.49,
        crate::world::Layer::Surface => level,
        _ => return None,
    };
    // Store south-to-north like the packed terrain. The halo supplies the
    // same four depth samples on both sides of every chunk boundary.
    let width = (SIDE + 2) as u32;
    let mut data = Vec::with_capacity((width * width * 4) as usize);
    let mut wet = false;
    for y in -1..=SIDE {
        for x in -1..=SIDE {
            let pixel = sample(chunk.tile(x, y), level);
            wet |= pixel[0] != 0 && (0..SIDE).contains(&x) && (0..SIDE).contains(&y);
            data.extend_from_slice(&[pixel[0], pixel[1], 0, 0]);
        }
    }
    if !wet {
        return None;
    }
    shore::fill(&mut data, chunk, neighbor);
    let mut image = Image::new(
        Extent3d {
            width,
            height: width,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    // Only depth and distance use this sampler. Both masks use textureLoad.
    image.sampler = ImageSampler::linear();
    image.texture_descriptor.label = Some("terrain water and shore");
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
        assert_eq!(stopped.foam.z, 0.);
        assert_eq!(stopped.drift, 0.);
    }

    #[test]
    #[cfg(feature = "debug-tools")]
    fn replay_rewinds_the_atlas_and_procedural_clock_across_wrap() {
        let mut settings = WaterSettings::default();
        settings.replay(3599.5);
        let s = settings.uniform();
        assert_eq!((3599.5 + s.atlas_offset) % 3600., 0.);
        assert_eq!((0.5 * s.clock.x + s.clock.y) % 3600., 1.);
        settings.toggle_pause(0.5);
        settings.replay(12.);
        let s = settings.uniform();
        assert_eq!(s.clock, Vec2::ZERO);
        assert_eq!((13. + s.atlas_offset) % 3600., 1.);
    }

    #[test]
    fn pause_keeps_procedural_phase_across_clock_wrap_and_leaves_atlas_running() {
        let mut settings = WaterSettings::default();
        let phase = |s: Surface, now: f32| (s.clock.x * now + s.clock.y) % 3600.;
        settings.toggle_pause(3599.5);
        assert!(settings.paused());
        let paused = settings.uniform();
        assert_eq!(phase(paused, 0.5), 3599.5);
        assert_eq!(paused.frame_rate, 6.);
        settings.toggle_pause(1.5);
        let resumed = settings.uniform();
        assert_eq!(phase(resumed, 1.5), 3599.5);
        assert_eq!(phase(resumed, 2.5), 0.5);
        settings.animate_atlas = false;
        assert_eq!(settings.uniform().frame_rate, 0.);
        assert_eq!(settings.uniform().clock, resumed.clock);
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
            ripples: None,
            indirect: None,
            shadow: None,
            light: default(),
            reflection: None,
            floor: default(),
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
            refraction: 24.,
            falloff: 3.,
            caustics: false,
            absorption: Vec3::new(1., 2., 3.),
            depth_range: 0.15,
            highlights: false,
            view: WaterView::Normals,
            amplitude: 0.5,
            direction: 90.,
            roughness: 0.8,
            foam_width: 3.,
            coast_strength: 0.5,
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
        assert_eq!(current.surface.depth_scale, 2.);
        assert_eq!(current.surface.absorption, changed.absorption);
        assert_eq!(current.surface.intensity, 0.);
        assert_eq!(current.surface.view, WaterView::Normals as u32);
        assert_eq!(current.surface.optics.truncate(), Vec3::new(24., 3., 0.));
        assert_eq!(current.floor, material.floor);
        assert_eq!(current.field, material.field);
        assert_eq!(current.tiles, material.tiles);
        assert_eq!(current.atlas, material.atlas);
        let disabled = WaterSettings {
            refract: false,
            caustics: true,
            waves: false,
            foam: false,
            coastal_waves: true,
            absorption_enabled: false,
            ..changed
        };
        assert_eq!(disabled.uniform().absorption, Vec3::ZERO);
        let surface = disabled.uniform();
        assert_eq!(surface.optics.x, 0.);
        assert!(surface.optics.z > 0.);
        assert!(surface.waves.iter().all(|wave| wave.w == 0.));
        assert_eq!(surface.foam.y, 0.);
        assert_eq!(surface.coast.y, disabled.coast_strength);
        let hidden = WaterSettings {
            floor_visible: false,
            refract: true,
            ..disabled
        }
        .uniform();
        assert_eq!(hidden.floor_visibility, 0.);
        assert_eq!(hidden.optics.x, 0.);
        assert_eq!(hidden.optics.z, 0.);
    }

    #[test]
    fn depth_is_clamped_and_independent_of_the_mask() {
        let wet = Tile {
            terrain: Terrain::ShallowWater,
            elevation: 0.4,
            feature: None,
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
        assert!(
            water_image(
                &generate(&settings, 0, 0).unwrap(),
                0.,
                |_, _| unreachable!()
            )
            .is_none()
        );
    }

    fn pixel(image: &Image, x: i32, y: i32) -> &[u8] {
        let offset = 4 * ((y + 1) * (SIDE + 2) + x + 1) as usize;
        &image.data.as_ref().unwrap()[offset..offset + 4]
    }

    #[test]
    fn cave_depth_ignores_surface_sea_level_and_joins_across_zero() {
        use crate::world::{Layer, generate_layer};
        for layer in [Layer::Iron, Layer::Gold] {
            let build = |x| {
                let (chunk, sample) = generate_layer(&default(), layer, x, -1).unwrap();
                let image = water_image(&chunk, 0., sample).unwrap();
                assert!(
                    image
                        .data
                        .as_ref()
                        .unwrap()
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[1] > 0)
                );
                image
            };
            let (west, east) = (build(-1), build(0));
            for y in -1..=SIDE {
                for x in [-1, 0] {
                    assert_eq!(pixel(&west, SIDE + x, y), pixel(&east, x, y));
                }
            }
        }
    }

    #[test]
    fn mask_matches_packed_visibility_and_water_fields_match_across_zero() {
        let settings = Settings {
            thresholds: [0.36, 0.55, 0.6, 0.8],
            ..default()
        };
        let build = |x, y| {
            let (chunk, neighbor) = crate::world::generate_with_neighbors(&settings, x, y).unwrap();
            let image = water_image(&chunk, settings.thresholds[1], neighbor).unwrap();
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
