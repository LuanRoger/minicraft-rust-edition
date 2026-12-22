use super::*;
use crate::{
    lighting::{Clouds, Lighting, Sky, WorldClock},
    rendering::{WaterSettings, reflection},
};
use bevy::ecs::system::SystemParam;
mod lighting;
mod preview;
mod water;
use crate::world::{CHUNK_LIMIT, NOISE_FREQUENCY, SEEDS, VEGETATION_DENSITY, WARP_STRENGTH};

#[derive(Default)]
pub(super) struct Inspector {
    visible: bool,
    draft: WorldConfig,
    preview: preview::Preview,
}

#[derive(SystemParam)]
pub(super) struct LiveSettings<'w> {
    overlay: ResMut<'w, ChunkOverlay>,
    water: ResMut<'w, WaterSettings>,
    time: Res<'w, Time<Virtual>>,
    rays: Res<'w, reflection::Frame>,
    clock: ResMut<'w, WorldClock>,
    sky: Res<'w, Sky>,
    lighting: ResMut<'w, Lighting>,
    clouds: ResMut<'w, Clouds>,
    shadows: ResMut<'w, reflection::shadows::Settings>,
}

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut inspector: Local<Inspector>,
    camera: Single<&Transform, With<crate::rendering::TerrainCamera>>,
    stream: Res<Stream>,
    mut config: ResMut<WorldConfig>,
    live: LiveSettings,
) -> Result {
    let Inspector {
        visible,
        draft,
        preview,
    } = &mut *inspector;
    if !toggle(&keys, KeyCode::F3, visible) {
        return Ok(());
    }
    let LiveSettings {
        mut overlay,
        mut water,
        time,
        rays,
        mut clock,
        sky,
        mut lighting,
        mut clouds,
        mut shadows,
    } = live;
    egui::Window::new("Terrain inspector (F3)")
        .open(visible)
        .default_height(640.)
        .vscroll(true)
        .show(contexts.ctx_mut()?, |ui| {
            let pos = camera.translation;
            ui.label(format!("Camera: {:.0}, {:.0} px", pos.x, pos.y));
            let chunk = (pos.truncate() / CHUNK_SIZE).floor().as_ivec2();
            ui.label(format!("Chunk: {}, {}", chunk.x, chunk.y));
            ui.small(format!("Generator bounds: ±{CHUNK_LIMIT} chunks per axis"));
            ui.checkbox(&mut overlay.0, "Chunk boundaries");
            ui.collapsing("Lighting · live", |ui| {
                let mut next = *clock;
                lighting::controls(ui, &mut next, &sky, &mut lighting);
                if next.valid() {
                    clock.set_if_neq(next);
                }
            });
            ui.collapsing("Clouds · live", |ui| {
                let mut next = *clouds;
                lighting::cloud_controls(ui, &mut next);
                clouds.set_if_neq(next);
            });
            ui.collapsing("Shadows · live", |ui| {
                lighting::shadow_controls(ui, &mut shadows, &rays);
            });
            ui.collapsing("Water · live", |ui| {
                let mut next = *water;
                water::controls(ui, &mut next, time.elapsed_secs_wrapped(), &rays);
                water.set_if_neq(next);
            });
            ui.label(format!("Seed: {}", config.settings.seed));
            ui.label(format!(
                "{} loaded  ·  {} pending  ·  {} generated",
                stream.loaded.len(),
                stream.pending_count(),
                stream.generated
            ));
            ui.separator();
            let settings = &mut draft.settings;
            ui.add(
                egui::DragValue::new(&mut settings.seed)
                    .range(SEEDS)
                    .prefix("Seed: "),
            );
            ui.add(egui::Slider::new(&mut settings.frequency, NOISE_FREQUENCY).text("Frequency"));
            ui.add(
                egui::Slider::new(&mut settings.warp_frequency, NOISE_FREQUENCY)
                    .text("Warp frequency"),
            );
            ui.add(
                egui::Slider::new(&mut settings.warp_strength, WARP_STRENGTH).text("Warp strength"),
            );
            ui.add(
                egui::Slider::new(&mut settings.vegetation, VEGETATION_DENSITY)
                    .text("Vegetation density"),
            );
            for (limit, label) in settings
                .thresholds
                .iter_mut()
                .zip(["Shallows", "Sand", "Grass", "Rock"])
            {
                ui.add(egui::Slider::new(limit, 0.0..=1.0).text(label));
            }
            let validation = settings.validate();
            ui.checkbox(&mut draft.elevation_view, "Elevation view");
            if let Err(error) = &validation {
                ui.label(error.to_string());
            }
            if ui
                .add_enabled(validation.is_ok(), egui::Button::new("Regenerate"))
                .clicked()
            {
                *config = *draft;
            }
            ui.separator();
            preview.show(ui, &stream, chunk);
        });
    Ok(())
}
