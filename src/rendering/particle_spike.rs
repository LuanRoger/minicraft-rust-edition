use super::TerrainCamera;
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
struct SpikeView;

pub(crate) fn install(app: &mut App) {
    app.add_plugins(ExtractComponentPlugin::<SpikeView>::default())
        .add_systems(PostStartup, mark_view);
    app.sub_app_mut(RenderApp)
        .add_systems(RenderStartup, setup)
        .add_systems(Render, dispatch.in_set(RenderSystems::PrepareBindGroups))
        .add_systems(
            Core2d,
            draw.after(Core2dSystems::MainPass)
                .before(Core2dSystems::EarlyPostProcess),
        );
}

fn mark_view(mut commands: Commands, camera: Single<Entity, With<TerrainCamera>>) {
    commands.entity(*camera).insert(SpikeView);
}

#[derive(Resource)]
struct Spike {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    compute: Option<Compute>,
}

struct Compute {
    pipeline: ComputePipeline,
    inputs: BindGroup,
    positions: Buffer,
    indirect: Option<Buffer>,
}

fn setup(mut commands: Commands, device: Res<RenderDevice>, adapter: Res<RenderAdapter>) {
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
    if gpu {
        entries.push(binding(
            1,
            BufferBindingType::Storage { read_only: true },
            false,
            POSITION_BYTES,
        ));
    }
    let layout = device.create_bind_group_layout("particle spike draw", &entries);
    let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("particle spike draw"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&RawRenderPipelineDescriptor {
        label: Some("particle spike draw"),
        layout: Some(&pipeline_layout),
        vertex: RawVertexState {
            module: &shader,
            entry_point: Some(if gpu { "vertex_gpu" } else { "vertex_fixed" }),
            compilation_options: default(),
            buffers: &[],
        },
        fragment: Some(RawFragmentState {
            module: &shader,
            entry_point: Some("fragment"),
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
    let compute = gpu.then(|| Compute::new(&device, &shader, indirect));
    commands.insert_resource(Spike {
        pipeline,
        layout,
        compute,
    });
}

impl Compute {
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

fn dispatch(
    spike: Option<Res<Spike>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
) {
    let Some(compute) = spike.as_ref().and_then(|spike| spike.compute.as_ref()) else {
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

fn draw(
    spike: Option<Res<Spike>>,
    device: Res<RenderDevice>,
    views: Res<ViewUniforms>,
    view: ViewQuery<(&ViewTarget, &ViewUniformOffset), With<SpikeView>>,
    mut context: RenderContext,
) {
    let (target, offset) = view.into_inner();
    let (Some(spike), Some(uniform)) = (spike, views.uniforms.binding()) else {
        return;
    };
    if target.main_texture_format() != HDR {
        return;
    }
    let mut entries = vec![BindGroupEntry {
        binding: 0,
        resource: uniform,
    }];
    if let Some(compute) = &spike.compute {
        entries.push(BindGroupEntry {
            binding: 1,
            resource: compute.positions.as_entire_binding(),
        });
    }
    let bindings = device.create_bind_group("particle spike draw", &spike.layout, &entries);
    let diagnostics = context.diagnostic_recorder();
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("particle spike draw"),
        color_attachments: &[Some(target.get_color_attachment())],
        ..default()
    });
    let recorder = diagnostics.as_deref();
    let span = recorder.pass_span(&mut pass, "particle_spike_draw");
    pass.set_render_pipeline(&spike.pipeline);
    pass.set_bind_group(0, &bindings, &[offset.offset]);
    if let Some(args) = spike
        .compute
        .as_ref()
        .and_then(|compute| compute.indirect.as_ref())
    {
        pass.draw_indirect(args, 0);
    } else {
        pass.draw(0..6, 0..COUNT);
    }
    span.end(&mut pass);
}
