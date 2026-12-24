use super::emission::{Pages, ParticleEmission, STYLES, Sites, Table};
use super::wind::{Field, Wind, WindSettings};
use crate::{
    lighting::{Clouds, Sky},
    rendering::TerrainCamera,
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
use std::{str::FromStr, time::Duration};

#[cfg(test)]
mod tests;

const HZ: u32 = 60;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const MAX_STEPS: usize = 4;
const WORKGROUP: u32 = 64;
const TICKS_PER_FIELD_SAMPLE: u32 = 3;
const IMPACT_CAPACITY: u64 = 512;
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
    capacity: Res<Simulation>,
) {
    if !capacity.capacity.supported(&device, &adapter) {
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

#[derive(Clone, Copy)]
pub(super) struct Capacity(u32);

impl FromStr for Capacity {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let count = value.parse::<u32>().map_err(|_| "invalid capacity")?;
        if !(2..=262_144).contains(&count) || count % 2 != 0 {
            return Err("capacity must be even and within 2..=262144");
        }
        Ok(Self(count))
    }
}

impl Capacity {
    pub(super) const DEFAULT: Self = Self(65_536);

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
}

#[derive(Resource, Default)]
struct Rain {
    current: f32,
    target: f32,
}

impl Rain {
    fn advance(&mut self, input: &mut Input) {
        let rate = 0.5 / HZ as f32;
        for step in &mut input.steps[..input.step_count as usize] {
            self.current += (self.target - self.current).clamp(-rate, rate);
            step.rain = self.current;
        }
    }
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
}

#[derive(Resource, Clone, Default)]
pub(super) struct Frame {
    serial: u64,
    input: Input,
    pages: Pages,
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

    fn emit(&mut self, input: &mut Input, pages: &Pages, bounds: Rect, sun: f32) {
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

pub(super) fn install(app: &mut App, capacity: Capacity, rain: f32) {
    app.add_plugins(ExtractResourcePlugin::<RippleMap>::default())
        .add_systems(Startup, create_ripple_map);
    app.insert_resource(Rain {
        target: rain,
        ..default()
    });
    app.insert_resource(Simulation {
        capacity,
        clock: default(),
        cursors: default(),
        world: None,
    })
    .init_resource::<WindSettings>()
    .init_resource::<ParticleEmission>()
    .init_resource::<Frame>()
    .add_systems(
        PostUpdate,
        (prepare, emit.after(crate::lighting::update_sky)).chain(),
    );
    app.sub_app_mut(RenderApp)
        .init_resource::<Frame>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, dispatch.in_set(RenderSystems::PrepareBindGroups));
}

fn prepare(
    time: Res<Time<Real>>,
    world: (Res<WorldConfig>, Res<Stream>),
    wind: (Res<WindSettings>, Res<Clouds>),
    (keys, mut rain): (Res<ButtonInput<KeyCode>>, ResMut<Rain>),
    mut simulation: ResMut<Simulation>,
    mut frame: ResMut<Frame>,
    #[cfg(feature = "debug-tools")] egui: Res<bevy_egui::input::EguiWantsInput>,
) {
    #[cfg(feature = "debug-tools")]
    let controls = !egui.wants_any_keyboard_input();
    #[cfg(not(feature = "debug-tools"))]
    let controls = true;
    let toggle_pause = controls && keys.just_pressed(KeyCode::KeyP);
    if toggle_pause {
        simulation.clock.paused = !simulation.clock.paused;
        info!(
            "Particles paused: {}; total dropped simulation time: {:.3} s",
            simulation.clock.paused,
            simulation.clock.dropped_ticks as f64 / f64::from(HZ),
        );
    }
    let dropped = simulation.clock.dropped_ticks;
    frame.input = simulation.advance(
        world.0.settings.seed as u32,
        world.1.revision,
        if toggle_pause {
            Duration::ZERO
        } else {
            time.delta()
        },
        controls && keys.just_pressed(KeyCode::KeyO),
    );
    frame.input.wind = wind.0.sample(&wind.1);
    if controls {
        if keys.just_pressed(KeyCode::BracketLeft) {
            rain.target = (rain.target - 0.25).max(0.);
        }
        if keys.just_pressed(KeyCode::BracketRight) {
            rain.target = (rain.target + 0.25).min(1.);
        }
    }
    rain.advance(&mut frame.input);
    frame.serial = frame.serial.wrapping_add(1);
    if dropped == 0 && simulation.clock.dropped_ticks > 0 {
        debug!("Particle simulation reached its {MAX_STEPS}-step frame cap");
    }
}

fn emit(
    mut simulation: ResMut<Simulation>,
    mut frame: ResMut<Frame>,
    mut region: ResMut<ParticleEmission>,
    sites: Query<&Sites>,
    camera: Single<(&Transform, &Camera), With<TerrainCamera>>,
    sky: Res<Sky>,
) {
    let (transform, camera) = *camera;
    let size = camera.physical_target_size().unwrap_or_default().as_vec2();
    let bounds = region.bounds(transform.translation.truncate(), size);
    // Let particles born near the edge finish moving before retirement.
    let outer = bounds.inflate(192.);
    frame.input.region = Vec4::new(outer.min.x, outer.min.y, outer.max.x, outer.max.y);
    let pages = Pages::collect(sites.iter(), frame.input.revision);
    simulation.emit(&mut frame.input, &pages, bounds, sky.sun.direction.z);
    frame.pages = pages;
}

fn extract(frame: Extract<Res<Frame>>, mut output: ResMut<Frame>) {
    output.clone_from(&**frame);
}

fn shader(device: &RenderDevice, use_field: bool) -> ShaderModule {
    let sampling = if use_field {
        include_str!("../../shaders/particle_wind_field.wgsl")
    } else {
        "fn turbulence(position: vec2<f32>, tick: u32, first_tick: u32, seed: u32) -> vec2<f32> {
            return world_curl(position, tick, seed);
        }"
    };
    let common = concat!(
        include_str!("../../shaders/particle_state.wgsl"),
        "\n",
        include_str!("../../shaders/particle_wind.wgsl"),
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
    dropped: Buffer,
    pub(super) capacity: Capacity,
    pipeline: ComputePipeline,
    consume: ComputePipeline,
    resolve: ComputePipeline,
    impacts: Buffer,
    winners: Buffer,
    ripples: Buffer,
    consume_bindings: Option<BindGroup>,
    resolve_bindings: Option<(TextureView, BindGroup)>,
    rain_tail: u32,
    wind: Option<Field>,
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
        use_field: bool,
    ) -> Self {
        let shader = shader(device, use_field);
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
                (STYLES * size_of::<[u32; 2]>()) as u64,
            ),
            capacity,
            pipeline: pipeline("simulate"),
            consume: pipeline("consume_impacts"),
            resolve: pipeline("resolve_ripples"),
            impacts: buffer("particle impact queue", 8 + IMPACT_CAPACITY * 32),
            winners: buffer("ripple bin winners", u64::from(RIPPLE_SIDE.pow(2)) * 4),
            ripples: buffer("ripple bins", u64::from(RIPPLE_SIDE.pow(2)) * 16),
            consume_bindings: None,
            resolve_bindings: None,
            rain_tail: 0,
            wind: use_field.then(|| Field::new(device, &shader)),
            uniform: default(),
            bindings: None,
            world: None,
            sites: Table::new(device),
            last_frame: None,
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
        if input.step_count == 0 && !reset {
            return;
        }
        self.uniform.set(input);
        self.uniform.write_buffer(device, queue);
        let uniform = self
            .uniform
            .binding()
            .expect("particle input uploaded above");
        if let Some(wind) = &mut self.wind {
            wind.encode(
                device,
                encoder,
                uniform.clone(),
                (input.seed, input.first_tick / TICKS_PER_FIELD_SAMPLE),
                diagnostics,
            );
        }
        let bindings = self.bindings.get_or_insert_with(|| {
            let mut entries = DynamicBindGroupEntries::sequential((
                self.state.as_entire_binding(),
                self.dropped.as_entire_binding(),
                uniform.clone(),
                self.sites.buffer.as_entire_binding(),
            ));
            if let Some(wind) = &self.wind {
                entries = entries.extend_sequential((&wind.view, &wind.sampler));
            }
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
        encoder.clear_buffer(&self.impacts, 0, Some(4));
        if reset {
            encoder.clear_buffer(&self.impacts, 4, Some(4));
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

        if input.steps[..input.step_count as usize]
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
        let consume = self.consume_bindings.get_or_insert_with(|| {
            device.create_bind_group(
                "particle impact consumer",
                &self.consume.get_bind_group_layout(0).into(),
                &BindGroupEntries::with_indices((
                    (0, self.state.as_entire_binding()),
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
    if gpu.last_frame == Some(frame.serial) {
        return;
    }
    gpu.last_frame = Some(frame.serial);
    gpu.sites.sync(&queue, &frame.pages);
    if frame.input.step_count == 0 && gpu.world == Some((frame.input.seed, frame.input.revision)) {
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
