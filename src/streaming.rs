#[cfg(feature = "debug-tools")]
use crate::debug;
use crate::{
    rendering::{self, CHUNK_SIZE},
    save::{BuiltSave, ChunkEditsSave, CultivatedSave, TerrainSave},
    world,
};
#[cfg(test)]
mod tests;
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use std::collections::HashMap;
#[cfg(feature = "debug-tools")]
use std::time::{Duration, Instant};

const MAX_PENDING: usize = 4;
pub(crate) const RADIUS: i32 = 2;
pub(crate) const CAPACITY: usize = (2 * RADIUS + 1).pow(2) as usize;
pub(crate) const CAMERA_LIMIT: f32 = (world::CHUNK_LIMIT - RADIUS) as f32 * CHUNK_SIZE;

#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub(crate) struct WorldConfig {
    pub(crate) layer: world::Layer,
    pub(crate) settings: world::Settings,
    pub(crate) elevation_view: bool,
}

#[derive(Resource, Default)]
pub(crate) struct Stream {
    center: Option<IVec2>,
    pub(crate) origin: IVec2,
    pub(crate) revision: u32,
    pub(crate) loaded: HashMap<IVec2, (Entity, world::Chunk)>,
    pending: HashMap<IVec2, Task<Result<PreparedChunk, world::GenerationError>>>,
    settings: Option<world::Settings>,
    preloaded_config: Option<WorldConfig>,
    pub(crate) layer: world::Layer,
    cleared: HashMap<(world::Layer, IVec2), Vec<IVec2>>,
    built: HashMap<(world::Layer, IVec2), HashMap<IVec2, Placement>>,
    cultivated: HashMap<(world::Layer, IVec2), HashMap<IVec2, world::Feature>>,
    terrain: HashMap<(world::Layer, IVec2), HashMap<IVec2, world::Terrain>>,
    dirty: Vec<IVec2>,
    pub(crate) generated: u64,
    #[cfg(feature = "debug-tools")]
    pub(crate) chunk_timings: debug::ChunkTimings,
}

#[derive(Clone, Copy)]
struct Placement {
    kind: world::Structure,
    over_floor: bool,
}

enum Edit {
    Cultivate(Option<world::Feature>),
    Harvest,
    Build(Option<Placement>),
    Terrain(world::Terrain),
}

struct PreparedChunk {
    sites: Option<rendering::Sites>,
    shore: rendering::reflection::Shore,
    chunk: world::Chunk,
    tiles: Image,
    water: Option<Image>,
    #[cfg(feature = "debug-tools")]
    elapsed: Duration,
}

fn prepare(
    config: WorldConfig,
    position: IVec2,
    revision: Option<u32>,
    cleared: &[IVec2],
    built: &HashMap<IVec2, Placement>,
    cultivated: &HashMap<IVec2, world::Feature>,
    terrain: &HashMap<IVec2, world::Terrain>,
) -> Result<PreparedChunk, world::GenerationError> {
    #[cfg(feature = "debug-tools")]
    let start = Instant::now();
    let (mut chunk, neighbor) =
        world::generate_layer(&config.settings, config.layer, position.x, position.y)?;
    for cell in cleared {
        chunk.clear_resource(cell.x, cell.y);
    }
    for (cell, &ground) in terrain {
        chunk.set_terrain(cell.x, cell.y, ground);
    }
    for (cell, placed) in built {
        chunk.set_structure(cell.x, cell.y, Some(placed.kind), placed.over_floor);
    }
    for (cell, &feature) in cultivated {
        chunk.cultivate(cell.x, cell.y, Some(feature));
    }
    #[cfg(feature = "debug-tools")]
    let elapsed = start.elapsed();
    let tiles = rendering::tile_image(&chunk, config.elevation_view);
    let water = if config.elevation_view {
        None
    } else {
        rendering::water_image(&chunk, config.settings.thresholds[1], neighbor)
    };
    Ok(PreparedChunk {
        sites: revision.map(|revision| {
            rendering::Sites::new(&chunk, position, config.settings.seed, revision)
                .with_occluders(position, &tiles)
        }),
        shore: rendering::reflection::Shore::new(&chunk, position),
        chunk,
        tiles,
        water,
        #[cfg(feature = "debug-tools")]
        elapsed,
    })
}

