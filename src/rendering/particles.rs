use super::TerrainCamera;
mod drawing;
mod emission;
mod simulation;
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
        render_resource::{BufferUsages, TextureFormat},
        renderer::{RenderAdapter, RenderDevice},
    },
};

const HDR: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
struct ParticleView;

pub(crate) fn install(app: &mut App) {
    let Some((capacity, direct, rain, presentation)) = options(std::env::args().skip(1)) else {
        return;
    };
    simulation::install(app, capacity, rain);
    drawing::install(app, direct, presentation);
    app.add_plugins(ExtractComponentPlugin::<ParticleView>::default())
        .add_systems(PostStartup, mark_view);
    app.sub_app_mut(RenderApp)
        .insert_resource(capacity)
        .add_systems(RenderStartup, setup);
}

fn options(
    args: impl IntoIterator<Item = String>,
) -> Option<(simulation::Capacity, bool, f32, drawing::Presentation)> {
    let mut capacity = simulation::Capacity::DEFAULT;
    let mut direct = false;
    let mut rain = 0.;
    let mut presentation = drawing::Presentation::default();
    let mut enabled = true;
    for arg in args {
        match arg.as_str() {
            "--particles" => enabled = true,
            "--no-particles" => enabled = false,
            "--particle-direct" => direct = true,
            "--particle-smooth" => presentation.smooth = true,
            "--particle-visual-hz=12" => presentation.animation_hz = 12,
            "--particle-visual-hz=24" => presentation.animation_hz = 24,
            _ if arg.starts_with("--particles=") => {
                capacity = arg["--particles=".len()..]
                    .parse()
                    .expect("invalid particle capacity");
            }
            _ if arg.starts_with("--particle-rain=") => {
                rain = arg["--particle-rain=".len()..]
                    .parse::<f32>()
                    .ok()
                    .filter(|value| (0.0..=1.0).contains(value))
                    .expect("use --particle-rain=<0 to 1>");
            }
            _ => {}
        }
    }
    enabled.then_some((capacity, direct, rain, presentation))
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
        BufferUsages::empty(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_are_enabled_by_default_and_can_be_disabled() {
        let (_, direct, rain, presentation) = options(Vec::new()).unwrap();
        assert!(!direct && rain == 0. && !presentation.unlit);
        assert!(options(["--no-particles".into()]).is_none());
        assert!(options(["--no-particles".into(), "--particles".into()]).is_some());
    }
}
