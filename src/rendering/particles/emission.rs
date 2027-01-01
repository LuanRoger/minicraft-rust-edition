use crate::{
    rendering::{TILE_SIZE, TREE_HEIGHT, TREE_RADIUS},
    streaming::{CAPACITY, RADIUS},
    world::{Chunk, Plant, SIDE, Structure, Terrain},
};
use bevy::{
    prelude::*,
    render::{
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
    },
};
use std::sync::Arc;

#[cfg(test)]
mod tests;

pub(super) const STYLES: usize = 3;
const CELLS: i32 = 8;
const PAGE: usize = STYLES * (CELLS * CELLS) as usize;
const PERIOD: u32 = 180;
const GUARD: f32 = 256.; // Covers leaf travel (18 px/s × 8 s), canopy and rain height.
const HYSTERESIS: f32 = 64.;
// The packed page layout is also read by particle_occlusion.wgsl.
const _: () = assert!(crate::rendering::GRID == 128 && TILE_SIZE == 16 && 2 * RADIUS + 1 == 5);
// Keep packed surface pages and the shader's high-altitude fast path in sync.
const _: () = assert!(SIDE == 64 && TREE_HEIGHT == 44. && crate::rendering::ROCK_HEIGHT <= 44.);
const _: () = assert!(Terrain::DeepWater as u8 == 0 && Terrain::ShallowWater as u8 == 1);

#[derive(Resource, Default)]
pub(crate) struct ParticleEmission {
    center: Option<Vec2>,
}

