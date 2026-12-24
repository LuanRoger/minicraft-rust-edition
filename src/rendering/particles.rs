use super::TerrainCamera;
mod drawing;
mod emission;
mod lights;
pub(crate) use emission::{ParticleEmission, Sites};
pub(crate) use lights::ParticleLightMap;
pub(crate) use simulation::RippleMap;
mod simulation;
mod wind;

#[cfg(feature = "debug-tools")]
pub(crate) use wind::WindSettings;

use bevy::{
    core_pipeline::{Core2d, Core2dSystems},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_resource::*,
        renderer::{RenderAdapter, RenderContext, RenderDevice, RenderQueue, ViewQuery},
        view::{ViewTarget, ViewUniformOffset, ViewUniforms},
    },
};

const COUNT: u32 = 4;
const POSITION_BYTES: u64 = COUNT as u64 * 8;
const ARGS_BYTES: u64 = 16;
const HDR: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
struct ParticleView;

pub(crate) fn install(app: &mut App) {
    let mut mode = None;
    let mut direct = false;
    let mut wind_field = false;
    let mut rain = None;
    let mut presentation = drawing::Presentation::default();
    for arg in std::env::args().skip(1) {
        let requested = match arg.as_str() {
            "--particle-spike" => Mode::Spike,
            "--particles" => Mode::Simulation(simulation::Capacity::DEFAULT),
            "--particle-rain-flipbook" => {
                presentation.rain_flipbook = true;
                continue;
            }
            "--particle-direct" => {
                direct = true;
                continue;
            }
            "--particle-smooth" => {
                presentation.smooth = true;
                continue;
            }
            "--particle-unlit" => {
                presentation.unlit = true;
                continue;
            }
            "--particle-pixel-glow" => {
                presentation.pixel_glow = true;
                continue;
            }
            "--particle-visual-hz=12" => {
                presentation.animation_hz = 12;
                continue;
            }
            "--particle-visual-hz=24" => {
                presentation.animation_hz = 24;
                continue;
            }
            "--particle-wind-field" => {
                wind_field = true;
                continue;
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--particle-rain=") {
                    rain = Some(
                        value
                            .parse::<f32>()
                            .ok()
                            .filter(|n| (0.0..=1.0).contains(n))
                            .expect("use --particle-rain=<0 to 1>"),
                    );
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--particle-lights=") {
                    presentation.lights = match value {
                        "0" => 0,
                        "8" => 8,
                        "32" => 32,
                        _ => panic!("use --particle-lights=0|8|32"),
                    };
                    continue;
                }
                let Some(value) = arg.strip_prefix("--particles=") else {
                    continue;
                };
                Mode::Simulation(
                    value
                        .parse()
                        .expect("use --particles=<even capacity from 2 to 262144>"),
                )
            }
        };
        assert!(
            mode.replace(requested).is_none(),
            "select one particle mode"
        );
    }
    assert!(
        !(direct || wind_field || presentation.enabled() || rain.is_some())
            || matches!(mode, Some(Mode::Simulation(_))),
        "particle rendering options require --particles"
    );
    let Some(mode) = mode else { return };
    if let Mode::Simulation(capacity) = mode {
        simulation::install(app, capacity, rain.unwrap_or_default());
        app.sub_app_mut(RenderApp)
            .insert_resource(wind::UseField(wind_field));
        drawing::install(app, direct, presentation);
    }
    app.add_plugins(ExtractComponentPlugin::<ParticleView>::default())
        .add_systems(PostStartup, mark_view);
    let render = app.sub_app_mut(RenderApp);
    render
        .insert_resource(mode)
        .add_systems(RenderStartup, setup);
    if matches!(mode, Mode::Spike) {
        render
            .add_systems(
                Render,
                dispatch_spike.in_set(RenderSystems::PrepareBindGroups),
            )
            .add_systems(
                Core2d,
                draw_spike
                    .after(Core2dSystems::MainPass)
                    .before(Core2dSystems::EarlyPostProcess),
            );
    }
}

fn mark_view(mut commands: Commands, camera: Single<Entity, With<TerrainCamera>>) {
    commands.entity(*camera).insert(ParticleView);
}

#[derive(Resource, Clone, Copy)]
enum Mode {
    Spike,
    Simulation(simulation::Capacity),
}

#[derive(Resource)]
struct ParticleDraw {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    storage: Option<Buffer>,
    indirect: Option<Buffer>,
    count: u32,
}

