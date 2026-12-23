use super::{EguiContexts, egui, toggle};
use crate::rendering::{
    WaterSettings, WaterView,
    reflection::{Frame, Mode, Options},
};
use bevy::prelude::*;

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    mut water: ResMut<WaterSettings>,
    time: Res<Time<Virtual>>,
    rays: Res<Frame>,
) -> Result {
    if !toggle(&keys, KeyCode::F7, &mut open) {
        return Ok(());
    }
    egui::Window::new("Water (F7)")
        .open(&mut open)
        .default_height(520.)
        .vscroll(true)
        .show(contexts.ctx_mut()?, |ui| {
            let mut next = *water;
            controls(ui, &mut next, time.elapsed_secs_wrapped(), &rays);
            water.set_if_neq(next);
        });
    Ok(())
}

fn reflection_controls(ui: &mut egui::Ui, options: &mut Options, frame: &Frame) {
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
    ui.small("Half-resolution reflections");
    ui.horizontal(|ui| {
        for (v, label) in [(0, "Composite"), (1, "Hit mask"), (2, "Reflection texture")] {
            ui.selectable_value(&mut options.preview, v, label);
        }
    });
}

pub(super) fn controls(ui: &mut egui::Ui, water: &mut WaterSettings, now: f32, frame: &Frame) {
    ui.collapsing("Reflections", |ui| {
        reflection_controls(ui, &mut water.reflections, frame);
    });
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
    ui.checkbox(&mut water.absorption_enabled, "Depth absorption");
    ui.add_enabled_ui(water.absorption_enabled, |ui| {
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
    ui.checkbox(&mut water.highlights, "Specular highlights");
    ui.add(egui::Slider::new(&mut water.intensity, 0.0..=1.0).text("Intensity"));
    ui.add(egui::Slider::new(&mut water.roughness, 0.0..=1.0).text("Glint width"));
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
