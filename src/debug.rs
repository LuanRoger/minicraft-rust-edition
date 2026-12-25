mod console;
mod hardware;
mod lighting;
mod memory;
mod performance;
mod rendering;
mod terrain;
mod water;

pub(crate) use console::plugin as log_plugin;

use crate::{
    rendering::CHUNK_SIZE,
    streaming::{Stream, WorldConfig},
};
use bevy::{
    diagnostic::{
        DiagnosticsStore, EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin as Frame,
        SystemInformationDiagnosticsPlugin as System,
    },
    prelude::*,
    render::diagnostic::RenderDiagnosticsPlugin,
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

#[derive(Resource, Default)]
struct ChunkOverlay(bool);

fn draw_chunk_boundaries(overlay: Res<ChunkOverlay>, stream: Res<Stream>, mut gizmos: Gizmos) {
    if overlay.0 {
        for position in stream.loaded.keys() {
            let center = ((*position - stream.origin).as_vec2() + 0.5) * CHUNK_SIZE;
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
        .add_systems(
            Update,
            draw_chunk_boundaries.after(crate::streaming::stream_chunks),
        )
        .add_systems(
            EguiPrimaryContextPass,
            (
                hardware::panel,
                performance::panel,
                terrain::panel,
                rendering::panel,
                console::panel,
                lighting::panel,
                water::panel,
            ),
        );
    }
}

pub(crate) fn toggle(keys: &ButtonInput<KeyCode>, key: KeyCode, open: &mut bool) -> bool {
    if keys.just_pressed(key) {
        *open = !*open;
    }
    *open
}
