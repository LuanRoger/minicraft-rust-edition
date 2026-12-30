use crate::{
    Stream,
    rendering::{CHUNK_TILE_TEXTURE, Tileset, WaterMaterial},
    world,
};
use bevy::{
    diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin as System},
    ecs::system::SystemParam,
    prelude::*,
    sprite_render::MeshMaterial2d,
};
use bevy_egui::egui;

#[derive(SystemParam)]
pub(super) struct MemoryAssets<'w, 's> {
    chunks: Query<'w, 's, &'static MeshMaterial2d<crate::lighting::TerrainMaterial>>,
    tileset: Res<'w, Tileset>,
    materials: Res<'w, Assets<crate::lighting::TerrainMaterial>>,
    water: Res<'w, Assets<WaterMaterial>>,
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
        let mut texture_pixels = 0;
        for (entity, chunk) in stream.loaded.values() {
            world_bytes += chunk.allocated_tile_bytes();
            if let Ok(material) = self.chunks.get(*entity)
                && let Some(image) = self
                    .materials
                    .get(&material.0)
                    .and_then(|material| self.images.get(&material.tile_data))
                    .and_then(|image| image.data.as_ref())
            {
                texture_pixels += image.capacity();
            }
        }

        for (_, water) in self.water.iter() {
            if let Some(pixels) = self
                .images
                .get(&water.field)
                .and_then(|image| image.data.as_ref())
            {
                texture_pixels += pixels.capacity();
            }
        }
        let shared_pixels = self.tileset.cpu_pixel_bytes(&self.images);
        let interior = stream.loaded.len()
            * (world::SIDE * world::SIDE) as usize
            * world::Chunk::BYTES_PER_CELL;
        ui.label(format!(
            "Tracked CPU buffers: {} · {} loaded chunks",
            kib(world_bytes + texture_pixels + shared_pixels),
            stream.loaded.len()
        ));
        ui.label(format!(
            "World tiles: {} ({} interior + {} padding/reserve)",
            kib(world_bytes),
            kib(interior),
            kib(world_bytes - interior),
        ))
        .on_hover_text(format!(
            "{} bytes per stored tile: elevation, terrain, feature and surface fields; excludes row padding.",
            world::Chunk::BYTES_PER_CELL,
        ));
        ui.label(format!(
            "Chunk pixels awaiting upload: {}",
            kib(texture_pixels)
        ));
        ui.label(format!(
            "Atlas pixels awaiting upload: {}",
            kib(shared_pixels)
        ));
        let chunk_images = self
            .images
            .iter()
            .filter(|(_, image)| image.texture_descriptor.label == Some(CHUNK_TILE_TEXTURE))
            .count();
        ui.label(format!(
            "Live assets: {chunk_images} chunk images · {} tilemap materials",
            self.materials.len(),
        ))
        .on_hover_text("Counts in Bevy's asset stores, including assets awaiting deferred cleanup. They do not measure GPU memory.");
        ui.label(format!("Water layers: {} live materials", self.water.len()))
            .on_hover_text("One mask/depth texture per wet chunk. The mesh, tile indices and atlas are shared.");
        ui.small("Buffer sizes exclude pending tasks, allocator overhead and GPU memory.");
    }
}

fn kib(bytes: usize) -> String {
    format!("{:.1} KiB", bytes as f64 / 1024.0)
}
