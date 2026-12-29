use super::Settings;
use super::emission::{Pages, ParticleEmission, STYLES, Sites, Table};
use super::wind::{Wind, WindSettings};
use crate::{
    lighting::{
        Clouds, Sky, Weather,
        weather::{HZ, STEPS as MAX_STEPS},
    },
    rendering::{TerrainCamera, WaterSettings},
    streaming::{Stream, WorldConfig},
};
use bevy::{
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderAdapter, RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};
use std::time::Duration;

#[cfg(test)]
mod tests;

const NANOS_PER_SECOND: u128 = 1_000_000_000;
const WORKGROUP: u32 = 64;
pub(super) const IMPACT_CAPACITY: u64 = 512;
// Three counters followed by the 8-byte-aligned Impact array.
pub(super) const IMPACT_HEADER: u64 = 16;
const RIPPLE_SIDE: u32 = 160;
const RIPPLE_FORMAT: TextureFormat = TextureFormat::Rgba32Float;
const RIPPLE_USAGE: TextureUsages =
    TextureUsages::STORAGE_BINDING.union(TextureUsages::TEXTURE_BINDING);

#[derive(Clone, Resource, ExtractResource)]
#[extract_app(RenderApp)]
pub(crate) struct RippleMap(pub Handle<Image>);

