mod scene;
use scene::{reference_scene, world_scene};
#[cfg(test)]
pub(crate) mod benchmark;
mod gpu;
#[cfg(test)]
mod tests;

use super::{TerrainMaterial, local};
use crate::rendering::{
    TerrainCamera, WaterMaterial, presentation::FloorTarget, reflection::Shore,
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::*, renderer::RenderDevice},
};
use std::sync::Arc;

#[derive(Resource, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    // 0 direct, 1 emitted transport preview, 2 one diffuse bounce.
    pub mode: u32,
    pub reference: bool,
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
            reference: false,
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

fn configure(device: Res<RenderDevice>, mut frame: ResMut<Frame>) {
    let limits = device.limits();
    frame.supported = limits.max_compute_invocations_per_workgroup >= 64
        && limits.max_storage_buffers_per_shader_stage >= 4
        && limits.max_storage_textures_per_shader_stage >= 1
        && limits.max_storage_buffer_binding_size >= 768 * 768 * 8 * 16;
}

#[derive(bevy::ecs::system::SystemParam)]
struct Targets<'w> {
    images: ResMut<'w, Assets<Image>>,
    materials: ResMut<'w, Assets<TerrainMaterial>>,
    waters: ResMut<'w, Assets<WaterMaterial>>,
}

impl Targets<'_> {
    fn resize(&mut self, frame: &mut Frame, size: UVec2) -> bool {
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
        for (_, m) in self.materials.iter_mut() {
            m.indirect = frame.target.clone();
        }
        for (_, m) in self.waters.iter_mut() {
            m.indirect = frame.target.clone();
        }
        true
    }
}

fn domain_size(settings: &Settings, supported: bool, viewport: UVec2) -> UVec2 {
    if settings.mode == 0 || !supported {
        UVec2::ZERO
    } else if settings.reference {
        UVec2::splat(128)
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
    mut sources: Local<Vec<Entity>>,
    mut targets: Targets,
) {
    let size = domain_size(&settings, frame.supported, floor.size);
    let resized = targets.resize(&mut frame, size);
    if size == UVec2::ZERO {
        if frame.mapping[0].z != 0. {
            frame.mapping = default();
            frame.scene = default();
            sources.clear();
        }
        return;
    }
    let cell = settings.cell as i32;
    let center = camera.translation.truncate().as_ivec2();
    let snap = IVec2::splat(cell * 8);
    let origin = if settings.reference {
        center - IVec2::splat(64 * cell)
    } else {
        center.div_euclid(snap) * snap - size.as_ivec2() / 2 * cell
    };
    let mapping = Vec4::new(
        origin.x as f32,
        origin.y as f32,
        cell as f32,
        settings.mode as f32,
    );
    let rebuild = resized
        || frame.settings.reference != settings.reference
        || (!settings.reference
            && (frame.mapping[0].truncate() != mapping.truncate()
                || field.is_changed()
                || !sources
                    .iter()
                    .copied()
                    .eq(shores.iter().map(|(entity, _)| entity))
                || shores.iter().any(|(_, s)| s.is_changed())));
    if rebuild {
        sources.clear();
        sources.extend(shores.iter().map(|(entity, _)| entity));
        frame.scene = Arc::new(if settings.reference {
            reference_scene()
        } else {
            world_scene(size, origin, cell as f32, &field, &shores)
        });
    }
    frame.settings = *settings;
    frame.mapping = [
        mapping,
        Vec4::new(
            settings.strength,
            settings.view as f32,
            f32::from(settings.reference),
            0.,
        ),
    ];
}
