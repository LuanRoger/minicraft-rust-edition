//! Debug-only E0 capture. Each invocation starts with fresh GPU simulation buffers.
use crate::{
    lighting::{Clouds, Lighting, WorldClock, local},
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
        render_resource::TextureFormat,
        renderer::{RenderAdapter, RenderDevice},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};

#[derive(Resource)]
pub(crate) struct Capture {
    scene: String,
    variant: String,
    frames: u32,
    pending: u8,
    panned: bool,
}

pub(crate) fn install(app: &mut App) {
    let mut args = std::env::args().skip_while(|a| a != "--e0");
    if args.next().is_none() {
        return;
    }
    app.insert_resource(Capture {
        scene: args
            .next()
            .expect("--e0 shore|canopy|night|negative|positive"),
        variant: args.next().unwrap_or_else(|| "full".into()),
        frames: 0,
        pending: 0,
        panned: false,
    })
    .add_systems(PostStartup, (stage, effects, report_device, set_zoom))
    .add_systems(Update, capture);
}

fn set_zoom(run: Res<Capture>, mut zoom: ResMut<crate::rendering::presentation::Zoom>) {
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
    mut local: ResMut<local::Settings>,
) {
    let center = match run.scene.as_str() {
        "shore" => vec2(-1384., 680.),
        "canopy" => vec2(2376., 2904.),
        "night" | "clearing" => vec2(1720., -360.),
        "negative" => vec2(-1050., -1024.),
        "positive" => vec2(998., 1024.),
        "far-west" | "far-east" => {
            let sign = if run.scene == "far-west" { -1 } else { 1 };
            // Set an exact integer origin before adding the sub-chunk offset.
            commands.queue(move |world: &mut World| {
                world.resource_mut::<Stream>().origin = IVec2::splat(sign * 999_990);
            });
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
        "dusk" => 18.,
        _ if night => 0.,
        _ => 9.,
    });
    clouds.paused = true;
    clouds.enabled = run.variant != "no-clouds";
    if run.variant == "overcast" {
        clouds.coverage = 1.;
    }
    local.bloom = !matches!(run.variant.as_str(), "pan" | "no-bloom");
    local.enabled = run.variant != "no-light";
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
    match run.variant.as_str() {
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
        "no-contact" | "overcast" => shadows.contact = 0.,
        "projection" => {
            shadows.contact = 0.;
            shadows.proximity = 0.;
            shadows.view = 1;
        }
        "shadow-mask" => shadows.view = 1,
        "no-reflection" => water.reflections.mode = reflection::Mode::Off,
        "no-rain" => particles.effects[3] = false,
        "hide-rain" => particles.opacity[3] = 0.,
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
    stream: Res<Stream>,
    canvas: Single<&Sprite, With<Canvas>>,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut particles: ResMut<particles::Settings>,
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
    if run.frames <= 180 && run.variant != "pan" {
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
            let suffix = if run.panned { "-53" } else { "" };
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
        particles.opacity[3] = 0.;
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
