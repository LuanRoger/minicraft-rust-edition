mod clouds;
mod moisture;
pub(crate) mod weather;
pub(crate) use weather::Weather;
pub(crate) mod gi;
pub(crate) mod local;
#[cfg(feature = "debug-tools")]
pub(crate) use clouds::CloudView;
pub(crate) use clouds::Clouds;

use crate::save::ClockSave;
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
        view::{ColorGrading, Tonemapping},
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
            .init_resource::<Weather>()
            .add_systems(PostUpdate, update);
        if app.get_sub_app(RenderApp).is_some() {
            local::install(app);
            gi::install(app);
            crate::shaders::install_lighting(app);
            app.add_plugins(Material2dPlugin::<TerrainMaterial>::default())
                .add_systems(PostUpdate, grade.after(update_sky))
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
            day_seconds: 840.0,
            speed: 1.0,
            paused: false,
            orbit_azimuth: 52.0,
            orbit_tilt: 52.0,
            moon_offset_hours: 12.0,
        }
    }
}

fn wrap_day(fraction: f64) -> f64 {
    // For a tiny negative number, rem_euclid can round up to exactly 1.
    fraction.rem_euclid(1.0).fract()
}

impl WorldClock {
    pub(crate) fn save_state(&self) -> ClockSave {
        ClockSave {
            fraction: self.fraction,
            day: self.day,
            day_seconds: self.day_seconds,
            speed: self.speed,
            orbit_azimuth: self.orbit_azimuth,
            orbit_tilt: self.orbit_tilt,
            moon_offset_hours: self.moon_offset_hours,
        }
    }

    pub(crate) fn restore_state(&mut self, save: &ClockSave) {
        self.fraction = save.fraction;
        self.day = save.day;
        self.day_seconds = save.day_seconds;
        self.speed = save.speed;
        self.orbit_azimuth = save.orbit_azimuth;
        self.orbit_tilt = save.orbit_tilt;
        self.moon_offset_hours = save.moon_offset_hours;
        self.paused = false;
    }

    pub(crate) fn validate_save(save: &ClockSave) -> Result<(), String> {
        if !(0.0..1.0).contains(&save.fraction)
            || !(1.0..=86_400.0).contains(&save.day_seconds)
            || !(0.0..=120.0).contains(&save.speed)
            || !(0.0..=360.0).contains(&save.orbit_azimuth)
            || !(1.0..=90.0).contains(&save.orbit_tilt)
            || !(0.0..=24.0).contains(&save.moon_offset_hours)
        {
            return Err("invalid world clock".into());
        }
        Ok(())
    }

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
    pub(crate) layer: crate::world::Layer,
    pub(crate) sun: CelestialLight,
    pub(crate) moon: CelestialLight,
    pub(crate) ambient: Vec3,
    pub(crate) horizon: Vec3,
    pub(crate) zenith: Vec3,
    pub(crate) stops: f32,
    saturation: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Self::evaluate(&WorldClock::default())
    }
}

impl Sky {
    pub(crate) fn evaluate(clock: &WorldClock) -> Self {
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
        let daylight = smoothstep(-0.035, 0.52, height);
        let twilight = smoothstep(-0.26, 0.0, height);
        let lunar_altitude = smoothstep(0.0, 0.75, moon.z);
        let evening = smoothstep(-0.18, 0.18, -sun.dot(east.as_vec3()));
        let horizon = Vec3::new(0.21, 0.18, 0.40).lerp(Vec3::new(0.34, 0.115, 0.29), evening);
        let warm = Vec3::new(1., 0.54, 0.26).lerp(Vec3::new(1., 0.36, 0.085), evening);
        Self {
            layer: crate::world::Layer::Surface,
            sun: CelestialLight {
                direction: sun,
                color: warm.lerp(Vec3::new(1., 0.78, 0.43), daylight),
                intensity: (4.25 - 2.63 * daylight) * smoothstep(0.0, 0.13, height),
            },
            moon: CelestialLight {
                direction: moon,
                color: Vec3::new(0.55, 0.58, 0.89).lerp(Vec3::new(0.27, 0.48, 1.0), lunar_altitude),
                intensity: 0.29 * smoothstep(0.0, 0.18, moon.z) * (1.0 - daylight),
            },
            // Skylight remains cool in the umbra. Put warmth in the direct term.
            ambient: Vec3::new(0.028, 0.039, 0.155)
                .lerp(horizon, twilight)
                .lerp(Vec3::new(0.075, 0.183, 0.35), daylight),
            horizon: Vec3::new(0.051, 0.081, 0.175)
                .lerp(warm, twilight)
                .lerp(Vec3::new(0.52, 0.70, 0.86), daylight),
            zenith: Vec3::new(0.014, 0.024, 0.061).lerp(Vec3::new(0.34, 0.59, 0.79), daylight),
            stops: (0.43 - twilight * 0.23) * (1. - daylight),
            saturation: 0.76 + 0.19 * twilight + 0.08 * daylight,
        }
    }
}

