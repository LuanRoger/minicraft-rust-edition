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

// RGB is emitted radiance (tag 2) or bounded diffuse reflectance (tag 1).
// Tag 0 is open space, including the ground and water receiving the result.
fn reference_scene() -> Vec<[f32; 4]> {
    let mut scene = vec![[0.; 4]; 128 * 128];
    for y in 0..128 {
        for x in 0..128 {
            scene[y * 128 + x] = match (x, y) {
                (38..=44, 59..=65) => [4., 0.65, 0.16, 2.],
                (79..=85, 82..=88) => [0.1, 1.4, 4., 2.],
                (53..=55, 42..=63 | 68..=88) => [0., 0., 0., 1.],
                (30..=58, 72..=74) => [0.08, 0.82, 0.18, 1.],
                (70..=94, 68..=70) => [0.75, 0.18, 0.1, 1.],
                _ => [0.; 4],
            };
        }
    }
    scene
}

fn world_scene(
    size: UVec2,
    origin: IVec2,
    cell: f32,
    field: &local::Field,
    shores: &Query<(Entity, Ref<Shore>)>,
) -> Vec<[f32; 4]> {
    let mut scene = vec![[0.; 4]; size.element_product() as usize];
    let mut stamp = |center: Vec2, radius: f32, value: [f32; 4]| {
        let p = (center - origin.as_vec2()) / cell;
        let r = (radius / cell).max(0.75);
        let lo = (p - r).floor().as_ivec2().max(IVec2::ZERO);
        let hi = (p + r).ceil().as_ivec2().min(size.as_ivec2());
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                if (Vec2::new(x as f32, y as f32) + 0.5).distance_squared(p) <= r * r {
                    scene[y as usize * size.x as usize + x as usize] = value;
                }
            }
        }
    };
    for (_, shore) in shores.iter() {
        for proxy in shore.local_blockers() {
            // Only solid stems and exposed rock faces intercept planar rays.
            let rock = proxy.z == 8.;
            stamp(
                proxy.xy(),
                if rock { 8. } else { 3. },
                if rock {
                    [0.42, 0.38, 0.36, 1.]
                } else {
                    [0.22, 0.55, 0.15, 1.]
                },
            );
        }
    }
    for i in 0..field.data[0].x as usize {
        let base = 1 + i * local::STRIDE;
        let radius = field.data[base + 2].x;
        if radius > 0. {
            let power = field.data[base + 1].truncate() * field.data[0].y;
            stamp(field.data[base].xy(), radius, power.extend(2.).to_array());
        }
    }
    scene
}

#[derive(bevy::ecs::system::SystemParam)]
struct Targets<'w> {
    images: ResMut<'w, Assets<Image>>,
    materials: ResMut<'w, Assets<TerrainMaterial>>,
    waters: ResMut<'w, Assets<WaterMaterial>>,
}

fn prepare(
    mut frame: ResMut<Frame>,
    (settings, field): (Res<Settings>, Res<local::Field>),
    camera: Single<&Transform, With<TerrainCamera>>,
    floor: Res<FloorTarget>,
    shores: Query<(Entity, Ref<Shore>)>,
    mut sources: Local<Vec<Entity>>,
    targets: Targets,
) {
    let Targets {
        mut images,
        mut materials,
        mut waters,
    } = targets;
    let size = if settings.mode == 0 || !frame.supported {
        UVec2::ZERO
    } else if settings.reference {
        UVec2::splat(128)
    } else {
        // Two transport iterations plus interpolation and snap margin.
        let margin = 2 * settings.range + 12;
        floor
            .size
            .map(|n| ((n.div_ceil(settings.cell) + 2 * margin).div_ceil(16) * 16).min(768))
    };
    let resized = frame.size != size;
    if resized {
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
            images.add(image)
        });
        for (_, m) in materials.iter_mut() {
            m.indirect = frame.target.clone();
        }
        for (_, m) in waters.iter_mut() {
            m.indirect = frame.target.clone();
        }
    }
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
