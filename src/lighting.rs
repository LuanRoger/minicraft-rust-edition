mod clouds;
pub(crate) mod gi;
pub(crate) mod local;
#[cfg(feature = "debug-tools")]
pub(crate) use clouds::CloudView;
pub(crate) use clouds::Clouds;

use bevy::{
    asset::RenderAssetUsages,
    math::DVec3,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, Extent3d, TexelCopyBufferLayout, TextureDimension, TextureFormat,
        },
        renderer::RenderQueue,
        texture::GpuImage,
    },
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
};
use std::f64::consts::TAU;

pub(super) struct LightingPlugin;

impl Plugin for LightingPlugin {
    fn build(&self, app: &mut App) {
        let update = update_sky;
        #[cfg(feature = "debug-tools")]
        let update = update.after(bevy_egui::EguiPostUpdateSet::EndPass);
        app.init_resource::<WorldClock>()
            .init_resource::<Sky>()
            .init_resource::<Lighting>()
            .init_resource::<Clouds>()
            .add_systems(PostUpdate, update);
        if app.get_sub_app(RenderApp).is_some() {
            local::install(app);
            gi::install(app);
            crate::shaders::install_lighting(app);
            app.add_plugins(Material2dPlugin::<TerrainMaterial>::default())
                .add_systems(Startup, create_light_map);
            app.sub_app_mut(RenderApp)
                .add_systems(ExtractSchedule, extract_sky)
                .add_systems(Render, upload.in_set(RenderSystems::PrepareResources));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Resource)]
pub(crate) struct WorldClock {
    pub(crate) fraction: f64,
    pub(crate) day: u64,
    pub(crate) day_seconds: f64,
    pub(crate) speed: f64,
    pub(crate) paused: bool,
    pub(crate) orbit_azimuth: f64,
    pub(crate) orbit_tilt: f64,
    pub(crate) moon_offset_hours: f64,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self {
            fraction: 0.5,
            day: 0,
            day_seconds: 600.0,
            speed: 1.0,
            paused: false,
            orbit_azimuth: 0.0,
            orbit_tilt: 65.0,
            moon_offset_hours: 12.0,
        }
    }
}

fn wrap_day(fraction: f64) -> f64 {
    // For a tiny negative number, rem_euclid can round up to exactly 1.
    fraction.rem_euclid(1.0).fract()
}

impl WorldClock {
    #[cfg(any(test, feature = "debug-tools"))]
    pub(crate) fn seek(&mut self, hours: f64) {
        if hours.is_finite() {
            self.fraction = wrap_day(hours / 24.0);
        }
    }

    #[cfg(any(test, feature = "debug-tools"))]
    pub(crate) fn valid(&self) -> bool {
        (1.0..=86_400.0).contains(&self.day_seconds)
            && (0.0..=120.0).contains(&self.speed)
            && (0.0..=360.0).contains(&self.orbit_azimuth)
            && (1.0..=90.0).contains(&self.orbit_tilt)
            && (0.0..=24.0).contains(&self.moon_offset_hours)
    }

