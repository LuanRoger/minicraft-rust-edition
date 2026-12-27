use crate::{
    lighting::{Clouds, Weather, WorldClock, gi, local},
    rendering::{TerrainCamera, WaterSettings, particles, reflection},
    streaming::{RADIUS, Stream, WorldConfig},
};
use bevy::{
    diagnostic::DiagnosticsStore,
    ecs::system::SystemParam,
    platform::time::Instant,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        diagnostic::{DiagnosticsRecorder, RecordDiagnostics, resolve_encoder},
        renderer::{
            PendingCommandBuffers, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue,
        },
    },
    window::PrimaryWindow,
};
use std::{collections::BTreeMap, time::Duration};

const CHUNKS: usize = (2 * RADIUS + 1).pow(2) as usize;
const WARMUP: Duration = Duration::from_secs(5);
const SAMPLE: Duration = Duration::from_secs(30);

#[derive(Resource)]
pub(crate) struct Site {
    name: String,
    position: Vec2,
    hour: f64,
}

pub(crate) fn install(app: &mut App) {
    let mut args = std::env::args().skip_while(|arg| arg != "--particle-baseline");
    if args.next().is_none() {
        return;
    }
    let name = args.next().unwrap_or_default();
    let (position, hour) = match name.as_str() {
        "shore" | "shore-hardware" | "storm" | "storm-dry" | "storm-no-impacts" => {
            (Vec2::new(-1384., 680.), 12.)
        }
        "mist" | "shafts" | "clear-air" => (Vec2::new(-1384., 680.), 6.65),
        "night"
        | "night-dark"
        | "night-no-bloom"
        | "night-bounce"
        | "night-moving"
        | "night-moving-bounce" => (Vec2::new(-1384., 680.), 0.),
        "forest" => (Vec2::new(-4723., 5632.), 12.),
        "water" => (Vec2::new(7565., 6656.), 12.),
        "origin" => (Vec2::ZERO, 12.),
        "shore-night" => (Vec2::new(-4723., 5632.), 0.),
        "forest-dawn" => (Vec2::new(-4723., 5632.), 6.),
        "forest-dusk" => (Vec2::new(-4723., 5632.), 18.),
        _ => panic!(
            "Unknown baseline site; see scripts/environment.sh and docs/benchmark/environment.md"
        ),
    };
    if name.starts_with("night-moving") {
        app.add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Transform::default(), local::LocalLight::lantern()));
        })
        .add_systems(Update, move_lantern);
    }
    if name.starts_with("storm")
        || name.starts_with("night")
        || matches!(
            name.as_str(),
            "shore" | "shore-hardware" | "mist" | "shafts" | "clear-air"
        )
    {
        app.add_systems(First, |mut start: ResMut<Start>| start.0 = Instant::now())
            .insert_resource(Start(Instant::now()));
        // Bevy records nested spans per thread. Use exclusive systems for
        // both endpoints, with the end marker behind all view encoders.
        app.sub_app_mut(RenderApp)
            .add_systems(
                Render,
                begin_gpu
                    .after(RenderSystems::PrepareResources)
                    .before(RenderSystems::PrepareBindGroups),
            )
            .add_systems(
                RenderGraph,
                end_gpu
                    .after(RenderGraphSystems::Render)
                    .before(resolve_encoder),
            );
    }
    app.insert_resource(Site {
        name,
        position,
        hour,
    })
    .add_systems(PostStartup, stage)
    .add_systems(Last, capture);
}

fn move_lantern(
    site: Res<Site>,
    time: Res<Time<Virtual>>,
    mut lamp: Single<&mut Transform, With<local::LocalLight>>,
) {
    let offset = Vec2::new(176. + 28. * time.elapsed_secs().sin(), 7.);
    lamp.translation = (site.position + offset).extend(0.);
}

#[derive(Resource)]
struct Start(Instant);

fn begin_gpu(world: &mut World) {
    let mut encoder = world
        .resource::<RenderDevice>()
        .create_command_encoder(&default());
    world
        .resource::<DiagnosticsRecorder>()
        .begin_time_span(&mut encoder, "environment_frame".into());
    world.resource::<RenderQueue>().submit([encoder.finish()]);
}

fn end_gpu(world: &mut World) {
    let mut encoder = world
        .resource::<RenderDevice>()
        .create_command_encoder(&default());
    world
        .resource::<DiagnosticsRecorder>()
        .end_time_span(&mut encoder);
    world
        .resource_mut::<PendingCommandBuffers>()
        .push_encoder(encoder, "end environment frame");
}

fn stage(
    site: Res<Site>,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut clock: ResMut<WorldClock>,
    mut clouds: ResMut<Clouds>,
    mut water: ResMut<WaterSettings>,
    (mut weather, mut particles, mut local, mut gi): (
        ResMut<Weather>,
        ResMut<particles::Settings>,
        ResMut<local::Settings>,
        ResMut<gi::Settings>,
    ),
    mut time: ResMut<Time<Virtual>>,
) {
    camera.translation.x = site.position.x;
    camera.translation.y = site.position.y;
    clock.paused = true;
    clock.seek(site.hour);
    if site.name.starts_with("storm") {
        if site.name == "storm-dry" {
            weather.moisture = false;
            weather.pools = false;
        }
        particles.impacts = site.name != "storm-no-impacts";
        time.pause();
        return;
    }
    weather.scattering = site.name == "shafts";
    weather.mist = site.name != "clear-air";
    local.night_lights = site.name != "night-dark" && !site.name.starts_with("night-moving");
    local.bloom = site.name != "night-no-bloom";
    if site.name.ends_with("-bounce") {
        gi.mode = 2;
    }
    if site.name == "shore-hardware" {
        water.reflections.mode = reflection::Mode::Hardware;
    }
    clouds.paused = true;
    let rain = weather.current.rain;
    weather.manual(&clouds, rain);
    water.toggle_pause(0.);
}

