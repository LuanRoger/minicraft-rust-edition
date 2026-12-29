use super::{
    Settings,
    drawing::Drawing,
    emission::{ParticleEmission, Sites},
    simulation::{GpuSimulation, IMPACT_HEADER},
    wind::WindSettings,
};
use crate::{
    debug::toggle,
    lighting::Clouds,
    rendering::{TerrainCamera, WaterSettings},
};
use bevy::{
    diagnostic::DiagnosticsStore,
    ecs::system::SystemParam,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_resource::*,
        renderer::{RenderAdapter, RenderDevice, RenderQueue},
    },
};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub(super) struct Overlay {
    pub(super) collect: bool,
    world: bool,
    impacts: bool,
    ripples: bool,
}

#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
struct Snapshot(Arc<Mutex<Option<Sample>>>);

#[derive(Default)]
struct Sample {
    measured: Option<Measured>,
    capacity: u32,
    indirect: bool,
    draws: u32,
    dispatches: u32,
    bytes: u64,
}

struct Measured {
    active: u32,
    visible: Option<u32>,
    dropped: u64,
    spawned: u32,
    retired: u32,
    attempted: u32,
    thinned: u32,
    overflow: u32,
    impacts: Vec<(Vec2, bool)>,
    ripples: Vec<(Vec2, f32)>,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Snapshot>()
        .init_resource::<Overlay>()
        .add_plugins((
            ExtractResourcePlugin::<Overlay>::default(),
            ExtractResourcePlugin::<Snapshot>::default(),
        ))
        .add_systems(EguiPrimaryContextPass, panel)
        .add_systems(Update, overlay);
    app.sub_app_mut(RenderApp)
        .add_systems(Render, sample.in_set(RenderSystems::Cleanup));
}

#[derive(SystemParam)]
struct Controls<'w> {
    frame: Res<'w, super::simulation::Frame>,
    settings: ResMut<'w, Settings>,
    rain: ResMut<'w, crate::lighting::Weather>,
    wind: ResMut<'w, WindSettings>,
    water: ResMut<'w, WaterSettings>,
    overlay: ResMut<'w, Overlay>,
    device: Res<'w, RenderDevice>,
    adapter: Res<'w, RenderAdapter>,
}

fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    (mut open, mut pending_capacity): (Local<bool>, Local<Option<u32>>),
    controls: Controls,
    snapshot: Res<Snapshot>,
    diagnostics: Res<DiagnosticsStore>,
) -> Result {
    let Controls {
        frame,
        mut settings,
        mut rain,
        mut wind,
        mut water,
        mut overlay,
        device,
        adapter,
    } = controls;
    if !toggle(&keys, KeyCode::F8, &mut open) {
        if overlay.collect {
            overlay.collect = false;
        }
        return Ok(());
    }
    overlay.collect = true;
    egui::Window::new("Particles (F8)")
        .open(&mut open)
        .vscroll(true)
        .show(contexts.ctx_mut()?, |ui| {
            ui.checkbox(&mut settings.enabled, "Enable particles");
            ui.horizontal(|ui| {
                use super::simulation::Capacity;
                let requested = pending_capacity.get_or_insert(settings.capacity.get());
                ui.add(
                    egui::DragValue::new(requested)
                        .range(Capacity::MIN.get()..=Capacity::MAX.get())
                        .speed(2)
                        .prefix("Particle capacity "),
                );
                let capacity = Capacity::new(*requested).filter(|capacity| {
                    *capacity != settings.capacity && capacity.supported(&device, &adapter)
                });
                if ui
                    .add_enabled(capacity.is_some(), egui::Button::new("Apply"))
                    .on_disabled_hover_text("Choose a different even capacity supported by the GPU.")
                    .clicked()
                    && let Some(capacity) = capacity
                {
                    settings.capacity = capacity;
                }
            });
            ui.checkbox(&mut settings.streaks, "Rain streaks (impacts continue)");
            ui.checkbox(&mut settings.impacts, "Splashes, drips and ripple impulses");
            ui.horizontal(|ui| {
                ui.checkbox(&mut settings.paused, "Pause");
                if ui.button("Step").clicked() {
                    settings.paused = true;
                    settings.step = true;
                }
                if ui.button("Reset simulation").clicked() {
                    settings.reset = true;
                }
            });
            let mut fixed = settings.seed.is_some();
            if ui.checkbox(&mut fixed, "Fixed particle seed").changed() {
                settings.seed = fixed.then_some(42);
            }
            if let Some(seed) = &mut settings.seed {
                ui.add(egui::DragValue::new(seed).prefix("Seed "));
            }
            ui.checkbox(&mut settings.direct, "Force direct draw");
            ui.checkbox(&mut settings.smooth, "Smooth sprite presentation");
            ui.checkbox(&mut settings.unlit, "Unlit sprite colors");
            egui::ComboBox::from_label("Leaf animation")
                .selected_text(match settings.animation_hz {
                    0 => "Continuous".into(),
                    hz => format!("{hz} Hz"),
                })
                .show_ui(ui, |ui| {
                    for (hz, label) in [(0, "Continuous"), (12, "12 Hz"), (24, "24 Hz")] {
                        ui.selectable_value(&mut settings.animation_hz, hz, label);
                    }
                });
            for (i, name) in ["Leaves", "Pollen and dust", "Fireflies and embers", "Rain and impacts"]
                .into_iter()
                .enumerate()
            {
                ui.collapsing(name, |ui| {
                    ui.checkbox(&mut settings.effects[i], "Enabled");
                    ui.add(
                        egui::Slider::new(&mut settings.density[i], 0.0..=2.0).text("Density ×"),
                    );
                    ui.add(
                        egui::Slider::new(&mut settings.lifetime[i], 0.25..=2.0)
                            .text("Lifetime × (new particles)"),
                    );
                    ui.add(egui::Slider::new(&mut settings.size[i], 0.25..=2.0).text("Size ×"));
                    ui.add(egui::Slider::new(&mut settings.opacity[i], 0.0..=1.0).text("Opacity"));
                    if let Some(effect) = wind.effects.get_mut(i) {
                        ui.add(egui::Slider::new(&mut effect.drag, 0.0..=6.0).text("Drag (1/s)"));
                        ui.add(
                            egui::Slider::new(&mut effect.turbulence, 0.0..=32.0)
                                .text("Turbulence"),
                        );
                        ui.add(
                            egui::Slider::new(&mut effect.gravity, 0.0..=12.0)
                                .text("Gravity / hover bias"),
                        );
                    }
                    if i == 2 {
                        ui.add(
                            egui::Slider::new(&mut settings.emission, 0.0..=1.0).text("Emission ×"),
                        );
                    }
                    if i == 3 {
                        let mut target = rain.target;
                        if ui.add(egui::Slider::new(&mut target.rain, 0.0..=1.0)
                            .text("Rain target · manual")).changed() {
                            rain.set_target(target);
                        }
                        ui.add(
                            egui::Slider::new(&mut water.ripple_strength, 0.0..=2.0)
                                .text("Ripple strength ×"),
                        );
                    }
                });
            }
            ui.collapsing("Wind", |ui| {
                ui.add(egui::Slider::new(&mut wind.ground_scale, 0.0..=1.0).text("Ground wind ×"));
                ui.add(egui::Slider::new(&mut wind.altitude_gain, 0.0..=1.5).text("Altitude gain"));
                ui.add(egui::Slider::new(&mut wind.gust, 0.0..=1.0).text("Gust strength"));
            });
            ui.checkbox(
                &mut overlay.world,
                "Sites, base wind, bounds and collision heights",
            );
            ui.checkbox(&mut overlay.impacts, "Sampled impacts");
            ui.checkbox(&mut overlay.ripples, "Sampled ripple field");
            ui.collapsing("Diagnostics (sampled)", |ui| {
                ui.label(format!(
                    "CPU emission preparation: {:.1} µs · last frame",
                    frame.emission_time.as_secs_f64() * 1e6
                ));
                let snapshot = snapshot.0.lock().unwrap();
                if let Some(sample) = snapshot.as_ref() {
                    let mode = if !settings.enabled {
                        "Off"
                    } else if sample.capacity == 0 {
                        "Unavailable"
                    } else if sample.indirect {
                        "Compacted indirect"
                    } else {
                        "Fixed direct"
                    };
                    ui.label(format!("Effective: {mode} · {} slots", sample.capacity));
                    ui.label(format!(
                        "{} draws · {} dispatches · {:.2} MiB core GPU buffers and ripple map (estimate)",
                        sample.draws,
                        sample.dispatches,
                        sample.bytes as f64 / 1048576.
                    ));
                    if let Some(m) = &sample.measured {
                        let visible = m
                            .visible
                            .map_or_else(|| "unavailable".into(), |n| n.to_string());
                        ui.label(format!(
                            "{} active · {visible} submitted after culling",
                            m.active
                        ));
                        ui.label(format!(
                            "{} spawned · {} retired (while sampled)",
                            m.spawned, m.retired
                        ));
                        ui.label(format!(
                            "{} dropped site spawns · {} impact overflow (since reset)",
                            m.dropped, m.overflow
                        ));
                        ui.label(format!("Impacts: {} attempted · {} thinned · {} accepted (last dispatch)",
                            m.attempted + m.thinned, m.thinned, m.attempted.min(super::simulation::IMPACT_CAPACITY as u32)));
                    } else {
                        ui.label("GPU counts unavailable / waiting for sample");
                    }
                }
                ui.small("Smoothed pass timings · — no sample in the last second");
                for name in [
                    "particle_simulation",
                    "particle_compact",
                    "particle_finalize",
                    "particle_draw",
                    "particle_impacts",
                    "particle_ripples",
                ] {
                    let timing = |kind| {
                        diagnostics
                            .get(&bevy::diagnostic::DiagnosticPath::new(format!(
                                "render/{name}/elapsed_{kind}"
                            )))
                            .and_then(crate::debug::recent_render_ms)
                            .map_or_else(|| "—".into(), |ms| format!("{:.1} µs", ms * 1000.))
                    };
                    ui.label(format!(
                        "{name}: GPU {} · CPU {}",
                        timing("gpu"),
                        timing("cpu")
                    ));
                }
            });
        });
    if !*open {
        overlay.collect = false;
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy injects independent overlay resources"
)]
fn overlay(
    options: Res<Overlay>,
    snapshot: Res<Snapshot>,
    sites: Query<&Sites>,
    region: Res<ParticleEmission>,
    camera: Single<(&Transform, &Camera), With<TerrainCamera>>,
    wind: Res<WindSettings>,
    clouds: Res<Clouds>,
    mut gizmos: Gizmos,
) {
    if !options.collect {
        return;
    }
    if options.world {
        let (transform, camera) = *camera;
        let Some(size) = camera.logical_viewport_size() else {
            return;
        };
        let view = Rect::from_center_size(transform.translation.truncate(), size);
        if let Some(bounds) = region.current_bounds(size) {
            gizmos.rect_2d(bounds.center(), bounds.size(), Color::srgb(0., 0.7, 1.));
        }
        let flow = wind.sample(&clouds).ground;
        for chunk in &sites {
            for (at, style) in chunk.debug_sites().filter(|(at, _)| view.contains(*at)) {
                let color = [
                    Color::srgb(0.5, 1., 0.1),
                    Color::srgb(1., 0.8, 0.2),
                    Color::srgb(0., 1., 1.),
                ][style];
                gizmos.circle_2d(at, 2., color);
                gizmos.arrow_2d(at, at + flow, color);
            }
            for (at, height, radius) in chunk.debug_surfaces(view) {
                gizmos.circle_2d(at, f32::from(radius), Color::srgb(1., 0.3, 0.6));
                gizmos.line_2d(
                    at,
                    at + Vec2::Y * f32::from(height),
                    Color::srgb(1., 0.3, 0.6),
                );
            }
        }
    }
    let snapshot = snapshot.0.lock().unwrap();
    let Some(m) = snapshot
        .as_ref()
        .and_then(|sample| sample.measured.as_ref())
    else {
        return;
    };
    if options.impacts {
        for &(at, wet) in &m.impacts {
            gizmos.circle_2d(
                at,
                3.,
                if wet {
                    Color::srgb(0., 0.8, 1.)
                } else {
                    Color::srgb(1., 0.6, 0.2)
                },
            );
        }
    }
    if options.ripples {
        for &(at, age) in &m.ripples {
            gizmos.circle_2d(at, 20. * age, Color::srgb(0.3, 0.6, 1.));
        }
    }
}

