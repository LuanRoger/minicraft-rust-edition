mod gpu;
pub(crate) mod shadows;

use super::{
    TerrainCamera, WaterMaterial, WaterSettings,
    presentation::{FLOOR_PADDING, FloorTarget},
};
use crate::{
    lighting::{Lighting, Sky},
    streaming::RADIUS,
    world::{Chunk, Plant, SIDE, Terrain},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_resource::{
            Extent3d, ShaderType, TextureDimension, TextureFormat, TextureUsages, WgpuFeatures,
        },
        renderer::RenderDevice,
    },
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Mode {
    #[cfg(any(test, feature = "debug-tools"))]
    Off = 0,
    Environment = 1,
    Hardware = 2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub mode: Mode,
    pub distance: f32,
    pub angle: f32,
    pub elevation: f32,
    pub strength: f32,
    pub preview: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: Mode::Environment,
            distance: 16.,
            angle: 90.,
            elevation: 20.,
            strength: 0.8,
            preview: 0,
        }
    }
}

impl Options {
    pub fn effective(self, supported: bool) -> Mode {
        if self.mode == Mode::Hardware && !supported {
            Mode::Environment
        } else {
            self.mode
        }
    }

    pub(super) fn incident(self) -> Vec4 {
        let (sin, cos) = self.elevation.to_radians().sin_cos();
        (Vec2::from_angle(self.angle.to_radians()) * cos)
            .extend(-sin)
            .extend(self.distance * 16.)
    }

    pub(super) fn uniform(self) -> Vec3 {
        Vec3::new(self.mode as u32 as f32, self.preview as f32, self.strength)
    }
}

const SPAN: i32 = 2 * RADIUS + 1;
// Match REFLECTION_CELL_SIZE in waves.wesl.
const CELL_SIZE: u32 = 2;
const WORDS: usize = (SIDE * SIDE / 32) as usize;
// The shader uses a fixed row stride and a 16-pixel tile.
const _: () = assert!(SPAN * SIDE == 320 && SIDE == 64 && super::TILE_SIZE == 16);

// Mask layer and low three bits of the instance index. Banks only reflect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Kind {
    Tree,
    Birch,
    Spruce,
    Cactus,
    Fern,
    Rock,
    Ridge,
    Bank,
}

#[derive(Component)]
pub struct Shore {
    chunk: IVec2,
    objects: Vec<Proxy>,
    wet: [u32; WORDS],
}

