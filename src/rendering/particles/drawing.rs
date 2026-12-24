use super::{HDR, ParticleView, simulation::GpuSimulation};
use crate::lighting::{LightMap, gi};
use bevy::{
    core_pipeline::{
        Core2d, Core2dSystems, core_2d::CORE_2D_DEPTH_FORMAT, tonemapping::tonemapping,
    },
    post_process::bloom::bloom,
    prelude::*,
    render::{
        Extract, ExtractSchedule, RenderApp, RenderStartup,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderAdapter, RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{FallbackImage, GpuImage},
        view::{ViewDepthStencilTexture, ViewTarget, ViewUniformOffset, ViewUniforms},
    },
};

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

const BATCHES: usize = 3;
const ARG_BYTES: u64 = 16;
const QUAD_VERTICES: u32 = 6;

#[derive(Resource)]
struct ForceDirect(bool);

#[derive(Resource, Default)]
pub(super) struct Presentation {
    pub smooth: bool,
    pub animation_hz: u32,
    pub unlit: bool,
    pub pixel_glow: bool,
    pub rain_flipbook: bool,
    pub lights: u32,
}

impl Presentation {
    pub fn enabled(&self) -> bool {
        self.smooth
            || self.animation_hz != 0
            || self.unlit
            || self.pixel_glow
            || self.lights != 0
            || self.rain_flipbook
    }
}

#[derive(Resource, Default)]
struct ReliefAtlas(Handle<Image>);

#[derive(Resource, Default)]
struct ShadowImage(Option<Handle<Image>>);

fn extract_relief(
    tileset: Extract<Option<Res<crate::rendering::atlas::Tileset>>>,
    mut atlas: ResMut<ReliefAtlas>,
    reflections: Extract<Res<crate::rendering::reflection::Frame>>,
    mut shadow: ResMut<ShadowImage>,
) {
    if let Some(tileset) = &*tileset {
        atlas.0 = tileset.relief.clone();
    }
    shadow.0.clone_from(&reflections.shadows.target);
}

pub(super) fn install(app: &mut App, direct: bool, presentation: Presentation) {
    super::lights::install(app, presentation.lights);
    let pixel_glow = presentation.pixel_glow;
    let render = app.sub_app_mut(RenderApp);
    render
        .insert_resource(ForceDirect(direct))
        .insert_resource(presentation)
        .init_resource::<ReliefAtlas>()
        .init_resource::<ShadowImage>()
        .add_systems(ExtractSchedule, extract_relief)
        .add_systems(RenderStartup, setup.after(super::setup));
    if pixel_glow {
        render.add_systems(
            Core2d,
            draw.after(bloom)
                .before(tonemapping)
                .in_set(Core2dSystems::PostProcess),
        );
    } else {
        render.add_systems(
            Core2d,
            draw.after(Core2dSystems::MainPass)
                .before(Core2dSystems::EarlyPostProcess),
        );
    }
}

#[derive(Resource)]
struct Drawing {
    view_layout: BindGroupLayout,
    relief_layout: BindGroupLayout,
    sprites: BindGroup,
    batches: [RenderPipeline; BATCHES],
    direct_instances: [u32; BATCHES],
    visibility: Option<Visibility>,
}

fn setup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    adapter: Res<RenderAdapter>,
    simulation: Option<Res<GpuSimulation>>,
    direct: Res<ForceDirect>,
    presentation: Res<Presentation>,
) {
    let Some(simulation) = simulation else { return };
    let shader = shader(&device);
    let view_layout = view_layout(&device);
    let relief_layout = device.create_bind_group_layout(
        "particle relief",
        &[
            storage(0, ShaderStages::FRAGMENT, true),
            BindGroupLayoutEntry {
                binding: 1,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: false },
                    view_dimension: TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            light_texture(2),
            light_texture(3),
            light_texture(4),
        ],
    );
    let count = simulation.capacity.get();
    let half = count / 2;
    let limits = device.limits();
    let use_indirect = !direct.0
        && adapter
            .get_downlevel_capabilities()
            .flags
            .contains(DownlevelFlags::INDIRECT_EXECUTION)
        && limits.max_storage_buffers_per_shader_stage >= 4
        && limits.max_storage_buffer_binding_size >= Visibility::index_bytes(half);
    let visibility = use_indirect.then(|| {
        Visibility::new(
            &device,
            &shader,
            &view_layout,
            &simulation.state,
            half,
            BufferUsages::empty(),
        )
    });
    let (sprites, batches) = prepare_sprites(
        &device,
        &queue,
        &shader,
        (&view_layout, &relief_layout),
        &simulation.state,
        visibility.as_ref(),
        &presentation,
    );
    let mode = if use_indirect {
        "compacted indirect"
    } else {
        "fixed direct"
    };
    info!("Particles effective mode: compute + {mode} draw ({count} slots)");
    commands.insert_resource(Drawing {
        view_layout,
        relief_layout,
        sprites,
        batches,
        direct_instances: [half, half.div_ceil(2), half / 2],
        visibility,
    });
}