struct Counter {
    pipeline: ComputePipeline,
    bindings: BindGroup,
    count: Buffer,
    capacity: super::simulation::Capacity,
}

#[derive(Default)]
struct Readback {
    last: Option<Instant>,
    counter: Option<Counter>,
    pending: Arc<AtomicBool>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy injects independent render resources"
)]
fn sample(
    gpu: Option<Res<GpuSimulation>>,
    drawing: Option<Res<Drawing>>,
    settings: Res<Settings>,
    overlay: Res<Overlay>,
    snapshot: Res<Snapshot>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut readback: Local<Readback>,
) {
    let draw = drawing.as_ref().map(|drawing| drawing.sample(&settings));
    // Nonblocking; callbacks may run before or after the next main-world frame.
    if readback.pending.load(Ordering::Acquire) {
        let _ = device.poll(PollType::Poll);
        if readback.pending.load(Ordering::Acquire) {
            return;
        }
    }
    if !overlay.collect {
        return;
    }
    if readback
        .last
        .is_some_and(|last| last.elapsed() < Duration::from_millis(500))
    {
        return;
    }
    readback.last = Some(Instant::now());
    let Some(gpu) = gpu else {
        *snapshot.0.lock().unwrap() = Some(Sample::default());
        return;
    };
    let (indirect, draws, counts, bytes) = draw.unwrap_or_default();
    let result = Sample {
        capacity: gpu.capacity.get(),
        indirect,
        draws,
        dispatches: gpu.dispatches + if indirect && draws > 0 { 2 } else { 0 },
        bytes: gpu.memory_bytes() + bytes,
        ..default()
    };
    if readback
        .counter
        .as_ref()
        .is_some_and(|counter| counter.capacity != gpu.capacity)
    {
        readback.counter = None;
    }
    let counter = readback.counter.get_or_insert_with(|| {
        let shader = device
            .wgpu_device()
            .create_shader_module(ShaderModuleDescriptor {
                label: Some("particle debug count"),
                source: ShaderSource::Wgsl(
                    concat!(
                        include_str!("../../shaders/particle_state.wgsl"),
                        "\n@group(0) @binding(0) var<storage, read> state: array<Particle>;
                 @group(0) @binding(1) var<storage, read_write> count: atomic<u32>;
                 @compute @workgroup_size(64)
                 fn active_count(@builtin(global_invocation_id) id: vec3<u32>) {
                     if id.x < arrayLength(&state) && state[id.x].lifetime > 0.0 {
                         atomicAdd(&count, 1u);
                     }
                 }"
                    )
                    .into(),
                ),
            });
        let pipeline = device.create_compute_pipeline(&RawComputePipelineDescriptor {
            label: Some("particle debug count"),
            layout: None,
            module: &shader,
            entry_point: Some("active_count"),
            compilation_options: default(),
            cache: None,
        });
        let count = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 4,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(
            "particle debug count",
            &pipeline.get_bind_group_layout(0).into(),
            &BindGroupEntries::sequential((
                gpu.state.as_entire_binding(),
                count.as_entire_binding(),
            )),
        );
        Counter {
            pipeline,
            bindings,
            count,
            capacity: gpu.capacity,
        }
    });
    // Preserve the last hit positions while paused or between simulation ticks.
    let impact_bytes = if overlay.impacts {
        gpu.impacts.size()
    } else {
        IMPACT_HEADER
    };
    let ripple_bytes = if overlay.ripples {
        gpu.ripples.size()
    } else {
        0
    };
    let staging = device.create_buffer(&BufferDescriptor {
        label: Some("particle diagnostics snapshot"),
        size: 60 + impact_bytes + ripple_bytes,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    encoder.clear_buffer(&counter.count, 0, None);
    {
        let mut pass = encoder.begin_compute_pass(&default());
        pass.set_pipeline(&counter.pipeline);
        pass.set_bind_group(0, &*counter.bindings, &[]);
        pass.dispatch_workgroups(gpu.capacity.groups(), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&counter.count, 0, &staging, 0, 4);
    encoder.copy_buffer_to_buffer(&gpu.dropped, 0, &staging, 4, 32);
    if let Some(counts) = counts {
        encoder.copy_buffer_to_buffer(counts, 0, &staging, 36, 24);
    }
    encoder.copy_buffer_to_buffer(&gpu.impacts, 0, &staging, 60, impact_bytes);
    if ripple_bytes != 0 {
        encoder.copy_buffer_to_buffer(&gpu.ripples, 0, &staging, 60 + impact_bytes, ripple_bytes);
    }
    queue.submit([encoder.finish()]);
    let has_visible = counts.is_some();
    let buffer = staging.clone();
    let shared = snapshot.0.clone();
    let pending = readback.pending.clone();
    pending.store(true, Ordering::Release);
    staging.slice(..).map_async(MapMode::Read, move |status| {
        let mut result = result;
        if status.is_ok() {
            let bytes = buffer.slice(..).get_mapped_range().unwrap();
            let word = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
            let float = |i: usize| f32::from_bits(word(i));
            let impact_end = 15 + impact_bytes as usize / 4;
            let first = 15 + IMPACT_HEADER as usize / 4;
            let events = (word(15) as usize).min((impact_end - first) / 8);
            let limit = result.capacity / 2;
            result.measured = Some(Measured {
                active: word(0),
                visible: has_visible
                    .then(|| [9, 11, 13].into_iter().map(|i| word(i).min(limit)).sum()),
                dropped: (1..7).map(|i| u64::from(word(i))).sum(),
                spawned: word(7),
                retired: word(8),
                attempted: word(15),
                thinned: word(16),
                overflow: word(17),
                impacts: (0..events)
                    .map(|event| {
                        let i = first + 8 * event;
                        (
                            Vec2::new(float(i), float(i + 1) + float(i + 2)),
                            word(i + 3) <= 2,
                        )
                    })
                    .collect(),
                ripples: (impact_end..bytes.len() / 4)
                    .step_by(4)
                    .filter(|i| float(*i + 2) > 0.)
                    .map(|i| (Vec2::new(float(i), float(i + 1)), float(i + 3)))
                    .collect(),
            });
            drop(bytes);
            buffer.unmap();
        }
        *shared.lock().unwrap() = Some(result);
        pending.store(false, Ordering::Release);
    });
}
