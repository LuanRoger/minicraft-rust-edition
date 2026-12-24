use crate::{
    lighting::{Clouds, WorldClock},
    rendering::{TerrainCamera, WaterSettings},
    streaming::{RADIUS, Stream, WorldConfig},
};
use bevy::{
    diagnostic::DiagnosticsStore, ecs::system::SystemParam, platform::time::Instant, prelude::*,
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
        "forest" => (Vec2::new(-4723., 5632.), 12.),
        "water" => (Vec2::new(7565., 6656.), 12.),
        "origin" => (Vec2::ZERO, 12.),
        "shore-night" => (Vec2::new(-4723., 5632.), 0.),
        "forest-dawn" => (Vec2::new(-4723., 5632.), 6.),
        "forest-dusk" => (Vec2::new(-4723., 5632.), 18.),
        _ => panic!(
            "Usage: --particle-baseline forest|water|origin|shore-night|forest-dawn|forest-dusk"
        ),
    };
    app.insert_resource(Site {
        name,
        position,
        hour,
    })
    .add_systems(PostStartup, stage)
    .add_systems(Last, capture);
}

fn stage(
    site: Res<Site>,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    mut clock: ResMut<WorldClock>,
    mut clouds: ResMut<Clouds>,
    mut water: ResMut<WaterSettings>,
) {
    camera.translation.x = site.position.x;
    camera.translation.y = site.position.y;
    clock.paused = true;
    clock.seek(site.hour);
    clouds.paused = true;
    water.toggle_pause(0.);
}

#[derive(Default)]
struct Sample {
    size: UVec2,
    ready_at: Option<Duration>,
    frames: Vec<f64>,
    passes: BTreeMap<String, (Instant, Vec<f64>)>,
}

#[derive(SystemParam)]
struct Scene<'w, 's> {
    stream: Res<'w, Stream>,
    world: Res<'w, WorldConfig>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera: Single<'w, 's, (&'static Camera, &'static Transform), With<TerrainCamera>>,
}

fn capture(
    site: Res<Site>,
    time: Res<Time<Real>>,
    scene: Scene,
    diagnostics: Res<DiagnosticsStore>,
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
    if age < WARMUP {
        return;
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
    if age < WARMUP + SAMPLE {
        return;
    }
    let (median, p95) = percentiles(&mut sample.frames);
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
                "{kind} {path} samples={} median_ms={median:.5} p95_ms={p95:.5}",
                values.len()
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