pub(crate) fn stream_chunks(
    mut commands: Commands,
    mut camera: Single<&mut Transform, With<rendering::TerrainCamera>>,
    config: Res<WorldConfig>,
    mut stream: ResMut<Stream>,
    mut renderer: rendering::ChunkRenderer,
    (particles, clouds): (
        Option<Res<rendering::ParticleEmission>>,
        Option<ResMut<crate::lighting::Clouds>>,
    ),
    mut lights: Query<
        &mut Transform,
        (
            With<crate::lighting::local::LocalLight>,
            Without<rendering::TerrainCamera>,
        ),
    >,
) {
    if let Err(error) = config.settings.validate() {
        if config.is_changed() {
            error!("Cannot stream terrain: {error}");
        }
        return;
    }
    let limit = IVec2::splat(CAMERA_LIMIT as i32);
    let global = (camera
        .translation
        .truncate()
        .floor()
        .as_ivec2()
        .as_i64vec2()
        + stream.origin_pixels().as_i64vec2())
    .clamp(-limit.as_i64vec2(), limit.as_i64vec2())
    .as_ivec2();
    let center = global.div_euclid(IVec2::splat(CHUNK_SIZE as i32));
    let focus = global.as_vec2() / CHUNK_SIZE;
    #[cfg(feature = "debug-tools")]
    if config.is_changed() {
        stream.chunk_timings = debug::ChunkTimings::default();
        tracing::info!(
            target: "minicraft::terrain",
            settings = ?config.settings,
            elevation_view = config.elevation_view,
            "Applying world settings"
        );
    }
    let preloaded = stream.preloaded_config.take() == Some(*config);
    let reset = config.is_changed() && !preloaded;
    if stream.center != Some(center) || reset {
        if reset {
            stream.layer = config.layer;
            stream.revision = stream.revision.wrapping_add(1);
            if stream.settings.replace(config.settings) != Some(config.settings) {
                stream.cleared.clear();
                stream.built.clear();
                stream.cultivated.clear();
                stream.terrain.clear();
            }
        }
        stream.evict(&mut commands, center, reset);
        // Recenter infrequently, in whole particle page rings. Keep resident
        // meshes and pending global generation jobs across this transition.
        let span = 25 * (2 * RADIUS + 1);
        let next = (center + span / 2).div_euclid(IVec2::splat(span)) * span;
        if next != stream.origin {
            let shift = next - stream.origin;
            stream.origin = next;
            camera.translation = (global - stream.origin_pixels()).as_vec2().extend(0.);
            for mut light in &mut lights {
                light.translation -= (shift.as_vec2() * CHUNK_SIZE).extend(0.);
            }
            for (entity, _) in stream.loaded.values() {
                commands
                    .entity(*entity)
                    .queue(move |mut chunk: EntityWorldMut| {
                        chunk.get_mut::<Transform>().unwrap().translation -=
                            (shift.as_vec2() * CHUNK_SIZE).extend(0.);
                        chunk
                            .get_mut::<rendering::reflection::Shore>()
                            .unwrap()
                            .shift(shift);
                        if let Some(mut sites) = chunk.get_mut::<rendering::Sites>() {
                            sites.shift(shift);
                        }
                    });
            }
            if let Some(mut clouds) = clouds {
                clouds.origin = stream.origin_pixels();
            }
        }
        stream.center = Some(center);
    } else if stream.loaded.len() == CAPACITY {
        return;
    }
    stream.apply_ready(&mut commands, &mut renderer);
    let revision = (particles.is_some() && !config.elevation_view).then_some(stream.revision);
    stream.schedule(center, focus, *config, revision);
}

