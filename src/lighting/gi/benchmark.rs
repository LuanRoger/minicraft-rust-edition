use super::*;
use bevy::ecs::system::SystemState;

pub(crate) const DOMAINS: [UVec2; 2] = [UVec2::new(288, 256), UVec2::new(688, 528)];

pub(crate) fn snapshot_fixture() -> impl FnMut(UVec2) -> Arc<Vec<[f32; 4]>> {
    let mut world = World::new();
    let settings = crate::world::Settings::default();
    for y in -crate::streaming::RADIUS..=crate::streaming::RADIUS {
        for x in -crate::streaming::RADIUS..=crate::streaming::RADIUS {
            let chunk = crate::world::generate(&settings, x, y).unwrap();
            world.spawn(Shore::new(&chunk, IVec2::new(x, y)));
        }
    }

    // Three emissive sources at the reference lights' world positions.
    let mut field = local::Field::default();
    field.data[0] = Vec4::new(3., 1., 0., 0.);
    for (i, (x, y, rgb)) in [
        (-56., 8., Vec3::new(1., 0.30, 0.055)),
        (72., -24., Vec3::new(0.08, 0.70, 1.)),
        (88., 72., Vec3::new(0.86, 0.15, 0.52)),
    ]
    .into_iter()
    .enumerate()
    {
        let base = 1 + i * local::STRIDE;
        field.data[base] = Vec4::new(x, y, 0., 0.);
        field.data[base + 1] = (1.8 * rgb).extend(0.);
        field.data[base + 2].x = 4.;
    }

    let mut query = SystemState::<Query<(Entity, Ref<Shore>)>>::new(&mut world);
    move |size| {
        let cell = 4;
        let origin = -size.as_ivec2() / 2 * cell;
        Arc::new(world_scene(
            size,
            origin,
            cell as f32,
            &field,
            &query.get(&world).unwrap(),
        ))
    }
}

pub(crate) use super::gpu::scene_bytes;