fn grade(
    sky: Res<Sky>,
    light: Res<Lighting>,
    mut camera: Single<
        (&mut ColorGrading, &mut Tonemapping),
        With<crate::rendering::TerrainCamera>,
    >,
) {
    let (grading, tone) = &mut *camera;
    let mut next = ColorGrading::default();
    if light.grading {
        next.global.exposure = sky.stops;
        next.global.post_saturation = sky.saturation;
    }
    grading.set_if_neq(next);
    tone.set_if_neq(light.tonemapping);
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn update_sky(
    time: Res<Time<Virtual>>,
    game: Option<Res<crate::player::gameplay::Game>>,
    stream: Option<Res<crate::Stream>>,
    mut clock: ResMut<WorldClock>,
    mut sky: ResMut<Sky>,
    mut clouds: ResMut<Clouds>,
    mut weather: ResMut<Weather>,
) {
    let mut next = *clock;
    let modal = game.is_some_and(|game| game.modal());
    if !modal {
        next.advance(time.delta_secs_f64());
    }
    clock.set_if_neq(next);
    let mut atmosphere = Sky::evaluate(&next);
    let mut next_clouds = *clouds;
    if !modal {
        weather.advance(time.delta(), &mut next_clouds, atmosphere.sun.direction.z);
    } else {
        weather.steps = 0;
    }
    weather.apply(&mut atmosphere);
    use crate::world::Layer;
    atmosphere.layer = stream.map_or(Layer::Surface, |s| s.layer);
    if atmosphere.layer.underground() {
        atmosphere.sun.direction = Vec3::NEG_Z;
        atmosphere.moon.direction = Vec3::NEG_Z;
        atmosphere.sun.intensity = 0.;
        atmosphere.moon.intensity = 0.;
        atmosphere.ambient = match atmosphere.layer {
            Layer::Iron => Vec3::new(0.23, 0.32, 0.48),
            Layer::Gold => Vec3::new(0.18, 0.32, 0.35),
            Layer::Lava => Vec3::new(0.33, 0.22, 0.34),
            _ => Vec3::new(0.28, 0.20, 0.44),
        };
        atmosphere.horizon = atmosphere.ambient * 0.23;
        atmosphere.zenith = atmosphere.ambient * 0.06;
        atmosphere.ambient *= 0.12;
        atmosphere.stops = 0.22;
        atmosphere.saturation = 1.02;
    }
    sky.set_if_neq(atmosphere);
    clouds.set_if_neq(next_clouds);
}

#[derive(Resource, Clone, Copy, PartialEq)]
pub(crate) struct Lighting {
    #[cfg(feature = "debug-tools")]
    pub hdr_view: HdrView,
    pub grading: bool,
    pub tonemapping: Tonemapping,
    pub bands: bool,
    pub ambient: bool,
    pub directional: bool,
    pub slopes: bool,
    pub strength: f32,
    pub sprite_normals: bool,
    pub cloud_shadows: bool,
    pub mist: bool,
    pub scattering: bool,
    pub sprite_strength: f32,
    pub sprite_view: SpriteView,
    pub variation: bool,
    pub details: bool,
    pub detail_limit: f32,
    pub detail_density: f32,
    pub night_sky: f32,
}

#[cfg(feature = "debug-tools")]
#[derive(Clone, Copy, Default, PartialEq)]
#[repr(u32)]
pub(crate) enum HdrView {
    #[default]
    Off,
    Split,
    Luminance,
    Bloom,
    Clipping,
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
    #[cfg(feature = "debug-tools")]
    Moisture = 5,
    #[cfg(feature = "debug-tools")]
    Pools,
    #[cfg(feature = "debug-tools")]
    Receivers,
    #[cfg(feature = "debug-tools")]
    Ripples,
    #[cfg(feature = "debug-tools")]
    Mist,
    #[cfg(feature = "debug-tools")]
    Visibility,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            #[cfg(feature = "debug-tools")]
            hdr_view: HdrView::Off,
            grading: true,
            tonemapping: Tonemapping::Linear,
            bands: false,
            ambient: true,
            directional: true,
            slopes: true,
            strength: 1.65,
            sprite_normals: true,
            cloud_shadows: true,
            mist: true,
            scattering: true,
            sprite_strength: 1.,
            sprite_view: SpriteView::Lit,
            variation: true,
            details: true,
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

// All three receivers must follow the same shadow and indirect target resizes.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct LightingTargets<'w> {
    pub images: ResMut<'w, Assets<Image>>,
    pub terrain: ResMut<'w, Assets<TerrainMaterial>>,
    pub water: ResMut<'w, Assets<crate::rendering::WaterMaterial>>,
    pub players: ResMut<'w, Assets<crate::player::PlayerMaterial>>,
}

// RGBA32F row: sky 0..5, clouds 5..9, shadows 9, sky colors 10..12,
// local records, GI, wind/waves, moisture profiles and atmosphere.
const LOCAL_HEADER: usize = 12;
const GI_MAPPING: usize = LOCAL_HEADER + local::TEXELS;
const WIND: usize = GI_MAPPING + 2;
const SOIL: usize = WIND + 5;
const AIR: usize = SOIL + 1 + moisture::PROFILES;
const WAKES: usize = AIR + 2;
const CONTACT: usize = WAKES + 4;
const ENVIRONMENT: usize = CONTACT + 1;
const SKY_PLANES: usize = ENVIRONMENT + 1;
const LIGHT_TEXELS: usize = SKY_PLANES + 1;

#[test]
fn shader_matches_light_texture_layout() {
    let shader = include_str!("shaders/lighting.wesl");
    for (name, offset) in [
        ("LOCAL_HEADER", LOCAL_HEADER),
        ("LOCAL_STRIDE", local::STRIDE),
        ("GI_MAPPING", GI_MAPPING),
        ("WIND", WIND),
        ("SOIL", SOIL),
        ("AIR", AIR),
        ("WAKES", WAKES),
        ("CONTACT", CONTACT),
        ("ENVIRONMENT", ENVIRONMENT),
        ("SKY_PLANES", SKY_PLANES),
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

#[derive(bevy::ecs::system::SystemParam)]
struct Atmosphere<'w> {
    sky: Res<'w, Sky>,
    lighting: Res<'w, Lighting>,
    clouds: Res<'w, Clouds>,
    weather: Res<'w, Weather>,
    time: Res<'w, Time<Virtual>>,
}

fn extract_sky(
    game: Extract<Option<Res<crate::player::gameplay::Game>>>,
    cameras: Extract<Query<&Transform, With<crate::rendering::TerrainCamera>>>,
    mut commands: Commands,
    environment: Extract<Atmosphere>,
    (map, frame): (
        Extract<Res<LightMap>>,
        Extract<Res<crate::rendering::reflection::Frame>>,
    ),
    (local, gi): (Extract<Res<local::Field>>, Extract<Res<gi::Frame>>),
) {
    let Atmosphere {
        sky,
        lighting,
        clouds,
        weather,
        time,
    } = &*environment;
    commands.insert_resource(**sky);
    commands.insert_resource(**lighting);
    let (mut visible_clouds, mut conditions) = sky.visible_weather(**clouds, **weather);
    if !sky.layer.underground() {
        visible_clouds.enabled &= lighting.cloud_shadows;
        conditions.mist = lighting.mist;
        conditions.scattering = lighting.scattering;
    }
    commands.insert_resource(visible_clouds);
    commands.insert_resource(conditions);
    commands.insert_resource((**map).clone());
    let contact = game
        .as_ref()
        .map_or(Vec4::ZERO, |g| g.fx.contact(clouds.origin));
    let parallax = if sky.layer == crate::world::Layer::Sky {
        let camera = cameras.single().map_or(Vec2::ZERO, |t| t.translation.xy());
        clouds.sky_planes(camera)
    } else {
        Vec4::ZERO
    };
    let seconds = match sky.layer {
        // Whole periods of both the thermal field and eight-frame artwork.
        crate::world::Layer::Lava => (time.elapsed_secs_f64() % 128.) as f32,
        crate::world::Layer::Dungeon => time.elapsed_secs_wrapped(),
        _ => 0.,
    };
    commands.insert_resource(ShadowMapping {
        shadows: frame.shadows.binding(),
        waves: frame.waves(),
        wakes: frame.wakes(),
        contact,
        environment: Vec4::new(0., 0., seconds, sky.layer as u8 as f32),
        parallax,
    });
    commands.insert_resource((**local).clone());
    commands.insert_resource((**gi).clone());
}

#[derive(Resource)]
struct ShadowMapping {
    shadows: Vec4,
    waves: [Vec4; 3],
    wakes: [Vec4; 4],
    contact: Vec4,
    environment: Vec4,
    parallax: Vec4,
}

impl Sky {
    fn visible_weather(self, mut clouds: Clouds, mut weather: Weather) -> (Clouds, Weather) {
        if self.layer.underground() {
            clouds.enabled = false;
            weather.current.rain = 0.;
            weather.current.wind = 0.;
            weather.sway = false;
            weather.wave_wind = false;
            weather.moisture = false;
            weather.pools = false;
            weather.mist = false;
            weather.scattering = false;
        }
        (clouds, weather)
    }
}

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
            light.intensity
        } else {
            0.0
        };
        (light.color * scale).extend(0.0)
    };
    [
        ambient.extend(strength),
        sky.sun.direction.extend(0.0),
        radiance(sky.sun),
        sky.moon.direction.extend(0.0),
        radiance(sky.moon),
    ]
}

