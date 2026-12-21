mod console;
mod memory;

pub(crate) use console::plugin as log_plugin;

use crate::{CHUNK_SIZE, Stream, WorldConfig};
use bevy::{
    diagnostic::{
        DiagnosticPath, DiagnosticsStore, EntityCountDiagnosticsPlugin,
        FrameTimeDiagnosticsPlugin as Frame, SystemInfo,
        SystemInformationDiagnosticsPlugin as System,
    },
    prelude::*,
    render::{diagnostic::RenderDiagnosticsPlugin, renderer::RenderAdapterInfo},
    window::PrimaryWindow,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use std::{collections::VecDeque, time::Duration};

pub struct DebugPlugin;

const FRAME_HISTORY: usize = 240;
const CHUNK_HISTORY: usize = 128;

#[derive(Default)]
pub(crate) struct ChunkTimings(VecDeque<Duration>);

impl ChunkTimings {
    pub fn record(&mut self, elapsed: Duration) {
        if self.0.len() == CHUNK_HISTORY {
            self.0.pop_front();
        }
        self.0.push_back(elapsed);
    }
}

#[derive(Default)]
struct Inspector {
    visible: bool,
    draft: WorldConfig,
}

#[derive(Resource, Default)]
struct ChunkOverlay(bool);

fn draw_chunk_boundaries(overlay: Res<ChunkOverlay>, stream: Res<Stream>, mut gizmos: Gizmos) {
    if overlay.0 {
        for position in stream.loaded.keys() {
            let center = (position.as_vec2() + 0.5) * CHUNK_SIZE;
            gizmos.rect_2d(center, Vec2::splat(CHUNK_SIZE), Color::srgb(1.0, 0.35, 0.8));
        }
    }
}

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            EguiPlugin::default(),
            Frame::new(FRAME_HISTORY),
            EntityCountDiagnosticsPlugin::default(),
            System,
            RenderDiagnosticsPlugin,
        ))
        .init_resource::<ChunkOverlay>()
        .add_systems(Update, draw_chunk_boundaries.after(crate::stream_chunks))
        .add_systems(
            EguiPrimaryContextPass,
            (
                hardware_panel,
                performance_panel,
                terrain_panel,
                rendering_panel,
                console::panel,
            ),
        );
    }
}

fn toggle(keys: &ButtonInput<KeyCode>, key: KeyCode, open: &mut bool) -> bool {
    if keys.just_pressed(key) {
        *open = !*open;
    }
    *open
}

fn metric(ui: &mut egui::Ui, diagnostics: &DiagnosticsStore, label: &str, path: &DiagnosticPath) {
    if let Some(diagnostic) = diagnostics.get(path)
        && let Some(value) = diagnostic.value().filter(|value| value.is_finite())
    {
        ui.label(format!("{label}: {value:.1} {}", diagnostic.suffix));
    } else {
        ui.label(format!("{label}: unavailable"));
    }
}

fn hardware_panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    info: Res<SystemInfo>,
    adapter: Option<Res<RenderAdapterInfo>>,
    diagnostics: Res<DiagnosticsStore>,
) -> Result {
    if !toggle(&keys, KeyCode::F1, &mut open) {
        return Ok(());
    }
    egui::Window::new("Hardware (F1)")
        .open(&mut open)
        .show(contexts.ctx_mut()?, |ui| {
            ui.label(format!("OS: {}", info.os));
            ui.label(format!("Kernel: {}", info.kernel));
            ui.label(format!(
                "CPU: {} ({} physical cores)",
                info.cpu, info.core_count
            ));
            ui.label(format!("RAM: {}", info.memory));
            ui.label(format!(
                "GPU: {}",
                adapter
                    .as_ref()
                    .map_or("unavailable", |gpu| gpu.name.as_str())
            ));
            ui.separator();
            metric(ui, &diagnostics, "System CPU", &System::SYSTEM_CPU_USAGE);
            metric(ui, &diagnostics, "System memory", &System::SYSTEM_MEM_USAGE);
            metric(
                ui,
                &diagnostics,
                "Game CPU (share of total capacity)",
                &System::PROCESS_CPU_USAGE,
            );
            metric(
                ui,
                &diagnostics,
                "Game memory (resident)",
                &System::PROCESS_MEM_USAGE,
            );
        });
    Ok(())
}

