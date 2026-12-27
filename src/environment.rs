//! Debug-only E0 capture. Each invocation starts with fresh GPU simulation buffers.
use crate::{
    lighting::{Clouds, HdrView, Lighting, SpriteView, Weather, WorldClock, local},
    rendering::{
        TerrainCamera, WaterSettings, particles,
        presentation::Canvas,
        reflection::{self, shadows},
    },
    streaming::{CAPACITY, Stream},
};
use bevy::{
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::*,
        renderer::{RenderAdapter, RenderContext, RenderDevice, ViewQuery},
        view::screenshot::{Screenshot, ScreenshotCaptured},
        view::{Tonemapping, ViewTarget},
    },
};

#[derive(Resource)]
pub(crate) struct Capture {
    scene: String,
    variant: String,
    frames: u32,
    pending: u8,
    panned: bool,
    storm: Option<(u64, u64)>, // stop tick, presentation FPS
}

pub(crate) fn install(app: &mut App) {
    let mut args = std::env::args().skip_while(|a| a != "--e0");
    if args.next().is_none() {
        return;
    }
    let scene = args
        .next()
        .expect("--e0 shore|canopy|night|negative|positive");
    let variant = args.next().unwrap_or_else(|| "full".into());
    if variant == "strip" {
        use bevy::core_pipeline::{Core2d, Core2dSystems};
        app.sub_app_mut(RenderApp)
            .init_resource::<Probe>()
            .add_systems(
                Core2d,
                probe
                    .in_set(Core2dSystems::EarlyPostProcess)
                    .before(bevy::core_pipeline::tonemapping::tonemapping),
            )
            .add_systems(Render, read_probe.in_set(RenderSystems::Cleanup));
    }
    if variant.starts_with("swatch") {
        app.add_systems(bevy_egui::EguiPrimaryContextPass, swatches);
    }
    let storm = if matches!(scene.as_str(), "storm" | "grove") {
        let seconds: u64 = variant
            .split('-')
            .next()
            .unwrap()
            .parse()
            .expect("storm <seconds>[-hidden]");
        assert!(seconds <= 120);
        let fps = if variant.ends_with("-30fps") {
            30
        } else if variant.ends_with("-120fps") {
            120
        } else if variant.ends_with("-60fps") {
            60
        } else {
            15
        };
        Some((seconds * u64::from(crate::lighting::weather::HZ), fps))
    } else {
        None
    };
    app.insert_resource(Capture {
        scene,
        variant,
        frames: 0,
        pending: 0,
        panned: false,
        storm,
    })
    .add_systems(PostStartup, (stage, effects, report_device, set_zoom))
    // Stop after the final simulated tick, before advancing virtual time again.
    .add_systems(Last, capture);
}

#[derive(Resource, Default)]
struct Probe(Option<Buffer>);

fn probe(
    target: ViewQuery<&ViewTarget>,
    mut probe: ResMut<Probe>,
    mut context: RenderContext,
    mut frame: Local<u32>,
) {
    let target = target.into_inner();
    if target.main_texture_format() != TextureFormat::Rgba16Float {
        return;
    }
    *frame += 1;
    if *frame != 78 {
        return;
    }
    let buffer = context.render_device().create_buffer(&BufferDescriptor {
        label: Some("E4 pre-tonemap strip"),
        size: 768,
        mapped_at_creation: false,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
    });
    context.command_encoder().copy_texture_to_buffer(
        target.main_texture().as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(768),
                rows_per_image: None,
            },
        },
        Extent3d {
            width: 96,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    probe.0 = Some(buffer);
}

fn read_probe(mut probe: ResMut<Probe>) {
    if let Some(buffer) = probe.0.take() {
        let staging = buffer.clone();
        buffer.slice(..).map_async(MapMode::Read, move |result| {
            result.expect("HDR readback failed");
            let bytes = staging.slice(..).get_mapped_range().unwrap();
            let levels: [u16; 6] = std::array::from_fn(|i| {
                let start = (i * 16 + 8) * 8;
                u16::from_le_bytes([bytes[start], bytes[start + 1]])
            });
            info!("E4 RGBA16Float red channel (binary16): {levels:04x?}");
            // 0.18 lies between two binary16 values; GPU conversion may truncate.
            assert!(matches!(levels[0], 0x31c2 | 0x31c3));
            assert_eq!(levels[1..], [0x3800, 0x3c00, 0x4000, 0x4400, 0x4800]);
        });
    }
}