fn upload(
    (sky, weather): (Res<Sky>, Res<Weather>),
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
    let [plane, shape, mut attenuation] = clouds.texels();
    attenuation.w = f32::from(lighting.bands);
    let sprites = Vec4::new(
        if lighting.sprite_normals {
            lighting.sprite_strength
        } else {
            0.
        },
        lighting.sprite_view as u8 as f32,
        lighting.detail_limit * lighting.detail_density * f32::from(lighting.details),
        0.,
    );
    let daylight = smoothstep(-0.12, 0.35, sky.sun.direction.z);
    let sky_scale = lighting.night_sky + daylight * (1.0 - lighting.night_sky);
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
        shadow.shadows,
        (sky.horizon * sky_scale).extend(local.view as f32),
        (sky.zenith * sky_scale).extend(0.0),
    ]);
    data[LOCAL_HEADER..GI_MAPPING].copy_from_slice(&local.data);
    data[GI_MAPPING..WIND].copy_from_slice(&gi.mapping);
    data[WIND] = if weather.sway {
        clouds.gust()
    } else {
        Vec4::ZERO
    };
    data[WIND + 1] = Vec4::new(
        weather.current.rain,
        weather.current.humidity,
        weather.current.wind,
        f32::from(weather.wave_wind),
    );
    data[WIND + 2..SOIL].copy_from_slice(&shadow.waves);
    data[WAKES..CONTACT].copy_from_slice(&shadow.wakes);
    data[CONTACT] = shadow.contact;
    data[ENVIRONMENT] = shadow.environment;
    data[SKY_PLANES] = shadow.parallax;
    let soil = weather.soil.texels();
    let wet = soil.iter().any(|profile| profile.max_element() > 0.001);
    // Ground color noise: 32-pixel cells, same 4096-cell lattice as clouds.
    let ground = clouds.origin.rem_euclid(IVec2::splat(32 * 4096)).as_vec2();
    data[SOIL] = Vec4::new(
        f32::from(wet && weather.moisture),
        f32::from(wet && weather.pools),
        ground.x,
        ground.y,
    );
    data[SOIL + 1..AIR].copy_from_slice(&soil);
    data[AIR] = Vec4::new(
        weather.mist_depth(&sky),
        f32::from(lighting.directional && weather.shafts(&sky)),
        f32::from(lighting.grading),
        f32::from(lighting.variation),
    );
    // Caustics repeat after 15×256×5 px (second octave 9/5).
    let origin = clouds
        .origin
        .rem_euclid(IVec2::splat(15 * 256 * 5))
        .as_vec2();
    data[AIR + 1] = (clouds.mist_offset(), origin).into();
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
    fn rising_and_setting_have_distinct_color_at_equal_elevation() {
        let mut clock = WorldClock::default();
        clock.seek(6.65);
        let rising = Sky::evaluate(&clock);
        clock.seek(17.35);
        let setting = Sky::evaluate(&clock);
        assert!((rising.sun.direction.z - setting.sun.direction.z).abs() < 1e-6);
        assert!(rising.ambient.z > setting.ambient.z);
        assert!(rising.sun.color.y > setting.sun.color.y);
        assert_eq!(rising.stops, setting.stops);
        for minute in 0..1440 {
            clock.seek(minute as f64 / 60.);
            let sky = Sky::evaluate(&clock);
            assert!((0.0..=0.43).contains(&sky.stops));
            assert!(sky.ambient.min_element() > 0.);
            if sky.sun.direction.z <= 0. {
                assert_eq!(sky.sun.intensity, 0.);
            }
        }
    }

    #[test]
    fn storm_and_daylight_stay_outside_and_return_after_ascent() {
        use crate::world::Layer;
        let mut app = App::new();
        app.init_resource::<Time<Virtual>>()
            .init_resource::<crate::Stream>()
            .add_plugins(LightingPlugin);
        let world = app.world_mut();
        world.resource_mut::<Weather>().current.rain = 1.;
        world.resource_mut::<WorldClock>().seek(12.);
        for layer in [
            Layer::Iron,
            Layer::Gold,
            Layer::Lava,
            Layer::Dungeon,
            Layer::Sky,
            Layer::Surface,
        ] {
            world.resource_mut::<crate::Stream>().layer = layer;
            world.run_schedule(PostUpdate);
            let sky = world.resource::<Sky>();
            let (clouds, weather) =
                sky.visible_weather(*world.resource::<Clouds>(), *world.resource::<Weather>());
            if layer.underground() {
                assert_eq!(sky.sun.intensity + sky.moon.intensity, 0.);
                assert!(!clouds.enabled && !weather.moisture && !weather.pools);
                assert_eq!(weather.current.rain + weather.mist_depth(sky), 0.);
            } else {
                assert!(sky.sun.intensity > 0.);
                assert_eq!(weather.current.rain, 1.);
            }
        }
    }

    #[test]
    fn diffuse_terms_switch_independently_with_warm_day_and_cool_night() {
        let mut clock = WorldClock::default();
        let mut light = Lighting::default();
        let noon = light_data(&Sky::evaluate(&clock), &light);
        let flat = |p: [Vec4; 5]| {
            p[0].truncate() + p[2].truncate() * p[1].z.max(0.) + p[4].truncate() * p[3].z.max(0.)
        };
        assert!(flat(noon).x > flat(noon).y && flat(noon).y > flat(noon).z);
        assert!(noon[0].z > noon[0].x && noon[0].y < flat(noon).y * 0.3);
        clock.seek(0.);
        let sky = Sky::evaluate(&clock);
        let night = light_data(&sky, &light);
        assert!(flat(night).min_element() > 0.07 && flat(night).max_element() < 0.4);
        assert!(flat(night).z > flat(night).x);
        light.directional = false;
        light.slopes = false;
        let ambient = light_data(&sky, &light);
        assert_eq!(ambient[0].w, 0.);
        assert_eq!(flat(ambient), sky.ambient);
        light.ambient = false;
        assert_eq!(flat(light_data(&sky, &light)), Vec3::ZERO);
        light.directional = true;
        assert!((flat(light_data(&sky, &light)) + flat(ambient)).abs_diff_eq(flat(night), 1e-6));
    }

    #[test]
    fn virtual_time_updates_the_shared_sky_through_midnight_and_pause() {
        let mut app = App::new();
        app.init_resource::<Time<Virtual>>()
            .init_resource::<Weather>()
            .add_plugins(LightingPlugin);
        let world = app.world_mut();
        world.resource_mut::<WorldClock>().seek(18.0);
        world
            .resource_mut::<Time<Virtual>>()
            .advance_by(Duration::from_secs(210));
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
        assert!((noon.sun.direction.z - (clock.orbit_tilt as f32).to_radians().sin()).abs() < 1e-6);
        assert!(noon.sun.direction.x < 0. && noon.sun.direction.y > 0.);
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
            assert!((before.stops - after.stops).abs() < 0.001);
        }
    }
}
