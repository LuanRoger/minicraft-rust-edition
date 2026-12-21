use crate::{Stream, WorldConfig};
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin as Frame},
    prelude::*,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};

pub struct DebugPlugin;

#[derive(Default)]
struct Inspector {
    visible: bool,
    draft: WorldConfig,
}

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((EguiPlugin::default(), Frame::default()))
            .add_systems(EguiPrimaryContextPass, panel);
    }
}

fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut inspector: Local<Inspector>,
    diagnostics: Res<DiagnosticsStore>,
    camera: Single<&Transform, With<Camera2d>>,
    stream: Res<Stream>,
    mut config: ResMut<WorldConfig>,
) -> Result {
    if keys.just_pressed(KeyCode::F3) {
        inspector.visible = !inspector.visible;
    }
    if !inspector.visible {
        return Ok(());
    }
    let draft = &mut inspector.draft;
    egui::Window::new("Terrain inspector").show(contexts.ctx_mut()?, |ui| {
        if let (Some(fps), Some(ms)) = (
            diagnostics.get(&Frame::FPS).and_then(|d| d.smoothed()),
            diagnostics
                .get(&Frame::FRAME_TIME)
                .and_then(|d| d.smoothed()),
        ) {
            ui.label(format!("{fps:.1} FPS  ·  {ms:.2} ms/frame"));
        }
        let pos = camera.translation;
        ui.label(format!("Camera: {:.0}, {:.0} px", pos.x, pos.y));
        ui.label(format!("Seed: {}", config.settings.seed));
        ui.label(format!(
            "{} loaded  ·  {} pending  ·  {} generated",
            stream.loaded.len(),
            stream.pending.len(),
            stream.generated
        ));
        if stream.generated > 0 {
            ui.label(format!(
                "Last generation: {:.2} ms",
                stream.last_time.as_secs_f64() * 1000.0
            ));
        }
        ui.separator();
        let settings = &mut draft.settings;
        ui.add(
            egui::DragValue::new(&mut settings.seed)
                .range(-1_000_000_000..=1_000_000_000)
                .prefix("Seed: "),
        );
        ui.add(egui::Slider::new(&mut settings.frequency, 0.001..=0.1).text("Frequency"));
        ui.add(egui::Slider::new(&mut settings.warp_frequency, 0.001..=0.1).text("Warp frequency"));
        ui.add(egui::Slider::new(&mut settings.warp_strength, 0.0..=64.0).text("Warp strength"));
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
