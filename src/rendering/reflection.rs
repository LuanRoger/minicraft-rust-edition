mod gpu;
pub(crate) mod shadows;

use super::{
    TerrainCamera, WaterSettings,
    presentation::{FLOOR_PADDING, FloorTarget},
};
use crate::{
    lighting::{Lighting, LightingTargets, Sky},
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

// Shadow mask layer. Banks only reflect; layer 7 is reserved for the player.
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
    Wall,
    Fence,
    Chest,
    Bench,
    Furnace,
    Anvil,
    Oven,
    Loom,
    DyeVat,
    Bed,
}

impl Kind {
    fn from_structure(kind: crate::world::Structure) -> Option<Self> {
        use crate::world::Structure::*;
        Some(match kind {
            Wall | StoneWall | Door => Self::Wall,
            Fence => Self::Fence,
            Chest | Composter => Self::Chest,
            Bench => Self::Bench,
            Furnace => Self::Furnace,
            Oven => Self::Oven,
            Anvil => Self::Anvil,
            Loom => Self::Loom,
            DyeVat => Self::DyeVat,
            Bed | BlueBed => Self::Bed,
            Floor | OpenDoor | Torch | Lantern => return None,
        })
    }
    fn construction(self) -> Option<(f32, f32)> {
        if (self as usize) < Self::Wall as usize {
            return None;
        }
        let def = shadows::assets::ASSETS.definitions[self as usize];
        Some((def.footprint.x, def.height))
    }
}

pub(super) fn construction_size(kind: crate::world::Structure) -> (f32, f32) {
    Kind::from_structure(kind)
        .and_then(Kind::construction)
        .unwrap_or((2., 12.))
}

#[derive(Component)]
pub struct Shore {
    chunk: IVec2,
    objects: Vec<Proxy>,
    lava: Vec<[u8; 3]>,
    lamps: Vec<(IVec2, bool)>,
    // Chunk-local, so rebasing only moves the chunk origin.
    wet: [u32; WORDS],
}

pub(crate) enum BlockerKind {
    Rock,
    Vegetation,
}

