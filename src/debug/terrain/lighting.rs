use crate::lighting::{Lighting, Sky, WorldClock};
use bevy_egui::egui;

pub(super) fn controls(ui: &mut egui::Ui, clock: &mut WorldClock, sky: &Sky, light: &mut Lighting) {
    let minute = (clock.fraction * 1440.0).floor() as u32;
    ui.label(format!(
        "Day {} · {:02}:{:02}",
        clock.day.saturating_add(1),
        minute / 60,
        minute % 60
    ));
    ui.checkbox(&mut clock.paused, "Pause world clock");
    let mut hours = clock.fraction * 24.0;
    if ui
        .add(egui::Slider::new(&mut hours, 0.0..=24.0).text("Time of day (h)"))
        .changed()
    {
        clock.seek(hours);
        clock.paused = true;
    }
    ui.horizontal_wrapped(|ui| {
        for (label, hour) in [
            ("Dawn", 6.0),
            ("Noon", 12.0),
            ("Dusk", 18.0),
            ("Midnight", 0.0),
        ] {
            if ui.button(label).clicked() {
                clock.seek(hour);
                clock.paused = true;
            }
        }
    });
    ui.add(
        egui::Slider::new(&mut clock.speed, 0.0..=120.0)
            .logarithmic(true)
            .text("Time scale"),
    );
    ui.add(
        egui::DragValue::new(&mut clock.day_seconds)
            .range(1.0..=86_400.0)
            .suffix(" s per day"),
    );
    ui.add(egui::Slider::new(&mut clock.orbit_azimuth, 0.0..=360.0).text("Orbit azimuth °"));
    ui.add(egui::Slider::new(&mut clock.orbit_tilt, 1.0..=90.0).text("Maximum elevation °"));
    ui.add(egui::Slider::new(&mut clock.moon_offset_hours, 0.0..=24.0).text("Lunar offset (h)"));
    let elevation = |z: f32| z.clamp(-1.0, 1.0).asin().to_degrees();
    ui.label(format!(
        "Sun elevation: {:.1}° · Moon elevation: {:.1}°",
        elevation(sky.sun.direction.z),
        elevation(sky.moon.direction.z)
    ));
    ui.checkbox(&mut light.ambient, "Ambient light");
    ui.checkbox(&mut light.directional, "Directional light");
    ui.checkbox(&mut light.slopes, "Elevation normals");
    ui.add_enabled(
        light.slopes,
        egui::Slider::new(&mut light.strength, 0.0..=4.0).text("Slope strength"),
    );
}