impl Stream {
    pub(crate) fn save_edits(&self) -> Vec<ChunkEditsSave> {
        use std::collections::BTreeSet;
        let mut keys = BTreeSet::new();
        for &(layer, chunk) in self.cleared.keys() {
            keys.insert((layer as usize, chunk.x, chunk.y));
        }
        for &(layer, chunk) in self.built.keys() {
            keys.insert((layer as usize, chunk.x, chunk.y));
        }
        for &(layer, chunk) in self.cultivated.keys() {
            keys.insert((layer as usize, chunk.x, chunk.y));
        }
        for &(layer, chunk) in self.terrain.keys() {
            keys.insert((layer as usize, chunk.x, chunk.y));
        }
        keys.into_iter()
            .map(|(layer, x, y)| {
                let layer = world::Layer::ALL[layer];
                let chunk = IVec2::new(x, y);
                let mut cleared: Vec<[i32; 2]> = self
                    .cleared
                    .get(&(layer, chunk))
                    .map(|cells| {
                        cells
                            .iter()
                            .filter(|c| {
                                (0..world::SIDE).contains(&c.x) && (0..world::SIDE).contains(&c.y)
                            })
                            .map(|c| c.to_array())
                            .collect()
                    })
                    .unwrap_or_default();
                cleared.sort_unstable();
                cleared.dedup();
                let mut built: Vec<BuiltSave> = self
                    .built
                    .get(&(layer, chunk))
                    .map(|entries| {
                        entries
                            .iter()
                            .filter(|(local, _)| {
                                (0..world::SIDE).contains(&local.x)
                                    && (0..world::SIDE).contains(&local.y)
                            })
                            .map(|(&local, placed)| BuiltSave {
                                local: local.to_array(),
                                kind: placed.kind,
                                over_floor: placed.over_floor,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                built.sort_by_key(|entry| entry.local);
                let mut cultivated: Vec<CultivatedSave> = self
                    .cultivated
                    .get(&(layer, chunk))
                    .map(|entries| {
                        entries
                            .iter()
                            .filter(|(local, _)| {
                                (0..world::SIDE).contains(&local.x)
                                    && (0..world::SIDE).contains(&local.y)
                            })
                            .map(|(&local, &feature)| CultivatedSave {
                                local: local.to_array(),
                                feature,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                cultivated.sort_by_key(|entry| entry.local);
                let mut terrain: Vec<_> = self
                    .terrain
                    .get(&(layer, chunk))
                    .into_iter()
                    .flat_map(|entries| entries.iter())
                    .filter(|(local, _)| {
                        (0..world::SIDE).contains(&local.x) && (0..world::SIDE).contains(&local.y)
                    })
                    .map(|(&local, &terrain)| TerrainSave {
                        local: local.to_array(),
                        terrain,
                    })
                    .collect();
                terrain.sort_by_key(|entry| entry.local);
                ChunkEditsSave {
                    layer,
                    chunk: [x, y],
                    cleared,
                    built,
                    cultivated,
                    terrain,
                }
            })
            .filter(|edit| {
                !edit.cleared.is_empty()
                    || !edit.built.is_empty()
                    || !edit.cultivated.is_empty()
                    || !edit.terrain.is_empty()
            })
            .collect()
    }

    pub(crate) fn restore_edits(
        &mut self,
        commands: &mut Commands,
        layer: world::Layer,
        settings: world::Settings,
        edits: &[ChunkEditsSave],
    ) {
        for (_, (entity, _)) in self.loaded.drain() {
            commands.entity(entity).despawn();
        }
        self.pending.clear();
        self.dirty.clear();
        self.center = None;
        self.origin = IVec2::ZERO;
        self.layer = layer;
        self.revision = self.revision.wrapping_add(1);
        self.settings = Some(settings);
        self.preloaded_config = None;
        self.cleared.clear();
        self.built.clear();
        self.cultivated.clear();
        self.terrain.clear();
        for edit in edits {
            let chunk = IVec2::from_array(edit.chunk);
            self.layer = edit.layer;
            let origin = chunk * world::SIDE;
            for &cell in &edit.cleared {
                self.edit(origin + IVec2::from_array(cell), Edit::Harvest);
            }
            for entry in &edit.terrain {
                self.edit(
                    origin + IVec2::from_array(entry.local),
                    Edit::Terrain(entry.terrain),
                );
            }
            for placed in &edit.built {
                self.edit(
                    origin + IVec2::from_array(placed.local),
                    Edit::Build(Some(Placement {
                        kind: placed.kind,
                        over_floor: placed.over_floor,
                    })),
                );
            }
            for feature in &edit.cultivated {
                self.edit(
                    origin + IVec2::from_array(feature.local),
                    Edit::Cultivate(Some(feature.feature)),
                );
            }
        }
        self.layer = layer;
    }

    pub(crate) fn validate_edits(edits: &[ChunkEditsSave]) -> Result<(), String> {
        use std::collections::HashSet;
        let mut chunks = HashSet::new();
        for edit in edits {
            let key = (edit.layer as u8, edit.chunk[0], edit.chunk[1]);
            if !chunks.insert(key) {
                return Err("duplicate chunk edits".into());
            }
            if edit
                .chunk
                .iter()
                .any(|&c| c.unsigned_abs() > world::CHUNK_LIMIT as u32)
            {
                return Err("chunk edit outside world bounds".into());
            }
            let mut cleared = HashSet::new();
            for &cell in &edit.cleared {
                if cell.iter().any(|&c| !(0..world::SIDE).contains(&c)) {
                    return Err("cleared cell outside chunk".into());
                }
                if !cleared.insert(cell) {
                    return Err("duplicate cleared cell".into());
                }
            }
            let mut built = HashSet::new();
            let mut ground = HashSet::new();
            for entry in &edit.terrain {
                if entry.local.iter().any(|&c| !(0..world::SIDE).contains(&c))
                    || !ground.insert(entry.local)
                    || !matches!(
                        entry.terrain,
                        world::Terrain::Grass
                            | world::Terrain::Dirt
                            | world::Terrain::Sand
                            | world::Terrain::Hole
                    )
                {
                    return Err("invalid terrain edit".into());
                }
            }
            for placed in &edit.built {
                if placed.local.iter().any(|&c| !(0..world::SIDE).contains(&c)) {
                    return Err("built cell outside chunk".into());
                }
                if !built.insert(placed.local) {
                    return Err("duplicate built cell".into());
                }
            }
            let mut cultivated = HashSet::new();
            for feature in &edit.cultivated {
                if feature
                    .local
                    .iter()
                    .any(|&c| !(0..world::SIDE).contains(&c))
                {
                    return Err("cultivated cell outside chunk".into());
                }
                if !cultivated.insert(feature.local) {
                    return Err("duplicate cultivated cell".into());
                }
                if !matches!(
                    feature.feature,
                    world::Feature::Dry(_)
                        | world::Feature::Wet(_)
                        | world::Feature::Sapling
                        | world::Feature::CactusBud
                        | world::Feature::Plant(_)
                ) {
                    return Err("invalid cultivated feature".into());
                }
            }
        }
        Ok(())
    }

    pub(crate) fn near_construction(&self, cell: IVec2) -> bool {
        const RADIUS: i32 = 7;
        let side = IVec2::splat(world::SIDE);
        let lo = (cell - RADIUS).div_euclid(side);
        let hi = (cell + RADIUS).div_euclid(side);
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let chunk = IVec2::new(x, y);
                if let Some(buildings) = self.built.get(&(self.layer, chunk))
                    && buildings.iter().any(|(p, placement)| {
                        // Round authored lamp radii up to whole tiles.
                        let distance = match placement.kind {
                            world::Structure::Lantern => 7,
                            world::Structure::Torch => 5,
                            _ => 4,
                        };
                        (chunk * side + *p - cell).abs().max_element() <= distance
                    })
                {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn nearest_stair(&self, feet: IVec2, stairs: world::Feature) -> Option<IVec2> {
        let size = rendering::TILE_SIZE as i32;
        self.loaded
            .values()
            .filter_map(|(_, data)| data.stair(stairs).map(|(x, y)| IVec2::new(x, y)))
            .min_by_key(|p| {
                (
                    (p * size + size / 2 - feet).as_i64vec2().length_squared(),
                    p.x,
                    p.y,
                )
            })
    }

    pub(crate) fn tile(&self, cell: IVec2) -> Option<world::Tile> {
        let side = IVec2::splat(world::SIDE);
        let (_, chunk) = self.loaded.get(&cell.div_euclid(side))?;
        let p = cell.rem_euclid(side);
        Some(chunk.tile(p.x, p.y))
    }

    /// Commit once at the owner, then mirror the edit into all overlapping halos.
    pub(crate) fn harvest(&mut self, cell: IVec2) -> bool {
        let side = IVec2::splat(world::SIDE);
        let owner = cell.div_euclid(side);
        let Some((_, chunk)) = self.loaded.get_mut(&owner) else {
            return false;
        };
        let p = cell.rem_euclid(side);
        if !chunk.clear_resource(p.x, p.y) {
            return false;
        }
        if self
            .cultivated
            .get(&(self.layer, owner))
            .is_some_and(|m| m.contains_key(&p))
        {
            self.cultivate(cell, None);
        } else {
            self.edit(cell, Edit::Harvest);
        }
        true
    }

    pub(crate) fn cultivate(&mut self, cell: IVec2, feature: Option<world::Feature>) {
        self.edit(cell, Edit::Cultivate(feature));
    }

    pub(crate) fn set_terrain(&mut self, cell: IVec2, terrain: world::Terrain) {
        self.edit(cell, Edit::Terrain(terrain));
    }

    /// Sample a bounded number of cells in each resident surface chunk.
    pub(crate) fn regrow_grass(&mut self, tick: u64) {
        if self.layer != world::Layer::Surface {
            return;
        }
        let mut chunks: Vec<_> = self.loaded.keys().copied().collect();
        chunks.sort_by_key(|p| (p.x, p.y));
        let mut changes = Vec::new();
        for chunk in chunks {
            for sample in 0..16u64 {
                let mut hash = tick
                    ^ (chunk.x as u32 as u64).wrapping_mul(0x9e3779b97f4a7c15)
                    ^ (chunk.y as u32 as u64).wrapping_mul(0xbf58476d1ce4e5b9)
                    ^ sample.wrapping_mul(0x94d049bb133111eb);
                hash ^= hash >> 30;
                hash = hash.wrapping_mul(0xbf58476d1ce4e5b9);
                hash ^= hash >> 27;
                hash = hash.wrapping_mul(0x94d049bb133111eb);
                hash ^= hash >> 31;
                let local = IVec2::new(
                    (hash % world::SIDE as u64) as i32,
                    ((hash >> 32) % world::SIDE as u64) as i32,
                );
                let cell = chunk * world::SIDE + local;
                if self
                    .tile(cell)
                    .is_some_and(|t| t.terrain == world::Terrain::Dirt && t.feature.is_none())
                    && [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
                        .into_iter()
                        .any(|d| {
                            self.tile(cell + d)
                                .is_some_and(|t| t.terrain == world::Terrain::Grass)
                        })
                {
                    changes.push(cell);
                }
            }
        }
        for cell in changes {
            self.set_terrain(cell, world::Terrain::Grass);
        }
    }

    /// Removing an object reveals any floor the player paid for separately.
    pub(crate) fn build(&mut self, cell: IVec2, kind: Option<world::Structure>) {
        let side = IVec2::splat(world::SIDE);
        let old = self
            .built
            .get(&(self.layer, cell.div_euclid(side)))
            .and_then(|entries| entries.get(&cell.rem_euclid(side)));
        let over_floor = old.is_some_and(|p| p.over_floor || p.kind == world::Structure::Floor);
        let next = kind.map(|kind| Placement { kind, over_floor }).or_else(|| {
            old.filter(|p| p.over_floor).map(|_| Placement {
                kind: world::Structure::Floor,
                over_floor: false,
            })
        });
        self.edit(cell, Edit::Build(next));
    }

    fn edit(&mut self, cell: IVec2, change: Edit) {
        let side = IVec2::splat(world::SIDE);
        let lo = (cell - 1).div_euclid(side);
        let hi = (cell + 1).div_euclid(side);
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let key = IVec2::new(x, y);
                let local = cell - key * side;
                if let Edit::Cultivate(next) = change {
                    let entries = self.cultivated.entry((self.layer, key)).or_default();
                    if let Some(feature) = next {
                        entries.insert(local, feature);
                    } else {
                        entries.remove(&local);
                        if entries.is_empty() {
                            self.cultivated.remove(&(self.layer, key));
                        }
                    }
                } else if let Edit::Build(next) = change {
                    let entries = self.built.entry((self.layer, key)).or_default();
                    if let Some(p) = next {
                        entries.insert(local, p);
                    } else {
                        entries.remove(&local);
                        if entries.is_empty() {
                            self.built.remove(&(self.layer, key));
                        }
                    }
                } else if let Edit::Terrain(ground) = change {
                    self.terrain
                        .entry((self.layer, key))
                        .or_default()
                        .insert(local, ground);
                } else {
                    let cleared = self.cleared.entry((self.layer, key)).or_default();
                    if !cleared.contains(&local) {
                        cleared.push(local);
                    }
                }
                // A running worker owns a pre-edit snapshot.
                self.pending.remove(&key);
                if let Some((_, chunk)) = self.loaded.get_mut(&key) {
                    if let Edit::Cultivate(next) = change {
                        chunk.cultivate(local.x, local.y, next);
                    } else if let Edit::Build(next) = change {
                        chunk.set_structure(
                            local.x,
                            local.y,
                            next.map(|p| p.kind),
                            next.is_some_and(|p| p.over_floor),
                        );
                    } else if let Edit::Terrain(ground) = change {
                        chunk.set_terrain(local.x, local.y, ground);
                    } else if key != cell.div_euclid(side) {
                        chunk.clear_resource(local.x, local.y);
                    }
                    if !self.dirty.contains(&key) {
                        self.dirty.push(key);
                    }
                }
            }
        }
    }

    pub(crate) fn origin_pixels(&self) -> IVec2 {
        self.origin * CHUNK_SIZE as i32
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn pending_count(&self) -> usize {
        self.pending.len()
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn edits(&self, position: IVec2) -> usize {
        self.cultivated
            .get(&(self.layer, position))
            .map_or(0, HashMap::len)
            + self
                .cleared
                .get(&(self.layer, position))
                .map_or(0, Vec::len)
            + self
                .built
                .get(&(self.layer, position))
                .map_or(0, HashMap::len)
    }

    fn evict(&mut self, commands: &mut Commands, center: IVec2, reset: bool) {
        let keep = |p: IVec2| !reset && (p - center).abs().max_element() <= RADIUS;
        // Drop old task handles before polling so stale results cannot be applied.
        self.pending.retain(|&p, _| keep(p));
        self.loaded.retain(|&p, (entity, _)| {
            if keep(p) {
                return true;
            }
            commands.entity(*entity).despawn();
            false
        });
    }

    fn apply_ready(&mut self, commands: &mut Commands, renderer: &mut rendering::ChunkRenderer) {
        self.pending.retain(|&p, task| {
            let mut ready = match check_ready(task) {
                None => return true,
                Some(Ok(ready)) => ready,
                Some(Err(error)) => {
                    error!("Cannot prepare chunk {p}: {error}");
                    return false;
                }
            };
            let origin = ((p - self.origin).as_vec2() + 0.5) * CHUNK_SIZE;
            let entity = renderer.spawn(commands, origin, ready.tiles, ready.water);
            ready.shore.shift(self.origin);
            commands.entity(entity).insert(ready.shore);
            if let Some(mut sites) = ready.sites {
                sites.shift(self.origin);
                commands.entity(entity).insert(sites);
            }
            self.loaded.insert(p, (entity, ready.chunk));
            self.generated += 1;
            #[cfg(feature = "debug-tools")]
            {
                self.chunk_timings.record(ready.elapsed);
                tracing::debug!(
                    target: "minicraft::terrain",
                    x = p.x,
                    y = p.y,
                    generation_ms = ready.elapsed.as_secs_f64() * 1000.0,
                    "Loaded terrain chunk"
                );
            }
            false
        });
    }

    fn schedule(&mut self, center: IVec2, focus: Vec2, config: WorldConfig, revision: Option<u32>) {
        if self.pending.len() == MAX_PENDING || self.loaded.len() + self.pending.len() == CAPACITY {
            return;
        }
        let mut missing = Vec::with_capacity(CAPACITY - self.loaded.len() - self.pending.len());
        for y in -RADIUS..=RADIUS {
            for x in -RADIUS..=RADIUS {
                let p = center + IVec2::new(x, y);
                if !self.loaded.contains_key(&p) && !self.pending.contains_key(&p) {
                    missing.push(p);
                }
            }
        }
        missing.sort_by_key(|p| ((p.as_vec2() + 0.5).distance_squared(focus) * 1000.0) as u32);
        for p in missing.into_iter().take(MAX_PENDING - self.pending.len()) {
            let task = self.prepare_task(p, config, revision);
            self.pending.insert(p, task);
        }
    }

    fn prepare_task(
        &self,
        p: IVec2,
        config: WorldConfig,
        revision: Option<u32>,
    ) -> Task<Result<PreparedChunk, world::GenerationError>> {
        let cleared = self
            .cleared
            .get(&(self.layer, p))
            .cloned()
            .unwrap_or_default();
        let built = self
            .built
            .get(&(self.layer, p))
            .cloned()
            .unwrap_or_default();
        let cultivated = self
            .cultivated
            .get(&(self.layer, p))
            .cloned()
            .unwrap_or_default();
        let terrain = self
            .terrain
            .get(&(self.layer, p))
            .cloned()
            .unwrap_or_default();
        AsyncComputeTaskPool::get().spawn(async move {
            prepare(config, p, revision, &cleared, &built, &cultivated, &terrain)
        })
    }
}

/// Prepare a complete initial view without changing the displayed stream.
pub(crate) struct Preload {
    stream: Stream,
    config: WorldConfig,
    center: IVec2,
    revision: u32,
    remaining: Vec<IVec2>,
    pending: HashMap<IVec2, Task<Result<PreparedChunk, world::GenerationError>>>,
    ready: Vec<(IVec2, PreparedChunk)>,
}

impl Preload {
    pub(crate) fn new(
        commands: &mut Commands,
        data: &crate::save::SaveData,
        preview_revision: u32,
    ) -> Self {
        let config = WorldConfig {
            layer: data.layer,
            settings: data.settings,
            elevation_view: false,
        };
        let feet = bevy::math::DVec2::from_array(data.player.feet)
            .round()
            .as_ivec2();
        let center = feet.div_euclid(IVec2::splat(CHUNK_SIZE as i32));
        let focus = feet.as_vec2() / CHUNK_SIZE;
        let mut remaining: Vec<_> = (-RADIUS..=RADIUS)
            .flat_map(|y| (-RADIUS..=RADIUS).map(move |x| center + IVec2::new(x, y)))
            .collect();
        // Pop nearest first.
        remaining.sort_by_key(|p| {
            std::cmp::Reverse(((p.as_vec2() + 0.5).distance_squared(focus) * 1000.) as u32)
        });
        let mut stream = Stream::default();
        stream.restore_edits(commands, data.layer, data.settings, &data.edits);
        Self {
            stream,
            config,
            center,
            revision: preview_revision.wrapping_add(1),
            remaining,
            pending: HashMap::new(),
            ready: Vec::with_capacity(CAPACITY),
        }
    }

    pub(crate) fn preview_revision(&self) -> u32 {
        self.revision.wrapping_sub(1)
    }

    pub(crate) fn progress(&self) -> (usize, usize) {
        (self.ready.len(), CAPACITY)
    }

    pub(crate) fn poll(&mut self) -> Result<bool, world::GenerationError> {
        let mut failure = None;
        self.pending.retain(|&p, task| match check_ready(task) {
            None => true,
            Some(Ok(chunk)) => {
                self.ready.push((p, chunk));
                false
            }
            Some(Err(error)) => {
                failure = Some(error);
                false
            }
        });
        if let Some(error) = failure {
            return Err(error);
        }
        while self.pending.len() < MAX_PENDING {
            let Some(p) = self.remaining.pop() else {
                break;
            };
            self.pending.insert(
                p,
                self.stream
                    .prepare_task(p, self.config, Some(self.revision)),
            );
        }
        Ok(self.ready.len() == CAPACITY)
    }

    pub(crate) fn install(
        self,
        commands: &mut Commands,
        stream: &mut Stream,
        renderer: &mut rendering::ChunkRenderer,
        camera: &mut Transform,
        clouds: &mut crate::lighting::Clouds,
        feet: IVec2,
    ) {
        debug_assert_eq!(self.ready.len(), CAPACITY);
        debug_assert_eq!(stream.revision, self.revision);
        let span = 25 * (2 * RADIUS + 1);
        stream.origin = (self.center + span / 2).div_euclid(IVec2::splat(span)) * span;
        stream.center = Some(self.center);
        stream.preloaded_config = Some(self.config);
        camera.translation = (feet - stream.origin_pixels()).as_vec2().extend(0.);
        clouds.origin = stream.origin_pixels();
        for (p, mut ready) in self.ready {
            let origin = ((p - stream.origin).as_vec2() + 0.5) * CHUNK_SIZE;
            let entity = renderer.spawn(commands, origin, ready.tiles, ready.water);
            ready.shore.shift(stream.origin);
            commands.entity(entity).insert(ready.shore);
            if let Some(mut sites) = ready.sites {
                sites.shift(stream.origin);
                commands.entity(entity).insert(sites);
            }
            stream.loaded.insert(p, (entity, ready.chunk));
            stream.generated += 1;
        }
    }
}

/// Terrain, floor and water share the same tile image. No edit changes wet/dry
/// classification, so the depth field, meshes and all material bindings survive.
pub(crate) fn refresh(
    mut stream: ResMut<Stream>,
    config: Res<WorldConfig>,
    chunks: Query<&MeshMaterial2d<crate::lighting::TerrainMaterial>>,
    materials: Res<Assets<crate::lighting::TerrainMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
    particles: Option<Res<rendering::ParticleEmission>>,
) {
    while let Some(key) = stream.dirty.pop() {
        let Some((entity, chunk)) = stream.loaded.get(&key) else {
            continue;
        };
        let tiles = rendering::tile_image(chunk, config.elevation_view);
        let mut shore = rendering::reflection::Shore::new(chunk, key);
        shore.shift(stream.origin);
        commands.entity(*entity).insert(shore);
        if particles.is_some() && !config.elevation_view {
            let mut sites =
                rendering::Sites::new(chunk, key, config.settings.seed, stream.revision)
                    .with_occluders(key, &tiles);
            sites.shift(stream.origin);
            commands.entity(*entity).insert(sites);
        }
        let material = materials.get(&chunks.get(*entity).unwrap().0).unwrap();
        images.insert(material.tile_data.id(), tiles).unwrap();
    }
}
