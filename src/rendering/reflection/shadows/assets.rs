use super::*;
use std::sync::LazyLock;

pub const PLAYER: usize = 7;
use super::super::Kind;
pub const COUNT: usize = Kind::Bed as usize + 1;
// Seven more land poses share the player's shape, pivot and contact settings.
const ACTORS: usize = COUNT + 7;
pub(super) const MASKS: usize = ACTORS + 8 * crate::player::art::MOB_ROWS;

pub(in crate::rendering::reflection) fn actor_mask(tag: u32) -> usize {
    ACTORS + (((tag >> 6) - 1) * 8 + (tag & 3) + ((tag & 16) >> 2)) as usize
}

pub(in crate::rendering::reflection) fn player_mask(tag: u32) -> usize {
    let pose = ((tag & 3) | ((tag & 16) >> 2)) as usize;
    if pose == 0 { PLAYER } else { COUNT + pose - 1 }
}
pub(super) const PAD: usize = 4;
pub(super) const SIDE: usize = 16 + 2 * PAD;
#[cfg(feature = "debug-tools")]
pub const NAMES: [&str; COUNT] = [
    "Oak",
    "Birch",
    "Spruce",
    "Cactus",
    "Fern",
    "Isolated rock",
    "Rock boundary",
    "Player",
    "Wall / door",
    "Fence",
    "Chest",
    "Bench",
    "Furnace",
    "Anvil",
    "Oven",
    "Loom",
    "Dye vat",
    "Bed",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Definition {
    pub pivot: Vec2,
    pub height: f32,
    pub reach: f32,
    pub footprint: Vec2,
    pub contact: f32,
    pub opacity: f32,
}

pub(in crate::rendering::reflection) struct AssetsData {
    pub masks: [[u8; 256]; MASKS],
    pub definitions: [Definition; COUNT],
}

impl AssetsData {
    // Static occupancy kernels travel with each instance. A four-pixel
    // apron reaches across chunk edges without sampling the water halo.
    pub(super) fn texture(&self) -> Vec<u8> {
        let mut data = Vec::with_capacity(MASKS * SIDE * SIDE * 2);
        for (kind, mask) in self.masks.iter().enumerate() {
            let def = &self.definitions[if kind < COUNT { kind } else { PLAYER }];
            let height = |p: Vec2| {
                if kind == 6 || kind == Kind::Wall as usize {
                    return if p.abs().max_element() <= 8. {
                        def.height
                    } else {
                        0.
                    };
                }
                let r2 = (p / def.footprint).length_squared();
                if kind == 5 {
                    def.height * (1. - r2).max(0.).sqrt()
                } else if r2 <= 1. {
                    def.height
                } else {
                    0.
                }
            };
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let p = vec2(x as f32, y as f32) + 0.5 - PAD as f32;
                    let alpha = if p.min_element() >= 0. && p.max_element() < 16. {
                        mask[p.y as usize * 16 + p.x as usize]
                    } else {
                        0
                    };
                    let delta = p - def.pivot * 16.;
                    let receiver = height(delta);
                    let mut sum = 0.;
                    for i in 0..8 {
                        let axis = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                        for distance in [1., 2., 4.] {
                            let rise = height(delta + (axis * distance).round()) - receiver;
                            sum += (rise / distance).clamp(0., 1.) / distance;
                        }
                    }
                    data.extend([alpha, (255. * sum / 14.).round() as u8]);
                }
            }
        }
        data
    }
}

