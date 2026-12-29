use super::{
    CHUNK_LIMIT, Chunk, Feature, GenerationError, Layer, OCTAVES, Row, SIDE, STRIDE, Settings,
    Surface, Terrain, classify, landmarks,
    layers::Caverns,
    vegetation::{plant_at, priority},
};
use fastnoise_lite::{DomainWarpType, FastNoiseLite, FractalType, NoiseType};

struct Ground {
    noise: FastNoiseLite,
    warp: FastNoiseLite,
    thresholds: [f32; 4],
}

impl Ground {
    fn new(settings: &Settings) -> Self {
        let mut noise = FastNoiseLite::with_seed(settings.seed);
        noise.set_noise_type(Some(NoiseType::OpenSimplex2));
        noise.set_frequency(Some(settings.frequency));
        noise.set_fractal_type(Some(FractalType::FBm));
        noise.set_fractal_octaves(Some(OCTAVES));
        noise.set_fractal_lacunarity(Some(2.0));
        noise.set_fractal_gain(Some(0.5));

        let mut warp = FastNoiseLite::with_seed(settings.seed ^ 0x571a);
        warp.set_domain_warp_type(Some(DomainWarpType::OpenSimplex2));
        warp.set_frequency(Some(settings.warp_frequency));
        warp.set_domain_warp_amp(Some(settings.warp_strength));
        Self {
            noise,
            warp,
            thresholds: settings.thresholds,
        }
    }

    fn sample(&self, x: i32, y: i32) -> (f32, Terrain) {
        let (u, v) = self.warp.domain_warp_2d(x as f32, y as f32);
        let elevation = (self.noise.get_noise_2d(u, v) * 0.5 + 0.5).clamp(0.0, 1.0);
        (elevation, classify(elevation, self.thresholds))
    }
}

/// Generates a chunk, rejecting invalid settings or coordinates outside
/// `-CHUNK_LIMIT..=CHUNK_LIMIT` before sampling.
pub fn generate(settings: &Settings, x: i32, y: i32) -> Result<Chunk, GenerationError> {
    generate_with_neighbors(settings, x, y).map(|(chunk, _)| chunk)
}

/// Also returns a terrain sampler for wider margins. Coordinates are signed
/// tile offsets from the chunk origin, bounded to keep global arithmetic safe.
pub fn generate_with_neighbors(
    settings: &Settings,
    x: i32,
    y: i32,
) -> Result<(Chunk, impl Fn(i16, i16) -> Terrain), GenerationError> {
    generate_layer(settings, Layer::Surface, x, y)
}

/// Generate the active stratum and a wider sampler for water shore distances.
pub fn generate_layer(
    settings: &Settings,
    layer: Layer,
    x: i32,
    y: i32,
) -> Result<(Chunk, impl Fn(i16, i16) -> Terrain + use<>), GenerationError> {
    settings.validate()?;
    let bounds = -CHUNK_LIMIT..=CHUNK_LIMIT;
    if !bounds.contains(&x) || !bounds.contains(&y) {
        return Err(GenerationError::ChunkOutOfRange { x, y });
    }
    let ground = Ground::new(settings);
    let caves = (layer != Layer::Surface)
        .then(|| Caverns::new(layer, settings.seed, x, y, |x, y| ground.sample(x, y)));
    let field = |salt, wavelength: f32| {
        let mut noise = FastNoiseLite::with_seed(settings.seed ^ salt);
        noise.set_frequency(Some(wavelength.recip()));
        noise
    };
    let moisture = field(0x4d01, 48.);
    let patch = field(0x4d02, 12.);
    let variation = field(0x4d03, 3.);
    let (left, bottom) = (x * SIDE - 1, y * SIDE - 1);
    let mut rows = Vec::with_capacity(STRIDE);
    for y in bottom..bottom + STRIDE as i32 {
        let mut row = Row {
            elevation: [0.0; STRIDE],
            terrain: [Terrain::DeepWater; STRIDE],
            features: [None; STRIDE],
            surface: [Surface::default(); STRIDE],
        };
        for col in 0..STRIDE {
            let x = left + col as i32;
            if let Some(caves) = &caves {
                let tile = caves.tile(x, y);
                row.elevation[col] = tile.elevation;
                row.terrain[col] = tile.terrain;
                row.features[col] = tile.feature;
                row.surface[col].rank = priority(settings.seed, x, y) as u8;
                continue;
            }
            (row.elevation[col], row.terrain[col]) = ground.sample(x, y);
            let sample =
                |field: &FastNoiseLite| (field.get_noise_2d(x as f32, y as f32) * 127.) as i8;
            row.surface[col] = Surface {
                moisture: sample(&moisture),
                patch: sample(&patch),
                variation: sample(&variation),
                rank: priority(settings.seed ^ 0x4d04 ^ row.terrain[col] as i32, x, y) as u8,
            };
        }
        rows.push(row);
    }
    let stairs = if let Some(field) = &caves {
        field.stairs
    } else {
        if settings.vegetation > 0.0 {
            populate_plants(&mut rows, &ground, settings, left, bottom);
        }
        landmarks::populate(&mut rows, settings.seed, left, bottom, |x, y| {
            ground.sample(x, y)
        })
    };
    let neighbor = move |dx: i16, dy: i16| {
        let (x, y) = (left + 1 + i32::from(dx), bottom + 1 + i32::from(dy));
        match &caves {
            Some(field) => field.terrain_at(x, y, |x, y| ground.sample(x, y)),
            None => ground.sample(x, y).1,
        }
    };
    Ok((
        Chunk {
            layer,
            rows,
            stairs,
        },
        neighbor,
    ))
}

fn populate_plants(rows: &mut [Row], ground: &Ground, settings: &Settings, left: i32, bottom: i32) {
    let mut forest = FastNoiseLite::with_seed(settings.seed ^ 0x4f21);
    forest.set_frequency(Some(0.035));
    for row in 0..STRIDE {
        for col in 0..STRIDE {
            let terrain = rows[row].terrain[col];
            if !matches!(terrain, Terrain::Grass | Terrain::Sand) {
                continue;
            }
            let x = left + col as i32;
            let y = bottom + row as i32;
            let Some(plant) = plant_at(settings, &forest, terrain, x, y) else {
                continue;
            };
            // Only a plant candidate in the margin can require another ground sample.
            let same_ground = |(dx, dy): (i32, i32)| {
                let (i, j) = ((col as i32 + dx) as usize, (row as i32 + dy) as usize);
                let neighbor = if i < STRIDE && j < STRIDE {
                    rows[j].terrain[i]
                } else {
                    ground.sample(x + dx, y + dy).1
                };
                neighbor == terrain
            };
            if [(0, 1), (0, -1), (1, 0), (-1, 0)]
                .into_iter()
                .all(same_ground)
            {
                rows[row].features[col] = Some(Feature::Plant(plant));
            }
        }
    }
}