fn shader(device: &RenderDevice) -> ShaderModule {
    let (_, lighting) = include_str!("../../shaders/lighting.wesl")
        .split_once("// Shared lighting functions")
        .expect("particle shader shares the material lighting functions");
    device
        .wgpu_device()
        .create_shader_module(ShaderModuleDescriptor {
            label: Some("particle drawing"),
            source: ShaderSource::Wgsl({
                let particles = concat!(
                    include_str!("../../shaders/particle_state.wgsl"),
                    "\n",
                    include_str!("../../shaders/particle_occlusion.wgsl"),
                    "\n",
                    include_str!("../../shaders/particle_draw.wgsl"),
                    "\n",
                    include_str!("../../shaders/lighting/clouds.wesl"),
                );
                format!("{particles}\n// Shared lighting functions{lighting}").into()
            }),
        })
}

fn light_texture(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: false },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn view_layout(device: &RenderDevice) -> BindGroupLayout {
    device.create_bind_group_layout(
        "particle view",
        &[BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::VERTEX | ShaderStages::COMPUTE,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: BufferSize::new(64),
            },
            count: None,
        }],
    )
}

fn storage(binding: u32, visibility: ShaderStages, read_only: bool) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn prepare_sprites(
    device: &RenderDevice,
    queue: &RenderQueue,
    shader: &ShaderModule,
    (view_layout, relief_layout): (&BindGroupLayout, &BindGroupLayout),
    state: &Buffer,
    visibility: Option<&Visibility>,
    presentation: &Presentation,
) -> (BindGroup, [RenderPipeline; BATCHES]) {
    let sheet = atlas(device, queue);
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Nearest,
        min_filter: FilterMode::Nearest,
        ..default()
    });
    let mut layout = vec![
        storage(0, ShaderStages::VERTEX, true),
        BindGroupLayoutEntry {
            binding: 2,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 3,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Filtering),
            count: None,
        },
    ];
    let mut bindings = vec![
        BindGroupEntry {
            binding: 0,
            resource: state.as_entire_binding(),
        },
        BindGroupEntry {
            binding: 2,
            resource: BindingResource::TextureView(&sheet),
        },
        BindGroupEntry {
            binding: 3,
            resource: BindingResource::Sampler(&sampler),
        },
    ];
    if let Some(visibility) = visibility {
        layout.push(storage(1, ShaderStages::VERTEX, true));
        bindings.push(BindGroupEntry {
            binding: 1,
            resource: visibility.indices.as_entire_binding(),
        });
    }
    let layout = device.create_bind_group_layout("particle sprites", &layout);
    let sprites = device.create_bind_group("particle sprites", &layout, &bindings);
    let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("particle sprites"),
        bind_group_layouts: &[Some(view_layout), Some(&layout), Some(relief_layout)],
        immediate_size: 0,
    });
    let additive = BlendState {
        color: BlendComponent {
            src_factor: BlendFactor::SrcAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };
    let batches = std::array::from_fn(|style| {
        let compilation_options = PipelineCompilationOptions {
            constants: &[
                ("STYLE", style as f64),
                ("SMOOTH", if presentation.smooth { 1. } else { 0. }),
                ("ANIMATION_HZ", f64::from(presentation.animation_hz)),
                (
                    "RAIN_FLIPBOOK",
                    if presentation.rain_flipbook { 1. } else { 0. },
                ),
            ],
            ..default()
        };
        device.create_render_pipeline(&RawRenderPipelineDescriptor {
            label: Some(
                [
                    "particle cutout",
                    "particle translucent",
                    "particle additive",
                ][style],
            ),
            layout: Some(&pipeline_layout),
            vertex: RawVertexState {
                module: shader,
                entry_point: Some(if visibility.is_some() {
                    "vertex_indirect"
                } else {
                    "vertex_direct"
                }),
                compilation_options,
                buffers: &[],
            },
            fragment: Some(RawFragmentState {
                module: shader,
                entry_point: Some("fragment_particle"),
                compilation_options: PipelineCompilationOptions {
                    constants: &[
                        ("STYLE", style as f64),
                        ("UNLIT", u8::from(presentation.unlit) as f64),
                    ],
                    ..default()
                },
                targets: &[Some(ColorTargetState {
                    format: HDR,
                    blend: [None, Some(BlendState::ALPHA_BLENDING), Some(additive)][style],
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: default(),
            depth_stencil: Some(DepthStencilState {
                format: CORE_2D_DEPTH_FORMAT,
                depth_write_enabled: Some(style == 0),
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: default(),
                bias: default(),
            }),
            multisample: default(),
            multiview_mask: None,
            cache: None,
        })
    });
    (sprites, batches)
}

fn atlas(device: &RenderDevice, queue: &RenderQueue) -> TextureView {
    // Original masks, one isolated 8x8 frame per array layer. Tint is
    // supplied by the particle record; nearest sampling cannot bleed layers.
    let masks = [
        [0x00u8, 0x0c, 0x1e, 0x3e, 0x7c, 0x78, 0x30, 0x00],
        [0x00, 0x18, 0x3c, 0x7e, 0x7e, 0x3c, 0x18, 0x00],
        [0x00, 0x18, 0x18, 0x7e, 0x7e, 0x18, 0x18, 0x00],
        [0x00, 0x08, 0x18, 0x3c, 0x3c, 0x18, 0x10, 0x00],
        [0x00, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x00],
        [0x00, 0x00, 0x08, 0x08, 0x08, 0x08, 0x00, 0x00],
    ];
    let pixels: Vec<_> = masks
        .into_iter()
        .flatten()
        .flat_map(|row| (0..8).map(move |x| if row & (0x80 >> x) != 0 { 255 } else { 0 }))
        .collect();
    let texture = device.create_texture_with_data(
        queue,
        &TextureDescriptor {
            label: Some("particle atlas"),
            size: Extent3d {
                width: 8,
                height: 8,
                depth_or_array_layers: masks.len() as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        },
        TextureDataOrder::LayerMajor,
        &pixels,
    );
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    })
}

struct Visibility {
    indices: Buffer,
    counts: Buffer,
    args: Buffer,
    bindings: BindGroup,
    compact: ComputePipeline,
    finalize: ComputePipeline,
}

impl Visibility {
    fn index_bytes(per_batch: u32) -> u64 {
        u64::from(per_batch) * BATCHES as u64 * size_of::<u32>() as u64
    }

    fn new(
        device: &RenderDevice,
        shader: &ShaderModule,
        view_layout: &BindGroupLayout,
        state: &Buffer,
        per_batch: u32,
        extra_usage: BufferUsages,
    ) -> Self {
        let buffer = |label, size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE | usage | extra_usage,
                mapped_at_creation: false,
            })
        };
        let indices = buffer(
            "particle visible indices",
            Self::index_bytes(per_batch),
            BufferUsages::empty(),
        );
        let counts = buffer(
            "particle visibility counters",
            (BATCHES * size_of::<[u32; 2]>()) as u64,
            BufferUsages::COPY_DST,
        );
        let args = buffer(
            "particle indirect args",
            BATCHES as u64 * ARG_BYTES,
            BufferUsages::INDIRECT,
        );
        let layout = device.create_bind_group_layout(
            "particle compaction",
            &[
                storage(0, ShaderStages::COMPUTE, true),
                storage(1, ShaderStages::COMPUTE, false),
                storage(2, ShaderStages::COMPUTE, false),
                storage(3, ShaderStages::COMPUTE, false),
            ],
        );
        let bindings = device.create_bind_group(
            "particle compaction",
            &layout,
            &BindGroupEntries::sequential((
                state.as_entire_binding(),
                indices.as_entire_binding(),
                counts.as_entire_binding(),
                args.as_entire_binding(),
            )),
        );
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("particle visibility"),
            bind_group_layouts: &[Some(view_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |name| {
            device.create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: shader,
                entry_point: Some(name),
                compilation_options: default(),
                cache: None,
            })
        };
        Self {
            indices,
            counts,
            args,
            bindings,
            compact: pipeline("compact"),
            finalize: pipeline("finalize"),
        }
    }

    fn encode(
        &self,
        encoder: &mut CommandEncoder,
        view: &BindGroup,
        offset: u32,
        groups: u32,
        diagnostics: Option<&bevy::render::diagnostic::DiagnosticsRecorder>,
    ) {
        encoder.clear_buffer(&self.counts, 0, None);
        for (pipeline, groups, name) in [
            (&self.compact, groups, "particle_compact"),
            (&self.finalize, 1, "particle_finalize"),
        ] {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some(name),
                ..default()
            });
            let span = diagnostics.pass_span(&mut pass, name);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &**view, &[offset]);
            pass.set_bind_group(1, &*self.bindings, &[]);
            pass.dispatch_workgroups(groups, 1, 1);
            span.end(&mut pass);
        }
    }
}