impl Shore {
    pub(crate) fn lamps(&self) -> impl Iterator<Item = (Vec2, bool)> + '_ {
        self.lamps
            .iter()
            .map(|&(pos, lantern)| (((self.chunk * SIDE + pos) * 16 + 8).as_vec2(), lantern))
    }

    pub(crate) fn lava_sources(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        self.lava.iter().map(|&[x, y, heat]| {
            let tile = self.chunk * SIDE + IVec2::new(x.into(), y.into());
            (tile.as_vec2() * 16. + 8., 0.75 + f32::from(heat) / 16.)
        })
    }

    pub(crate) fn nearby(&self, center: Vec2, radius: Vec2) -> bool {
        let half = super::CHUNK_SIZE / 2.;
        let delta = (self.chunk.as_vec2() * super::CHUNK_SIZE + half - center).abs();
        delta.cmple(radius + half).all()
    }

    pub(crate) fn shift(&mut self, chunks: IVec2) {
        self.chunk -= chunks;
        for object in &mut self.objects {
            object.tile -= chunks * SIDE;
        }
    }

    // XY center, planar radius and height for optional short local-light rays.
    pub(crate) fn local_blockers(&self) -> impl Iterator<Item = (BlockerKind, Vec4)> + '_ {
        self.objects.iter().filter_map(|p| {
            let (kind, radius, height) = if let Some((radius, height)) = p.kind.construction() {
                (BlockerKind::Rock, radius, height)
            } else {
                match p.kind {
                    Kind::Bank | Kind::Fern => return None,
                    Kind::Rock | Kind::Ridge => (BlockerKind::Rock, 8., super::ROCK_HEIGHT),
                    Kind::Cactus => (BlockerKind::Vegetation, 4., 32.),
                    _ => (
                        BlockerKind::Vegetation,
                        super::TREE_RADIUS,
                        super::TREE_HEIGHT,
                    ),
                }
            };
            Some((
                kind,
                (p.tile.as_vec2() * 16. + 8.).extend(radius).extend(height),
            ))
        })
    }

    pub fn new(data: &Chunk, chunk: IVec2) -> Self {
        let mut shore = Self {
            chunk,
            lava: Vec::new(),
            lamps: Vec::new(),
            objects: Vec::new(),
            wet: [0; WORDS],
        };
        let mut lit = [false; (SIDE * SIDE / 16) as usize];
        for y in 0..SIDE {
            for x in 0..SIDE {
                let tile = data.tile(x, y);
                if let Some(kind) = tile.structure() {
                    use crate::world::Structure::*;
                    if matches!(kind, Torch | Lantern) {
                        shore.lamps.push((IVec2::new(x, y), kind == Lantern));
                        continue;
                    }
                    let Some(caster) = Kind::from_structure(kind) else {
                        continue;
                    };
                    let mut edges = 0;
                    if matches!(caster, Kind::Wall | Kind::Fence) {
                        for (i, (dx, dy)) in
                            [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().enumerate()
                        {
                            let other = data.tile(x + dx, y + dy);
                            // Walls store exposed faces, fences store rail directions.
                            let edge = if caster == Kind::Wall {
                                !matches!(other.structure(), Some(Wall | StoneWall | Door))
                            } else {
                                super::transitions::connects(Fence, other)
                            };
                            edges |= u8::from(edge) << i;
                        }
                    }
                    shore.objects.push(Proxy {
                        tile: chunk * SIDE + IVec2::new(x, y),
                        kind: caster,
                        edges,
                    });
                    continue;
                }
                let adjacent = |test: fn(Terrain) -> bool| {
                    [(-1, 0), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .any(|(dx, dy)| test(data.tile(x + dx, y + dy).terrain))
                };
                let mut edges = 0;
                let kind = match (tile.terrain, tile.plant()) {
                    (Terrain::Lava, _) => {
                        let group = ((y / 4) * (SIDE / 4) + x / 4) as usize;
                        if !lit[group] && adjacent(|t| t != Terrain::Lava) {
                            lit[group] = true;
                            // Average heat stays cacheable as the surface turns over.
                            let heat = if data.layer == crate::world::Layer::Lava {
                                super::transitions::lava_heat(data, x, y).iter().sum()
                            } else {
                                4 // Dungeon keeps unit gain.
                            };
                            shore.lava.push([x as u8, y as u8, heat]);
                        }
                        continue;
                    }
                    (Terrain::ShallowWater | Terrain::DeepWater, _) => {
                        let bit = (y * SIDE + x) as usize;
                        shore.wet[bit / 32] |= 1 << (bit % 32);
                        continue;
                    }
                    (_, Some(Plant::Oak)) => Kind::Tree,
                    (_, Some(Plant::Spruce)) => Kind::Spruce,
                    (_, Some(Plant::Birch)) => Kind::Birch,
                    (_, Some(Plant::Cactus)) => Kind::Cactus,
                    (_, Some(Plant::Fern)) => Kind::Fern,
                    (Terrain::Rock, _) if tile.feature.is_none() => {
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
    pub(crate) fn reflection_active(&self) -> bool {
        self.target.is_some()
    }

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
        for proxy in &self.scene.objects {
            if proxy.kind != Kind::Bank {
                total += 1;
                let p = proxy.tile * 16;
                visible += i32::from((p + 16).cmpgt(origin).all() && p.cmplt(end).all());
            }
        }
        if params.player.z != 0. {
            let p = params.player.xy().as_ivec2();
            total += 1;
            visible += i32::from((p + 8).cmpgt(origin).all() && (p - 8).cmplt(end).all());
        }
        for actor in &frame.actors {
            let p = actor.xy().as_ivec2();
            total += 1;
            visible += i32::from((p + 8).cmpgt(origin).all() && (p - 8).cmplt(end).all());
        }
        let pixels = frame.size.element_product();
        format!(
            "{visible} visible · {} offscreen · 1 draw\n{} × {} · ~{} KiB field, masks and instances",
            total - visible,
            frame.size.x,
            frame.size.y,
            (pixels * 4 + shadows::MASK_BYTES + total as u32 * 16) / 1024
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

fn configure(
    device: Res<RenderDevice>,
    mut frame: ResMut<Frame>,
    #[cfg(feature = "debug-tools")] capture: Option<Res<crate::debug::capture::Capture>>,
) {
    frame.supported = device
        .features()
        .contains(WgpuFeatures::EXPERIMENTAL_RAY_QUERY);
    #[cfg(feature = "debug-tools")]
    if capture.is_some() && std::env::var_os("MINICRAFT_TEST_NO_RAY_QUERY").is_some() {
        frame.supported = false;
    }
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
    tool: Option<Res<'w, crate::player::gameplay::ToolShadow>>,
    game: Option<Res<'w, crate::player::gameplay::Game>>,
    water: Res<'w, WaterSettings>,
    time: Res<'w, Time>,
    floor: Res<'w, FloorTarget>,
    shadows: Option<Res<'w, shadows::Settings>>,
    sky: Option<Res<'w, Sky>>,
    lighting: Option<Res<'w, Lighting>>,
    weather: Option<Res<'w, crate::lighting::Weather>>,
    clouds: Option<Res<'w, crate::lighting::Clouds>>,
}

fn update(
    player: Option<
        Single<(
            &crate::player::Player,
            &Transform,
            &Visibility,
            &bevy::mesh::MeshTag,
        )>,
    >,
    (mut frame, mut region): (ResMut<Frame>, Local<Region>),
    inputs: SceneInputs,
    actors: Query<
        (&Transform, &Visibility, &bevy::mesh::MeshTag),
        With<crate::player::gameplay::creatures::Actor>,
    >,
    camera: Single<&Transform, With<TerrainCamera>>,
    chunks: Query<(Entity, Ref<Shore>)>,
    mut targets: LightingTargets,
) {
    let SceneInputs {
        tool,
        game,
        water: settings,
        time,
        floor,
        shadows,
        sky,
        lighting,
        weather,
        clouds,
    } = inputs;
    let options = settings.reflections;
    let hardware = options.effective(frame.supported) == Mode::Hardware;
    let view = floor.size.saturating_sub(UVec2::splat(FLOOR_PADDING * 2));
    let camera = camera.translation.truncate().as_ivec2();
    if let (Some(shadows), Some(sky), Some(lighting)) =
        (shadows, sky.as_deref(), lighting.as_deref())
        && frame.shadows.update(
            &mut targets.images,
            *shadows,
            (sky, lighting.directional),
            (view, camera),
        )
    {
        for (_, material) in targets.water.iter_mut() {
            material.shadow = frame.shadows.target.clone();
        }
        for (_, material) in targets.players.iter_mut() {
            material.shadow = frame.shadows.target.clone();
        }
        for (_, material) in targets.terrain.iter_mut() {
            material.shadow = frame.shadows.target.clone();
        }
    }
    if let Some(player) = player {
        let (player, transform, visibility, tag) = *player;
        if let Some(center) = player.shadow_center(transform, visibility) {
            let mask = shadows::assets::player_mask(tag.value);
            frame.shadows.params.player = center
                .extend(shadows::assets::PLAYER as f32)
                .extend(mask as f32);
            frame.shadows.params.tool = tool.map_or(IVec4::ZERO, |tool| tool.0);
        }
    }
    frame.shadows.actors.clear();
    for (transform, visibility, tag) in &actors {
        if *visibility != Visibility::Hidden && tag.value & 12 == 0 {
            let mask = shadows::assets::actor_mask(tag.value);
            frame.shadows.actors.push(
                transform
                    .translation
                    .xy()
                    .extend(shadows::assets::PLAYER as f32)
                    .extend(mask as f32),
            );
        }
    }
    // Reserve room for a partial group at either side of the viewport.
    let gust = clouds.as_ref().map_or(Vec4::ZERO, |c| c.gust());
    let s = settings.uniform();
    let outside = sky.as_ref().is_none_or(|s| !s.layer.underground());
    let wave_wind = outside && weather.as_ref().is_some_and(|w| w.wave_wind);
    let offsets = clouds
        .as_ref()
        .map_or([Vec4::ZERO; 2], |c| c.wave_offsets(s.waves, wave_wind));
    frame.params.offsets = offsets;
    let origin = clouds.as_ref().map_or(IVec2::ZERO, |c| c.origin);
    frame.params.wakes = game
        .as_ref()
        .map_or([Vec4::ZERO; 4], |g| g.fx.water(origin));
    frame.params.gust = if wave_wind { gust } else { Vec4::ZERO };
    if weather.as_ref().is_some_and(|w| w.sway) {
        frame.shadows.params.wind = gust;
    }
    if let (Some(weather), Some(sky), Some(lighting)) = (&weather, &sky, &lighting) {
        let mut weather = **weather;
        weather.scattering = lighting.scattering;
        frame.shadows.params.scattering =
            u32::from(frame.shadows.params.sun.w > 0. && weather.shafts(sky));
    }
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
                TextureFormat::Rgba16Float,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.texture_descriptor.usage =
                TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING;
            targets.images.add(image)
        });
        for (_, material) in targets.water.iter_mut() {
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
    let t = (time.elapsed_secs_wrapped() * s.clock.x + s.clock.y) % 3600.;
    let first =
        super::presentation::view_origin(camera, view).div_euclid(IVec2::splat(CELL_SIZE as i32));
    frame.params = Params {
        wakes: frame.params.wakes,
        offsets,
        gust: frame.params.gust,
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
    offsets: [Vec4; 2],
    gust: Vec4,
    wakes: [Vec4; 4],
}

impl Frame {
    pub(crate) fn wakes(&self) -> [Vec4; 4] {
        self.params.wakes
    }

    pub(crate) fn waves(&self) -> [Vec4; 3] {
        [
            self.params.offsets[0],
            self.params.offsets[1],
            self.params.gust,
        ]
    }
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