pub(in crate::rendering::reflection) static ASSETS: LazyLock<AssetsData> = LazyLock::new(|| {
    macro_rules! alpha {
        ($name:literal) => {{
            image::load_from_memory(include_bytes!(concat!(
                "../../../../resources/assets/textures/tile/",
                $name,
                ".png"
            )))
            .expect("validated embedded tileset")
            .to_rgba8()
        }};
    }
    // A dedicated mask can replace a sprite here without changing the albedo atlas.
    let sprites = [
        alpha!("oak"),
        alpha!("birch"),
        alpha!("spruce"),
        alpha!("cactus"),
        alpha!("fern"),
        alpha!("rock_border"),
    ];
    let mut masks = [[0; 256]; MASKS];
    for (i, image) in sprites.iter().enumerate() {
        for (j, a) in masks[i].iter_mut().enumerate() {
            // Isolated rocks use the same four outer quadrants as the tile renderer.
            let coord = |v: usize| (if i == 5 && v >= 8 { v + 8 } else { v }) as u32;
            *a = image.get_pixel(coord(j % 16), coord(j / 16))[3];
        }
    }
    masks[6].fill(255);
    let player = crate::player::art::skins();
    for frame in 0..4 {
        for flip in [0, 16] {
            for (pixel, alpha) in masks[player_mask(frame | flip)].iter_mut().enumerate() {
                let x = pixel as u32 % 16;
                *alpha = player.get_pixel(
                    frame * 16 + if flip == 0 { x } else { 15 - x },
                    pixel as u32 / 16,
                )[3];
            }
        }
    }
    // Pivots in untrimmed source pixels, +Y down. Rocks use a plan footprint.
    let defs = [
        (15.5, 19., 32., 3., 1.8, 0.25, 0.82),
        (15.5, 16., 32., 3., 1.8, 0.20, 0.78),
        (15.5, 18., 32., 3., 1.8, 0.23, 0.84),
        (15.5, 10., 20., 2.5, 1.5, 0.18, 0.78),
        (15.5, 8., 13., 2., 1.5, 0.15, 0.65),
        (8., 5., 9., 7., 6., 0.2, 0.74),
        (8., 11., 20., 8., 2., 0.18, 0.80),
        (14.5, 13., 24., 4., 1.8, 0.25, 0.80),
        (8., crate::rendering::ROCK_HEIGHT, 32., 8., 2., 0.26, 0.86),
        (8., 9., 16., 2., 2., 0.23, 0.77),
    ];
    masks[Kind::Wall as usize].fill(255);
    for (a, p) in masks[Kind::Fence as usize]
        .iter_mut()
        .zip(alpha!("wood_fence").pixels())
    {
        *a = p[3];
    }
    let mut definitions = std::array::from_fn(|i| {
        let (base, height, reach, x, y, contact, opacity) = defs[i.min(defs.len() - 1)];
        Definition {
            pivot: vec2(8., base) / 16.,
            height,
            reach,
            footprint: Vec2::new(x, y),
            contact,
            opacity,
        }
    });
    for (kind, sprite, height) in
        crate::rendering::atlas::furnishings().expect("validated furniture")
    {
        use crate::world::Structure;
        if !(Structure::Chest as usize..=Structure::Bed as usize).contains(&(kind as usize)) {
            continue;
        }
        let i = Kind::from_structure(kind).unwrap() as usize;
        for (alpha, p) in masks[i].iter_mut().zip(sprite.pixels()) {
            *alpha = p[3];
        }
        let base = masks[i].iter().rposition(|&a| a != 0).unwrap() / 16;
        let radius = masks[i]
            .iter()
            .enumerate()
            .filter(|(_, a)| **a != 0)
            .map(|(j, _)| (j % 16).abs_diff(8))
            .max()
            .unwrap() as f32;
        definitions[i] = Definition {
            pivot: vec2(8., base as f32 + 0.5) / 16.,
            height,
            reach: height * 1.7,
            footprint: vec2(radius, 2.5),
            contact: 0.22,
            opacity: 0.79,
        };
    }
    let atlas = crate::player::art::creatures();
    for row in 0..crate::player::art::MOB_ROWS as u32 {
        for frame in 0..4 {
            for flip in [0, 16] {
                let mask = actor_mask(((row + 1) << 6) | frame | flip);
                for (i, alpha) in masks[mask].iter_mut().enumerate() {
                    let x = i as u32 % 16;
                    let x = if flip == 0 { x } else { 15 - x };
                    *alpha = atlas.get_pixel(frame * 16 + x, row * 16 + i as u32 / 16)[3];
                }
            }
        }
    }
    AssetsData { masks, definitions }
});