fn performance_panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    diagnostics: Res<DiagnosticsStore>,
    stream: Res<Stream>,
    memory: memory::MemoryAssets,
) -> Result {
    if !toggle(&keys, KeyCode::F2, &mut open) {
        return Ok(());
    }
    egui::Window::new("Performance (F2)")
        .open(&mut open)
        .show(contexts.ctx_mut()?, |ui| {
            if let Some(fps) = diagnostics.get(&Frame::FPS).and_then(|d| d.smoothed()) {
                ui.label(format!("{fps:.1} FPS (smoothed)"));
            }
            if let Some(frame_time) = diagnostics.get(&Frame::FRAME_TIME)
                && let Some(average) = frame_time.average()
            {
                let peak = frame_time.values().copied().fold(0.0, f64::max);
                ui.label(format!(
                    "Frame time: {average:.2} ms mean · {peak:.2} ms peak"
                ));
                ui.label(format!(
                    "Last {} frames · chart: 0–{peak:.1} ms",
                    frame_time.history_len()
                ));
                let size = egui::vec2(ui.available_width().max(240.0), 72.0);
                let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
                let rect = response.rect;
                let scale = peak.max(0.001);
                let points: Vec<_> = frame_time
                    .values()
                    .enumerate()
                    .map(|(i, &ms)| {
                        egui::pos2(
                            rect.left() + rect.width() * i as f32 / (FRAME_HISTORY - 1) as f32,
                            rect.bottom() - rect.height() * (ms / scale) as f32,
                        )
                    })
                    .collect();
                if points.len() >= 2 {
                    painter.add(egui::Shape::line(
                        points,
                        egui::Stroke::new(1.5, ui.visuals().text_color()),
                    ));
                }
            }
            ui.separator();
            if let Some(entities) = diagnostics
                .get(&EntityCountDiagnosticsPlugin::ENTITY_COUNT)
                .and_then(|d| d.value())
            {
                ui.label(format!("ECS entities: {entities:.0}"));
            }
            let samples = &stream.chunk_timings.0;
            if let Some(last) = samples.back() {
                let ms = |duration: &Duration| duration.as_secs_f64() * 1000.0;
                let average = samples.iter().map(ms).sum::<f64>() / samples.len() as f64;
                let peak = samples.iter().map(ms).fold(0.0, f64::max);
                ui.label(format!(
                    "Chunk generation: {:.2} ms last · {average:.2} ms mean · {peak:.2} ms peak",
                    ms(last),
                ));
                ui.small(format!(
                    "{} completed chunks · generation only",
                    samples.len()
                ));
            }
            memory.show(ui, &diagnostics, &stream);
        });
    Ok(())
}

