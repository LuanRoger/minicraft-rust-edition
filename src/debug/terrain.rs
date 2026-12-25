use super::*;
mod preview;
use crate::world::{CHUNK_LIMIT, NOISE_FREQUENCY, SEEDS, VEGETATION_DENSITY, WARP_STRENGTH};

#[derive(Default)]
pub(super) struct Inspector {
    visible: bool,
    draft: WorldConfig,
    preview: preview::Preview,
}

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut inspector: Local<Inspector>,
    camera: Single<&Transform, With<crate::rendering::TerrainCamera>>,
    stream: Res<Stream>,
    mut config: ResMut<WorldConfig>,
    mut overlay: ResMut<ChunkOverlay>,
) -> Result {
    let Inspector {
        visible,
        draft,
        preview,
    } = &mut *inspector;
    if !toggle(&keys, KeyCode::F3, visible) {
        return Ok(());
    }
    egui::Window::new("Terrain inspector (F3)")
        .open(visible)
        .default_height(640.)
        .vscroll(true)
        .show(contexts.ctx_mut()?, |ui| {
            let pos = camera.translation.truncate().as_ivec2() + stream.origin_pixels();
            ui.label(format!("Camera: {}, {} px", pos.x, pos.y));
            let chunk = pos.div_euclid(IVec2::splat(CHUNK_SIZE as i32));
            ui.label(format!("Chunk: {}, {}", chunk.x, chunk.y));
            ui.small(format!("Generator bounds: ±{CHUNK_LIMIT} chunks per axis"));
            ui.checkbox(&mut overlay.0, "Chunk boundaries");
            ui.label(format!("Active seed: {}", config.settings.seed));
            ui.label(format!(
                "{} loaded · {} pending · {} applied since startup",
                stream.loaded.len(),
                stream.pending_count(),
                stream.generated
            ));
            ui.separator();
            ui.heading("Generation settings");
            ui.small("Applied together when you select Regenerate.");
            let settings = &mut draft.settings;
            ui.add(
                egui::DragValue::new(&mut settings.seed)
                    .range(SEEDS)
                    .prefix("Seed: "),
            );
            ui.add(egui::Slider::new(&mut settings.frequency, NOISE_FREQUENCY).text("Frequency"));
            ui.add(
                egui::Slider::new(&mut settings.warp_frequency, NOISE_FREQUENCY)
                    .text("Warp frequency"),
            );
            ui.add(
                egui::Slider::new(&mut settings.warp_strength, WARP_STRENGTH).text("Warp strength"),
            );
            ui.add(
                egui::Slider::new(&mut settings.vegetation, VEGETATION_DENSITY)
                    .text("Vegetation density"),
            );
            for (limit, label) in settings
                .thresholds
                .iter_mut()
                .zip(["Shallows", "Sand", "Grass", "Rock"])
            {
                ui.add(egui::Slider::new(limit, 0.0..=1.0).text(label));
            }
            let validation = settings.validate();
            ui.checkbox(&mut draft.elevation_view, "Elevation view");
            if let Err(error) = &validation {
                ui.label(error.to_string());
            }
            if ui
                .add_enabled(validation.is_ok(), egui::Button::new("Regenerate"))
                .clicked()
            {
                *config = *draft;
            }
            ui.separator();
            preview.show(ui, &stream, chunk);
        });
    Ok(())
}