// The three tree profiles share identical coverage. Index rows in sheet order.
pub(crate) fn rain_rows() -> [u32; 56] {
    let border = image::load_from_memory(include_bytes!(
        "../../../../resources/assets/textures/tile/water_border.png"
    ))
    .expect("validated water border")
    .into_rgba8();
    std::array::from_fn(|row| {
        let mut bits = 0;
        if row < 32 {
            let mask = &ASSETS.masks[if row < 16 { 0 } else { 3 }];
            for x in 0..16 {
                bits |= u32::from(mask[(row % 16) * 16 + x] != 0) << x;
            }
        } else {
            for x in 0..24 {
                bits |= u32::from(border.get_pixel(x, row as u32 - 32)[3] != 0) << x;
            }
        }
        bits
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actor_masks_match_the_lit_atlas_and_mirror_without_carrying_tool_tint() {
        let atlas = crate::player::art::creatures();
        for row in 0..crate::player::art::MOB_ROWS as u32 {
            for frame in 0..4 {
                let tag = ((row + 1) << 6) | frame;
                for x in 0..16 {
                    for y in 0..16 {
                        let alpha = atlas.get_pixel(frame * 16 + x, row * 16 + y)[3];
                        assert_eq!(ASSETS.masks[actor_mask(tag)][(16 * y + x) as usize], alpha);
                        assert_eq!(
                            ASSETS.masks[actor_mask(tag | 16 | 32)][(16 * y + 15 - x) as usize],
                            alpha
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn player_masks_match_every_visible_land_pose_and_ignore_damage_tint() {
        let sheet = crate::player::art::skins();
        for tag in [0, 1, 2, 3, 16, 17, 18, 19] {
            let index = player_mask(tag);
            assert_eq!(index, player_mask(tag | 32));
            for y in 0..16 {
                for x in 0..16 {
                    let u = if tag & 16 == 0 { x } else { 15 - x };
                    assert_eq!(
                        ASSETS.masks[index][(16 * y + x) as usize],
                        sheet.get_pixel((tag & 3) * 16 + u, y)[3]
                    );
                }
            }
        }
        assert_ne!(ASSETS.masks[player_mask(2)], ASSETS.masks[player_mask(3)]);
    }

    #[test]
    fn masks_keep_cutouts_and_share_only_matching_tree_geometry() {
        assert_eq!(ASSETS.masks[0], ASSETS.masks[1]);
        assert_eq!(ASSETS.masks[0], ASSETS.masks[2]);
        assert_ne!(ASSETS.masks[0], ASSETS.masks[3]);
        assert_ne!(ASSETS.masks[3], ASSETS.masks[4]);
        for (kind, mask) in ASSETS.masks.iter().enumerate() {
            if kind == 6 || kind == Kind::Wall as usize {
                assert_eq!(*mask, [255; 256]);
                continue;
            }
            assert!(mask.contains(&0) && mask.contains(&255));
            if kind > PLAYER {
                continue;
            }
            let pivot = ASSETS.definitions[kind].pivot * 16.;
            assert_eq!(mask[pivot.y as usize * 16 + pivot.x as usize], 255);
            if kind < 5 || kind == PLAYER {
                assert_eq!(
                    mask.iter().rposition(|&a| a > 0).unwrap() / 16,
                    pivot.y as usize
                );
            }
        }
    }

    #[test]
    fn proximity_reaches_across_tile_edges_and_stops_after_four_pixels() {
        let data = ASSETS.texture();
        let below = |d: usize| data[((PAD + 15 + d) * SIDE + PAD + 8) * 2 + 1];
        assert!(below(2) > below(4) && below(4) > 0);
        assert_eq!(data[1], 0);
        assert_eq!(below(0), 0);
    }
}