fn swatches(mut contexts: bevy_egui::EguiContexts) -> Result {
    use bevy_egui::egui::*;
    let painter = contexts.ctx_mut()?.debug_painter();
    for (i, color) in [Color32::RED, Color32::GRAY, Color32::LIGHT_BLUE]
        .into_iter()
        .enumerate()
    {
        painter.rect_filled(
            Rect::from_min_size(pos2(12. + i as f32 * 32., 12.), Vec2::splat(32.)),
            0.,
            color,
        );
    }
    Ok(())
}

fn set_zoom(
    run: Res<Capture>,
    mut zoom: ResMut<crate::rendering::presentation::Zoom>,
    mut window: Single<&mut Window, With<bevy::window::PrimaryWindow>>,
) {
    if run.storm.is_some() {
        window.present_mode = bevy::window::PresentMode::AutoNoVsync;
    }
    if run.variant == "overview" {
        zoom.0 = -1;
    }
}

fn stage(
    run: Res<Capture>,
    mut commands: Commands,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut time: ResMut<Time<Virtual>>,
    mut clock: ResMut<WorldClock>,
    mut clouds: ResMut<Clouds>,
    (mut local, mut weather, mut gi): (
        ResMut<local::Settings>,
        ResMut<Weather>,
        ResMut<crate::lighting::gi::Settings>,
    ),
) {
    let center = match run.scene.as_str() {
        "shore" | "storm" => vec2(-1384., 680.),
        "canopy" => vec2(2376., 2904.),
        "grove" => vec2(2552., 2960.),
        "night" | "clearing" => vec2(1720., -360.),
        "negative" => vec2(-1050., -1024.),
        "positive" => vec2(998., 1024.),
        "far-west" | "far-east" => {
            let sign = if run.scene == "far-west" { -1 } else { 1 };
            // Set an exact integer origin before adding the sub-chunk offset.
            commands.queue(move |world: &mut World| {
                world.resource_mut::<Stream>().origin = IVec2::splat(sign * 999_990);
            });
            clouds.origin = IVec2::splat(sign * 999_990 * crate::rendering::CHUNK_SIZE as i32);
            vec2(-26., 0.)
        }
        _ => panic!("unknown E0 scene"),
    };
    camera.translation = center.extend(0.);
    time.pause();
    clock.paused = true;
    let night = run.scene == "night";
    clock.seek(match run.variant.as_str() {
        "neutral" | "overview" | "bare" => 12.,
        _ if night => 0.,
        _ => 9.,
    });
    clouds.paused = true;
    clouds.enabled = run.variant != "no-clouds";
    if run.variant == "overcast" {
        clouds.coverage = 1.;
        clouds.solar_strength = 0.9;
    }
    if run.storm.is_some() {
        weather.replay(&mut clouds);
        weather.paused = true;
        clock.seek(12.);
        if run.variant.contains("west") {
            clouds.wind_angle = 155.;
        }
        if run.variant.contains("calm") {
            weather.sway = false;
        }
        if run.variant.contains("still") {
            clouds.wind_enabled = false;
        }
        if run.variant.contains("dawn") {
            clock.seek(6.65);
        }
        if run.variant.contains("dusk") {
            clock.seek(15.);
            clock.day_seconds = 360.;
            clock.speed = 1.;
            clock.paused = false;
        }
        if run.variant.contains("dry") {
            weather.moisture = false;
            weather.pools = false;
        }
    } else {
        let rain = weather.current.rain;
        weather.manual(&clouds, rain);
    }
    weather.mist = !run.variant.contains("clear-air");
    weather.scattering = run.variant.contains("shafts")
        || run.variant.contains("slices")
        || run.variant == "dawn-pan";
    local.bloom = !matches!(
        run.variant.as_str(),
        "pan" | "no-bloom" | "strip" | "night-no-bloom" | "dusk-pan" | "dawn-pan"
    ) && !run.variant.contains("-wet")
        && !run.variant.contains("-pools");
    match run.variant.as_str() {
        "dawn" | "dawn-pan" | "shafts" | "slices" | "clear-air" | "morning"
        | "morning-no-contact" => clock.seek(6.65),
        "dusk" | "dusk-pan" | "swatch-dusk" | "bands" | "evening-no-contact" | "split" => {
            clock.seek(17.35)
        }
        "midnight" | "night-dark" | "night-no-bloom" | "swatch-night" | "night-threshold" => {
            clock.seek(0.)
        }
        "noon" | "overcast" | "swatch-noon" | "noon-no-contact" | "threshold" | "luminance"
        | "clipping" | "reinhard" | "luma" | "display" | "no-grade" | "identity" => clock.seek(12.),
        _ => {}
    }
    local.night_lights = !night && run.variant != "night-dark";
    local.enabled = run.variant != "no-light";
    if let Some(sun) = run.variant.strip_prefix("sun-") {
        clock.seek(12.);
        // At noon the sun is due north with zero orbit azimuth.
        clock.orbit_azimuth = match sun.split('-').next().unwrap() {
            "east" => 270.,
            "north" => 0.,
            "west" => 90.,
            "south" => 180.,
            _ => panic!("unknown light direction"),
        };
        clock.orbit_tilt = if sun.contains("low") { 10. } else { 30. };
        clouds.enabled = false;
        local.night_lights = false;
        local.bloom = false;
        weather.mist = false;
    }
    if run.variant.starts_with("lantern") {
        clock.seek(0.);
        local.night_lights = false;
        local.enabled = !run.variant.contains("-dark");
        local.bloom = run.variant.contains("-bloom");
        local.shadows = !run.variant.contains("-open");
        if run.variant.contains("-coreless") {
            local.emission = 0.;
        }
        if run.variant.contains("-bounce") {
            gi.mode = 2;
        }
        if run.variant.contains("-indirect") {
            gi.mode = 2;
            gi.view = 6;
        }
        for (flag, view) in [
            ("-source", 1),
            ("-occupancy", 2),
            ("-reflectance", 3),
            ("-secondary", 4),
        ] {
            if run.variant.contains(flag) {
                gi.mode = 1;
                gi.view = view;
            }
        }
        if run.variant.contains("-emitted") {
            gi.mode = 1;
        }
        if run.variant.contains("-direct") {
            local.view = 1;
        }
        if run.variant.contains("-emission") {
            local.view = 2;
        }
        let offset = if run.variant.contains("-moved") {
            vec2(226., 18.)
        } else {
            vec2(185., 7.)
        };
        commands.spawn((
            Transform::from_translation((center + offset).extend(0.)),
            local::LocalLight::lantern(),
        ));
    }
    if night {
        let offset = if run.variant == "move-light" { 48. } else { 0. };
        commands.spawn((
            Transform::from_translation((center + Vec2::X * offset).extend(0.)),
            local::LocalLight {
                height: 12.,
                color: LinearRgba::rgb(1., 0.55, 0.2),
                intensity: 2.,
                radius: 72.,
                enabled: true,
                casts_shadows: true,
                core: 2.,
            },
        ));
    }
}

