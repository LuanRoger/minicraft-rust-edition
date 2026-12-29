use super::*;
mod preview;
use crate::world::{CHUNK_LIMIT, NOISE_FREQUENCY, SEEDS, VEGETATION_DENSITY, WARP_STRENGTH};

#[derive(Default)]
pub(super) struct Inspector {
    visible: bool,
    environment: bool,
    draft: WorldConfig,
    preview: preview::Preview,
}

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut inspector: Local<Inspector>,
    camera: Single<(&Transform, &Camera), With<crate::rendering::TerrainCamera>>,
    stream: Res<Stream>,
    mut config: ResMut<WorldConfig>,
    (mut overlay, live, mut player): (
        ResMut<ChunkOverlay>,
        lighting::LiveSettings,
        Single<&mut crate::player::Player>,
    ),
) -> Result {
    let Inspector {
        visible,
        environment,
        draft,
        preview,
    } = &mut *inspector;
    if keys.just_pressed(KeyCode::F6) {
        *visible = !*visible || !*environment;
        *environment = true;
    }
    if !toggle(&keys, KeyCode::F3, visible) {
        return Ok(());
    }
    egui::Window::new("World inspector (F3)")
        .open(visible)
        .default_width(400.)
        .default_height(640.)
        .vscroll(true)
        .show(contexts.ctx_mut()?, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(environment, false, "Terrain");
                ui.selectable_value(environment, true, "Environment (F6)");
            });
            let (transform, view) = *camera;
            let pos = transform.translation.truncate().as_ivec2() + stream.origin_pixels();
            ui.label(format!("Camera: {}, {} px", pos.x, pos.y));
            let chunk = pos.div_euclid(IVec2::splat(CHUNK_SIZE as i32));
            ui.label(format!("Chunk: {}, {}", chunk.x, chunk.y));
            ui.small(format!("Bounds: ±{CHUNK_LIMIT} chunks per axis"));
            ui.checkbox(&mut overlay.0, "Chunk boundaries");
            let camera_button = if player.scouting() {
                "Return to player"
            } else {
                "Enable free camera"
            };
            if ui.button(camera_button).clicked() {
                player.toggle_scout();
            }
            ui.label(format!("Active seed: {}", config.settings.seed));
            ui.label(format!(
                "Layer: {:?} · revision {}",
                stream.layer, stream.revision
            ));
            ui.horizontal_wrapped(|ui| {
                for layer in crate::world::Layer::ALL {
                    if ui
                        .selectable_label(config.layer == layer, format!("{layer:?}"))
                        .clicked()
                        && config.layer != layer
                    {
                        config.layer = layer;
                    }
                }
            });
            ui.small("F on stairs · white descends, cyan climbs");
            if let Some(size) = view.physical_target_size() {
                let first = crate::rendering::presentation::view_origin(pos, size);
                let last = first + size.as_ivec2() - 1;
                let span = IVec2::splat(CHUNK_SIZE as i32);
                let min = first.div_euclid(span);
                let max = last.div_euclid(span);
                let visible = stream
                    .loaded
                    .keys()
                    .filter(|p| p.cmpge(min).all() && p.cmple(max).all())
                    .count();
                ui.label(format!(
                    "{visible} visible chunks · {} × {} logical px",
                    size.x, size.y
                ));
            } else {
                ui.label("Visible chunks: unavailable");
            }
            ui.label(format!(
                "{} loaded · {} pending · {} applied since startup",
                stream.loaded.len(),
                stream.pending_count(),
                stream.generated
            ));
            ui.separator();
            if *environment {
                lighting::panel(ui, live);
                return;
            }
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
                draft.layer = config.layer;
                *config = *draft;
            }
            ui.separator();
            preview.show(ui, &stream, chunk);
        });
    Ok(())
}
