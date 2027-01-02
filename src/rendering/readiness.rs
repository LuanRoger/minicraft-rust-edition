//! Render-world acknowledgement for the initial terrain, water and lighting.
use super::{FloorMaterial, TerrainCamera, WaterMaterial, presentation::FloorTarget, reflection};
use crate::{
    lighting::{LightMap, TerrainMaterial, gi},
    streaming::{CAPACITY, Stream},
};
use bevy::{
    asset::{AssetId, UntypedAssetId},
    mesh::Mesh,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        erased_render_asset::ErasedRenderAssets,
        mesh::RenderMesh,
        render_asset::RenderAssets,
        render_resource::{CachedPipelineState, PipelineCache},
        texture::GpuImage,
    },
    shader::ShaderCacheError,
    sprite_render::{MeshMaterial2d, PreparedMaterial2d},
};
use std::{
    hash::{Hash, Hasher},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Resource, Default, Clone)]
pub(crate) struct Readiness {
    ready: Arc<AtomicU64>,
    failed: Arc<AtomicU64>,
}

impl Readiness {
    pub(crate) fn ready(&self, revision: u32) -> bool {
        self.ready.load(Ordering::Acquire) == u64::from(revision) + 1
    }

    pub(crate) fn failed(&self, revision: u32) -> bool {
        self.failed.load(Ordering::Acquire) == u64::from(revision) + 1
    }

    #[cfg(test)]
    pub(crate) fn mark_ready(&self, revision: u32) {
        self.ready.store(u64::from(revision) + 1, Ordering::Release);
    }
}

#[derive(Resource)]
struct Probe {
    revision: u32,
    materials: Vec<UntypedAssetId>,
    meshes: Vec<AssetId<Mesh>>,
    images: Vec<AssetId<Image>>,
}

pub(crate) fn install(app: &mut App) {
    let status = Readiness::default();
    app.insert_resource(status.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(status)
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, acknowledge.in_set(RenderSystems::Cleanup));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn extract(
    mut commands: Commands,
    stream: Extract<Res<Stream>>,
    roots: Extract<Query<(&MeshMaterial2d<TerrainMaterial>, &Mesh2d, Option<&Children>)>>,
    waters: Extract<Query<&MeshMaterial2d<WaterMaterial>>>,
    floors: Extract<Query<&MeshMaterial2d<FloorMaterial>>>,
    water_assets: Extract<Res<Assets<WaterMaterial>>>,
    water_settings: Extract<Res<super::WaterSettings>>,
    light: Extract<Res<LightMap>>,
    floor: Extract<Res<FloorTarget>>,
    reflection: Extract<Res<reflection::Frame>>,
    indirect: Extract<Res<gi::Frame>>,
    gi_settings: Extract<Res<gi::Settings>>,
    cameras: Extract<Query<&Camera, With<TerrainCamera>>>,
) {
    if stream.loaded.len() != CAPACITY || cameras.single().is_err() {
        commands.remove_resource::<Probe>();
        return;
    }
    let hardware =
        water_settings.reflections.effective(reflection.supported) == reflection::Mode::Hardware;
    if floor.size == UVec2::ZERO
        || hardware && reflection.target.is_none()
        || gi_settings.mode != 0 && indirect.supported && indirect.target.is_none()
    {
        commands.remove_resource::<Probe>();
        return;
    }
    let mut probe = Probe {
        revision: stream.revision,
        materials: Vec::new(),
        meshes: Vec::new(),
        images: vec![light.0.id(), floor.image.id()],
    };
    for image in [
        reflection.target.as_ref(),
        reflection.shadows.target.as_ref(),
        indirect.target.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        probe.images.push(image.id());
    }
    for (entity, _) in stream.loaded.values() {
        let Ok((terrain, mesh, children)) = roots.get(*entity) else {
            commands.remove_resource::<Probe>();
            return;
        };
        probe.materials.push(terrain.0.id().untyped());
        probe.meshes.push(mesh.0.id());
        if let Some(children) = children {
            for child in children.iter() {
                if let Ok(water) = waters.get(child) {
                    let Some(material) = water_assets.get(&water.0) else {
                        commands.remove_resource::<Probe>();
                        return;
                    };
                    if material.floor != floor.image
                        || material.reflection != reflection.target
                        || material.indirect != indirect.target
                        || material.shadow != reflection.shadows.target
                    {
                        commands.remove_resource::<Probe>();
                        return;
                    }
                    probe.materials.push(water.0.id().untyped());
                }
                if let Ok(floor) = floors.get(child) {
                    probe.materials.push(floor.0.id().untyped());
                }
            }
        }
    }
    commands.insert_resource(probe);
}

fn acknowledge(
    probe: Option<Res<Probe>>,
    status: Res<Readiness>,
    materials: Res<ErasedRenderAssets<PreparedMaterial2d>>,
    meshes: Res<RenderAssets<RenderMesh>>,
    images: Res<RenderAssets<GpuImage>>,
    pipelines: Res<PipelineCache>,
    mut stable: Local<Option<(u32, u64)>>,
) {
    let Some(probe) = probe else {
        *stable = None;
        return;
    };
    let revision = u64::from(probe.revision) + 1;
    if pipelines.pipelines().any(|pipeline| {
        matches!(
            pipeline.state,
            CachedPipelineState::Err(
                ShaderCacheError::ProcessShaderError(_) | ShaderCacheError::CreateShaderModule(_)
            )
        )
    }) {
        status.failed.store(revision, Ordering::Release);
        *stable = None;
        return;
    }
    if pipelines.waiting_pipelines().next().is_some()
        || probe
            .materials
            .iter()
            .any(|id| materials.get(*id).is_none())
        || probe.meshes.iter().any(|id| meshes.get(*id).is_none())
        || probe.images.iter().any(|id| images.get(*id).is_none())
    {
        *stable = None;
        return;
    }
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    probe.materials.hash(&mut hash);
    probe.meshes.hash(&mut hash);
    probe.images.hash(&mut hash);
    let signature = (probe.revision, hash.finish());
    // Two completed render schedules confirm that newly prepared bindings have
    // passed through extraction and the cameras have rendered with them.
    if *stable == Some(signature) {
        if status.failed.load(Ordering::Acquire) == revision {
            status.failed.store(0, Ordering::Release);
        }
        status.ready.store(revision, Ordering::Release);
    } else {
        *stable = Some(signature);
    }
}
