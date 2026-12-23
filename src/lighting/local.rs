use crate::rendering::{
    TerrainCamera, WaterSettings, presentation::FloorTarget, reflection::Shore,
};
use bevy::{
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
};

// XY comes from the entity's world transform. Render depth never sets height.
#[derive(Component)]
pub(crate) struct LocalLight {
    pub height: f32,
    pub color: LinearRgba,
    pub intensity: f32,
    pub radius: f32,
    pub enabled: bool,
    pub casts_shadows: bool,
    /// Radius of the emissive diamond in world pixels. Zero for an invisible light.
    pub core: f32,
}

#[derive(Component)]
pub(super) struct Reference;

#[derive(Resource)]
pub(crate) struct Settings {
    pub enabled: bool,
    pub reference: bool,
    pub shadows: bool,
    pub radius: f32,
    pub intensity: f32,
    pub emission: f32,
    pub falloff: f32,
    pub bloom: bool,
    pub bloom_strength: f32,
    pub view: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            reference: true,
            shadows: false,
            radius: 1.,
            intensity: 1.,
            emission: 4.,
            falloff: 2.,
            bloom: true,
            bloom_strength: 0.12,
            view: 0,
        }
    }
}

const LIMIT: usize = 8;
const BLOCKERS: usize = 8;
pub(super) const STRIDE: usize = 3 + BLOCKERS;
pub(super) const TEXELS: usize = 1 + LIMIT * STRIDE;

#[derive(Resource, Clone, PartialEq)]
pub(crate) struct Field {
    pub(super) data: [Vec4; TEXELS],
    pub(super) view: u32,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            data: [Vec4::ZERO; TEXELS],
            view: 0,
        }
    }
}

