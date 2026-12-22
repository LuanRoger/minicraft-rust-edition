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
    (mut overlay, mut water, time, rays): (
        ResMut<ChunkOverlay>,
        ResMut<WaterSettings>,
        Res<Time<Virtual>>,
        Res<crate::rendering::reflection::Frame>,
    ),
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
                ui.collapsing("Reflections", |ui| {
                    reflection_controls(ui, &mut next.reflections, &rays)
                });
                water_controls(ui, &mut next, time.elapsed_secs_wrapped());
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

fn reflection_controls(
    ui: &mut egui::Ui,
    options: &mut crate::rendering::reflection::Options,
    frame: &crate::rendering::reflection::Frame,
) {
    use crate::rendering::reflection::Mode;
    ui.horizontal_wrapped(|ui| {
        for (mode, label) in [
            (Mode::Off, "Off"),
            (Mode::Environment, "Environment"),
            (Mode::Hardware, "Hardware ray query"),
        ] {
            ui.selectable_value(&mut options.mode, mode, label);
        }
    });
    ui.small(format!(
        "Effective: {:?} · Ray query: {} · {} proxies",
        options.effective(frame.supported),
        if frame.supported {
            "available"
        } else {
            "unavailable"
        },
        frame.count()
    ));
    if options.mode == Mode::Off {
        return;
    }
    ui.add(egui::Slider::new(&mut options.strength, 0.0..=1.0).text("Reflection strength"));
    ui.add(egui::Slider::new(&mut options.angle, 0.0..=360.0).text("View azimuth °"));
    ui.add(egui::Slider::new(&mut options.elevation, 8.0..=90.0).text("View elevation °"));
    if options.effective(frame.supported) != Mode::Hardware {
        return;
    }
    ui.add(egui::Slider::new(&mut options.distance, 1.0..=32.0).text("Ray length (tiles)"));
    ui.horizontal(|ui| {
        for (d, label) in [(1, "Full"), (2, "Half"), (4, "Quarter")] {
            ui.selectable_value(&mut options.divisor, d, label);
        }
    });
    ui.horizontal(|ui| {
        for (v, label) in [(0, "Composite"), (1, "Hit mask"), (2, "Reflection texture")] {
            ui.selectable_value(&mut options.preview, v, label);
        }
    });
}

fn water_controls(ui: &mut egui::Ui, water: &mut WaterSettings, now: f32) {
    use crate::rendering::WaterView;

    ui.horizontal_wrapped(|ui| {
        for (view, label) in [
            (WaterView::Composite, "Composite"),
            (WaterView::Mask, "Wet mask"),
            (WaterView::Depth, "Depth"),
            (WaterView::Shore, "Shore distance"),
            (WaterView::Normals, "Normals"),
        ] {
            ui.selectable_value(&mut water.view, view, label);
        }
    });
    ui.checkbox(&mut water.floor_visible, "Underwater floor");
    ui.add_enabled_ui(water.floor_visible, |ui| {
        ui.checkbox(&mut water.refract, "Refraction");
        ui.add_enabled_ui(water.refract, |ui| {
            ui.add(egui::Slider::new(&mut water.refraction, 0.0..=48.0).text("Refraction (px)"));
            ui.add(egui::Slider::new(&mut water.falloff, 0.0..=6.0).text("Depth falloff"));
        });
        ui.checkbox(&mut water.caustics, "Procedural caustics");
        ui.add(egui::Slider::new(&mut water.caustic_strength, 0.0..=1.0).text("Caustic intensity"));
    });
    ui.checkbox(&mut water.banded, "Compare original depth bands");
    ui.add_enabled_ui(!water.banded, |ui| {
        ui.checkbox(&mut water.absorption_enabled, "Depth absorption");
        ui.add(egui::Slider::new(&mut water.depth_range, 0.05..=0.30).text("Depth range"));
        for (label, value) in ["Red", "Green", "Blue"]
            .into_iter()
            .zip(water.absorption.as_mut())
        {
            ui.add(egui::Slider::new(value, 0.0..=8.0).text(label));
        }
    });
    ui.checkbox(&mut water.animate_atlas, "Animate atlas");
    let mut paused = water.paused();
    if ui
        .checkbox(&mut paused, "Pause procedural motion")
        .changed()
    {
        water.toggle_pause(now);
    }
    ui.checkbox(&mut water.waves, "Surface waves");
    ui.add(egui::Slider::new(&mut water.variation, 0.0..=2.0).text("Surface variation"));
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
    ui.checkbox(&mut water.highlights, "Specular highlights");
    ui.add(egui::Slider::new(&mut water.light_direction, 0.0..=360.0).text("Light direction °"));
    ui.add(egui::Slider::new(&mut water.intensity, 0.0..=1.0).text("Intensity"));
    ui.add(egui::Slider::new(&mut water.roughness, 0.0..=1.0).text("Glint roughness"));
    ui.add_enabled(
        water.highlights,
        egui::Slider::new(&mut water.glow, 0.0..=1.0).text("Glint glow"),
    );
    ui.label("Shoreline");
    ui.checkbox(&mut water.foam, "Foam");
    ui.add(egui::Slider::new(&mut water.foam_width, 0.5..=4.0).text("Foam width (px)"));
    ui.add(egui::Slider::new(&mut water.foam_intensity, 0.0..=1.0).text("Foam intensity"));
    ui.add(egui::Slider::new(&mut water.pulse_speed, 0.0..=3.0).text("Pulse speed ×"));
    ui.checkbox(&mut water.coastal_waves, "Coastal crests");
    ui.add(egui::Slider::new(&mut water.coast_radius, 1.0..=4.0).text("Reach (tiles)"));
    ui.add(egui::Slider::new(&mut water.coast_strength, 0.0..=1.0).text("Crest intensity"));
    if ui.button("Reset water").clicked() {
        *water = WaterSettings::default();
    }
}
