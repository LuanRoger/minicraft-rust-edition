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
        RenderApp, RenderStartup,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_resource::{BufferUsages, TextureFormat},
        renderer::{RenderAdapter, RenderDevice},
    },
};

#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub(crate) struct Settings {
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

const HDR: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct ParticleView;

pub(crate) fn install(app: &mut App) {
    let (capacity, rain) = options(std::env::args().skip(1));
    if let Some(rate) = rain {
        let clouds = *app.world().resource::<crate::lighting::Clouds>();
        app.world_mut()
            .resource_mut::<crate::lighting::Weather>()
            .manual(&clouds, rate);
    }
    simulation::install(app, capacity);
    drawing::install(app);
    app.init_resource::<Settings>()
        .add_plugins(ExtractResourcePlugin::<Settings>::default());
    #[cfg(feature = "debug-tools")]
    tools::install(app);
    app.add_plugins(ExtractComponentPlugin::<ParticleView>::default())
        .add_systems(PostStartup, mark_view);
    app.sub_app_mut(RenderApp)
        .insert_resource(capacity)
        .add_systems(RenderStartup, setup);
}

fn options(args: impl IntoIterator<Item = String>) -> (simulation::Capacity, Option<f32>) {
    let mut capacity = simulation::Capacity::DEFAULT;
    let mut rain = None;
    for arg in args {
        match arg.as_str() {
            _ if arg.starts_with("--particles=") => {
                capacity = arg["--particles=".len()..]
                    .parse()
                    .expect("invalid particle capacity");
            }
            _ if arg.starts_with("--particle-rain=") => {
                rain = Some(
                    arg["--particle-rain=".len()..]
                        .parse::<f32>()
                        .ok()
                        .filter(|value| (0.0..=1.0).contains(value))
                        .expect("use --particle-rain=<0 to 1>"),
                );
            }
            _ => {}
        }
    }
    (capacity, rain)
}

fn mark_view(mut commands: Commands, camera: Single<Entity, With<TerrainCamera>>) {
    commands.entity(*camera).insert(ParticleView);
}

fn setup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapter>,
    capacity: Res<simulation::Capacity>,
) {
    if !capacity.supported(&device, &adapter) {
        warn!(
            "Particles effective mode: off (device cannot simulate {} slots)",
            capacity.get()
        );
        return;
    }
    commands.insert_resource(simulation::GpuSimulation::new(
        &device,
        *capacity,
        if cfg!(feature = "debug-tools") {
            BufferUsages::COPY_SRC
        } else {
            BufferUsages::empty()
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_start_enabled_with_rain_off() {
        let (capacity, rain) = options(Vec::new());
        assert_eq!(capacity.get(), 65_536);
        assert_eq!(rain, None);
        assert_eq!(options(["--particle-rain=0".into()]).1, Some(0.));
        assert!(Settings::default().enabled);
    }
}
