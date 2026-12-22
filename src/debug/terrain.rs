use super::*;
use crate::rendering::WaterSettings;
mod preview;
use crate::world::{CHUNK_LIMIT, NOISE_FREQUENCY, SEEDS, VEGETATION_DENSITY, WARP_STRENGTH};

#[derive(Default)]
pub(super) struct Inspector {
    visible: bool,
    draft: WorldConfig,
    preview: preview::Preview,
}

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut inspector: Local<Inspector>,
    camera: Single<&Transform, With<crate::rendering::TerrainCamera>>,
    stream: Res<Stream>,
    mut config: ResMut<WorldConfig>,
    (mut overlay, mut water): (ResMut<ChunkOverlay>, ResMut<WaterSettings>),
) -> Result {
    let Inspector {
        visible,
        draft,
        preview,
    } = &mut *inspector;
    if !toggle(&keys, KeyCode::F3, visible) {
        return Ok(());
    }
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
            ui.collapsing("Water · live", |ui| {
                let mut next = *water;
                water_controls(ui, &mut next);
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

fn water_controls(ui: &mut egui::Ui, water: &mut WaterSettings) {
    ui.label("Waves");
    ui.add(egui::Slider::new(&mut water.amplitude, 0.0..=2.0).text("Amplitude (px)"));
    ui.add(egui::Slider::new(&mut water.speed, 0.0..=3.0).text("Speed ×"));
    ui.add(egui::Slider::new(&mut water.frequency, 0.25..=2.0).text("Frequency ×"));
    ui.add(egui::Slider::new(&mut water.direction, 0.0..=360.0).text("Direction °"));
    ui.horizontal(|ui| {
        ui.label("Motion");
        for (rate, label) in [(0, "Smooth"), (12, "12 Hz"), (24, "24 Hz")] {
            ui.selectable_value(&mut water.updates_per_second, rate, label);
        }
    });
    ui.label("Highlights");
    ui.add(egui::Slider::new(&mut water.light_direction, 0.0..=360.0).text("Light direction °"));
    ui.add(egui::Slider::new(&mut water.intensity, 0.0..=1.0).text("Intensity"));
    ui.add(egui::Slider::new(&mut water.roughness, 0.0..=1.0).text("Roughness"));
    if ui.button("Reset water").clicked() {
        *water = WaterSettings::default();
    }
}