fn create_ripple_map(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapter>,
) {
    if !Capacity::MIN.supported(&device, &adapter) {
        return;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: RIPPLE_SIDE,
            height: RIPPLE_SIDE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        RIPPLE_FORMAT,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.usage = RIPPLE_USAGE;
    commands.insert_resource(RippleMap(images.add(image)));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Capacity(u32);

impl Default for Capacity {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Capacity {
    pub(super) const MIN: Self = Self(2);
    pub(super) const DEFAULT: Self = Self(65_536);
    #[cfg(any(test, feature = "debug-tools"))]
    pub(super) const MAX: Self = Self(262_144);

    #[cfg(any(test, feature = "debug-tools"))]
    pub(super) fn new(count: u32) -> Option<Self> {
        ((Self::MIN.0..=Self::MAX.0).contains(&count) && count.is_multiple_of(2))
            .then_some(Self(count))
    }

    pub(super) fn get(self) -> u32 {
        self.0
    }

    fn budgets(self) -> [u32; STYLES] {
        let half = self.0 / 2;
        let alpha = half.div_ceil(2);
        // Reserve the last quarter of the alpha ring for procedural rain.
        [half, alpha - alpha / 4, half / 2]
    }

    pub(super) fn groups(self) -> u32 {
        self.0.div_ceil(WORKGROUP)
    }

    fn bytes(self) -> u64 {
        u64::from(self.0) * Particle::SHADER_SIZE.get()
    }

    pub(super) fn supported(self, device: &RenderDevice, adapter: &RenderAdapter) -> bool {
        let limits = device.limits();
        adapter.get_downlevel_capabilities().flags.contains(
            DownlevelFlags::COMPUTE_SHADERS
                | DownlevelFlags::VERTEX_STORAGE
                | DownlevelFlags::FRAGMENT_STORAGE,
        ) && limits.max_storage_buffers_per_shader_stage >= 5
            && limits.max_storage_textures_per_shader_stage >= 1
            && adapter
                .get_texture_format_features(RIPPLE_FORMAT)
                .allowed_usages
                .contains(RIPPLE_USAGE)
            && limits.max_compute_workgroups_per_dimension >= RIPPLE_SIDE.pow(2) / WORKGROUP
            && limits.max_storage_buffer_binding_size
                >= self.bytes().max(Table::BYTES).max(Table::OCCLUDER_BYTES)
            && limits.max_buffer_size >= self.bytes().max(Table::BYTES).max(Table::OCCLUDER_BYTES)
            && limits.max_uniform_buffer_binding_size >= Input::SHADER_SIZE.get()
            && limits.max_compute_workgroups_per_dimension >= self.groups()
            && limits.max_compute_invocations_per_workgroup >= WORKGROUP
            && limits.max_compute_workgroup_size_x >= WORKGROUP
    }
}

// ShaderType describes the storage layout; Rust struct memory is never uploaded.
#[derive(ShaderType)]
struct Particle {
    position: Vec2,
    velocity: Vec2,
    height: f32,
    vertical_velocity: f32,
    age: f32,
    lifetime: f32,
    rotation: f32,
    angular_velocity: f32,
    size: f32,
    seed: u32,
    color: Vec4,
}

#[derive(Clone, Copy, Default, ShaderType)]
struct Spawn {
    count: u32,
    cursor: u32,
    sites: [UVec4; 2],
}

#[derive(Clone, Copy, Default, ShaderType)]
struct Step {
    emitters: [Spawn; STYLES],
    rain: f32,
    night: f32,
    gust: Vec4,
    cloud: Vec4,
    ground: Vec2,
}

#[derive(Clone, Copy, Default, ShaderType)]
struct Input {
    step_count: u32,
    seed: u32,
    first_tick: u32,
    revision: u32,
    wind: Wind,
    region: Vec4,
    steps: [Step; MAX_STEPS],
    lifetime_scale: Vec4,
    count_lifecycle: u32,
    ordered_impacts: u32,
    shift: Vec2,
    origin: IVec2,
    sway: u32,
    suppress_impacts: u32,
    prior_edge: Vec2,
    fresh_pages: u32,
    resized: u32,
    plane: Vec4,
    shape: Vec4,
}

#[derive(Resource, Clone, Default)]
pub(super) struct Frame {
    pub(super) capacity: Capacity,
    serial: u64,
    input: Input,
    pages: Pages,
    clear: bool,
    #[cfg(feature = "debug-tools")]
    pub(super) emission_time: Duration,
}

#[derive(Default)]
struct Clock {
    remainder: u128,
    dropped_ticks: u128,
    paused: bool,
    tick: u32,
}

impl Clock {
    fn advance(&mut self, delta: Duration, single_step: bool) -> usize {
        if self.paused {
            return usize::from(single_step);
        }
        // Accumulate in units of 1/(60 * 10^9) seconds, with no rounding per tick.
        self.remainder += delta.as_nanos() * u128::from(HZ);
        let ticks = self.remainder / NANOS_PER_SECOND;
        self.remainder %= NANOS_PER_SECOND;
        let steps = ticks.min(MAX_STEPS as u128);
        self.dropped_ticks += ticks - steps;
        steps as usize
    }
}

#[derive(Resource)]
struct Simulation {
    capacity: Capacity,
    clock: Clock,
    cursors: [u32; STYLES],
    world: Option<(u32, u32)>,
}

impl Simulation {
    fn advance(&mut self, seed: u32, revision: u32, delta: Duration, single_step: bool) -> Input {
        if self.world != Some((seed, revision)) {
            self.world = Some((seed, revision));
            self.clock.remainder = 0;
            self.clock.tick = 0;
            self.cursors = default();
        }
        let count = self.clock.advance(delta, single_step);
        let input = Input {
            step_count: count as u32,
            seed,
            revision,
            first_tick: self.clock.tick,
            ..default()
        };
        self.clock.tick = self.clock.tick.wrapping_add(count as u32);
        input
    }

    fn emit(
        &mut self,
        input: &mut Input,
        pages: &Pages,
        bounds: Rect,
        sun: f32,
        density: [f32; 4],
    ) {
        let budgets = self.capacity.budgets();
        for (i, step) in input
            .steps
            .iter_mut()
            .take(input.step_count as usize)
            .enumerate()
        {
            step.night = 1. - super::emission::daylight(sun);
            pages.requests(
                input.first_tick.wrapping_add(i as u32),
                bounds,
                sun,
                density,
                |style, site| {
                    let request = &mut step.emitters[style];
                    let index = request.count as usize;
                    if index < 8 {
                        request.sites[index / 4][index % 4] = site;
                    }
                    request.count += 1;
                },
            );
            for ((spawn, cursor), budget) in
                step.emitters.iter_mut().zip(&mut self.cursors).zip(budgets)
            {
                spawn.cursor = *cursor;
                *cursor = (*cursor + spawn.count.min(8)) % budget.max(1);
            }
        }
    }
}

pub(super) fn install(app: &mut App) {
    app.add_plugins(ExtractResourcePlugin::<RippleMap>::default())
        .add_systems(Startup, create_ripple_map);
    app.insert_resource(Simulation {
        capacity: Capacity::DEFAULT,
        clock: default(),
        cursors: default(),
        world: None,
    })
    .init_resource::<WindSettings>()
    .init_resource::<ParticleEmission>()
    .init_resource::<Frame>()
    .add_systems(
        PostUpdate,
        (prepare.before(crate::rendering::water::sync_surface), emit)
            .chain()
            .after(crate::lighting::update_sky),
    );
    app.sub_app_mut(RenderApp)
        .init_resource::<Frame>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, dispatch.in_set(RenderSystems::PrepareBindGroups));
}

fn prepare(
    time: Res<Time<Virtual>>,
    (config, stream, mut previous): (Res<WorldConfig>, Res<Stream>, Local<IVec2>),
    (wind, clouds, mut water): (Res<WindSettings>, Res<Clouds>, ResMut<WaterSettings>),
    (weather, mut settings, mut ripple_tail): (Res<Weather>, ResMut<Settings>, Local<u32>),
    mut simulation: ResMut<Simulation>,
    mut frame: ResMut<Frame>,
    #[cfg(feature = "debug-tools")] tools: Res<super::tools::Overlay>,
) {
    let dropped = simulation.clock.dropped_ticks;
    frame.clear = settings.reset
        || frame.input.revision != stream.revision
        || simulation.capacity != settings.capacity
        || (!settings.enabled && simulation.clock.tick != 0);
    if frame.clear {
        settings.reset = false;
        simulation.capacity = settings.capacity;
        simulation.world = None;
    }
    frame.capacity = simulation.capacity;
    simulation.clock.paused = settings.paused || !settings.enabled;
    let single_step = settings.step;
    if settings.step {
        settings.step = false;
    }
    frame.input = simulation.advance(
        settings.seed.unwrap_or(config.settings.seed as u32),
        stream.revision,
        time.delta(),
        settings.enabled && single_step,
    );
    frame.input.wind = wind.sample(&clouds);
    if stream.layer.underground() {
        frame.input.wind.ground = Vec2::ZERO;
    }
    let origin = stream.origin_pixels();
    frame.input.shift = (origin - *previous).as_vec2();
    *previous = origin;
    frame.input.origin = origin;
    frame.input.sway = u32::from(weather.sway && !stream.layer.underground());
    frame.input.suppress_impacts = u32::from(!settings.impacts);
    let [plane, shape, _] = clouds.texels();
    frame.input.plane = plane;
    frame.input.shape = shape;
    frame.input.lifetime_scale = Vec4::from_array(settings.lifetime);
    #[cfg(feature = "debug-tools")]
    {
        frame.input.count_lifecycle = u32::from(tools.collect);
        frame.input.ordered_impacts = u32::from(settings.direct);
    }
    let step_count = frame.input.step_count as usize;
    for (i, step) in frame.input.steps[..step_count].iter_mut().enumerate() {
        if stream.layer.underground() {
            step.rain = 0.;
            step.gust = Vec4::ZERO;
            step.ground = Vec2::ZERO;
            continue;
        }
        let sample = if weather.steps == step_count {
            weather.samples[i]
        } else {
            weather.sample(&clouds)
        };
        step.rain = sample.rain * settings.density[3] * f32::from(settings.effects[3]);
        step.gust = sample.gust;
        step.cloud = sample.cloud.extend(0.);
        step.ground = (sample.gust.zw() * wind.ground_scale).clamp_length_max(20.);
    }
    if frame.clear {
        *ripple_tail = 0;
    }
    if settings.impacts
        && frame.input.steps[..frame.input.step_count as usize]
            .iter()
            .any(|step| step.rain > 0.)
    {
        *ripple_tail = 2 * HZ;
    }
    *ripple_tail = ripple_tail.saturating_sub(frame.input.step_count);
    let wet = settings.enabled && settings.effects[3] && settings.impacts && *ripple_tail != 0;
    if water.rain_ripples_active != wet {
        water.rain_ripples_active = wet;
    }
    frame.serial = frame.serial.wrapping_add(1);
    if dropped == 0 && simulation.clock.dropped_ticks > 0 {
        debug!("Particle simulation reached its {MAX_STEPS}-step frame cap");
    }
}

fn emit(
    mut simulation: ResMut<Simulation>,
    mut frame: ResMut<Frame>,
    (mut region, mut last): (ResMut<ParticleEmission>, Local<Option<(Rect, u32)>>),
    sites: Query<&Sites>,
    settings: Res<Settings>,
    camera: Single<(&Transform, &Camera), With<TerrainCamera>>,
    sky: Res<Sky>,
) {
    #[cfg(feature = "debug-tools")]
    let start = bevy::platform::time::Instant::now();
    let (transform, camera) = *camera;
    let size = camera.physical_target_size().unwrap_or_default().as_vec2();
    if frame.clear {
        *region = default();
        *last = None;
    }
    region.shift(frame.input.shift);
    let bounds = region.bounds(transform.translation.truncate(), size);
    // Let particles born near the edge finish moving before retirement.
    let outer = bounds.inflate(192.);
    frame.input.region = Vec4::new(outer.min.x, outer.min.y, outer.max.x, outer.max.y);
    let pages = Pages::collect(sites.iter(), frame.input.revision);
    // A page can arrive on a render frame without a simulation tick. Keep
    // the last simulated coverage until its drops can actually be restored.
    let mask = pages.surface_mask();
    let (prior, resident) = last.get_or_insert((outer, 0));
    prior.min -= frame.input.shift;
    prior.max -= frame.input.shift;
    frame.input.prior_edge = prior.min;
    frame.input.fresh_pages = mask & !*resident;
    frame.input.resized = u32::from(prior.size() != outer.size());
    if frame.input.step_count != 0 {
        *last = Some((outer, mask));
    }
    let density = std::array::from_fn(|effect| {
        settings.density[effect] * f32::from(settings.effects[effect])
    });
    simulation.emit(
        &mut frame.input,
        &pages,
        bounds,
        sky.sun.direction.z,
        density,
    );
    frame.pages = pages;
    #[cfg(feature = "debug-tools")]
    {
        frame.emission_time = start.elapsed();
    }
}

fn extract(frame: Extract<Res<Frame>>, mut output: ResMut<Frame>) {
    output.clone_from(&**frame);
}

fn shader(device: &RenderDevice) -> ShaderModule {
    let sampling =
        "fn turbulence(position: vec2<f32>, tick: u32, first_tick: u32, seed: u32) -> vec2<f32> {
            return world_curl(position, tick, seed);
        }";
    let common = concat!(
        include_str!("../../shaders/particle_state.wgsl"),
        "\n",
        include_str!("../../shaders/particle_wind.wgsl"),
        include_str!("../../shaders/lighting/gust.wesl"),
        include_str!("../../shaders/lighting/clouds.wesl"),
        "\n",
        include_str!("../../shaders/particle_simulation.wgsl"),
        include_str!("../../shaders/particle_impact.wgsl"),
    );
    device
        .wgpu_device()
        .create_shader_module(ShaderModuleDescriptor {
            label: Some("particle simulation"),
            source: ShaderSource::Wgsl(format!("{common}\n{sampling}").into()),
        })
}

#[derive(Resource)]
pub(super) struct GpuSimulation {
    pub(super) state: Buffer,
    pub(super) dropped: Buffer,
    pub(super) capacity: Capacity,
    pipeline: ComputePipeline,
    consume: ComputePipeline,
    resolve: ComputePipeline,
    pub(super) impacts: Buffer,
    winners: Buffer,
    pub(super) ripples: Buffer,
    #[cfg(feature = "debug-tools")]
    pub(super) dispatches: u32,
    consume_bindings: Option<BindGroup>,
    resolve_bindings: Option<(TextureView, BindGroup)>,
    rain_tail: u32,
    uniform: UniformBuffer<Input>,
    bindings: Option<BindGroup>,
    world: Option<(u32, u32)>,
    pub(super) sites: Table,
    last_frame: Option<u64>,
}

impl GpuSimulation {
    pub(super) fn new(
        device: &RenderDevice,
        capacity: Capacity,
        extra_usage: BufferUsages,
    ) -> Self {
        let shader = shader(device);
        let buffer = |label, size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | extra_usage,
                mapped_at_creation: false,
            })
        };
        let pipeline = |entry| {
            device.create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &shader,
                entry_point: Some(entry),
                compilation_options: default(),
                cache: None,
            })
        };
        Self {
            state: buffer("particle state", capacity.bytes()),
            dropped: buffer(
                "particle dropped spawns",
                ((STYLES + 1) * size_of::<[u32; 2]>()) as u64,
            ),
            capacity,
            pipeline: pipeline("simulate"),
            consume: pipeline("consume_impacts"),
            resolve: pipeline("resolve_ripples"),
            impacts: buffer(
                "particle impact queue",
                IMPACT_HEADER + IMPACT_CAPACITY * 32,
            ),
            winners: buffer("ripple bin winners", u64::from(RIPPLE_SIDE.pow(2)) * 4),
            ripples: buffer("ripple bins", u64::from(RIPPLE_SIDE.pow(2)) * 16),
            consume_bindings: None,
            resolve_bindings: None,
            rain_tail: 0,
            uniform: default(),
            bindings: None,
            world: None,
            sites: Table::new(device),
            last_frame: None,
            #[cfg(feature = "debug-tools")]
            dispatches: 0,
        }
    }

    fn encode(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        input: Input,
        diagnostics: Option<&DiagnosticsRecorder>,
        ripple_map: Option<&TextureView>,
    ) {
        let reset = self.world != Some((input.seed, input.revision));
        if reset {
            self.world = Some((input.seed, input.revision));
            encoder.clear_buffer(&self.state, 0, None);
            encoder.clear_buffer(&self.dropped, 0, None);
            encoder.clear_buffer(&self.ripples, 0, None);
            self.rain_tail = 0;
        }
        if input.step_count == 0 && !reset && input.shift == Vec2::ZERO {
            return;
        }
        self.uniform.set(input);
        self.uniform.write_buffer(device, queue);
        let uniform = self
            .uniform
            .binding()
            .expect("particle input uploaded above");
        let bindings = self.bindings.get_or_insert_with(|| {
            let mut entries = DynamicBindGroupEntries::sequential((
                self.state.as_entire_binding(),
                self.dropped.as_entire_binding(),
                uniform.clone(),
                self.sites.buffer.as_entire_binding(),
            ));
            entries = entries.extend_with_indices((
                (7, self.sites.surface.as_entire_binding()),
                (8, self.impacts.as_entire_binding()),
            ));
            device.create_bind_group(
                "particle simulation",
                &self.pipeline.get_bind_group_layout(0).into(),
                &entries,
            )
        });
        encoder.clear_buffer(
            &self.impacts,
            0,
            Some(if reset { IMPACT_HEADER } else { 8 }),
        );
        #[cfg(feature = "debug-tools")]
        {
            self.dispatches = 1;
        }
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("particle simulation"),
                ..default()
            });
            let span = diagnostics.pass_span(&mut pass, "particle_simulation");
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &**bindings, &[]);
            pass.dispatch_workgroups(self.capacity.groups(), 1, 1);
            span.end(&mut pass);
        }

        if input.suppress_impacts == 0
            && input.steps[..input.step_count as usize]
                .iter()
                .any(|step| step.rain > 0.)
        {
            self.rain_tail = 2 * HZ;
        }
        let active = self.rain_tail != 0;
        self.rain_tail = self.rain_tail.saturating_sub(input.step_count);
        if !active && !reset {
            return;
        }
        encoder.clear_buffer(&self.winners, 0, None);
        #[cfg(feature = "debug-tools")]
        {
            self.dispatches += 1;
        }
        let consume = self.consume_bindings.get_or_insert_with(|| {
            device.create_bind_group(
                "particle impact consumer",
                &self.consume.get_bind_group_layout(0).into(),
                &BindGroupEntries::with_indices((
                    (0, self.state.as_entire_binding()),
                    (1, self.dropped.as_entire_binding()),
                    (2, uniform.clone()),
                    (8, self.impacts.as_entire_binding()),
                    (9, self.winners.as_entire_binding()),
                )),
            )
        });
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        let span = diagnostics.pass_span(&mut pass, "particle_impacts");
        pass.set_pipeline(&self.consume);
        pass.set_bind_group(0, &**consume, &[]);
        pass.dispatch_workgroups(IMPACT_CAPACITY as u32 / WORKGROUP, 1, 1);
        span.end(&mut pass);
        drop(pass);

        let Some(map) = ripple_map else { return };
        #[cfg(feature = "debug-tools")]
        {
            self.dispatches += 1;
        }
        if self
            .resolve_bindings
            .as_ref()
            .is_none_or(|(view, _)| view.id() != map.id())
        {
            self.resolve_bindings = Some((
                map.clone(),
                device.create_bind_group(
                    "particle ripple resolve",
                    &self.resolve.get_bind_group_layout(0).into(),
                    &BindGroupEntries::with_indices((
                        (2, uniform),
                        (8, self.impacts.as_entire_binding()),
                        (9, self.winners.as_entire_binding()),
                        (10, self.ripples.as_entire_binding()),
                        (11, map),
                    )),
                ),
            ));
        }
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
        let span = diagnostics.pass_span(&mut pass, "particle_ripples");
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, &*self.resolve_bindings.as_ref().unwrap().1, &[]);
        pass.dispatch_workgroups(RIPPLE_SIDE.pow(2) / WORKGROUP, 1, 1);
        span.end(&mut pass);
    }
}