    fn advance(&mut self, delta_seconds: f64) {
        if self.paused || self.day_seconds <= 0.0 || !self.day_seconds.is_finite() {
            return;
        }
        let next = self.fraction + delta_seconds * self.speed / self.day_seconds;
        if next.is_finite() && next >= self.fraction {
            self.day = self.day.saturating_add(next.floor() as u64);
            self.fraction = wrap_day(next);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CelestialLight {
    /// Unit direction from the surface toward the light, with physical Z up.
    pub(crate) direction: Vec3,
    pub(crate) color: Vec3,
    pub(crate) intensity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub(crate) struct Sky {
    pub(crate) sun: CelestialLight,
    pub(crate) moon: CelestialLight,
    pub(crate) ambient: Vec3,
    pub(crate) horizon: Vec3,
    pub(crate) zenith: Vec3,
    pub(crate) exposure: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Self::evaluate(&WorldClock::default())
    }
}

impl Sky {
    fn evaluate(clock: &WorldClock) -> Self {
        let azimuth = clock.orbit_azimuth.to_radians();
        let (sin_tilt, cos_tilt) = clock.orbit_tilt.to_radians().sin_cos();
        let east = DVec3::new(azimuth.cos(), azimuth.sin(), 0.0);
        let north = DVec3::new(-east.y, east.x, 0.0);
        let tilted = north * cos_tilt + DVec3::Z * sin_tilt;
        let direction = |fraction: f64| {
            let (sin, cos) = (TAU * (fraction - 0.25)).sin_cos();
            (east * cos + tilted * sin).as_vec3()
        };
        let sun = direction(clock.fraction);
        let moon = direction(wrap_day(clock.fraction + clock.moon_offset_hours / 24.0));
        let height = sun.z;
        let daylight = smoothstep(-0.12, 0.35, height);
        let warmth = smoothstep(-0.24, -0.04, height) * (1.0 - smoothstep(0.0, 0.35, height));
        let lunar_altitude = smoothstep(0.0, 0.75, moon.z);
        // Both direct sources are gated at the horizon. Keep twilight
        // readable with cooler morning fill and a warmer evening sky.
        let evening = (0.5 - 0.5 * (TAU * (clock.fraction - 0.25)).cos()) as f32;
        let twilight = Vec3::new(0.23, 0.26, 0.34).lerp(Vec3::new(0.40, 0.235, 0.18), evening);
        let noon_fill = 1.0 - 0.65 * 65_f32.to_radians().sin();
        Self {
            sun: CelestialLight {
                direction: sun,
                color: Vec3::new(1.0, 0.46, 0.24).lerp(Vec3::ONE, smoothstep(0.0, 0.5, height)),
                intensity: 0.65 * smoothstep(0.0, 0.15, height),
            },
            moon: CelestialLight {
                direction: moon,
                color: Vec3::new(0.58, 0.68, 0.88).lerp(Vec3::new(0.70, 0.80, 1.0), lunar_altitude),
                intensity: 0.09 * smoothstep(0.0, 0.18, moon.z) * (1.0 - daylight),
            },
            // Default noon ambient + direct on a flat surface is about 1.0.
            ambient: Vec3::new(0.11, 0.13, 0.18)
                .lerp(Vec3::splat(noon_fill), daylight)
                .lerp(twilight, warmth),
            horizon: Vec3::new(0.055, 0.075, 0.13)
                .lerp(Vec3::new(0.52, 0.70, 0.86), daylight)
                .lerp(Vec3::new(0.78, 0.29, 0.13), warmth),
            zenith: Vec3::new(0.014, 0.024, 0.061).lerp(Vec3::new(0.34, 0.59, 0.79), daylight),
            exposure: 1.08 - 0.08 * daylight,
        }
    }
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn update_sky(
    time: Res<Time<Virtual>>,
    mut clock: ResMut<WorldClock>,
    mut sky: ResMut<Sky>,
    mut clouds: ResMut<Clouds>,
) {
    let mut next = *clock;
    next.advance(time.delta_secs_f64());
    clock.set_if_neq(next);
    sky.set_if_neq(Sky::evaluate(&next));
    let mut next_clouds = *clouds;
    next_clouds.advance(time.delta_secs_f64());
    clouds.set_if_neq(next_clouds);
}

#[derive(Resource, Clone, Copy, PartialEq)]
pub(crate) struct Lighting {
    pub ambient: bool,
    pub directional: bool,
    pub slopes: bool,
    pub strength: f32,
    pub sprite_normals: bool,
    pub sprite_strength: f32,
    pub sprite_view: SpriteView,
    pub detail_limit: f32,
    pub detail_density: f32,
    pub night_sky: f32,
}

#[derive(Clone, Copy, Default, PartialEq)]
#[repr(u8)]
pub(crate) enum SpriteView {
    #[default]
    Lit,
    #[cfg(feature = "debug-tools")]
    Albedo,
    #[cfg(feature = "debug-tools")]
    Normals,
    #[cfg(feature = "debug-tools")]
    Height,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            ambient: true,
            directional: true,
            slopes: true,
            strength: 1.0,
            sprite_normals: true,
            sprite_strength: 0.35,
            sprite_view: SpriteView::Lit,
            detail_limit: 44.,
            detail_density: 1.,
            night_sky: 1.0,
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct TerrainMaterial {
    #[texture(0, dimension = "2d_array")]
    pub tileset: Handle<Image>,
    #[texture(1, sample_type = "u_int")]
    pub tile_data: Handle<Image>,
    #[texture(2, dimension = "2d_array")]
    pub relief: Handle<Image>,
    #[texture(7, filterable = false)]
    pub light: Handle<Image>,
    #[texture(8)]
    pub shadow: Option<Handle<Image>>,
    #[texture(9)]
    pub indirect: Option<Handle<Image>>,
}

impl Material2d for TerrainMaterial {
    fn fragment_shader() -> ShaderRef {
        crate::shaders::terrain()
    }
}

// A single, unfiltered float texture keeps all chunk bindings stable and
// avoids requiring fragment storage buffers. See lighting.wesl for the layout.
#[derive(Resource, Clone, Default)]
pub(crate) struct LightMap(pub Handle<Image>);

// RGBA32F row: sky 0..5, clouds 5..9, shadows 9, sky colors 10..12,
// local header and records, then GI mapping and options.
const LOCAL_HEADER: usize = 12;
const GI_MAPPING: usize = LOCAL_HEADER + local::TEXELS;
const LIGHT_TEXELS: usize = GI_MAPPING + 2;

#[test]
fn shader_matches_light_texture_layout() {
    let shader = include_str!("shaders/lighting.wesl");
    for (name, offset) in [
        ("LOCAL_HEADER", LOCAL_HEADER),
        ("LOCAL_STRIDE", local::STRIDE),
        ("GI_MAPPING", GI_MAPPING),
    ] {
        let declaration = format!("const {name}: i32 = {offset};");
        assert!(
            shader.lines().any(|line| line.trim() == declaration),
            "expected {declaration}"
        );
    }
}

fn create_light_map(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = Image::new_uninit(
        Extent3d {
            width: LIGHT_TEXELS as u32,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba32Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    commands.insert_resource(LightMap(images.add(image)));
}

fn extract_sky(
    mut commands: Commands,
    sky: Extract<Res<Sky>>,
    lighting: Extract<Res<Lighting>>,
    clouds: Extract<Res<Clouds>>,
    map: Extract<Res<LightMap>>,
    frame: Extract<Res<crate::rendering::reflection::Frame>>,
    (local, gi): (Extract<Res<local::Field>>, Extract<Res<gi::Frame>>),
) {
    commands.insert_resource(**sky);
    commands.insert_resource(**lighting);
    commands.insert_resource(**clouds);
    commands.insert_resource((**map).clone());
    commands.insert_resource(ShadowMapping(frame.shadows.binding()));
    commands.insert_resource((**local).clone());
    commands.insert_resource((**gi).clone());
}

#[derive(Resource)]
struct ShadowMapping(Vec4);

fn light_data(sky: &Sky, lighting: &Lighting) -> [Vec4; 5] {
    let ambient = if lighting.ambient {
        sky.ambient
    } else {
        Vec3::ZERO
    };
    let strength = if lighting.slopes {
        lighting.strength
    } else {
        0.0
    };
    let radiance = |light: CelestialLight| {
        let scale = if lighting.directional {
            light.intensity * sky.exposure
        } else {
            0.0
        };
        (light.color * scale).extend(0.0)
    };
    [
        (ambient * sky.exposure).extend(strength),
        sky.sun.direction.extend(0.0),
        radiance(sky.sun),
        sky.moon.direction.extend(0.0),
        radiance(sky.moon),
    ]
}

fn upload(
    sky: Res<Sky>,
    lighting: Res<Lighting>,
    (map, gi): (Res<LightMap>, Res<gi::Frame>),
    (clouds, shadow, local): (Res<Clouds>, Res<ShadowMapping>, Res<local::Field>),
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
    mut last: Local<Option<[Vec4; LIGHT_TEXELS]>>,
) {
    let Some(image) = images.get(&map.0) else {
        return;
    };
    let [a, b, c, d, e] = light_data(&sky, &lighting);
    let [plane, shape, attenuation] = clouds.texels();
    let sprites = Vec4::new(
        if lighting.sprite_normals {
            lighting.sprite_strength
        } else {
            0.
        },
        lighting.sprite_view as u8 as f32,
        lighting.detail_limit * lighting.detail_density,
        0.,
    );
    let daylight = smoothstep(-0.12, 0.35, sky.sun.direction.z);
    let sky_scale = sky.exposure * (lighting.night_sky + daylight * (1.0 - lighting.night_sky));
    let mut data = [Vec4::ZERO; LIGHT_TEXELS];
    data[..LOCAL_HEADER].copy_from_slice(&[
        a,
        b,
        c,
        d,
        e,
        plane,
        shape,
        attenuation,
        sprites,
        shadow.0,
        (sky.horizon * sky_scale).extend(local.view as f32),
        (sky.zenith * sky_scale).extend(0.0),
    ]);
    data[LOCAL_HEADER..GI_MAPPING].copy_from_slice(&local.data);
    data[GI_MAPPING..].copy_from_slice(&gi.mapping);
    if *last == Some(data) {
        return;
    }
    let bytes = data.map(|v| v.to_array().map(f32::to_ne_bytes));
    queue.write_texture(
        image.texture.as_image_copy(),
        bytes.as_flattened().as_flattened(),
        TexelCopyBufferLayout::default(),
        image.texture_descriptor.size,
    );
    *last = Some(data);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn diffuse_terms_switch_independently_and_preserve_noon() {
        let mut clock = WorldClock::default();
        let mut light = Lighting::default();
        let noon = light_data(&Sky::evaluate(&clock), &light);
        let flat = |p: [Vec4; 5]| {
            p[0].truncate() + p[2].truncate() * p[1].z.max(0.) + p[4].truncate() * p[3].z.max(0.)
        };
        assert!(flat(noon).abs_diff_eq(Vec3::ONE, 1e-6));
        clock.seek(0.);
        let sky = Sky::evaluate(&clock);
        let night = light_data(&sky, &light);
        assert!(flat(night).min_element() > 0.1 && flat(night).max_element() < 0.4);
        assert!(flat(night).z > flat(night).x);
        light.directional = false;
        light.slopes = false;
        let ambient = light_data(&sky, &light);
        assert_eq!(ambient[0].w, 0.);
        assert_eq!(flat(ambient), sky.ambient * sky.exposure);
        light.ambient = false;
        assert_eq!(flat(light_data(&sky, &light)), Vec3::ZERO);
        light.directional = true;
        assert!((flat(light_data(&sky, &light)) + flat(ambient)).abs_diff_eq(flat(night), 1e-6));
    }

    #[test]
    fn virtual_time_updates_the_shared_sky_through_midnight_and_pause() {
        let mut app = App::new();
        app.init_resource::<Time<Virtual>>()
            .add_plugins(LightingPlugin);
        let world = app.world_mut();
        world.resource_mut::<WorldClock>().seek(18.0);
        world
            .resource_mut::<Time<Virtual>>()
            .advance_by(Duration::from_secs(150));
        app.update();
        let world = app.world_mut();
        let mut clock = world.resource_mut::<WorldClock>();
        assert_eq!((clock.day, clock.fraction), (1, 0.0));
        clock.paused = true;
        clock.seek(-6.0);
        let cloud_plane = world.resource::<Clouds>().texels()[0];
        app.update();
        let clock = app.world().resource::<WorldClock>();
        assert_eq!((clock.day, clock.fraction), (1, 0.75));
        assert_eq!(*app.world().resource::<Sky>(), Sky::evaluate(clock));
        assert_ne!(app.world().resource::<Clouds>().texels()[0], cloud_plane);
        app.world_mut().resource_mut::<WorldClock>().paused = false;
        app.update();
        assert_eq!(app.world().resource::<WorldClock>().day, 2);
    }

    #[test]
    fn invalid_clock_edits_and_delta_do_not_advance_time() {
        let mut clock = WorldClock::default();
        assert!(clock.valid());
        clock.seek(f64::NAN);
        clock.advance(f64::INFINITY);
        assert_eq!(clock.fraction, 0.5);
        clock.day_seconds = 0.0;
        assert!(!clock.valid());
        clock.advance(600.0);
        assert_eq!(clock.fraction, 0.5);
    }

    #[test]
    fn light_curves_are_finite_and_continuous_with_normalized_directions() {
        let mut clock = WorldClock::default();
        let noon = Sky::evaluate(&clock);
        assert!((noon.sun.direction.z - 65_f32.to_radians().sin()).abs() < 1e-6);
        let flat = noon.ambient + noon.sun.color * noon.sun.intensity * noon.sun.direction.z;
        assert!(flat.abs_diff_eq(Vec3::ONE, 0.002));
        for hour in [0.0, 6.0, 12.0, 18.0, 24.0] {
            clock.seek(hour - 0.0001);
            let before = Sky::evaluate(&clock);
            clock.seek(hour + 0.0001);
            let after = Sky::evaluate(&clock);
            for (a, b) in [(before.sun, after.sun), (before.moon, after.moon)] {
                assert!((a.direction.length() - 1.0).abs() < 1e-6);
                assert!(a.direction.abs_diff_eq(b.direction, 0.001));
                assert!(a.color.abs_diff_eq(b.color, 0.001));
                assert!((a.intensity - b.intensity).abs() < 0.001);
                assert!(a.intensity >= 0.0);
                if a.direction.z <= 0.0 {
                    assert_eq!(a.intensity, 0.0);
                }
            }
            assert!(before.ambient.abs_diff_eq(after.ambient, 0.001));
            assert!(before.horizon.abs_diff_eq(after.horizon, 0.001));
            assert!(before.zenith.abs_diff_eq(after.zenith, 0.001));
            assert!((before.exposure - after.exposure).abs() < 0.001);
        }
    }
}
