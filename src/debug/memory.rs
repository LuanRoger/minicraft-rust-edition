use crate::{Stream, rendering::Tileset, world};
use bevy::{
    diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin as System},
    ecs::system::SystemParam,
    prelude::*,
    sprite_render::{MeshMaterial2d, TileData, TilemapChunkMaterial, TilemapChunkTileData},
};
use bevy_egui::egui;

#[derive(SystemParam)]
pub(super) struct MemoryAssets<'w, 's> {
    chunks: Query<
        'w,
        's,
        (
            &'static TilemapChunkTileData,
            &'static MeshMaterial2d<TilemapChunkMaterial>,
        ),
    >,
    tileset: Res<'w, Tileset>,
    materials: Res<'w, Assets<TilemapChunkMaterial>>,
    images: Res<'w, Assets<Image>>,
}

impl MemoryAssets<'_, '_> {
    pub(super) fn show(&self, ui: &mut egui::Ui, diagnostics: &DiagnosticsStore, stream: &Stream) {
        ui.separator();
        ui.heading("Memory");
        if let Some(rss) = diagnostics.get(&System::PROCESS_MEM_USAGE)
            && let Some(current) = rss.value().filter(|sample| sample.is_finite())
        {
            let peak = rss.values().copied().fold(current, f64::max);
            ui.label(format!(
                "Process RSS: {:.1} MiB · {:.1} MiB recent peak",
                current * 1024.0,
                peak * 1024.0,
            ))
            .on_hover_text(format!(
                "Highest of the last {} process samples. Includes non-world memory.",
                rss.history_len()
            ));
        } else {
            ui.label("Process RSS: unavailable");
        }

        let mut world_bytes = 0;
        let mut render_tiles = 0;
        let mut texture_pixels = 0;
        for (entity, chunk) in stream.loaded.values() {
            world_bytes += chunk.allocated_tile_bytes();
            if let Ok((tile_data, material)) = self.chunks.get(*entity) {
                render_tiles += tile_data.capacity() * size_of::<Option<TileData>>();
                if let Some(image) = self
                    .materials
                    .get(&material.0)
                    .and_then(|material| self.images.get(&material.tile_data))
                    .and_then(|image| image.data.as_ref())
                {
                    texture_pixels += image.capacity();
                }
            }
        }

        let shared_pixels = self.tileset.cpu_pixel_bytes(&self.images);
        let interior =
            stream.loaded.len() * (world::SIDE * world::SIDE) as usize * size_of::<world::Tile>();
        ui.label(format!(
            "Tracked CPU buffers: {} · {} loaded chunks",
            kib(world_bytes + render_tiles + texture_pixels + shared_pixels),
            stream.loaded.len()
        ));
        ui.label(format!(
            "World tiles: {} ({} interior + {} padding/reserve)",
            kib(world_bytes),
            kib(interior),
            kib(world_bytes - interior),
        ))
        .on_hover_text(format!(
            "{} bytes per tile: elevation, terrain, plant and layout padding.",
            size_of::<world::Tile>(),
        ));
        ui.label(format!("Render tile records: {}", kib(render_tiles)));
        ui.label(format!("Chunk texture backing: {}", kib(texture_pixels)));
        ui.label(format!(
            "Shared atlas and water frames: {}",
            kib(shared_pixels)
        ));
        ui.small("Buffer sizes exclude pending tasks, allocator overhead and GPU memory.");
    }
}

fn kib(bytes: usize) -> String {
    format!("{:.1} KiB", bytes as f64 / 1024.0)
}
