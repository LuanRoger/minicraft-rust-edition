use super::{Shore, local};
use bevy::prelude::*;

// RGB is emitted radiance (tag 2) or bounded diffuse reflectance (tag 1).
// Tag 0 is open space, including the ground and water receiving the result.
pub(super) fn world_scene(
    size: UVec2,
    origin: IVec2,
    cell: f32,
    field: &local::Field,
    shores: &Query<(Entity, Ref<Shore>)>,
) -> Vec<[f32; 4]> {
    let mut scene = vec![[0.; 4]; size.element_product() as usize];
    let mut stamp = |center: Vec2, radius: f32, value: [f32; 4]| {
        let p = (center - origin.as_vec2()) / cell;
        let r = (radius / cell).max(0.75);
        let lo = (p - r).floor().as_ivec2().max(IVec2::ZERO);
        let hi = (p + r).ceil().as_ivec2().min(size.as_ivec2());
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                if (Vec2::new(x as f32, y as f32) + 0.5).distance_squared(p) <= r * r {
                    scene[y as usize * size.x as usize + x as usize] = value;
                }
            }
        }
    };
    for (_, shore) in shores.iter() {
        for (kind, proxy) in shore.local_blockers() {
            // Only solid stems and exposed rock faces intercept planar rays.
            use crate::rendering::reflection::BlockerKind;
            match kind {
                BlockerKind::Rock => stamp(proxy.xy(), 8., [0.42, 0.38, 0.36, 1.]),
                BlockerKind::Vegetation => stamp(proxy.xy(), 3., [0.22, 0.55, 0.15, 1.]),
            }
        }
    }
    for i in 0..field.data[0].x as usize {
        let base = 1 + i * local::STRIDE;
        let radius = field.data[base + 2].x;
        if radius > 0. {
            let power = field.data[base + 1].truncate() * field.data[0].y;
            stamp(field.data[base].xy(), radius, power.extend(2.).to_array());
        }
    }
    scene
}
