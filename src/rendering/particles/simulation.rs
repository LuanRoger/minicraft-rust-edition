use super::wind::{Field, Wind, WindSettings};
use crate::{lighting::Clouds, streaming::WorldConfig};
use bevy::{
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        render_resource::*,
        renderer::{RenderAdapter, RenderDevice, RenderQueue},
    },
};
use std::{str::FromStr, time::Duration};

#[cfg(test)]
mod tests;

const HZ: u32 = 60;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const MAX_STEPS: usize = 4;
const WORKGROUP: u32 = 64;
const RATES: [u32; 2] = [24, 12];
const TICKS_PER_FIELD_SAMPLE: u32 = 3;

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

    fn slots_per_effect(self) -> u32 {
        self.0 / RATES.len() as u32
    }

    pub(super) fn groups(self) -> u32 {
        self.0.div_ceil(WORKGROUP)
    }

    fn bytes(self) -> u64 {
        u64::from(self.0) * Particle::SHADER_SIZE.get()
    }

    pub(super) fn supported(self, device: &RenderDevice, adapter: &RenderAdapter) -> bool {
        let limits = device.limits();
        adapter
            .get_downlevel_capabilities()
            .flags
            .contains(DownlevelFlags::COMPUTE_SHADERS | DownlevelFlags::VERTEX_STORAGE)
            && limits.max_storage_buffers_per_shader_stage >= 2
            && limits.max_storage_buffer_binding_size >= self.bytes()
            && limits.max_buffer_size >= self.bytes()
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
    sequence_low: u32,
    sequence_high: u32,
}

#[derive(Clone, Copy, Default, ShaderType)]
struct Step {
    emitters: [Spawn; RATES.len()],
}

#[derive(Clone, Copy, Default, ShaderType)]
struct Input {
    step_count: u32,
    seed: u32,
    first_tick: u32,
    wind: Wind,
    steps: [Step; MAX_STEPS],
}

#[derive(Resource, Clone, Copy, Default)]
struct Frame {
    serial: u64,
    input: Input,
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

#[derive(Default)]
struct Emitter {
    carry: u32,
    sequence: u64,
}

impl Emitter {
    fn request(&mut self, rate: u32, slots: u32) -> Spawn {
        self.carry += rate;
        let count = self.carry / HZ;
        self.carry %= HZ;
        let sequence = self.sequence;
        self.sequence = sequence.wrapping_add(u64::from(count));
        Spawn {
            count,
            cursor: (sequence % u64::from(slots)) as u32,
            sequence_low: sequence as u32,
            sequence_high: (sequence >> 32) as u32,
        }
    }
}

#[derive(Resource)]
struct Simulation {
    capacity: Capacity,
    clock: Clock,
    emitters: [Emitter; RATES.len()],
    seed: Option<u32>,
}

impl Simulation {
    fn advance(&mut self, seed: u32, delta: Duration, single_step: bool) -> Input {
        if self.seed != Some(seed) {
            self.seed = Some(seed);
            self.clock.remainder = 0;
            self.clock.tick = 0;
            self.emitters = default();
        }
        let count = self.clock.advance(delta, single_step);
        let mut input = Input {
            step_count: count as u32,
            seed,
            first_tick: self.clock.tick,
            ..default()
        };
        self.clock.tick = self.clock.tick.wrapping_add(count as u32);
        for step in &mut input.steps[..count] {
            for ((emitter, spawn), rate) in
                self.emitters.iter_mut().zip(&mut step.emitters).zip(RATES)
            {
                *spawn = emitter.request(rate, self.capacity.slots_per_effect());
            }
        }
        input
    }
}

pub(super) fn install(app: &mut App, capacity: Capacity) {
    app.insert_resource(Simulation {
        capacity,
        clock: default(),
        emitters: default(),
        seed: None,
    })
    .init_resource::<WindSettings>()
    .init_resource::<Frame>()
    .add_systems(PostUpdate, prepare);
    app.sub_app_mut(RenderApp)
        .init_resource::<Frame>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, dispatch.in_set(RenderSystems::PrepareBindGroups));
}

fn prepare(
    time: Res<Time<Real>>,
    world: Res<WorldConfig>,
    wind: (Res<WindSettings>, Res<Clouds>),
    keys: Res<ButtonInput<KeyCode>>,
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
        world.settings.seed as u32,
        if toggle_pause {
            Duration::ZERO
        } else {
            time.delta()
        },
        controls && keys.just_pressed(KeyCode::KeyO),
    );
    frame.input.wind = wind.0.sample(&wind.1);
    frame.serial = frame.serial.wrapping_add(1);
    if dropped == 0 && simulation.clock.dropped_ticks > 0 {
        debug!("Particle simulation reached its {MAX_STEPS}-step frame cap");
    }
}

fn extract(frame: Extract<Res<Frame>>, mut output: ResMut<Frame>) {
    *output = **frame;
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
    wind: Option<Field>,
    uniform: UniformBuffer<Input>,
    bindings: Option<BindGroup>,
    seed: Option<u32>,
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
        let pipeline = device.create_compute_pipeline(&RawComputePipelineDescriptor {
            label: Some("particle simulation"),
            layout: None,
            module: &shader,
            entry_point: Some("simulate"),
            compilation_options: default(),
            cache: None,
        });
        Self {
            state: buffer("particle state", capacity.bytes()),
            dropped: buffer(
                "particle dropped spawns",
                (RATES.len() * size_of::<[u32; 2]>()) as u64,
            ),
            capacity,
            pipeline,
            wind: use_field.then(|| Field::new(device, &shader)),
            uniform: default(),
            bindings: None,
            seed: None,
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
    ) {
        if self.seed != Some(input.seed) {
            self.seed = Some(input.seed);
            encoder.clear_buffer(&self.state, 0, None);
            encoder.clear_buffer(&self.dropped, 0, None);
        }
        if input.step_count == 0 {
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
                uniform,
            ));
            if let Some(wind) = &self.wind {
                entries = entries.extend_sequential((&wind.view, &wind.sampler));
            }
            device.create_bind_group(
                "particle simulation",
                &self.pipeline.get_bind_group_layout(0).into(),
                &entries,
            )
        });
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
}

fn dispatch(
    gpu: Option<ResMut<GpuSimulation>>,
    frame: Res<Frame>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
) {
    let Some(mut gpu) = gpu else { return };
    if gpu.last_frame == Some(frame.serial) {
        return;
    }
    gpu.last_frame = Some(frame.serial);
    if frame.input.step_count == 0 && gpu.seed == Some(frame.input.seed) {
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
    );
    queue.submit([encoder.finish()]);
}
