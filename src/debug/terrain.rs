use super::*;

#[derive(Default)]
pub(super) struct Inspector {
    visible: bool,
    draft: WorldConfig,
}

pub(super) fn panel(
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
                stream.pending_count(),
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
