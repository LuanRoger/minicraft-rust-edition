use super::*;
use bevy::{
    diagnostic::{DiagnosticPath, SystemInfo},
    render::renderer::RenderAdapterInfo,
};

fn metric(ui: &mut egui::Ui, diagnostics: &DiagnosticsStore, label: &str, path: &DiagnosticPath) {
    if let Some(diagnostic) = diagnostics.get(path)
        && let Some(value) = diagnostic.value().filter(|value| value.is_finite())
    {
        ui.label(format!("{label}: {value:.1} {}", diagnostic.suffix));
    } else {
        ui.label(format!("{label}: unavailable"));
    }
}

pub(super) fn panel(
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
