use super::*;

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut open: Local<bool>,
    diagnostics: Res<DiagnosticsStore>,
    stream: Res<Stream>,
    game: Res<crate::player::gameplay::Game>,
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
            let (mobs, alert, shots) = game.population();
            ui.label(format!("Creatures {mobs}  Alert {alert}  Arrows {shots}"));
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