#[derive(Resource)]
struct SpikeCompute {
    pipeline: ComputePipeline,
    inputs: BindGroup,
    positions: Buffer,
    indirect: Option<Buffer>,
}

fn setup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapter>,
    mode: Res<Mode>,
    wind_field: Option<Res<wind::UseField>>,
) {
    if let Mode::Simulation(capacity) = *mode {
        if !capacity.supported(&device, &adapter) {
            warn!(
                "Particles effective mode: off (device cannot simulate {} slots)",
                capacity.get()
            );
            return;
        }
        let requested_field = wind_field.is_some_and(|field| field.0);
        let use_field = requested_field && wind::Field::supported(&device, &adapter);
        if requested_field && !use_field {
            warn!("Particle wind texture unavailable; using direct curl noise");
        }
        info!(
            "Particle wind mode: {}",
            if use_field {
                "shared texture"
            } else {
                "direct curl noise"
            }
        );
        let simulation =
            simulation::GpuSimulation::new(&device, capacity, BufferUsages::empty(), use_field);
        commands.insert_resource(simulation);
        return;
    }
    let limits = device.limits();
    let downlevel = adapter.get_downlevel_capabilities();
    let features = device.features();
    let gpu = downlevel
        .flags
        .contains(DownlevelFlags::COMPUTE_SHADERS | DownlevelFlags::VERTEX_STORAGE)
        && limits.max_storage_buffers_per_shader_stage >= 1
        && limits.max_storage_buffer_binding_size >= POSITION_BYTES
        && limits.max_buffer_size >= POSITION_BYTES
        && limits.max_compute_workgroups_per_dimension >= 1
        && limits.max_compute_invocations_per_workgroup >= COUNT
        && limits.max_compute_workgroup_size_x >= COUNT;
    let indirect = gpu
        && downlevel.flags.contains(DownlevelFlags::INDIRECT_EXECUTION)
        && limits.max_storage_buffers_per_shader_stage >= 2;
    let mode = match (gpu, indirect) {
        (true, true) => "compute + indirect",
        (true, false) => "compute + fixed direct draw",
        (false, _) => "vertex-only fixed quads",
    };
    info!("Particle spike adapter: {:?}", adapter.get_info());
    info!("Particle spike device: {features:?}; {limits:?}; {downlevel:?}");
    for format in [
        HDR,
        TextureFormat::Bgra8UnormSrgb,
        TextureFormat::Rgba8Unorm,
        TextureFormat::Rgba16Uint,
        TextureFormat::Rgba32Float,
    ] {
        info!(
            "Particle spike adapter format {format:?}: {:?}",
            adapter.get_texture_format_features(format)
        );
    }
    info!("Particle spike effective mode: {mode}");

    let shader = device
        .wgpu_device()
        .create_shader_module(ShaderModuleDescriptor {
            label: Some("particle spike"),
            source: ShaderSource::Wgsl(include_str!("../shaders/particle_spike.wgsl").into()),
        });
    let compute = gpu.then(|| SpikeCompute::new(&device, &shader, indirect));
    let (storage, indirect) = compute.as_ref().map_or((None, None), |compute| {
        (Some(compute.positions.clone()), compute.indirect.clone())
    });
    commands.insert_resource(ParticleDraw::new(
        &device,
        &shader,
        (if gpu { "vertex_gpu" } else { "vertex_fixed" }, "fragment"),
        storage,
        indirect,
        COUNT,
    ));
    if let Some(compute) = compute {
        commands.insert_resource(compute);
    }
}

