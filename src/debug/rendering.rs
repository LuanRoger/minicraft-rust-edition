use super::*;
use bevy::{render::renderer::RenderAdapterInfo, window::PrimaryWindow};

pub(super) fn panel(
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
