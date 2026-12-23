#[cfg(feature = "debug-tools")]
use crate::debug;
use crate::{
    rendering::{self, CHUNK_SIZE},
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

#[derive(Resource, Default, Clone, Copy)]
pub(crate) struct WorldConfig {
    pub(crate) settings: world::Settings,
    pub(crate) elevation_view: bool,
}

#[derive(Resource, Default)]
pub(crate) struct Stream {
    center: Option<IVec2>,
    pub(crate) revision: u32,
    pub(crate) loaded: HashMap<IVec2, (Entity, world::Chunk)>,
    pending: HashMap<IVec2, Task<Result<PreparedChunk, world::GenerationError>>>,
    pub(crate) generated: u64,
    #[cfg(feature = "debug-tools")]
    pub(crate) chunk_timings: debug::ChunkTimings,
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
) -> Result<PreparedChunk, world::GenerationError> {
    #[cfg(feature = "debug-tools")]
    let start = Instant::now();
    let (chunk, neighbor) =
        world::generate_with_neighbors(&config.settings, position.x, position.y)?;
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
    camera: Single<&Transform, With<rendering::TerrainCamera>>,
    config: Res<WorldConfig>,
    mut stream: ResMut<Stream>,
    mut renderer: rendering::ChunkRenderer,
    particles: Option<Res<rendering::ParticleEmission>>,
) {
    if let Err(error) = config.settings.validate() {
        if config.is_changed() {
            error!("Cannot stream terrain: {error}");
        }
        return;
    }
    let limit = Vec2::splat(CAMERA_LIMIT);
    let focus = camera.translation.truncate().clamp(-limit, limit) / CHUNK_SIZE;
    let center = focus.floor().as_ivec2();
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
    if stream.center != Some(center) || config.is_changed() {
        if config.is_changed() {
            stream.revision = stream.revision.wrapping_add(1);
        }
        stream.evict(&mut commands, center, config.is_changed());
        stream.center = Some(center);
    } else if stream.loaded.len() == CAPACITY {
        return;
    }
    stream.apply_ready(&mut commands, &mut renderer);
    let revision = (particles.is_some() && !config.elevation_view).then_some(stream.revision);
    stream.schedule(center, focus, *config, revision);
}

impl Stream {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn pending_count(&self) -> usize {
        self.pending.len()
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
            let ready = match check_ready(task) {
                None => return true,
                Some(Ok(ready)) => ready,
                Some(Err(error)) => {
                    error!("Cannot prepare chunk {p}: {error}");
                    return false;
                }
            };
            let origin = (p.as_vec2() + 0.5) * CHUNK_SIZE;
            let entity = renderer.spawn(commands, origin, ready.tiles, ready.water);
            commands.entity(entity).insert(ready.shore);
            if let Some(sites) = ready.sites {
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
            let task =
                AsyncComputeTaskPool::get().spawn(async move { prepare(config, p, revision) });
            self.pending.insert(p, task);
        }
    }
}
