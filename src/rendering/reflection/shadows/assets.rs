use super::*;
use std::sync::LazyLock;

pub const COUNT: usize = 7;
#[cfg(feature = "debug-tools")]
pub const NAMES: [&str; COUNT] = [
    "Oak",
    "Birch",
    "Spruce",
    "Cactus",
    "Fern",
    "Isolated rock",
    "Rock boundary",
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

pub(super) struct AssetsData {
    pub masks: [[u8; 256]; COUNT],
    pub definitions: [Definition; COUNT],
}

fn estimate(mask: &[u8; 256]) -> Vec2 {
    let Some(bottom) = mask.iter().rposition(|a| *a >= 128).map(|i| i / 16) else {
        return Vec2::splat(0.5);
    };
    let row = &mask[bottom * 16..bottom * 16 + 16];
    let left = row.iter().position(|a| *a >= 128).unwrap();
    let right = row.iter().rposition(|a| *a >= 128).unwrap();
    Vec2::new((left + right + 1) as f32 * 0.5, bottom as f32 + 0.5) / 16.
}

pub(super) static ASSETS: LazyLock<AssetsData> = LazyLock::new(|| {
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
    let mut masks = [[0; 256]; COUNT];
    for (i, image) in sprites.iter().enumerate() {
        for (j, a) in masks[i].iter_mut().enumerate() {
            // Isolated rocks use the same four outer quadrants as the tile renderer.
            let coord = |v: usize| (if i == 5 && v >= 8 { v + 8 } else { v }) as u32;
            *a = image.get_pixel(coord(j % 16), coord(j / 16))[3];
        }
    }
    masks[6].fill(255);
    let defs = [
        (16., 5., 3., 0.25, 0.82, None),
        (12., 4., 2., 0.20, 0.78, None),
        (15., 4., 2.5, 0.23, 0.84, None),
        (10., 2.5, 1.5, 0.18, 0.78, None),
        (4., 4., 2., 0.15, 0.58, Some(0.88)),
        (3., 3., 2., 0.2, 0.74, Some(0.88)),
        (8., 8., 2., 0.18, 0.80, Some(0.5)),
    ];
    let definitions = std::array::from_fn(|i| {
        let (height, x, y, contact, opacity, pivot_y) = defs[i];
        let mut pivot = estimate(&masks[i]);
        if let Some(y) = pivot_y {
            pivot.y = y;
        }
        Definition {
            pivot,
            height,
            reach: height * 2.,
            footprint: Vec2::new(x, y),
            contact,
            opacity,
        }
    });
    AssetsData { masks, definitions }
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_keep_cutouts_and_share_only_matching_tree_geometry() {
        assert_eq!(ASSETS.masks[0], ASSETS.masks[1]);
        assert_eq!(ASSETS.masks[0], ASSETS.masks[2]);
        assert_ne!(ASSETS.masks[0], ASSETS.masks[3]);
        assert_ne!(ASSETS.masks[3], ASSETS.masks[4]);
        for mask in &ASSETS.masks[..6] {
            assert!(mask.contains(&0) && mask.contains(&255));
            let pivot = estimate(mask) * 16.;
            assert_eq!(mask[pivot.y as usize * 16 + pivot.x as usize], 255);
        }
    }
}
