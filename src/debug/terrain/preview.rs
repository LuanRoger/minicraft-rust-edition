use crate::{
    Stream,
    world::{Feature, Plant, SIDE, Terrain},
};
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32, ColorImage, TextureOptions};
use std::time::Instant;

const WIDTH: usize = 3 * SIDE as usize;
type ChunkKey = Option<(Entity, usize)>;

#[derive(Default)]
pub(super) struct Preview {
    elevation: bool,
    key: Option<(IVec2, [ChunkKey; 9], bool)>,
    texture: Option<egui::TextureHandle>,
    micros: f64,
}

fn position(center: IVec2, i: usize) -> IVec2 {
    center + IVec2::new(i as i32 % 3 - 1, 1 - i as i32 / 3)
}

fn draw(stream: &Stream, center: IVec2, elevation: bool) -> ColorImage {
    let mut image = ColorImage::filled([WIDTH; 2], Color32::from_gray(25));
    for i in 0..9 {
        let Some((_, chunk)) = stream.loaded.get(&position(center, i)) else {
            continue;
        };
        for y in 0..SIDE {
            let row = i / 3 * SIDE as usize + (SIDE - 1 - y) as usize;
            let start = row * WIDTH + i % 3 * SIDE as usize;
            for x in 0..SIDE {
                let tile = chunk.tile(x, y);
                image.pixels[start + x as usize] = if elevation {
                    Color32::from_gray((tile.elevation * 255.).round() as u8)
                } else {
                    match tile.feature {
                        Some(
                            Feature::Dry(_)
                            | Feature::Wet(_)
                            | Feature::Sapling
                            | Feature::CactusBud,
                        ) => Color32::LIGHT_GREEN,
                        Some(Feature::Built(_) | Feature::OnFloor(_)) => Color32::LIGHT_YELLOW,
                        Some(Feature::StairsDown) => Color32::WHITE,
                        Some(Feature::StairsUp) => Color32::CYAN,
                        Some(
                            Feature::GoldOre
                            | Feature::IronOre
                            | Feature::CloudOre
                            | Feature::GemOre
                            | Feature::LapisOre
                            | Feature::ObsidianOre,
                        ) => Color32::YELLOW,
                        Some(Feature::Chest) => Color32::GOLD,
                        Some(Feature::RuinFloor) => Color32::from_rgb(170, 121, 77),
                        Some(Feature::RuinWall) => Color32::from_rgb(98, 57, 40),
                        Some(Feature::Plant(Plant::Oak | Plant::Birch | Plant::Spruce)) => {
                            Color32::from_rgb(41, 97, 54)
                        }
                        _ => match tile.terrain {
                            Terrain::DeepWater => Color32::from_rgb(33, 62, 137),
                            Terrain::ShallowWater => Color32::from_rgb(57, 129, 212),
                            Terrain::Sand => Color32::from_rgb(234, 209, 123),
                            Terrain::Grass => Color32::from_rgb(85, 168, 83),
                            Terrain::Rock => Color32::from_gray(153),
                            Terrain::Lava => Color32::from_rgb(244, 80, 22),
                            Terrain::Dirt => Color32::from_rgb(95, 69, 50),
                            Terrain::Ash => Color32::from_gray(64),
                            Terrain::Obsidian => Color32::from_rgb(71, 35, 89),
                            Terrain::Void => Color32::from_rgb(51, 91, 154),
                            Terrain::Hole => Color32::BLACK,
                            Terrain::Cloud => Color32::from_gray(196),
                        },
                    }
                };
            }
        }
    }
    image
}

impl Preview {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, stream: &Stream, center: IVec2) {
        ui.horizontal(|ui| {
            ui.label("Preview");
            ui.selectable_value(&mut self.elevation, false, "Terrain");
            ui.selectable_value(&mut self.elevation, true, "Elevation");
        });
        let ids = std::array::from_fn(|i| {
            let p = position(center, i);
            stream
                .loaded
                .get(&p)
                .map(|entry| (entry.0, stream.edits(p)))
        });
        let key = (center, ids, self.elevation);
        if self.key != Some(key) {
            let start = Instant::now();
            let image = draw(stream, center, self.elevation);
            if let Some(texture) = &mut self.texture {
                texture.set(image, TextureOptions::NEAREST);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "terrain preview",
                    image,
                    TextureOptions::NEAREST,
                ));
            }
            self.key = Some(key);
            self.micros = start.elapsed().as_secs_f64() * 1e6;
        }
        if let Some(texture) = &self.texture {
            ui.image(texture);
            ui.small(format!(
                "3 × 3 chunks · {} KiB · {:.0} µs last CPU update",
                WIDTH * WIDTH * size_of::<Color32>() / 1024,
                self.micros
            ));
        }
    }
}

#[test]
fn preview_tracks_only_visible_chunks_and_flips_world_y() {
    use crate::world::{Settings, generate};
    let mut stream = Stream::default();
    let center = IVec2::new(-1, 0);
    let ctx = egui::Context::default();
    let mut preview = Preview::default();
    let mut show = |stream: &Stream, elevation| {
        preview.elevation = elevation;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            preview.show(ui, stream, center);
        });
        let updated = output
            .textures_delta
            .set
            .iter()
            .any(|(id, _)| *id == preview.texture.as_ref().unwrap().id());
        output.textures_delta.clear();
        updated
    };
    assert!(show(&stream, false));
    assert!(!show(&stream, false));
    stream.loaded.insert(
        center + IVec2::new(2, 0),
        (
            Entity::PLACEHOLDER,
            generate(&Settings::default(), 1, 0).unwrap(),
        ),
    );
    assert!(!show(&stream, false));
    for i in 0..9 {
        let p = position(center, i);
        stream.loaded.insert(
            p,
            (
                Entity::from_raw_u32(i as u32).unwrap(),
                generate(&Settings::default(), p.x, p.y).unwrap(),
            ),
        );
    }
    assert!(show(&stream, false));
    assert!(stream.harvest(IVec2::new(2, 1)));
    assert!(show(&stream, false));
    assert!(!show(&stream, false));
    assert!(show(&stream, true));
    assert!(!show(&stream, true));
    let image = draw(&stream, center, true);
    let tile = stream.loaded[&IVec2::new(-2, 1)].1.tile(0, SIDE - 1);
    assert_eq!(
        image.pixels[0],
        Color32::from_gray((tile.elevation * 255.).round() as u8)
    );
    stream.loaded.get_mut(&center).unwrap().0 = Entity::from_raw_u32(10).unwrap();
    assert!(show(&stream, true));
    stream.loaded.remove(&center);
    assert!(show(&stream, true));
}
