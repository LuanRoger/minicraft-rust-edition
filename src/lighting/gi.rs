mod scene;
use scene::world_scene;
#[cfg(test)]
pub(crate) mod benchmark;
mod gpu;
#[cfg(test)]
mod tests;

use super::{LightingTargets, local};
use crate::rendering::{TerrainCamera, presentation::FloorTarget, reflection::Shore};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::*,
        renderer::{RenderAdapter, RenderDevice},
    },
};
use std::sync::Arc;

#[derive(Resource, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    // 0 direct, 1 emitted transport preview, 2 one diffuse bounce.
    pub mode: u32,
    pub cell: u32,
    pub directions: u32,
    pub range: u32,
    pub strength: f32,
    pub view: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: 0,
            cell: 4,
            directions: 8,
            range: 32,
            strength: 1.,
            view: 0,
        }
    }
}

#[derive(Resource, Default, Clone)]
pub(crate) struct Frame {
    pub target: Option<Handle<Image>>,
    pub supported: bool,
    pub size: UVec2,
    pub(super) mapping: [Vec4; 2],
    settings: Settings,
    scene: Arc<Vec<[f32; 4]>>,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Settings>()
        .init_resource::<Frame>()
        .add_systems(Startup, configure)
        .add_systems(PostUpdate, prepare.after(local::gather));
    app.sub_app_mut(RenderApp).add_systems(
        Render,
        gpu::dispatch.in_set(RenderSystems::PrepareBindGroups),
    );
}

fn configure(
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapter>,
    mut frame: ResMut<Frame>,
    #[cfg(feature = "debug-tools")] capture: Option<Res<crate::debug::capture::Capture>>,
) {
    let limits = device.limits();
    frame.supported = adapter
        .get_downlevel_capabilities()
        .flags
        .contains(DownlevelFlags::COMPUTE_SHADERS)
        && adapter
            .get_texture_format_features(TextureFormat::Rgba16Float)
            .allowed_usages
            .contains(TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING)
        && limits.max_compute_invocations_per_workgroup >= 64
        && limits.max_compute_workgroup_size_x >= 64
        && limits.max_compute_workgroups_per_dimension >= 1024
        && limits.max_buffer_size >= 768 * 768 * 8 * 16
        && limits.max_storage_buffers_per_shader_stage >= 4
        && limits.max_storage_textures_per_shader_stage >= 1
        && limits.max_storage_buffer_binding_size >= 768 * 768 * 8 * 16;
    #[cfg(feature = "debug-tools")]
    if capture.is_some() && std::env::var_os("MINICRAFT_TEST_NO_GI").is_some() {
        frame.supported = false;
    }
}

impl LightingTargets<'_> {
    fn resize_indirect(&mut self, frame: &mut Frame, size: UVec2) -> bool {
        if frame.size == size {
            return false;
        }
        frame.size = size;
        frame.target = (size != UVec2::ZERO).then(|| {
            let mut image = Image::new_uninit(
                Extent3d {
                    width: size.x,
                    height: size.y,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                TextureFormat::Rgba16Float,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.texture_descriptor.usage =
                TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
            self.images.add(image)
        });
        for (_, m) in self.terrain.iter_mut() {
            m.indirect = frame.target.clone();
        }
        for (_, m) in self.water.iter_mut() {
            m.indirect = frame.target.clone();
        }
        for (_, m) in self.players.iter_mut() {
            m.indirect = frame.target.clone();
        }
        true
    }
}

fn domain_size(settings: &Settings, supported: bool, viewport: UVec2) -> UVec2 {
    if settings.mode == 0 || !supported {
        UVec2::ZERO
    } else {
        // Two transport iterations plus interpolation and snap margin.
        let margin = 2 * settings.range + 12;
        viewport.map(|n| ((n.div_ceil(settings.cell) + 2 * margin).div_ceil(16) * 16).min(768))
    }
}

fn prepare(
    mut frame: ResMut<Frame>,
    (settings, field): (Res<Settings>, Res<local::Field>),
    camera: Single<&Transform, With<TerrainCamera>>,
    floor: Res<FloorTarget>,
    shores: Query<(Entity, Ref<Shore>)>,
    (mut sources, mut emitters): (Local<Vec<Entity>>, Local<Vec<local::Emitter>>),
    mut targets: LightingTargets,
) {
    let size = domain_size(&settings, frame.supported, floor.size);
    let resized = targets.resize_indirect(&mut frame, size);
    if size == UVec2::ZERO {
        if frame.mapping[0].z != 0. {
            frame.mapping = default();
            frame.scene = default();
            sources.clear();
            emitters.clear();
        }
        return;
    }
    let cell = settings.cell as i32;
    let center = camera.translation.truncate().as_ivec2();
    let snap = IVec2::splat(cell * 8);
    let origin = center.div_euclid(snap) * snap - size.as_ivec2() / 2 * cell;
    let mapping = Vec4::new(
        origin.x as f32,
        origin.y as f32,
        cell as f32,
        settings.mode as f32,
    );
    let rebuild = resized
        || frame.mapping[0].truncate() != mapping.truncate()
        || (field.is_changed() && !field.emitters().eq(emitters.iter().copied()))
        || !sources
            .iter()
            .copied()
            .eq(shores.iter().map(|(entity, _)| entity))
        || shores.iter().any(|(_, s)| s.is_changed());
    if rebuild {
        sources.clear();
        sources.extend(shores.iter().map(|(entity, _)| entity));
        emitters.clear();
        emitters.extend(field.emitters());
        frame.scene = Arc::new(world_scene(size, origin, cell as f32, &field, &shores));
    }
    frame.settings = *settings;
    frame.mapping = [
        mapping,
        Vec4::new(settings.strength, settings.view as f32, 0., 0.),
    ];
}