pub(super) fn dispatch(
    gpu: Option<ResMut<GpuSimulation>>,
    frame: Res<Frame>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
    ripple_map: Option<Res<RippleMap>>,
    images: Res<RenderAssets<GpuImage>>,
) {
    let Some(mut gpu) = gpu else { return };
    #[cfg(feature = "debug-tools")]
    {
        gpu.dispatches = 0;
    }
    if gpu.last_frame == Some(frame.serial) {
        return;
    }
    gpu.last_frame = Some(frame.serial);
    if frame.clear {
        gpu.world = None;
    }
    gpu.sites.sync(&queue, &frame.pages);
    if frame.input.step_count == 0
        && frame.input.shift == Vec2::ZERO
        && gpu.world == Some((frame.input.seed, frame.input.revision))
    {
        return;
    }
    // Submit once before camera rendering. A substep only touches the slot owned
    // by its invocation, so several substeps can run inside one dispatch.
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    gpu.encode(
        &device,
        &queue,
        &mut encoder,
        frame.input,
        diagnostics.as_deref(),
        ripple_map
            .and_then(|map| images.get(&map.0))
            .map(|image| &image.texture_view),
    );
    queue.submit([encoder.finish()]);
}

#[cfg(feature = "debug-tools")]
impl GpuSimulation {
    pub(super) fn memory_bytes(&self) -> u64 {
        self.state.size()
            + self.dropped.size()
            + self.impacts.size()
            + self.winners.size()
            + 2 * self.ripples.size()
            + Table::BYTES
            + Table::OCCLUDER_BYTES
            + Table::SURFACE_BYTES
    }
}