impl ParticleEmission {
    pub(super) fn shift(&mut self, delta: Vec2) {
        if let Some(center) = &mut self.center {
            *center -= delta;
        }
    }
    #[cfg(feature = "debug-tools")]
    pub(super) fn current_bounds(&self, size: Vec2) -> Option<Rect> {
        self.center.map(|center| {
            Rect::from_center_half_size(center, size * 0.5 + Vec2::splat(GUARD + HYSTERESIS))
        })
    }
    pub(super) fn bounds(&mut self, camera: Vec2, size: Vec2) -> Rect {
        let center = self.center.get_or_insert(camera);
        if (*center - camera).abs().max_element() > HYSTERESIS {
            *center = camera;
        }
        Rect::from_center_half_size(*center, size * 0.5 + Vec2::splat(GUARD + HYSTERESIS))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Site {
    // Select the low spawn height for dust and sparks.
    low: bool,
    tile: IVec2,
    id: u64,
    style: usize,
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

fn identity(tile: IVec2, seed: i32, revision: u32, variant: u32, style: usize) -> u64 {
    let pair = |a: u32, b: u32| (u64::from(a) << 32) | u64::from(b);
    let world = mix(pair(seed as u32, revision));
    let object = mix(pair(tile.x as u32, tile.y as u32) ^ world);
    mix(object ^ pair(variant, style as u32))
}

#[derive(Component)]
pub(crate) struct Sites {
    page: usize,
    revision: u32,
    records: Arc<[Site]>,
    occluders: Arc<[u8]>,
    surface: Arc<[u8]>,
}

impl Sites {
    pub(crate) fn shift(&mut self, chunks: IVec2) {
        if chunks == IVec2::ZERO {
            return;
        }
        // IDs stay global. Both GPU page headers and emitter positions are local.
        for record in Arc::make_mut(&mut self.records) {
            record.tile -= chunks * SIDE;
        }
        for page in [&mut self.surface, &mut self.occluders] {
            let bytes = Arc::make_mut(page);
            for (axis, offset) in chunks.to_array().into_iter().enumerate() {
                let tag = &mut bytes[axis * 4..axis * 4 + 4];
                let value = i32::from_le_bytes(tag[..].try_into().unwrap()) - offset;
                tag.copy_from_slice(&value.to_le_bytes());
            }
        }
        debug_assert_eq!(chunks % (2 * RADIUS + 1), IVec2::ZERO);
    }

    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_sites(&self) -> impl Iterator<Item = (Vec2, usize)> + '_ {
        self.records.iter().map(|site| (site.center(), site.style))
    }

    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_surfaces(&self, bounds: Rect) -> impl Iterator<Item = (Vec2, u8, u8)> + '_ {
        let bytes = self.surface.as_chunks::<4>().0;
        let chunk = IVec2::new(i32::from_le_bytes(bytes[0]), i32::from_le_bytes(bytes[1]));
        bytes[2..]
            .iter()
            .enumerate()
            .filter_map(move |(index, tile)| {
                let local = IVec2::new(index as i32 % SIDE, index as i32 / SIDE);
                let center = ((chunk * SIDE + local).as_vec2() + 0.5) * TILE_SIZE as f32;
                (tile[0] > 2 && tile[1] != 0 && bounds.contains(center))
                    .then_some((center, tile[1], tile[2]))
            })
    }
    pub(crate) fn new(chunk: &Chunk, position: IVec2, seed: i32, revision: u32) -> Self {
        // One deterministic representative per 8x8 tile cell and effect.
        let mut selected = [None::<Site>; PAGE];
        let mut surface = Vec::with_capacity(Table::SURFACE_STRIDE);
        surface.extend(position.x.to_le_bytes());
        surface.extend(position.y.to_le_bytes());
        for y in 0..SIDE {
            for x in 0..SIDE {
                let tile = chunk.tile(x, y);
                let plant = tile.plant();
                let (height, radius, profile) = match plant {
                    Some(Plant::Oak | Plant::Birch | Plant::Spruce) => {
                        (TREE_HEIGHT, TREE_RADIUS, 1)
                    }
                    Some(Plant::Cactus) => (32., 4., 2),
                    _ if let Some(kind) = tile
                        .structure()
                        .filter(|kind| !matches!(kind, Structure::Floor | Structure::OpenDoor)) =>
                    {
                        let (radius, height) =
                            crate::rendering::reflection::construction_size(kind);
                        (height, radius, 3)
                    }
                    _ if tile.terrain == Terrain::Rock && tile.feature.is_none() => {
                        (crate::rendering::ROCK_HEIGHT, 8., 3)
                    }
                    _ => (0., 0., 0),
                };
                surface.extend([1 + tile.terrain as u8, height as u8, radius as u8, profile]);
                if !matches!(
                    tile.terrain,
                    Terrain::Grass
                        | Terrain::Sand
                        | Terrain::Dirt
                        | Terrain::Ash
                        | Terrain::Obsidian
                        | Terrain::Lava
                ) {
                    continue;
                }
                let global = position * SIDE + IVec2::new(x, y);
                let variant = plant.map_or(16 + tile.terrain as u32, |p| p as u32);
                let cell = (y * CELLS / SIDE * CELLS + x * CELLS / SIDE) as usize;
                let mut consider = |style| {
                    let id = identity(global, seed, revision, variant, style);
                    let slot = &mut selected[cell * STYLES + style];
                    if slot.is_none_or(|s| id < s.id) {
                        *slot = Some(Site {
                            low: tile.terrain == Terrain::Lava
                                || (style == 1 && tile.terrain != Terrain::Grass),
                            tile: global,
                            id,
                            style,
                        });
                    }
                };
                if matches!(plant, Some(Plant::Oak | Plant::Birch | Plant::Spruce)) {
                    consider(0);
                }
                if tile.terrain == Terrain::Lava {
                    consider(2);
                }
                if plant.is_some()
                    || matches!(
                        tile.terrain,
                        Terrain::Sand | Terrain::Dirt | Terrain::Ash | Terrain::Obsidian
                    )
                {
                    consider(1);
                }
                if matches!(tile.terrain, Terrain::Grass | Terrain::Sand)
                    && (plant.is_some()
                        || [(-1, 0), (1, 0), (0, -1), (0, 1)]
                            .into_iter()
                            .any(|(dx, dy)| {
                                matches!(
                                    chunk.tile(x + dx, y + dy).terrain,
                                    Terrain::ShallowWater | Terrain::DeepWater
                                )
                            }))
                {
                    consider(2);
                }
            }
        }
        let mut records: Vec<_> = selected.into_iter().flatten().collect();
        records.sort_unstable_by_key(|s| (s.phase(), s.id));
        // No two resident chunks in the stream's square can alias a page.
        let span = 2 * RADIUS + 1;
        let page = (position.y.rem_euclid(span) * span + position.x.rem_euclid(span)) as usize;
        Self {
            page,
            revision,
            records: records.into(),
            occluders: Arc::default(),
            surface: surface.into(),
        }
    }

    pub(crate) fn with_occluders(mut self, position: IVec2, tiles: &Image) -> Self {
        let data = tiles
            .data
            .as_ref()
            .expect("packed chunk pixels are still on the worker");
        let mut page = Vec::with_capacity(Table::OCCLUDER_STRIDE);
        page.extend(position.x.to_le_bytes());
        page.extend(position.y.to_le_bytes());
        let surface = Arc::make_mut(&mut self.surface);
        for (i, tile) in data.as_chunks::<8>().0.iter().enumerate() {
            // Keep the atlas quadrant and orientation, omitting packed color/slope.
            page.extend_from_slice(&tile[..2]);
            page.extend_from_slice(&tile[6..]);
            // Water needs no height. Reuse those bits for four border quadrant
            // indices, including the exact land material behind the cutout.
            let x = i % crate::rendering::GRID as usize;
            let y = i / crate::rendering::GRID as usize;
            let offset = 8 + (y / 2 * SIDE as usize + x / 2) * 4;
            if surface[offset] <= 2 && (4..crate::rendering::PLANTS as u8).contains(&tile[0]) {
                let layer = u16::from_le_bytes([tile[0], tile[1]]);
                let code = if layer >= crate::rendering::WATER_ON_GRASS {
                    10 + layer - crate::rendering::WATER_ON_GRASS
                } else if layer >= crate::rendering::WATER_ON_SAND {
                    1 + layer - crate::rendering::WATER_ON_SAND
                } else {
                    1 + layer - 4
                };
                let bytes = &mut surface[offset..offset + 4];
                let word = u32::from_le_bytes(bytes.try_into().unwrap());
                let shift = 8 + 5 * ((y % 2) * 2 + x % 2);
                bytes.copy_from_slice(&(word | (u32::from(code) << shift)).to_le_bytes());
            }
        }
        debug_assert_eq!(page.len(), Table::OCCLUDER_STRIDE);
        self.occluders = page.into();
        self
    }
}

pub(super) fn daylight(sun: f32) -> f32 {
    let t = ((sun + 0.2) / 0.45).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Site {
    fn phase(self) -> u32 {
        // Rehash after selecting the smallest ID in each cell to avoid bias.
        (mix(self.id) % u64::from(PERIOD)) as u32
    }

    fn center(self) -> Vec2 {
        (self.tile.as_vec2() + 0.5) * TILE_SIZE as f32
    }
}

#[derive(Default, Clone)]
pub(super) struct Pages(
    [Option<Arc<[Site]>>; CAPACITY],
    [Option<Arc<[u8]>>; CAPACITY],
    [Option<Arc<[u8]>>; CAPACITY],
);

impl Pages {
    pub(super) fn surface_mask(&self) -> u32 {
        const _: () = assert!(CAPACITY <= u32::BITS as usize);
        self.2
            .iter()
            .enumerate()
            .fold(0, |mask, (i, page)| mask | (u32::from(page.is_some()) << i))
    }

    pub(super) fn collect<'a>(chunks: impl Iterator<Item = &'a Sites>, revision: u32) -> Self {
        let mut pages = Self::default();
        for chunk in chunks.filter(|c| c.revision == revision) {
            pages.0[chunk.page] = Some(chunk.records.clone());
            pages.1[chunk.page] = Some(chunk.occluders.clone());
            pages.2[chunk.page] = Some(chunk.surface.clone());
        }
        pages
    }

    pub(super) fn requests(
        &self,
        tick: u32,
        bounds: Rect,
        sun: f32,
        density: [f32; 4],
        mut emit: impl FnMut(usize, u32),
    ) {
        let phase = tick % PERIOD;
        let day = daylight(sun);
        let chances = [0.38, 0.06 + 0.44 * day, 0.34 * (1. - day)];
        for (page, records) in self.0.iter().enumerate() {
            let Some(records) = records else { continue };
            let start = records.partition_point(|s| s.phase() < phase);
            for (i, site) in records
                .iter()
                .enumerate()
                .skip(start)
                .take_while(|(_, s)| s.phase() == phase)
            {
                let sample = (mix(site.id ^ u64::from(tick) ^ 0x85ebca6b) >> 40) as f32 / 16777216.;
                let chance = if site.low && site.style == 1 {
                    0.04 + 0.25 * day
                } else {
                    chances[site.style]
                };
                if sample < chance * density[site.style] && bounds.contains(site.center()) {
                    emit(site.style, (page * PAGE + i) as u32);
                }
            }
        }
    }
}

pub(super) struct Table {
    pub buffer: Buffer,
    pub occluders: Buffer,
    pub surface: Buffer,
    uploaded: Pages,
}

impl Table {
    const STRIDE: usize = 24;
    pub const BYTES: u64 = (PAGE * CAPACITY * Self::STRIDE) as u64;
    const OCCLUDER_STRIDE: usize = (2 + (crate::rendering::GRID as usize).pow(2)) * 4;
    pub const OCCLUDER_BYTES: u64 = (CAPACITY * Self::OCCLUDER_STRIDE) as u64;
    const SURFACE_STRIDE: usize = (2 + SIDE as usize * SIDE as usize) * 4;
    const ROW_OFFSET: u64 = (CAPACITY * Self::SURFACE_STRIDE) as u64;
    pub const SURFACE_BYTES: u64 = Self::ROW_OFFSET + 56 * 4;