fn rendering_panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    window: Single<&Window, With<PrimaryWindow>>,
    adapter: Option<Res<RenderAdapterInfo>>,
    diagnostics: Res<DiagnosticsStore>,
) -> Result {
    if !toggle(&keys, KeyCode::F4, &mut open) {
        return Ok(());
    }
    egui::Window::new("Rendering (F4)")
        .open(&mut open)
        .show(contexts.ctx_mut()?, |ui| {
            if let Some(gpu) = adapter.as_ref() {
                ui.label(format!("Adapter: {} ({:?})", gpu.name, gpu.device_type));
                ui.label(format!(
                    "Backend: {:?} · Driver: {} {}",
                    gpu.backend, gpu.driver, gpu.driver_info
                ));
            } else {
                ui.label("Graphics adapter: unavailable");
            }
            ui.label(format!(
                "Surface: {} × {} px · scale {:.2}×",
                window.physical_width(),
                window.physical_height(),
                window.scale_factor()
            ));
            ui.label(format!("Requested present mode: {:?}", window.present_mode));
            ui.separator();
            let mut timings: Vec<_> = diagnostics
                .iter()
                .filter_map(|d| {
                    let name = d.path().as_str().strip_prefix("render/")?;
                    let (pass, metric) = name.rsplit_once('/')?;
                    let column = match metric {
                        "elapsed_cpu" => 0,
                        "elapsed_gpu" => 1,
                        _ => return None,
                    };
                    Some((pass, column, d.smoothed()?))
                })
                .collect();
            timings.sort_unstable_by_key(|&(pass, column, _)| (pass, column));
            if timings.is_empty() {
                ui.label("Render pass timings: unavailable");
                return;
            }
            ui.label("Smoothed render timings (ms). GPU values depend on timestamp support.");
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    egui::Grid::new("render timings")
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong("Pass");
                            ui.strong("CPU");
                            ui.strong("GPU");
                            ui.end_row();
                            for group in timings.chunk_by(|a, b| a.0 == b.0) {
                                ui.label(group[0].0);
                                for column in 0..2 {
                                    let value = group.iter().find(|entry| entry.1 == column);
                                    ui.label(value.map_or_else(
                                        || "—".into(),
                                        |entry| format!("{:.3}", entry.2),
                                    ));
                                }
                                ui.end_row();
                            }
                        });
                });
        });
    Ok(())
}

fn terrain_panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut inspector: Local<Inspector>,
    camera: Single<&Transform, With<Camera2d>>,
    stream: Res<Stream>,
    mut config: ResMut<WorldConfig>,
    mut overlay: ResMut<ChunkOverlay>,
) -> Result {
    let Inspector { visible, draft } = &mut *inspector;
    if !toggle(&keys, KeyCode::F3, visible) {
        return Ok(());
    }
    egui::Window::new("Terrain inspector (F3)")
        .open(visible)
        .show(contexts.ctx_mut()?, |ui| {
            let pos = camera.translation;
            ui.label(format!("Camera: {:.0}, {:.0} px", pos.x, pos.y));
            let chunk = (pos.truncate() / CHUNK_SIZE).floor().as_ivec2();
            ui.label(format!("Chunk: {}, {}", chunk.x, chunk.y));
            ui.checkbox(&mut overlay.0, "Chunk boundaries");
            ui.label(format!("Seed: {}", config.settings.seed));
            ui.label(format!(
                "{} loaded  ·  {} pending  ·  {} generated",
                stream.loaded.len(),
                stream.pending.len(),
                stream.generated
            ));
            ui.separator();
            let settings = &mut draft.settings;
            ui.add(
                egui::DragValue::new(&mut settings.seed)
                    .range(-1_000_000_000..=1_000_000_000)
                    .prefix("Seed: "),
            );
            ui.add(egui::Slider::new(&mut settings.frequency, 0.001..=0.1).text("Frequency"));
            ui.add(
                egui::Slider::new(&mut settings.warp_frequency, 0.001..=0.1).text("Warp frequency"),
            );
            ui.add(
                egui::Slider::new(&mut settings.warp_strength, 0.0..=64.0).text("Warp strength"),
            );
            ui.add(
                egui::Slider::new(&mut settings.vegetation, 0.0..=2.0).text("Vegetation density"),
            );
            for (limit, label) in settings
                .thresholds
                .iter_mut()
                .zip(["Shallows", "Sand", "Grass", "Rock"])
            {
                ui.add(egui::Slider::new(limit, 0.0..=1.0).text(label));
            }
            let valid = settings.thresholds.is_sorted();
            ui.checkbox(&mut draft.elevation_view, "Elevation view");
            if !valid {
                ui.label("Thresholds must be in ascending order.");
            }
            if ui
                .add_enabled(valid, egui::Button::new("Regenerate"))
                .clicked()
            {
                *config = *draft;
            }
        });
    Ok(())
}
