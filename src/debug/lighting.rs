use super::{StepWorld, egui};
use crate::lighting::{HdrView, Weather, gi, local};
use crate::rendering::{WaterSettings, WindSettings, particles};
use bevy::{ecs::system::SystemParam, prelude::*};

#[derive(SystemParam)]
pub(super) struct LiveSettings<'w> {
    time: ResMut<'w, Time<Virtual>>,
    step: ResMut<'w, StepWorld>,
    particles: ResMut<'w, particles::Settings>,
    water: ResMut<'w, WaterSettings>,
    rays: Res<'w, Frame>,
    clock: ResMut<'w, WorldClock>,
    sky: Res<'w, Sky>,
    lighting: ResMut<'w, Lighting>,
    clouds: ResMut<'w, Clouds>,
    weather: ResMut<'w, Weather>,
    particle_wind: Option<ResMut<'w, WindSettings>>,
    shadows: ResMut<'w, Settings>,
    local: ResMut<'w, local::Settings>,
    field: Res<'w, local::Field>,
    gi: ResMut<'w, gi::Settings>,
    transport: Res<'w, gi::Frame>,
}

pub(super) fn panel(ui: &mut egui::Ui, live: LiveSettings) {
    let LiveSettings {
        mut time,
        mut step,
        mut particles,
        mut water,
        rays,
        mut clock,
        sky,
        mut lighting,
        mut clouds,
        mut weather,
        particle_wind,
        mut shadows,
        mut local,
        field,
        mut gi,
        transport,
    } = live;
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(if time.is_paused() {
                "Resume world"
            } else {
                "Pause world"
            })
            .clicked()
        {
            if time.is_paused() {
                time.unpause();
            } else {
                time.pause();
            }
        }
        if ui.button("One tick").clicked() {
            time.pause();
            step.0 = true;
        }
        if ui.button("Replay storm").clicked() {
            weather.replay(&mut clouds);
            // update_sky and the particle simulation will consume this frame's delta.
            water.replay(time.elapsed_secs_wrapped() - time.delta_secs());
            particles.reset = true;
            particles.paused = false;
            particles.step = false;
            time.unpause();
        }
    });
    ui.label(format!(
        "Tick {} · {} lights · {} instances · F4 timings · F8 impacts",
        weather.tick,
        field.count(),
        rays.count()
    ));
    ui.horizontal_wrapped(|ui| {
        for (view, label) in [
            (HdrView::Off, "World"),
            (HdrView::Split, "Neutral | graded"),
            (HdrView::Luminance, "HDR luma"),
            (HdrView::Bloom, "Bloom threshold"),
            (HdrView::Clipping, "RGB > 1"),
        ] {
            ui.selectable_value(&mut lighting.hdr_view, view, label);
        }
    });
    ui.collapsing("Lighting · live", |ui| {
        let mut next = *clock;
        controls(ui, &mut next, &sky, &mut lighting);
        if next.valid() {
            clock.set_if_neq(next);
        }
    });
    ui.collapsing("Weather, wind and surfaces", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut weather.automatic, "Storm cycle");
                    ui.checkbox(&mut weather.paused, "Freeze weather");
                    if ui.button("Step").clicked() {
                        weather.paused = true;
                        weather.step = true;
                    }
                });
                let w = weather.current;
                ui.label(format!(
                    "{:.2} s · coverage {:.2} · opacity {:.2} · wind {:.1} px/s · rain {:.2} · humidity {:.2}",
                    weather.tick as f64 / f64::from(crate::lighting::weather::HZ),
                    w.coverage, w.thickness, w.wind, w.rain, w.humidity
                ));
                ui.label("Editing targets selects manual weather");
                let mut target = weather.target;
                ui.add(egui::Slider::new(&mut target.coverage, 0.0..=1.0).text("Coverage"));
                ui.add(egui::Slider::new(&mut target.thickness, 0.0..=1.0).text("Solar attenuation"));
                ui.add(egui::Slider::new(&mut target.wind, 0.0..=100.).text("Wind px/s"));
                ui.add(egui::Slider::new(&mut target.rain, 0.0..=1.).text("Precipitation"));
                ui.add(egui::Slider::new(&mut target.humidity, 0.0..=1.).text("Humidity"));
                if target != weather.target {
                    weather.automatic = false;
                    weather.target = target;
                }
                ui.checkbox(&mut clouds.wind_enabled, "Wind");
                ui.checkbox(&mut weather.sway, "Canopy sway");
                ui.checkbox(&mut weather.wave_wind, "Wind on water");
                ui.checkbox(&mut particles.streaks, "Rain streaks");
                ui.checkbox(&mut particles.impacts, "Rain impacts and ripples");
                ui.checkbox(&mut weather.mist, "Ground mist");
                ui.checkbox(&mut weather.scattering, "Sun shafts · four height slices");
                ui.checkbox(&mut weather.moisture, "Surface wetness");
                ui.checkbox(&mut weather.pools, "Temporary pools");
                let mut next = *clouds;
                cloud_controls(ui, &mut next);
                clouds.set_if_neq(next);
            });
    if let Some(mut wind) = particle_wind {
        ui.collapsing("Particle wind · live", |ui| {
            particle_wind_controls(ui, &mut wind)
        });
    }
    ui.collapsing("Local lights and bloom", |ui| {
        ui.checkbox(&mut local.night_lights, "Night lanterns and bank fireflies");
        ui.label(format!("{} nearby sources", field.count()));
        ui.horizontal_wrapped(|ui| {
            for (view, label) in [(0, "Lit"), (1, "Local irradiance"), (2, "Emission")] {
                ui.selectable_value(&mut local.view, view, label);
            }
        });
        ui.checkbox(&mut local.enabled, "Local illumination");
        ui.checkbox(&mut local.emit, "Emit light from cores");
        ui.checkbox(&mut local.shadows, "Local occlusion");
        ui.add(egui::Slider::new(&mut local.radius, 0.5..=2.).text("Radius ×"));
        ui.add(egui::Slider::new(&mut local.falloff, 1.0..=4.).text("Falloff exponent"));
        ui.add(egui::Slider::new(&mut local.intensity, 0.0..=3.).text("Intensity ×"));
        ui.add(egui::Slider::new(&mut local.emission, 0.0..=8.).text("Emission"));
        ui.checkbox(&mut local.bloom, "Bloom");
        ui.add(egui::Slider::new(&mut local.bloom_strength, 0.0..=0.5).text("Bloom strength"));
    });
    ui.collapsing("Shadows · live", |ui| {
        shadow_controls(ui, &mut shadows, &rays);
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
                    "{} × {} · 3 cascades · {:.2} MiB GPU (estimate)\nF4: gi_emitted / gi_bounce on refresh",
                    transport.size.x, transport.size.y,
                    f64::from(transport.size.element_product()) * (40. + 32. * f64::from(gi.directions)) / 1048576.
                ));
            });
}