impl Shore {
    pub fn new(data: &Chunk, chunk: IVec2) -> Self {
        let mut shore = Self {
            chunk,
            objects: Vec::new(),
            wet: [0; WORDS],
        };
        for y in 0..SIDE {
            for x in 0..SIDE {
                let tile = data.tile(x, y);
                let adjacent = |test: fn(Terrain) -> bool| {
                    [(-1, 0), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .any(|(dx, dy)| test(data.tile(x + dx, y + dy).terrain))
                };
                let mut edges = 0;
                let kind = match tile.terrain {
                    Terrain::ShallowWater | Terrain::DeepWater => {
                        let bit = (y * SIDE + x) as usize;
                        shore.wet[bit / 32] |= 1 << (bit % 32);
                        continue;
                    }
                    _ if tile.plant == Some(Plant::Oak) => Kind::Tree,
                    _ if tile.plant == Some(Plant::Spruce) => Kind::Spruce,
                    _ if tile.plant == Some(Plant::Birch) => Kind::Birch,
                    _ if tile.plant == Some(Plant::Cactus) => Kind::Cactus,
                    _ if tile.plant == Some(Plant::Fern) => Kind::Fern,
                    Terrain::Rock => {
                        for (i, (dx, dy)) in
                            [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().enumerate()
                        {
                            if data.tile(x + dx, y + dy).terrain != Terrain::Rock {
                                edges |= 1 << i;
                            }
                        }
                        match edges {
                            0 => continue,
                            15 => Kind::Rock,
                            _ => Kind::Ridge,
                        }
                    }
                    _ if adjacent(|t| matches!(t, Terrain::ShallowWater | Terrain::DeepWater)) => {
                        Kind::Bank
                    }
                    _ => continue,
                };
                shore.objects.push(Proxy {
                    tile: chunk * SIDE + IVec2::new(x, y),
                    kind,
                    edges,
                });
            }
        }
        shore
    }
}

#[derive(Resource, Default, Clone)]
pub struct Frame {
    pub(super) target: Option<Handle<Image>>,
    size: UVec2,
    scene: Arc<Scene>,
    params: Params,
    pub supported: bool,
    pub(crate) shadows: shadows::Frame,
}

impl Frame {
    #[cfg(feature = "debug-tools")]
    pub fn count(&self) -> usize {
        self.scene.objects.len()
    }
    #[cfg(feature = "debug-tools")]
    pub fn shadow_stats(&self) -> String {
        let frame = &self.shadows;
        if frame.target.is_none() {
            return "Shadows disabled".into();
        }
        let params = &frame.params;
        let origin = params.origin_size.xy();
        let end = origin + frame.size.as_ivec2() * params.settings.x as i32;
        let mut visible = 0;
        let mut total = 0;
        let mut instances = 0;
        let hardware = frame.mode.hardware();
        let tracing = hardware || self.target.is_some();
        for proxy in &self.scene.objects {
            if proxy.kind == Kind::Fern
                && matches!(frame.mode, shadows::Mode::Hardware | shadows::Mode::Capsule)
            {
                continue;
            }
            if proxy.kind != Kind::Bank {
                total += 1;
                let p = proxy.tile * 16;
                visible += i32::from((p + 16).cmpgt(origin).all() && p.cmplt(end).all());
                if hardware {
                    instances += 1;
                    if frame.mode == shadows::Mode::Volume
                        || (frame.mode == shadows::Mode::Billboard && proxy.kind == Kind::Ridge)
                    {
                        continue;
                    }
                }
            }
            instances += i32::from(tracing && proxy.kind != Kind::Fern);
        }
        let pixels = frame.size.element_product();
        let rays = if hardware {
            pixels
                * (u32::from(params.sun.w > 0.)
                    + u32::from(params.moon.w > 0.)
                    + u32::from(frame.view == 10))
        } else {
            0
        };
        let meshes = if tracing { 9 } else { 0 };
        let triangles = if tracing {
            28 + shadows::assets::VOLUMES
                .iter()
                .map(|v| v.len() / 36)
                .sum::<usize>()
        } else {
            0
        };
        let draws = u32::from(frame.mode != shadows::Mode::Hardware);
        format!(
            "{visible} visible · {} offscreen · {draws} draws · {rays} shadow rays\n{} × {} · ~{} KiB field, masks and raster instances (excludes AS)\n{meshes} unique meshes / BLAS · {triangles} unique triangles · {instances} TLAS instances",
            total - visible,
            frame.size.x,
            frame.size.y,
            (pixels * 4 + 1792 + total as u32 * 16 * draws) / 1024
        )
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Frame>()
        .init_resource::<shadows::Settings>()
        .add_systems(Startup, configure)
        .add_systems(PostUpdate, update.after(crate::lighting::update_sky));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(ExtractSchedule, extract).add_systems(
            Render,
            gpu::dispatch.in_set(RenderSystems::PrepareBindGroups),
        );
    }
}

fn configure(device: Res<RenderDevice>, mut frame: ResMut<Frame>) {
    frame.supported = device
        .features()
        .contains(WgpuFeatures::EXPERIMENTAL_RAY_QUERY);
    info!(
        "Water reflections: Environment, device ray query: {}",
        frame.supported
    );
}

#[derive(Default)]
struct Region {
    entities: Vec<Entity>,
    center: IVec2,
}

#[derive(bevy::ecs::system::SystemParam)]
struct SceneInputs<'w> {
    water: Res<'w, WaterSettings>,
    time: Res<'w, Time>,
    floor: Res<'w, FloorTarget>,
    shadows: Option<Res<'w, shadows::Settings>>,
    sky: Option<Res<'w, Sky>>,
    lighting: Option<Res<'w, Lighting>>,
}

fn update(
    mut frame: ResMut<Frame>,
    inputs: SceneInputs,
    camera: Single<&Transform, With<TerrainCamera>>,
    chunks: Query<(Entity, Ref<Shore>)>,
    mut region: Local<Region>,
    mut images: ResMut<Assets<Image>>,
    (mut materials, mut ground): (
        ResMut<Assets<WaterMaterial>>,
        Option<ResMut<Assets<crate::lighting::TerrainMaterial>>>,
    ),
) {
    let SceneInputs {
        water: settings,
        time,
        floor,
        shadows,
        sky,
        lighting,
    } = inputs;
    let options = settings.reflections;
    let hardware = options.effective(frame.supported) == Mode::Hardware;
    let view = floor.size.saturating_sub(UVec2::splat(FLOOR_PADDING * 2));
    let camera = camera.translation.truncate().as_ivec2();
    let supported = frame.supported;
    if let (Some(shadows), Some(sky), Some(lighting)) = (shadows, sky, lighting)
        && frame.shadows.update(
            &mut images,
            *shadows,
            supported,
            (&sky, lighting.directional),
            (view, camera),
        )
    {
        for (_, material) in materials.iter_mut() {
            material.shadow = frame.shadows.target.clone();
        }
        if let Some(ground) = &mut ground {
            for (_, material) in ground.iter_mut() {
                material.shadow = frame.shadows.target.clone();
            }
        }
    }
    // Reserve room for a partial group at either side of the viewport.
    let size = if hardware {
        view.map(|n| (n + CELL_SIZE - 1).div_ceil(CELL_SIZE))
    } else {
        UVec2::ZERO
    };
    if size != frame.size {
        frame.size = size;
        frame.target = hardware.then(|| {
            let mut image = Image::new_uninit(
                Extent3d {
                    width: size.x,
                    height: size.y,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                TextureFormat::Rgba8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.texture_descriptor.usage =
                TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING;
            images.add(image)
        });
        for (_, material) in materials.iter_mut() {
            material.reflection = frame.target.clone();
        }
    }
    if !hardware && frame.shadows.target.is_none() {
        if !region.entities.is_empty() || !frame.scene.mask.is_empty() {
            frame.scene = default();
            region.entities.clear();
        }
        return;
    }
    let center = camera.div_euclid(IVec2::splat(super::CHUNK_SIZE as i32));
    let corner = center - IVec2::splat(RADIUS);
    // Include the whole camera chunk plus a viewport and ray-length margin.
    // Crossing a pixel or changing the view angle doesn't invalidate the TLAS.
    let reach = if hardware { options.distance * 16. } else { 0. };
    let reach = reach.max(frame.shadows.distance());
    let radius =
        ((view.max_element() as f32 * 0.5 + reach + 16.) / super::CHUNK_SIZE).ceil() as i32;
    let nearby = || {
        chunks
            .iter()
            .filter(|(_, shore)| (shore.chunk - center).abs().max_element() <= radius)
    };
    let entities = nearby().map(|(id, _)| id);
    if frame.scene.mask.is_empty()
        || region.center != center
        || !region.entities.iter().copied().eq(entities)
        || nearby().any(|(_, s)| s.is_changed())
    {
        region.center = center;
        region.entities.clear();
        let mut scene = Scene::empty_region();
        for (id, shore) in nearby() {
            region.entities.push(id);
            scene.insert_chunk(&shore, corner);
        }
        frame.scene = Arc::new(scene);
    }
    let s = settings.uniform();
    let t = (time.elapsed_secs_wrapped() * s.clock.x + s.clock.y) % 3600.;
    let first = (camera - (view / 2).as_ivec2()).div_euclid(IVec2::splat(CELL_SIZE as i32));
    frame.params = Params {
        waves: s.waves,
        motion: Vec3::new(t, s.drift, s.variation),
        view: options.incident(),
        origin: IVec4::new(first.x, first.y, corner.x * SIDE, corner.y * SIDE),
    };
}

fn extract(mut commands: Commands, frame: Extract<Res<Frame>>) {
    commands.insert_resource(frame.as_ref().clone());
}

#[derive(Clone, Copy, ShaderType, Default)]
struct Params {
    waves: [Vec4; 3],
    motion: Vec3,
    view: Vec4,
    origin: IVec4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Proxy {
    tile: IVec2,
    kind: Kind,
    edges: u8,
}

#[derive(Default)]
struct Scene {
    objects: Vec<Proxy>,
    mask: Vec<u32>,
}

impl Scene {
    fn empty_region() -> Self {
        Self {
            objects: Vec::new(),
            mask: vec![0; WORDS * (SPAN * SPAN) as usize],
        }
    }

    fn insert_chunk(&mut self, shore: &Shore, corner: IVec2) {
        let offset = shore.chunk - corner;
        if offset.min_element() < 0 || offset.max_element() >= SPAN {
            return;
        }
        // Each 64-tile chunk contributes two words to each row of the region.
        for (y, row) in shore.wet.as_chunks::<2>().0.iter().enumerate() {
            let start = ((offset.y * SIDE + y as i32) * SPAN + offset.x) as usize * 2;
            self.mask[start..start + 2].copy_from_slice(row);
        }
        self.objects.extend_from_slice(&shore.objects);
    }
}

#[cfg(test)]
mod tests;