fn effects(
    run: Res<Capture>,
    mut particles: ResMut<particles::Settings>,
    mut shadows: ResMut<shadows::Settings>,
    mut water: ResMut<WaterSettings>,
    mut lighting: ResMut<Lighting>,
) {
    particles.paused = true;
    particles.seed = Some(42);
    // Fixed slot order makes overlapping alpha blends reproducible.
    particles.direct = true;
    if run.variant.starts_with("lantern") {
        particles.enabled = false;
        return;
    }
    if run.variant.starts_with("sun-") {
        particles.enabled = false;
        lighting.grading = false;
        lighting.sprite_normals = !run.variant.contains("-flat");
        shadows.contacts = !run.variant.contains("-no-contact");
        return;
    }
    if run.storm.is_some() {
        if run.variant.contains("-low") {
            particles.density[3] = 0.25;
        }
        if run.variant.contains("-hidden") {
            particles.streaks = false;
        }
        if run.variant.contains("-no-impacts") {
            particles.impacts = false;
        }
        if run.variant.contains("-wet") {
            lighting.sprite_view = SpriteView::Moisture;
        }
        if run.variant.contains("-pools") {
            lighting.sprite_view = SpriteView::Pools;
        }
        if run.variant.contains("-ids") {
            lighting.sprite_view = SpriteView::Receivers;
        }
        if run.variant.contains("-mist") {
            lighting.sprite_view = SpriteView::Mist;
        }
        if run.variant.contains("-slices") {
            lighting.sprite_view = SpriteView::Visibility;
        }
        if run.variant.contains("-ripples") {
            lighting.sprite_view = SpriteView::Ripples;
        }
        if lighting.sprite_view != SpriteView::Lit {
            particles.streaks = false;
            particles.opacity = [0.; 4];
        }
        if run.variant.contains("-off") {
            particles.enabled = false;
        }
        return;
    }
    match run.variant.as_str() {
        "strip" => {
            lighting.sprite_view = SpriteView::Strip;
            lighting.grading = false;
            particles.enabled = false;
        }
        "bands" => {
            particles.enabled = false;
            lighting.bands = true;
        }
        "slices" => {
            particles.enabled = false;
            lighting.sprite_view = SpriteView::Visibility;
        }
        "dawn" | "shafts" | "clear-air" | "noon" | "overcast" | "midnight" | "night-dark"
        | "night-no-bloom" | "swatch-dusk" | "swatch-noon" | "swatch-night" | "dawn-pan"
        | "dusk-pan" | "morning" => particles.enabled = false,
        "reinhard" | "luma" | "display" | "no-grade" | "split" | "identity" | "threshold"
        | "night-threshold" | "luminance" | "clipping" => {
            particles.enabled = false;
            lighting.grading = !matches!(run.variant.as_str(), "identity" | "no-grade");
            match run.variant.as_str() {
                "reinhard" => lighting.tonemapping = Tonemapping::Reinhard,
                "luma" => lighting.tonemapping = Tonemapping::ReinhardLuminance,
                "display" => lighting.tonemapping = Tonemapping::SomewhatBoringDisplayTransform,
                "identity" | "split" => lighting.hdr_view = HdrView::Split,
                "threshold" | "night-threshold" => lighting.hdr_view = HdrView::Bloom,
                "luminance" => lighting.hdr_view = HdrView::Luminance,
                "clipping" => lighting.hdr_view = HdrView::Clipping,
                _ => {}
            }
        }
        "morning-no-contact" | "noon-no-contact" | "evening-no-contact" => {
            particles.enabled = false;
            shadows.contacts = false;
        }
        "neutral" | "overview" | "bare" | "dusk" => {
            particles.enabled = false;
            if run.variant == "bare" {
                lighting.detail_density = 0.;
            }
            if run.variant != "dusk" {
                lighting.sprite_view = crate::lighting::SpriteView::Albedo;
            }
        }
        "full" | "no-clouds" | "no-bloom" | "no-light" | "move-light" => (),
        "no-normals" => lighting.sprite_normals = false,
        "no-slopes" => lighting.slopes = false,
        "no-direct" => lighting.directional = false,
        "no-ambient" => lighting.ambient = false,
        "no-refraction" => water.refract = false,
        "no-waves" => water.waves = false,
        "no-foam" => water.foam = false,
        "no-highlights" => water.highlights = false,
        "no-caustics" => water.caustics = false,
        "contact-mask" => shadows.view = 11,
        "ao-mask" => shadows.view = 10,
        "anchors" => shadows.view = 12,
        "receivers" => shadows.view = 13,
        "weights" => shadows.view = 6,
        "no-ao" => shadows.proximity = 0.,
        "no-shadows" => shadows.mode = shadows::Mode::Off,
        "no-contact" => shadows.contact = 0.,
        "projection" => {
            shadows.contact = 0.;
            shadows.proximity = 0.;
            shadows.view = 1;
        }
        "shadow-mask" => shadows.view = 1,
        "no-reflection" => water.reflections.mode = reflection::Mode::Off,
        "no-rain" => particles.effects[3] = false,
        "hide-rain" => particles.streaks = false,
        "pan" | "no-particles" => particles.enabled = false,
        _ => panic!("unknown E0 variant"),
    }
}

