use crate::lighting::{CloudView, Clouds, Lighting, Sky, SpriteView, WorldClock};
use crate::rendering::reflection::{
    Frame,
    shadows::{Mode, Settings},
};
use bevy_egui::egui;

pub(super) fn shadow_controls(ui: &mut egui::Ui, settings: &mut Settings, frame: &Frame) {
    ui.horizontal_wrapped(|ui| {
        for (mode, label) in [
            (Mode::Off, "Off"),
            (Mode::Capsule, "Legacy capsules"),
            (Mode::Projected, "Sprite silhouettes"),
            (Mode::Hardware, "Hardware boxes"),
            (Mode::Billboard, "Hardware alpha"),
            (Mode::Volume, "Hardware volumes"),
        ] {
            ui.selectable_value(&mut settings.mode, mode, label);
        }
    });
    ui.label(format!(
        "Effective: {:?} · Ray queries: {}",
        frame.shadows.mode,
        if frame.supported {
            "available"
        } else {
            "unavailable"
        }
    ));
    ui.collapsing("Projection and contact", |ui| {
        for (label, value, min, max) in [
            ("Height", &mut settings.height, 0.1, 2.),
            ("Maximum length", &mut settings.length, 0.1, 2.),
            ("Opacity", &mut settings.opacity, 0., 1.),
            ("Pivot Y offset", &mut settings.pivot, -0.5, 0.5),
            ("Width", &mut settings.width, 0.25, 2.),
            ("Contact radius", &mut settings.radius, 0.25, 2.),
            ("Contact strength", &mut settings.contact, 0., 2.),
            ("Horizon fade (Z)", &mut settings.horizon, 0.04, 0.6),
            ("Min penumbra (px)", &mut settings.minimum, 0., 2.),
            ("Max penumbra (px)", &mut settings.softness, 0., 2.),
            ("Alpha cutoff", &mut settings.cutoff, 0.01, 1.),
            ("Ray bias (px)", &mut settings.bias, 0.01, 0.5),
            ("Volume depth", &mut settings.thickness, 0.25, 2.),
        ] {
            ui.add(egui::Slider::new(value, min..=max).text(label));
        }
        settings.minimum = settings.minimum.min(settings.softness);
    });
    ui.collapsing("Caster overrides", |ui| {
        for (name, def) in crate::rendering::reflection::shadows::assets::NAMES
            .into_iter()
            .zip(&mut settings.definitions)
        {
            ui.collapsing(name, |ui| {
                for (label, value, min, max) in [
                    ("Pivot X", &mut def.pivot.x, 0.05, 1.),
                    ("Pivot Y", &mut def.pivot.y, 0.05, 1.),
                    ("Height (px)", &mut def.height, 1., 32.),
                    ("Reach (px)", &mut def.reach, 1., 64.),
                    ("Radius X", &mut def.footprint.x, 0.5, 10.),
                    ("Radius Y", &mut def.footprint.y, 0.5, 10.),
                    ("Contact", &mut def.contact, 0., 1.),
                    ("Opacity", &mut def.opacity, 0., 1.),
                ] {
                    ui.add(egui::Slider::new(value, min..=max).text(label));
                }
            });
        }
        if ui.button("Reset shadow settings").clicked() {
            *settings = Settings::default();
        }
    });
    if settings.mode.hardware() {
        ui.horizontal(|ui| {
            for (cell, label) in [(1, "Full"), (2, "Half"), (4, "Quarter")] {
                ui.selectable_value(&mut settings.ray_cell, cell, label);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        if settings.mode != frame.shadows.mode && frame.supported {
            settings.view = 0;
        }
        for (view, label) in [
            (0, "Lit"),
            (1, "Solar visibility"),
            (2, "Lunar visibility"),
            (3, "Contact"),
            (4, "Pivots"),
            (5, "Footprints"),
            (6, "Height"),
            (7, "Silhouette"),
            (8, "Clouds R/G"),
            (9, "Combined R/G"),
            (10, "Proxy geometry"),
            (11, "Ray hits"),
        ] {
            if (3..=6).contains(&view)
                && matches!(frame.shadows.mode, Mode::Hardware | Mode::Capsule)
            {
                continue;
            }
            if view >= 10 && !frame.shadows.mode.hardware()
                || view == 7 && frame.shadows.mode != Mode::Projected
            {
                continue;
            }
            ui.selectable_value(&mut settings.view, view, label);
        }
    });
    ui.collapsing("Shadow statistics", |ui| {
        ui.label(frame.shadow_stats());
        ui.label("F4: object_shadows includes contact. Shared builds: water_blas / water_tlas.");
    });
}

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
    ui.checkbox(&mut light.sprite_normals, "Sprite normals");
    ui.add_enabled(
        light.sprite_normals,
        egui::Slider::new(&mut light.sprite_strength, 0.0..=1.0).text("Sprite normal strength"),
    );
    ui.horizontal_wrapped(|ui| {
        for (view, label) in [
            (SpriteView::Lit, "Lit"),
            (SpriteView::Albedo, "Albedo"),
            (SpriteView::Normals, "Normals"),
            (SpriteView::Height, "Height"),
        ] {
            ui.selectable_value(&mut light.sprite_view, view, label);
        }
    });
}

pub(super) fn cloud_controls(ui: &mut egui::Ui, clouds: &mut Clouds) {
    ui.checkbox(&mut clouds.enabled, "Cloud shadows");
    ui.checkbox(&mut clouds.paused, "Pause cloud motion");
    ui.add(egui::Slider::new(&mut clouds.coverage, 0.0..=1.0).text("Coverage"));
    ui.add(egui::Slider::new(&mut clouds.contrast, 0.5..=2.0).text("Density contrast"));
    ui.add(egui::Slider::new(&mut clouds.scale, 256.0..=768.0).text("Feature size (px)"));
    ui.add(egui::Slider::new(&mut clouds.softness, 0.025..=0.25).text("Edge softness"));
    ui.add(egui::Slider::new(&mut clouds.altitude, 128.0..=256.0).text("Altitude (px)"));
    ui.add(egui::Slider::new(&mut clouds.solar_strength, 0.0..=0.65).text("Solar attenuation"));
    ui.add(egui::Slider::new(&mut clouds.lunar_strength, 0.0..=0.35).text("Lunar attenuation"));
    ui.add(egui::Slider::new(&mut clouds.wind_speed, 0.0..=20.0).text("Wind speed (px/s)"));
    ui.add(egui::Slider::new(&mut clouds.wind_angle, 0.0..=360.0).text("Wind direction °"));
    ui.horizontal_wrapped(|ui| {
        for (view, label) in [
            (CloudView::Composite, "Composite"),
            (CloudView::Density, "Density"),
            (CloudView::SolarTransmission, "Solar transmittance"),
        ] {
            ui.selectable_value(&mut clouds.view, view, label);
        }
    });
}