use crate::lighting::{CloudView, Clouds, Lighting, Sky, SpriteView, WorldClock};
use crate::rendering::reflection::{
    Frame,
    shadows::{Mode, Settings},
};

pub(super) fn shadow_controls(ui: &mut egui::Ui, settings: &mut Settings, frame: &Frame) {
    let mut enabled = settings.mode == Mode::Projected;
    if ui.checkbox(&mut enabled, "Sprite silhouettes").changed() {
        settings.mode = if enabled { Mode::Projected } else { Mode::Off };
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut settings.projection, "Projection");
        ui.checkbox(&mut settings.contacts, "Contact");
        ui.checkbox(&mut settings.occlusion, "Occlusion");
    });
    ui.vertical(|ui| {
        ui.label(egui::RichText::new("Projection and contact").strong());
        for (label, value, min, max) in [
            ("Height", &mut settings.height, 0.1, 2.),
            ("Maximum length", &mut settings.length, 0.1, 2.),
            ("Opacity", &mut settings.opacity, 0., 1.),
            ("Pivot Y offset", &mut settings.pivot, -0.5, 0.5),
            ("Width", &mut settings.width, 0.25, 2.),
            ("Contact radius", &mut settings.radius, 0.25, 2.),
            ("Contact strength", &mut settings.contact, 0., 2.),
            ("Proximity AO", &mut settings.proximity, 0., 1.),
            ("Horizon fade (Z)", &mut settings.horizon, 0.04, 0.6),
            ("Min penumbra (px)", &mut settings.minimum, 0., 2.),
            ("Max penumbra (px)", &mut settings.softness, 0., 2.),
            ("Alpha cutoff", &mut settings.cutoff, 0.01, 1.),
        ] {
            ui.add(egui::Slider::new(value, min..=max).text(label));
        }
        settings.minimum = settings.minimum.min(settings.softness);
    });
    ui.vertical(|ui| {
        ui.label(egui::RichText::new("Caster overrides").strong());
        for (name, def) in crate::rendering::reflection::shadows::assets::NAMES
            .into_iter()
            .zip(&mut settings.definitions)
        {
            ui.vertical(|ui| {
                ui.small(name);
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
    ui.horizontal_wrapped(|ui| {
        for (view, label) in [
            (0, "Lit"),
            (1, "Solar visibility"),
            (2, "Lunar visibility"),
            (3, "Ambient visibility"),
            (4, "Pivots"),
            (5, "Footprints"),
            (6, "Height"),
            (7, "Silhouette"),
            (8, "Clouds R/G"),
            (9, "Combined R/G"),
            (10, "Proximity AO"),
            (11, "Contact"),
            (12, "Anchor overlay"),
            (13, "Ground receivers"),
        ] {
            ui.selectable_value(&mut settings.view, view, label);
        }
    });
    if settings.view == 12 {
        ui.label("16×16 px · trim (0,0) · no flips · cyan bounds, yellow support, red pivot, green projection");
    }
    ui.vertical(|ui| {
        ui.label(egui::RichText::new("Shadow statistics").strong());
        ui.label(frame.shadow_stats());
        ui.label("F4: object_shadows includes contact.");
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
    ui.checkbox(&mut light.bands, "Four diffuse bands");
    ui.checkbox(&mut light.grading, "Solar exposure and saturation");
    ui.horizontal_wrapped(|ui| {
        use bevy::render::view::Tonemapping;
        for (mode, name) in [
            (Tonemapping::Linear, "Linear"),
            (Tonemapping::ReinhardLuminance, "Reinhard luma"),
            (
                Tonemapping::SomewhatBoringDisplayTransform,
                "Display transform",
            ),
        ] {
            ui.selectable_value(&mut light.tonemapping, mode, name);
        }
    });
    ui.add(egui::Slider::new(&mut light.night_sky, 0.0..=2.0).text("Night sky radiance"));
    ui.checkbox(&mut light.slopes, "Elevation normals");
    ui.add_enabled(
        light.slopes,
        egui::Slider::new(&mut light.strength, 0.0..=4.0).text("Slope strength"),
    );
    ui.add(egui::Slider::new(&mut light.detail_density, 0.0..=1.0).text("Ground detail density"));
    ui.checkbox(&mut light.variation, "Terrain palette");
    ui.checkbox(&mut light.details, "Ground details");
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
            (SpriteView::Moisture, "Wetness"),
            (SpriteView::Pools, "Pools"),
            (SpriteView::Receivers, "Receiver IDs"),
            (SpriteView::Ripples, "Ripple gradients"),
            (SpriteView::Mist, "Mist opacity"),
            (SpriteView::Visibility, "Mist visibility"),
        ] {
            ui.selectable_value(&mut light.sprite_view, view, label);
        }
    });
}

pub(super) fn cloud_controls(ui: &mut egui::Ui, clouds: &mut Clouds) {
    ui.checkbox(&mut clouds.enabled, "Cloud shadows");
    ui.checkbox(&mut clouds.paused, "Pause cloud motion");
    ui.add(egui::Slider::new(&mut clouds.contrast, 0.5..=2.0).text("Density contrast"));
    ui.add(egui::Slider::new(&mut clouds.scale, 256.0..=768.0).text("Feature size (px)"));
    ui.add(egui::Slider::new(&mut clouds.softness, 0.025..=0.25).text("Edge softness"));
    ui.add(egui::Slider::new(&mut clouds.altitude, 128.0..=256.0).text("Altitude (px)"));
    ui.add(egui::Slider::new(&mut clouds.lunar_strength, 0.0..=0.35).text("Lunar attenuation"));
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

fn particle_wind_controls(ui: &mut egui::Ui, wind: &mut WindSettings) {
    ui.label("Uses the cloud wind direction and speed settings.");
    ui.add(egui::Slider::new(&mut wind.ground_scale, 0.0..=1.0).text("Ground wind ×"));
    ui.add(egui::Slider::new(&mut wind.altitude_gain, 0.0..=1.5).text("Altitude gain"));
    ui.add(egui::Slider::new(&mut wind.gust, 0.0..=1.0).text("Gust strength"));
    for (name, effect) in ["Leaves", "Pollen and dust"]
        .into_iter()
        .zip(&mut wind.effects)
    {
        ui.label(name);
        ui.add(egui::Slider::new(&mut effect.drag, 0.0..=6.0).text("Drag (1/s)"));
        ui.add(egui::Slider::new(&mut effect.turbulence, 0.0..=32.0).text("Turbulence (px/s)"));
        ui.add(egui::Slider::new(&mut effect.gravity, 0.0..=32.0).text("Gravity (px/s²)"));
        ui.add(
            egui::Slider::new(&mut effect.terminal_speed, 0.0..=40.0).text("Terminal speed (px/s)"),
        );
    }
}
