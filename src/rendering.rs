use crate::world::{Chunk, SIDE, Terrain};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const PIXELS: usize = 8;
const WIDTH: usize = SIDE as usize * PIXELS;

pub fn texture(chunk: &Chunk, elevation_view: bool) -> Image {
    let mut data = vec![0; WIDTH * WIDTH * 4];
    for row in 0..SIDE {
        for col in 0..SIDE {
            let tile = chunk.tile(col, row);
            let x = col as usize * PIXELS;
            let y = (SIDE - 1 - row) as usize * PIXELS;
            let shade = (tile.elevation * 255.0) as u8;
            let base = if elevation_view {
                [shade; 3]
            } else {
                match tile.terrain {
                    Terrain::DeepWater => [33, 69, 122],
                    Terrain::ShallowWater => [50, 149, 177],
                    Terrain::Sand => [235, 209, 143],
                    Terrain::Grass => [107, 169, 81],
                    Terrain::Rock => [126, 120, 119],
                }
            };
            for row in y..y + PIXELS {
                let offset = (row * WIDTH + x) * 4;
                data[offset..offset + PIXELS * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .fill([base[0], base[1], base[2], 255]);
            }
            if !elevation_view {
                if tile.terrain == Terrain::ShallowWater {
                    for (dx, dy, start, stride) in [
                        (0, 1, 0, 1),
                        (0, -1, WIDTH * (PIXELS - 1), 1),
                        (-1, 0, 0, WIDTH),
                        (1, 0, PIXELS - 1, WIDTH),
                    ] {
                        if matches!(
                            chunk.tile(col + dx, row + dy).terrain,
                            Terrain::Sand | Terrain::Grass | Terrain::Rock
                        ) {
                            for i in 0..PIXELS {
                                let offset = (y * WIDTH + x + start + i * stride) * 4;
                                data[offset..offset + 3].copy_from_slice(&[155, 224, 212]);
                            }
                        }
                    }
                }
                let offset =
                    ((y + 1 + shade as usize % 6) * WIDTH + x + 1 + shade as usize / 6 % 5) * 4;
                for channel in &mut data[offset..offset + 3] {
                    *channel = channel.saturating_add(20);
                }
            }
        }
    }
    Image::new(
        Extent3d {
            width: WIDTH as u32,
            height: WIDTH as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
