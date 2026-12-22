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
    local: ResMut<'w, crate::lighting::local::Settings>,
    field: Res<'w, crate::lighting::local::Field>,
    gi: ResMut<'w, crate::lighting::gi::Settings>,
    transport: Res<'w, crate::lighting::gi::Frame>,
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
        mut local,
        field,
        mut gi,
        transport,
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
            ui.collapsing("Local lights · live", |ui| {
                ui.label(format!("{} nearby sources", field.count()));
                ui.horizontal_wrapped(|ui| {
                    for (view, label) in [(0, "Lit"), (1, "Local irradiance"), (2, "Emission")] {
                        ui.selectable_value(&mut local.view, view, label);
                    }
                });
                ui.checkbox(&mut local.reference, "Shoreline demo at (0, 0)");
                ui.checkbox(&mut local.enabled, "Local illumination");
                ui.checkbox(&mut local.shadows, "Local occlusion");
                ui.add(egui::Slider::new(&mut local.radius, 0.5..=2.).text("Radius ×"));
                ui.add(egui::Slider::new(&mut local.falloff, 1.0..=4.).text("Falloff exponent"));
                ui.add(egui::Slider::new(&mut local.intensity, 0.0..=3.).text("Intensity ×"));
                ui.add(egui::Slider::new(&mut local.emission, 0.0..=8.).text("Emission"));
                ui.checkbox(&mut local.bloom, "Bloom");
                ui.add(
                    egui::Slider::new(&mut local.bloom_strength, 0.0..=0.5).text("Bloom strength"),
                );
            });
            ui.collapsing("Shadows · live", |ui| {
                lighting::shadow_controls(ui, &mut shadows, &rays);
            });
            ui.collapsing("Global illumination · experimental", |ui| {
                if !transport.supported {
                    ui.label("Compute unavailable · direct only");
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [
                        (0, "Direct only"),
                        (1, "Emitted preview"),
                        (2, "One bounce"),
                    ] {
                        ui.selectable_value(&mut gi.mode, mode, label);
                    }
                });
                if gi.mode == 0 {
                    return;
                }
                if ui
                    .checkbox(&mut gi.reference, "Isolated reference scene")
                    .changed()
                {
                    gi.cell = if gi.reference { 2 } else { 4 };
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("Pixels per texel");
                    for n in [1, 2, 4, 8] {
                        ui.selectable_value(&mut gi.cell, n, n.to_string());
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Base directions");
                    for n in [4, 8] {
                        ui.selectable_value(&mut gi.directions, n, n.to_string());
                    }
                });
                ui.add(egui::Slider::new(&mut gi.range, 16..=48).text("Range (texels)"));
                ui.add(egui::Slider::new(&mut gi.strength, 0.0..=8.0).text("Bounce intensity"));
                ui.horizontal_wrapped(|ui| {
                    for (view, label) in [
                        (0, "Result"),
                        (1, "Emission"),
                        (2, "Opacity"),
                        (3, "Reflectance"),
                        (4, "Bounce source"),
                        (5, "Transmittance"),
                        (6, "Resolved"),
                    ] {
                        ui.selectable_value(&mut gi.view, view, label);
                    }
                });
                ui.label(format!(
                    "{} × {} · 3 cascades · F4: gi_emitted / gi_bounce",
                    transport.size.x, transport.size.y
                ));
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