#[cfg(feature = "debug-tools")]
impl Field {
    pub fn count(&self) -> usize {
        self.data[0].x as usize
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Settings>()
        .init_resource::<Field>()
        .add_systems(Startup, reference)
        .add_systems(
            PostUpdate,
            (gather, bloom)
                .after(TransformSystems::Propagate)
                .after(super::update_sky),
        );
}

fn reference(mut commands: Commands) {
    // Seed 42: north bank, eastern inlet and grove at the starting camera.
    for (x, y, height, rgb) in [
        (-56., 8., 24., [1., 0.30, 0.055]),
        (72., -24., 24., [0.08, 0.70, 1.]),
        (88., 72., 52., [0.86, 0.15, 0.52]),
    ] {
        commands.spawn((
            Reference,
            Transform::from_xyz(x, y, 0.),
            LocalLight {
                height,
                color: LinearRgba::rgb(rgb[0], rgb[1], rgb[2]),
                intensity: 1.8,
                radius: 86.,
                enabled: true,
                casts_shadows: true,
                core: 4.,
            },
        ));
    }
}

fn bloom(
    mut commands: Commands,
    (settings, gi): (Res<Settings>, Res<super::gi::Settings>),
    camera: Single<(Entity, Option<&Bloom>), With<TerrainCamera>>,
) {
    let (entity, current) = *camera;
    if !settings.bloom
        || settings.view != 0
        || (gi.mode != 0 && (gi.mode == 1 || gi.view != 0 || gi.reference))
    {
        if current.is_some() {
            commands.entity(entity).remove::<Bloom>();
        }
    } else if current.is_none_or(|b| b.intensity != settings.bloom_strength) {
        commands.entity(entity).insert(Bloom {
            intensity: settings.bloom_strength,
            composite_mode: BloomCompositeMode::Additive,
            prefilter: BloomPrefilter {
                threshold: 1.,
                threshold_softness: 0.05,
            },
            ..default()
        });
    }
}

pub(super) fn gather(
    lights: Query<(Entity, &GlobalTransform, &LocalLight, Has<Reference>)>,
    shores: Query<&Shore>,
    camera: Single<&Transform, With<TerrainCamera>>,
    floor: Res<FloorTarget>,
    water: Res<WaterSettings>,
    (settings, gi): (Res<Settings>, Option<Res<super::gi::Settings>>),
    mut field: ResMut<Field>,
) {
    let mut next = Field {
        view: settings.view,
        ..default()
    };
    let center = camera.translation.truncate();
    let half = floor.size.as_vec2() * 0.5;
    // Keep sources whose radii cross the edge, plus possible reflected cores.
    let hardware = water.reflections.mode == crate::rendering::reflection::Mode::Hardware;
    let reach = if hardware {
        water.reflections.distance * 16.
    } else {
        0.
    };
    let mut candidates = Vec::with_capacity(LIMIT + 1);
    for (entity, transform, light, demo) in &lights {
        if !light.enabled || (demo && !settings.reference) {
            continue;
        }
        let xy = transform.translation().truncate();
        let radius = light.radius * settings.radius;
        let outside = ((xy - center).abs() - half).max(Vec2::ZERO);
        let mut margin = radius + reach;
        if let Some(gi) = gi.as_deref()
            && gi.mode != 0
            && !gi.reference
            && light.core > 0.
        {
            margin = margin.max(((gi.range * 2 + 8) * gi.cell) as f32 + light.core);
        }
        if light.core > 0. && !hardware {
            // Environment rays can see a luminous core beyond its light radius.
            margin = margin.max(water.reflections.distance * 16. + light.core);
        }
        if radius <= 0. || outside.length_squared() > margin * margin {
            continue;
        }
        let key = (
            outside.length_squared(),
            xy.distance_squared(center),
            entity,
        );
        let index = candidates.partition_point(|(old, _, _, _)| *old < key);
        if index < LIMIT {
            candidates.insert(index, (key, xy, radius, light));
            candidates.truncate(LIMIT);
        }
    }
    next.data[0] = Vec4::new(
        candidates.len() as f32,
        settings.emission,
        f32::from(settings.enabled),
        settings.falloff,
    );
    for (i, (_, xy, radius, light)) in candidates.into_iter().enumerate() {
        let base = 1 + i * STRIDE;
        next.data[base] = xy.extend(light.height).extend(radius);
        next.data[base + 1] = Vec3::from_array(light.color.to_f32_array_no_alpha())
            .extend(light.intensity * settings.intensity);
        let mut count = 0;
        if settings.enabled && settings.shadows && light.casts_shadows {
            let slots = &mut next.data[base + 3..base + STRIDE];
            for (_, proxy) in shores.iter().flat_map(Shore::local_blockers) {
                let d = proxy.xy().distance_squared(xy);
                if d > (radius + proxy.z).powi(2) {
                    continue;
                }
                let idx = slots[..count].partition_point(|p| p.xy().distance_squared(xy) < d);
                if idx < BLOCKERS {
                    slots[idx..].rotate_right(1);
                    slots[idx] = proxy;
                    count = (count + 1).min(BLOCKERS);
                }
            }
        }
        next.data[base + 2] = Vec4::new(light.core, count as f32, 0., 0.);
    }
    field.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_tracks_motion_edges_and_capacity_without_using_render_depth() {
        let mut app = App::new();
        app.init_resource::<Settings>()
            .init_resource::<Field>()
            .init_resource::<WaterSettings>()
            .init_resource::<FloorTarget>()
            .add_systems(Update, gather);
        let world = app.world_mut();
        world.resource_mut::<FloorTarget>().size = UVec2::splat(100);
        world.spawn((TerrainCamera, Transform::from_xyz(-100., 0., 0.)));
        let source = |x| {
            (
                GlobalTransform::from_xyz(x, 0., 900.),
                LocalLight {
                    height: 5.,
                    radius: 24.,
                    color: LinearRgba::WHITE,
                    intensity: 1.,
                    casts_shadows: false,
                    enabled: true,
                    core: 0.,
                },
            )
        };
        let id = world.spawn(source(-170.)).id();
        world.spawn(source(-175.));
        app.update();
        let field = app.world().resource::<Field>();
        assert_eq!(field.data[0].x, 1.);
        assert_eq!(field.data[1], Vec4::new(-170., 0., 5., 24.));
        app.world_mut().get_mut::<LocalLight>(id).unwrap().enabled = false;
        app.update();
        assert_eq!(app.world().resource::<Field>().data[0].x, 0.);
        for i in (1..=12).rev() {
            app.world_mut().spawn(source(i as f32 - 100.));
        }
        app.update();
        let field = app.world().resource::<Field>();
        assert_eq!(field.data[0].x, LIMIT as f32);
        assert_eq!(field.data[1].x, -99.);
        assert_eq!(field.data[1 + (LIMIT - 1) * STRIDE].x, -92.);
        app.world_mut().get_mut::<LocalLight>(id).unwrap().enabled = true;
        *app.world_mut().get_mut::<GlobalTransform>(id).unwrap() =
            GlobalTransform::from_xyz(-100., 0., 0.);
        app.update();
        assert_eq!(app.world().resource::<Field>().data[1].x, -100.);
    }
}
