use super::TerrainCamera;
mod drawing;
mod emission;
mod simulation;
#[cfg(feature = "debug-tools")]
mod tools;
mod wind;

pub(crate) use emission::{ParticleEmission, Sites};
pub(crate) use simulation::RippleMap;
#[cfg(feature = "debug-tools")]
pub(crate) use wind::WindSettings;

use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_resource::{BufferUsages, TextureFormat},
        renderer::{RenderAdapter, RenderDevice},
    },
};

#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub(crate) struct Settings {
    capacity: simulation::Capacity,
    supported: bool,
    pub enabled: bool,
    pub effects: [bool; 4],
    pub density: [f32; 4],
    pub lifetime: [f32; 4],
    pub size: [f32; 4],
    pub opacity: [f32; 4],
    pub emission: f32,
    pub smooth: bool,
    pub animation_hz: u32,
    pub unlit: bool,
    pub direct: bool,
    pub streaks: bool,
    pub impacts: bool,
    pub paused: bool,
    pub step: bool,
    pub reset: bool,
    pub seed: Option<u32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            capacity: simulation::Capacity::DEFAULT,
            supported: true,
            enabled: true,
            effects: [true; 4],
            density: [1.; 4],
            lifetime: [1.; 4],
            size: [1.; 4],
            opacity: [1.; 4],
            emission: 1.,
            smooth: false,
            animation_hz: 0,
            unlit: false,
            direct: false,
            streaks: true,
            impacts: true,
            paused: false,
            step: false,
            reset: false,
            seed: None,
        }
    }
}

impl Settings {
    pub(crate) fn set_capacity(
        &mut self,
        capacity: u32,
        device: Option<(&RenderDevice, &RenderAdapter)>,
    ) {
        let selected = [65_536, 32_768, 8_192]
            .into_iter()
            .filter(|count| *count <= capacity)
            .filter_map(simulation::Capacity::new)
            .find(|candidate| {
                device.is_none_or(|(device, adapter)| candidate.supported(device, adapter))
            });
        self.supported = selected.is_some();
        self.capacity = selected.unwrap_or(simulation::Capacity::new(8_192).unwrap());
    }

    #[cfg(any(test, feature = "debug-tools"))]
    pub(crate) fn capacity(&self) -> u32 {
        self.capacity.get()
    }

    pub(crate) fn effective_capacity(&self) -> u32 {
        if self.supported {
            self.capacity.get()
        } else {
            0
        }
    }
}

const HDR: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct ParticleView;

pub(crate) fn install(app: &mut App) {
    simulation::install(app);
    drawing::install(app);
    app.init_resource::<Settings>()
        .add_plugins(ExtractResourcePlugin::<Settings>::default());
    #[cfg(feature = "debug-tools")]
    tools::install(app);
    app.add_plugins(ExtractComponentPlugin::<ParticleView>::default())
        .add_systems(PostStartup, mark_view);
    app.sub_app_mut(RenderApp)
        .add_systems(Render, setup.in_set(RenderSystems::PrepareResources));
}

fn mark_view(mut commands: Commands, camera: Single<Entity, With<TerrainCamera>>) {
    commands.entity(*camera).insert(ParticleView);
}

fn setup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapter>,
    queue: Res<bevy::render::renderer::RenderQueue>,
    frame: Res<simulation::Frame>,
    mut previous: Local<Option<simulation::Capacity>>,
) {
    let capacity = frame.capacity;
    if *previous == Some(capacity) {
        return;
    }
    *previous = Some(capacity);
    if !capacity.supported(&device, &adapter) {
        commands.remove_resource::<simulation::GpuSimulation>();
        commands.remove_resource::<drawing::Drawing>();
        warn!(
            "Particles effective mode: off (device cannot simulate {} slots)",
            capacity.get()
        );
        return;
    }
    let simulation = simulation::GpuSimulation::new(
        &device,
        capacity,
        if cfg!(feature = "debug-tools") {
            BufferUsages::COPY_SRC
        } else {
            BufferUsages::empty()
        },
    );
    let drawing = drawing::setup(&device, &queue, &adapter, &simulation);
    commands.insert_resource(simulation);
    commands.insert_resource(drawing);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_start_enabled_with_default_capacity() {
        let settings = Settings::default();
        assert_eq!(settings.capacity.get(), 65_536);
        assert!(settings.enabled);
    }

    #[test]
    #[ignore = "requires native Vulkan compute"]
    fn gpu_particle_capacity_replaces_buffers_and_drawing() {
        use bevy::{
            render::{
                renderer::initialize_renderer,
                settings::{Backends, RenderResources, WgpuSettings},
            },
            tasks::block_on,
        };
        let RenderResources(device, queue, _, adapter, ..) = block_on(initialize_renderer(
            Backends::VULKAN,
            None,
            &WgpuSettings::default(),
        ));
        let mut world = World::new();
        world.insert_resource(device);
        world.insert_resource(queue);
        world.insert_resource(adapter);
        world.init_resource::<simulation::Frame>();
        for count in [65_536, 8_192, 32_768, 65_536, 128, 65_536] {
            world.resource_mut::<simulation::Frame>().capacity =
                simulation::Capacity::new(count).unwrap();
            world.run_system_cached(setup).unwrap();
            let gpu = world.resource::<simulation::GpuSimulation>();
            assert_eq!(gpu.capacity.get(), count);
            assert_eq!(gpu.state.size(), u64::from(count) * 64);
            assert!(world.is_resource_changed::<drawing::Drawing>());
            world.clear_trackers();
        }
    }
}