fn report_device(adapter: Res<RenderAdapter>, device: Res<RenderDevice>) {
    info!("E0 device features {:?}", device.features());
    for format in [
        TextureFormat::Bgra8UnormSrgb,
        TextureFormat::Rgba16Float,
        TextureFormat::Rgba8Unorm,
        TextureFormat::R8Unorm,
    ] {
        info!(
            "E0 {format:?}: {:?}",
            adapter.get_texture_format_features(format)
        );
    }
}

fn capture(
    mut commands: Commands,
    mut run: ResMut<Capture>,
    (stream, canvas): (Res<Stream>, Single<&Sprite, With<Canvas>>),
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut particles: ResMut<particles::Settings>,
    (mut time, mut weather, mut strategy): (
        ResMut<Time<Virtual>>,
        ResMut<Weather>,
        ResMut<bevy::time::TimeUpdateStrategy>,
    ),
    mut exit: MessageWriter<AppExit>,
) {
    if run.pending != 0 || stream.loaded.len() != CAPACITY {
        return;
    }
    run.frames += 1;
    // Warm pipelines, single-step a reproducible shower, then drain render latency.
    if run.frames <= 60 {
        return;
    }
    if let Some((tick, fps)) = run.storm {
        if weather.tick < tick {
            // Round timestamps, not frame lengths. All frame rates reach
            // exactly the same sub-second water and animation phases.
            let frame = u64::from(run.frames - 61);
            let ns = |n: u64| (n * 1_000_000_000).div_ceil(fps);
            *strategy = bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_nanos(ns(frame + 1) - ns(frame)),
            );
            if run.variant.contains("pan")
                && !run.panned
                && weather.tick >= tick.saturating_sub(120)
            {
                let direction = if run.variant.contains("west") {
                    -1.
                } else {
                    1.
                };
                camera.translation.x += 53. * direction;
                run.panned = true;
            }
            if run.frames == 61 {
                time.unpause();
                weather.paused = false;
                particles.paused = false;
            }
            return;
        }
        assert_eq!(weather.tick, tick);
        if !time.is_paused() {
            time.pause();
            particles.paused = true;
            weather.paused = true;
            run.frames = 180;
            info!(
                "Storm tick {tick} time {:?} {:?}",
                time.elapsed(),
                weather.current
            );
            if run.variant.contains("reload") {
                camera.translation.x += 8. * crate::rendering::CHUNK_SIZE;
                return;
            }
        }
        if run.frames == 181 && run.variant.contains("reload") {
            camera.translation.x -= 8. * crate::rendering::CHUNK_SIZE;
            return;
        }
    } else if run.frames <= 180 && run.variant != "pan" {
        particles.step = particles.enabled;
        return;
    }
    if run.frames < 190 {
        return;
    }
    if run.frames == 190 {
        std::fs::create_dir_all("target/e0").unwrap();
        for (name, target) in [
            ("logical", Screenshot::image(canvas.image.clone())),
            ("window", Screenshot::primary_window()),
        ] {
            let suffix = if run.panned && run.storm.is_none() {
                "-53"
            } else {
                ""
            };
            let path = format!("target/e0/{}-{}{suffix}-{name}.png", run.scene, run.variant);
            commands.spawn(target).observe(
                move |shot: On<ScreenshotCaptured>, mut state: ResMut<Capture>| {
                    shot.image
                        .clone()
                        .try_into_dynamic()
                        .unwrap()
                        .to_rgb8()
                        .save(&path)
                        .unwrap();
                    state.pending -= 1;
                },
            );
            run.pending += 1;
        }
    } else if run.scene == "shore" && run.variant == "full" {
        // Compare the same GPU state; atomic impact ordering can vary across launches.
        particles.streaks = false;
        run.variant = "hide-rain".into();
        run.frames = 180;
    } else if !run.panned
        && matches!(
            run.scene.as_str(),
            "negative" | "positive" | "far-west" | "far-east"
        )
    {
        camera.translation.x += 53.;
        run.panned = true;
        run.frames = 180;
    } else {
        exit.write(AppExit::Success);
    }
}
