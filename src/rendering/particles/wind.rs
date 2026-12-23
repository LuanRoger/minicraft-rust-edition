use crate::lighting::Clouds;
use bevy::{
    prelude::*,
    render::{
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        render_resource::*,
        renderer::{RenderAdapter, RenderDevice},
    },
};

const SIZE: u32 = 64;
const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const FIELD_USAGE: TextureUsages =
    TextureUsages::TEXTURE_BINDING.union(TextureUsages::STORAGE_BINDING);

#[derive(Resource)]
pub(super) struct UseField(pub bool);

#[derive(Clone, Copy, Default, ShaderType)]
pub(crate) struct EffectWind {
    pub drag: f32,
    pub turbulence: f32,
    pub gravity: f32,
    pub terminal_speed: f32,
}

#[derive(Resource)]
pub(crate) struct WindSettings {
    pub ground_scale: f32,
    pub altitude_gain: f32,
    pub gust: f32,
    pub effects: [EffectWind; 2],
}

impl Default for WindSettings {
    fn default() -> Self {
        Self {
            ground_scale: 0.65,
            altitude_gain: 0.6,
            gust: 0.45,
            effects: [
                EffectWind {
                    drag: 2.0,
                    turbulence: 12.0,
                    gravity: 4.0,
                    terminal_speed: 10.0,
                },
                EffectWind {
                    drag: 1.1,
                    turbulence: 21.0,
                    gravity: 0.5,
                    terminal_speed: 6.0,
                },
            ],
        }
    }
}

#[derive(Clone, Copy, Default, ShaderType)]
pub(super) struct Wind {
    pub(super) ground: Vec2,
    altitude_gain: f32,
    gust: f32,
    effects: [EffectWind; 2],
}

impl WindSettings {
    pub(super) fn sample(&self, clouds: &Clouds) -> Wind {
        Wind {
            ground: (clouds.wind_velocity().as_vec2() * self.ground_scale).clamp_length_max(20.0),
            altitude_gain: self.altitude_gain,
            gust: self.gust,
            effects: self.effects,
        }
    }
}

pub(super) struct Field {
    pub view: TextureView,
    pub sampler: Sampler,
    pipeline: ComputePipeline,
    binding: Option<BindGroup>,
    cached: Option<(u32, u32)>,
}

impl Field {
    pub(super) fn supported(device: &RenderDevice, adapter: &RenderAdapter) -> bool {
        let format = adapter.get_texture_format_features(FORMAT);
        format.allowed_usages.contains(FIELD_USAGE)
            && format.flags.contains(TextureFormatFeatureFlags::FILTERABLE)
            && device.limits().max_texture_dimension_2d >= SIZE
            && device.limits().max_texture_array_layers >= 3
            && device.limits().max_storage_textures_per_shader_stage >= 1
            && device.limits().max_compute_workgroup_size_y >= 8
    }

    pub(super) fn new(device: &RenderDevice, shader: &ShaderModule) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("particle wind vectors"),
            size: Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 3,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: FIELD_USAGE,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..default()
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        });
        Self {
            view,
            sampler,
            pipeline: device.create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some("particle wind field"),
                layout: None,
                module: shader,
                entry_point: Some("generate_wind_field"),
                compilation_options: default(),
                cache: None,
            }),
            binding: None,
            cached: None,
        }
    }

    pub(super) fn encode(
        &mut self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        uniform: BindingResource,
        key: (u32, u32),
        diagnostics: Option<&DiagnosticsRecorder>,
    ) {
        if self.cached == Some(key) {
            return;
        }
        self.cached = Some(key);
        let binding = self.binding.get_or_insert_with(|| {
            device.create_bind_group(
                "particle wind generation",
                &self.pipeline.get_bind_group_layout(0).into(),
                &[
                    BindGroupEntry {
                        binding: 2,
                        resource: uniform,
                    },
                    BindGroupEntry {
                        binding: 5,
                        resource: BindingResource::TextureView(&self.view),
                    },
                ],
            )
        });
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("particle wind field"),
            ..default()
        });
        let span = diagnostics.pass_span(&mut pass, "particle_wind_field");
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &**binding, &[]);
        pass.dispatch_workgroups(SIZE.div_ceil(8), SIZE.div_ceil(8), 3);
        span.end(&mut pass);
    }
}