fn draw(
    drawing: Option<Res<Drawing>>,
    simulation: Option<Res<GpuSimulation>>,
    device: Res<RenderDevice>,
    assets: DrawAssets,
    view: ViewQuery<
        (
            &ViewTarget,
            &ViewUniformOffset,
            &ViewDepthStencilTexture,
            &ExtractedCamera,
        ),
        With<ParticleView>,
    >,
    mut context: RenderContext,
    mut cached: Local<Bindings>,
) {
    let (target, offset, depth, camera) = view.into_inner();
    let (Some(drawing), Some(simulation), Some(buffer), Some(uniform)) = (
        drawing,
        simulation,
        assets.views.uniforms.buffer(),
        assets.views.uniforms.binding(),
    ) else {
        return;
    };
    if target.main_texture_format() != HDR {
        return;
    }
    let Some(relief) = assets.images.get(&assets.atlas.0) else {
        return;
    };
    if cached
        .view
        .as_ref()
        .is_some_and(|(id, _)| *id != buffer.id())
    {
        cached.view = None;
    }
    let Some(light) = assets.images.get(&assets.light.0) else {
        return;
    };
    let fallback = &assets.fallback.d2.texture_view;
    let image = |handle: Option<&Handle<Image>>| {
        handle
            .and_then(|id| assets.images.get(id))
            .map_or(fallback, |image| &image.texture_view)
    };
    let shadow = image(assets.shadow.0.as_ref());
    let transport = image(assets.gi.target.as_ref());
    let textures = [&relief.texture_view, &light.texture_view, shadow, transport];
    let ids = textures.map(TextureView::id);
    if cached
        .relief
        .as_ref()
        .is_some_and(|(previous, _)| *previous != ids)
    {
        cached.relief = None;
    }
    let Bindings {
        view,
        relief: relief_cache,
    } = &mut *cached;
    let (_, relief_binding) = relief_cache.get_or_insert_with(|| {
        (
            ids,
            device.create_bind_group(
                "particle relief",
                &drawing.relief_layout,
                &BindGroupEntries::sequential((
                    simulation.sites.occluders.as_entire_binding(),
                    textures[0],
                    textures[1],
                    textures[2],
                    textures[3],
                )),
            ),
        )
    });
    let (_, bindings) = view.get_or_insert_with(|| {
        (
            buffer.id(),
            device.create_bind_group(
                "particle view",
                &drawing.view_layout,
                &BindGroupEntries::single(uniform),
            ),
        )
    });
    let diagnostics = context.diagnostic_recorder();
    let recorder = diagnostics.as_deref();
    if let Some(visibility) = &drawing.visibility {
        // Each Core2d view consumes its list before the next view reuses it.
        visibility.encode(
            context.command_encoder(),
            bindings,
            offset.offset,
            simulation.capacity.groups(),
            recorder,
        );
    }
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("particle draw"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        ..default()
    });
    let span = recorder.pass_span(&mut pass, "particle_draw");
    if let Some(viewport) = &camera.viewport {
        pass.set_camera_viewport(viewport);
    }
    pass.set_bind_group(0, bindings, &[offset.offset]);
    pass.set_bind_group(1, &drawing.sprites, &[]);
    pass.set_bind_group(2, relief_binding, &[]);
    for (style, pipeline) in drawing.batches.iter().enumerate() {
        pass.set_render_pipeline(pipeline);
        if let Some(visibility) = &drawing.visibility {
            pass.draw_indirect(&visibility.args, style as u64 * ARG_BYTES);
        } else {
            pass.draw(0..QUAD_VERTICES, 0..drawing.direct_instances[style]);
        }
    }
    span.end(&mut pass);
}

#[derive(bevy::ecs::system::SystemParam)]
struct DrawAssets<'w> {
    views: Res<'w, ViewUniforms>,
    images: Res<'w, RenderAssets<GpuImage>>,
    atlas: Res<'w, ReliefAtlas>,
    light: Res<'w, LightMap>,
    shadow: Res<'w, ShadowImage>,
    gi: Res<'w, gi::Frame>,
    fallback: Res<'w, FallbackImage>,
}

#[derive(Default)]
struct Bindings {
    view: Option<(BufferId, BindGroup)>,
    relief: Option<([TextureViewId; 4], BindGroup)>,
}