impl ParticleDraw {
    fn new(
        device: &RenderDevice,
        shader: &ShaderModule,
        (vertex, fragment): (&str, &str),
        storage: Option<Buffer>,
        indirect: Option<Buffer>,
        count: u32,
    ) -> Self {
        let binding = |index, ty, dynamic, bytes| BindGroupLayoutEntry {
            binding: index,
            visibility: ShaderStages::VERTEX,
            ty: BindingType::Buffer {
                ty,
                has_dynamic_offset: dynamic,
                min_binding_size: BufferSize::new(bytes),
            },
            count: None,
        };
        let mut entries = vec![binding(0, BufferBindingType::Uniform, true, 64)];
        if let Some(buffer) = &storage {
            entries.push(binding(
                1,
                BufferBindingType::Storage { read_only: true },
                false,
                buffer.size(),
            ));
        }
        let layout = device.create_bind_group_layout("particle spike draw", &entries);
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("particle draw"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&RawRenderPipelineDescriptor {
            label: Some("particle draw"),
            layout: Some(&pipeline_layout),
            vertex: RawVertexState {
                module: shader,
                entry_point: Some(vertex),
                compilation_options: default(),
                buffers: &[],
            },
            fragment: Some(RawFragmentState {
                module: shader,
                entry_point: Some(fragment),
                compilation_options: default(),
                targets: &[Some(ColorTargetState {
                    format: HDR,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: default(),
            depth_stencil: None,
            multisample: default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            layout,
            storage,
            indirect,
            count,
        }
    }
}

impl SpikeCompute {
    fn new(device: &RenderDevice, shader: &ShaderModule, indirect: bool) -> Self {
        let pipeline = device.create_compute_pipeline(&RawComputePipelineDescriptor {
            label: Some("particle spike compute"),
            layout: None,
            module: shader,
            entry_point: Some(if indirect {
                "compute_indirect"
            } else {
                "compute_direct"
            }),
            compilation_options: default(),
            cache: None,
        });
        let buffer = |label, size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let positions = buffer(
            "particle spike positions",
            POSITION_BYTES,
            BufferUsages::empty(),
        );
        let indirect = indirect.then(|| {
            buffer(
                "particle spike draw args",
                ARGS_BYTES,
                BufferUsages::INDIRECT,
            )
        });
        let mut entries = vec![BindGroupEntry {
            binding: 0,
            resource: positions.as_entire_binding(),
        }];
        if let Some(args) = &indirect {
            entries.push(BindGroupEntry {
                binding: 1,
                resource: args.as_entire_binding(),
            });
        }
        let inputs = device.create_bind_group(
            "particle spike compute",
            &pipeline.get_bind_group_layout(0).into(),
            &entries,
        );
        Self {
            pipeline,
            inputs,
            positions,
            indirect,
        }
    }
}

fn dispatch_spike(
    compute: Option<Res<SpikeCompute>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
) {
    let Some(compute) = compute else {
        return;
    };
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("particle spike compute"),
            ..default()
        });
        let recorder = diagnostics.as_deref();
        let span = recorder.pass_span(&mut pass, "particle_spike_compute");
        pass.set_pipeline(&compute.pipeline);
        pass.set_bind_group(0, &*compute.inputs, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        span.end(&mut pass);
    }
    // This submission precedes camera rendering. It runs once, independent of views.
    queue.submit([encoder.finish()]);
}

fn draw_spike(
    particles: Option<Res<ParticleDraw>>,
    device: Res<RenderDevice>,
    views: Res<ViewUniforms>,
    view: ViewQuery<(&ViewTarget, &ViewUniformOffset), With<ParticleView>>,
    mut context: RenderContext,
    mut cached: Local<Option<(BufferId, BindGroup)>>,
) {
    let (target, offset) = view.into_inner();
    let (Some(particles), Some(buffer), Some(uniform)) =
        (particles, views.uniforms.buffer(), views.uniforms.binding())
    else {
        return;
    };
    if target.main_texture_format() != HDR {
        return;
    }
    if cached.as_ref().is_some_and(|(id, _)| *id != buffer.id()) {
        *cached = None;
    }
    let (_, bindings) = cached.get_or_insert_with(|| {
        let mut entries = vec![BindGroupEntry {
            binding: 0,
            resource: uniform,
        }];
        if let Some(storage) = &particles.storage {
            entries.push(BindGroupEntry {
                binding: 1,
                resource: storage.as_entire_binding(),
            });
        }
        (
            buffer.id(),
            device.create_bind_group("particle draw", &particles.layout, &entries),
        )
    });
    let diagnostics = context.diagnostic_recorder();
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("particle draw"),
        color_attachments: &[Some(target.get_color_attachment())],
        ..default()
    });
    let recorder = diagnostics.as_deref();
    let span = recorder.pass_span(&mut pass, "particle_draw");
    pass.set_render_pipeline(&particles.pipeline);
    pass.set_bind_group(0, bindings, &[offset.offset]);
    if let Some(args) = &particles.indirect {
        pass.draw_indirect(args, 0);
    } else {
        pass.draw(0..6, 0..particles.count);
    }
    span.end(&mut pass);
}
