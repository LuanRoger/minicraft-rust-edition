use super::simulation::{GpuSimulation, dispatch};
use crate::rendering::TerrainCamera;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};

#[derive(Resource, Clone)]
pub(crate) struct ParticleLightMap {
    pub image: Handle<Image>,
}

#[derive(Resource)]
struct Budget(u32);

#[derive(Resource, Default)]
struct Scene {
    map: Handle<Image>,
    camera: Vec4,
}

#[derive(Resource)]
struct Selection {
    pipeline: ComputePipeline,
    retained: Buffer,
    camera: UniformBuffer<Vec4>,
    bindings: Option<BindGroup>,
}

pub(super) fn install(app: &mut App, budget: u32) {
    if budget == 0 {
        return;
    }
    app.insert_resource(Budget(budget))
        .add_systems(Startup, create_map);
    app.sub_app_mut(RenderApp)
        .init_resource::<Scene>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(RenderStartup, setup.after(super::setup))
        .add_systems(
            Render,
            select
                .after(dispatch)
                .in_set(RenderSystems::PrepareBindGroups),
        );
}

fn create_map(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    budget: Res<Budget>,
    device: Res<RenderDevice>,
    adapter: Res<bevy::render::renderer::RenderAdapter>,
) {
    let format = adapter.get_texture_format_features(TextureFormat::Rgba32Float);
    if !format
        .allowed_usages
        .contains(TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING)
        || device.limits().max_storage_textures_per_shader_stage == 0
    {
        warn!("Particle terrain lights unavailable; using emission only");
        return;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: budget.0,
            height: 2,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba32Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.usage =
        TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
    commands.insert_resource(ParticleLightMap {
        image: images.add(image),
    });
}

fn extract(
    map: Extract<Option<Res<ParticleLightMap>>>,
    camera: Extract<Single<(&Transform, &Camera), With<TerrainCamera>>>,
    mut scene: ResMut<Scene>,
) {
    let Some(map) = &*map else { return };
    let (transform, camera) = **camera;
    scene.map = map.image.clone();
    let center = transform.translation.truncate();
    let half_size = camera.physical_target_size().unwrap_or_default().as_vec2() * 0.5;
    scene.camera = Vec4::new(center.x, center.y, half_size.x, half_size.y);
}

fn setup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    simulation: Option<Res<GpuSimulation>>,
) {
    if simulation.is_none() {
        return;
    }
    let shader = device
        .wgpu_device()
        .create_shader_module(ShaderModuleDescriptor {
            label: Some("particle light selection"),
            source: ShaderSource::Wgsl(
                concat!(
                    include_str!("../../shaders/particle_state.wgsl"),
                    "\n",
                    include_str!("../../shaders/particle_lights.wgsl"),
                )
                .into(),
            ),
        });
    let pipeline = device.create_compute_pipeline(&RawComputePipelineDescriptor {
        label: Some("particle light selection"),
        layout: None,
        module: &shader,
        entry_point: Some("select_lights"),
        compilation_options: default(),
        cache: None,
    });
    let retained = device.create_buffer(&BufferDescriptor {
        label: Some("retained particle lights"),
        size: 32 * 8,
        usage: BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    commands.insert_resource(Selection {
        pipeline,
        retained,
        camera: default(),
        bindings: None,
    });
}

fn select(
    selection: Option<ResMut<Selection>>,
    simulation: Option<Res<GpuSimulation>>,
    scene: Res<Scene>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    diagnostics: Option<Res<DiagnosticsRecorder>>,
) {
    let (Some(mut selection), Some(simulation), Some(target)) =
        (selection, simulation, images.get(&scene.map))
    else {
        return;
    };
    selection.camera.set(scene.camera);
    selection.camera.write_buffer(&device, &queue);
    let selection = &mut *selection;
    let bindings = selection.bindings.get_or_insert_with(|| {
        device.create_bind_group(
            "particle light selection",
            &selection.pipeline.get_bind_group_layout(0).into(),
            &BindGroupEntries::sequential((
                simulation.state.as_entire_binding(),
                selection.retained.as_entire_binding(),
                selection.camera.binding().expect("camera uploaded above"),
                &target.texture_view,
            )),
        )
    });
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("particle light selection"),
            ..default()
        });
        let recorder = diagnostics.as_deref();
        let span = recorder.pass_span(&mut pass, "particle_light_selection");
        pass.set_pipeline(&selection.pipeline);
        pass.set_bind_group(0, &**bindings, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        span.end(&mut pass);
    }
    queue.submit([encoder.finish()]);
}
