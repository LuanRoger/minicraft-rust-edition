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

// Unit billboard corners: U grows to the right; V grows toward the ground.
pub(in crate::rendering::reflection) fn billboards() -> Vec<u8> {
    let mut data = Vec::new();
    for axis in [Vec3::X, Vec3::Y] {
        quad(&mut data, Vec3::Z - axis * 0.5, axis, -Vec3::Z);
    }
    data
}

fn quad(data: &mut Vec<u8>, p: Vec3, u: Vec3, v: Vec3) {
    for point in [p, p + u, p + u + v, p, p + u + v, p + v] {
        data.extend(point.to_array().into_iter().flat_map(f32::to_ne_bytes));
    }
}

// A sprite only specifies the front view. Infer depth from a rounded
// profile, then merge coplanar exposed faces into rectangles.
pub(in crate::rendering::reflection) static VOLUMES: LazyLock<[Vec<u8>; 5]> =
    LazyLock::new(|| [0, 3, 4, 5, 6].map(volume));

pub(in crate::rendering::reflection) fn volume_index(kind: usize) -> usize {
    kind.saturating_sub(2)
}

fn volume(kind: usize) -> Vec<u8> {
    let mask = &ASSETS.masks[kind];
    let mut voxels = [false; 4096];
    for (i, occupied) in voxels.iter_mut().enumerate() {
        let (x, y, z) = (i % 16, i / 16 % 16, i / 256);
        let dx = (x as f32 - 7.5) / 8.;
        let dy = (y as f32 - 7.5) / 8.;
        let h = (z as f32 + 0.5) / 16.;
        let radius = dx * dx + dy * dy;
        let front = mask[(15 - z) * 16 + x] >= 128;
        *occupied = match kind {
            0..=2 => radius < 0.045 || (front && radius + ((h - 0.61) / 0.4).powi(2) < 1.),
            3 => front && dy.abs() < 0.35 + 0.25 * (1. - dx.abs()),
            4 => front && radius + ((h - 0.42) / 0.6).powi(2) < 1.,
            5 => mask[(15 - y) * 16 + x] >= 128 && h < 1. - radius * 0.36,
            _ => true,
        };
    }
    let mut data = Vec::new();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let basis = [Vec3::X, Vec3::Y, Vec3::Z];
        for slice in 0..=16 {
            let mut face = [0i8; 256];
            for (i, f) in face.iter_mut().enumerate() {
                let inside = |s: i32| {
                    if !(0..16).contains(&s) {
                        return 0;
                    }
                    let mut p = [0; 3];
                    p[axis] = s as usize;
                    p[u] = i % 16;
                    p[v] = i / 16;
                    i8::from(voxels[p[0] + 16 * p[1] + 256 * p[2]])
                };
                *f = inside(slice) - inside(slice - 1);
            }
            for i in 0..256 {
                let sign = face[i];
                if sign == 0 {
                    continue;
                }
                let mut w = 1;
                while i % 16 + w < 16 && face[i + w] == sign {
                    w += 1;
                }
                let mut h = 1;
                while i / 16 + h < 16 && face[i + h * 16..i + h * 16 + w].iter().all(|s| *s == sign)
                {
                    h += 1;
                }
                for row in 0..h {
                    face[i + row * 16..i + row * 16 + w].fill(0);
                }
                let p = (basis[axis] * slice as f32
                    + basis[u] * (i % 16) as f32
                    + basis[v] * (i / 16) as f32)
                    / 16.;
                let a = basis[u] * w as f32 / 16.;
                let b = basis[v] * h as f32 / 16.;
                if sign > 0 {
                    quad(&mut data, p, b, a)
                } else {
                    quad(&mut data, p, a, b)
                }
            }
        }
    }
    data
}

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
        assert_eq!(VOLUMES[volume_index(6)].len(), 12 * 36);
        for mesh in &*VOLUMES {
            assert!(!mesh.is_empty() && mesh.len().is_multiple_of(36));
            assert!(
                mesh.as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| (0.0..=1.0).contains(&f32::from_ne_bytes(*p)))
            );
        }
    }
}