    pub fn new(device: &RenderDevice) -> Self {
        let surface = device.create_buffer(&BufferDescriptor {
            label: Some("particle collision pages and coverage masks"),
            size: Self::SURFACE_BYTES,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        let rows = crate::rendering::reflection::shadows::assets::rain_rows();
        {
            let mut bytes = surface
                .slice(Self::ROW_OFFSET..)
                .get_mapped_range_mut()
                .unwrap();
            bytes.copy_from_slice(rows.map(u32::to_le_bytes).as_flattened());
        }
        surface.unmap();
        Self {
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("particle emission sites"),
                size: Self::BYTES,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            occluders: device.create_buffer(&BufferDescriptor {
                label: Some("particle occluder pages"),
                size: Self::OCCLUDER_BYTES,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            surface,
            uploaded: Pages::default(),
        }
    }

    pub fn sync(&mut self, queue: &RenderQueue, pages: &Pages) {
        for (page, (old, next)) in self.uploaded.2.iter_mut().zip(&pages.2).enumerate() {
            let offset = (page * Self::SURFACE_STRIDE) as u64;
            if let Some(data) = next {
                if !old.as_ref().is_some_and(|prev| Arc::ptr_eq(prev, data)) {
                    queue.write_buffer(&self.surface, offset, data);
                }
            } else if old.is_some() {
                queue.write_buffer(&self.surface, offset, &i32::MAX.to_le_bytes());
            }
            old.clone_from(next);
        }
        for (page, (old, next)) in self.uploaded.1.iter_mut().zip(&pages.1).enumerate() {
            let offset = (page * Self::OCCLUDER_STRIDE) as u64;
            if let Some(data) = next {
                if !old.as_ref().is_some_and(|prev| Arc::ptr_eq(prev, data)) {
                    queue.write_buffer(&self.occluders, offset, data);
                }
            } else if old.is_some() {
                // Invalidate the signed chunk tag without uploading the payload.
                queue.write_buffer(&self.occluders, offset, &i32::MAX.to_le_bytes());
            }
            old.clone_from(next);
        }
        for (page, (old, next)) in self.uploaded.0.iter_mut().zip(&pages.0).enumerate() {
            // Unloaded pages immediately become unreachable: requests only
            // reference this frame's resident pages. Live particles own copies.
            let Some(records) = next else {
                *old = None;
                continue;
            };
            if old.as_ref().is_some_and(|prev| Arc::ptr_eq(prev, records)) {
                continue;
            }
            let mut bytes = Vec::with_capacity(records.len() * Self::STRIDE);
            for site in records.iter() {
                let [x, y] = site.center().to_array();
                bytes.extend(x.to_le_bytes());
                bytes.extend(y.to_le_bytes());
                bytes.extend(site.id.to_le_bytes());
                let height = match site.style {
                    0 => TREE_HEIGHT,
                    1 if site.low => 4.,
                    2 if site.low => 2.,
                    _ => 12.,
                };
                bytes.extend(height.to_le_bytes());
                let radius = if site.style == 0 {
                    TREE_RADIUS
                } else {
                    TILE_SIZE as f32 / 2.
                };
                bytes.extend(radius.to_le_bytes());
            }
            if !bytes.is_empty() {
                queue.write_buffer(&self.buffer, (page * PAGE * Self::STRIDE) as u64, &bytes);
            }
            *old = Some(records.clone());
        }
    }
}