#[derive(Default)]
struct Sample {
    size: UVec2,
    ready_at: Option<Duration>,
    frames: Vec<f64>,
    main_ms: Vec<f64>,
    passes: BTreeMap<String, (Instant, Vec<f64>)>,
}

#[derive(SystemParam)]
struct Scene<'w, 's> {
    stream: Res<'w, Stream>,
    world: Res<'w, WorldConfig>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera: Single<'w, 's, (&'static Camera, &'static Transform), With<TerrainCamera>>,
    time: ResMut<'w, Time<Virtual>>,
    weather: Res<'w, Weather>,
    water: Res<'w, WaterSettings>,
    reflection: Res<'w, reflection::Frame>,
    transport: Res<'w, gi::Frame>,
}

fn capture(
    site: Res<Site>,
    time: Res<Time<Real>>,
    mut scene: Scene,
    diagnostics: Res<DiagnosticsStore>,
    start: Option<Res<Start>>,
    mut sample: Local<Sample>,
    mut exit: MessageWriter<AppExit>,
) {
    let (camera, transform) = *scene.camera;
    assert_eq!(transform.translation.truncate(), site.position);
    let Some(logical) = camera.physical_target_size() else {
        return;
    };
    if scene.stream.loaded.len() != CHUNKS || logical != sample.size {
        *sample = Sample {
            size: logical,
            ..default()
        };
        return;
    }
    let elapsed = time.elapsed();
    let ready_at = *sample.ready_at.get_or_insert(elapsed);
    let age = elapsed - ready_at;
    let (warmup, duration) = if start.is_some() {
        (Duration::from_secs(10), Duration::from_secs(90))
    } else {
        (WARMUP, SAMPLE)
    };
    if age < warmup {
        return;
    }
    if site.name.starts_with("storm") && scene.time.is_paused() {
        scene.time.unpause();
        return;
    }
    if let Some(start) = &start {
        sample.main_ms.push(start.0.elapsed().as_secs_f64() * 1000.);
    }
    sample.frames.push(time.delta_secs_f64() * 1000.);
    for diagnostic in diagnostics.iter() {
        let path = diagnostic.path().as_str();
        if !path.ends_with("/elapsed_gpu")
            && !(path.starts_with("render/particle_") && path.ends_with("/elapsed_cpu"))
        {
            continue;
        }
        let Some(latest) = diagnostic.measurement() else {
            continue;
        };
        let (last, values) = sample
            .passes
            .entry(path.to_owned())
            .or_insert_with(|| (latest.time, Vec::new()));
        if latest.time > *last {
            // Multiple views can publish the same path for one render frame.
            let value = diagnostic
                .measurements()
                .filter(|measurement| measurement.time == latest.time)
                .map(|measurement| measurement.value)
                .sum();
            values.push(value);
            *last = latest.time;
        }
    }
    let sampling = if site.name.starts_with("storm") {
        scene.weather.tick < 90 * u64::from(crate::lighting::weather::HZ)
    } else {
        age < warmup + duration
    };
    if sampling {
        return;
    }
    let (median, p95) = percentiles(&mut sample.frames);
    if start.is_some() {
        let mode = scene
            .water
            .reflections
            .effective(scene.reflection.supported);
        println!(
            "reflection={mode:?} transport={}×{}",
            scene.transport.size.x, scene.transport.size.y
        );
        println!(
            "weather_tick={} GPU frame includes presentation, excludes present wait",
            scene.weather.tick
        );
        if !sample
            .passes
            .contains_key("render/environment_frame/elapsed_gpu")
        {
            println!("GPU frame unavailable");
        }
        let p99 = |values: &[f64]| values[(values.len() * 99).div_ceil(100) - 1];
        let (main, main95) = percentiles(&mut sample.main_ms);
        println!(
            "frame_p99_ms={:.4} main_ms={main:.4} main_p95_ms={main95:.4} main_p99_ms={:.4} present={:?}",
            p99(&sample.frames),
            p99(&sample.main_ms),
            scene.window.present_mode
        );
    }
    println!(
        "BASELINE {} camera={} seed={} radius={RADIUS} chunks={CHUNKS} window={}x{} logical={logical} frames={} median_ms={median:.4} p95_ms={p95:.4}",
        site.name,
        site.position,
        scene.world.settings.seed,
        scene.window.physical_width(),
        scene.window.physical_height(),
        sample.frames.len(),
    );
    for (path, (_, values)) in &mut sample.passes {
        if !values.is_empty() {
            let (median, p95) = percentiles(values);
            let kind = if path.ends_with("/elapsed_cpu") {
                "CPU"
            } else {
                "GPU"
            };
            println!(
                "{kind} {path} samples={} median_ms={median:.5} p95_ms={p95:.5} p99_ms={:.5}",
                values.len(),
                values[(values.len() * 99).div_ceil(100) - 1]
            );
        }
    }
    exit.write(AppExit::Success);
}

fn percentiles(values: &mut [f64]) -> (f64, f64) {
    values.sort_unstable_by(f64::total_cmp);
    let p95 = (values.len() * 95).div_ceil(100) - 1;
    let median = (values[values.len() / 2] + values[(values.len() - 1) / 2]) / 2.;
    (median, values[p95])
}
