use super::*;
use crate::rendering::presentation::FloorTarget;
use bevy::{render::renderer::RenderAdapterInfo, window::PrimaryWindow};

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    window: Single<&Window, With<PrimaryWindow>>,
    floor: Option<Res<FloorTarget>>,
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
                "Window surface: {} × {} physical px · OS scale {:.2}×",
                window.physical_width(),
                window.physical_height(),
                window.scale_factor()
            ));
            if let Some(floor) = floor {
                let logical = floor.size.saturating_sub(UVec2::splat(
                    2 * crate::rendering::presentation::FLOOR_PADDING,
                ));
                ui.label(format!(
                    "World: {} × {} · HDR pair: {:.2} MiB (estimate)",
                    logical.x,
                    logical.y,
                    logical.element_product() as f64 * 16. / 1048576.
                ));
                ui.label(format!("Padded floor: {} × {}", floor.size.x, floor.size.y));
            } else {
                ui.label("Logical world target: unavailable");
            }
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
                    Some((pass, column, recent_render_ms(d)?))
                })
                .collect();
            timings.sort_unstable_by_key(|&(pass, column, _)| (pass, column));
            if timings.is_empty() {
                ui.label("Render pass timings: no recent samples");
                return;
            }
            ui.label("Smoothed pass timings (ms) · last sample within 1 s");
            ui.small("— unavailable · idle and cached passes disappear");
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
