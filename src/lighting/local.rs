use crate::rendering::{
    TerrainCamera, WaterSettings, presentation::FloorTarget, reflection::Shore,
};
use bevy::{
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
};

// XY comes from the entity's world transform. Render depth never sets height.
#[derive(Component, Clone, Copy)]
pub(crate) struct LocalLight {
    pub height: f32,
    pub color: LinearRgba,
    pub intensity: f32,
    pub radius: f32,
    pub enabled: bool,
    pub casts_shadows: bool,
    /// Core radius, in logical pixels. Zero for an invisible light.
    pub core: f32,
}

#[derive(Resource)]
pub(crate) struct Settings {
    pub enabled: bool,
    pub emit: bool,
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
            emit: true,
            shadows: true,
            radius: 1.,
            intensity: 1.,
            emission: 4.,
            falloff: 2.,
            bloom: true,
            bloom_strength: 0.16,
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

pub(super) type Emitter = (Vec2, f32, Vec3);

impl Field {
    // Exclude sub-cell lights from indirect transport to avoid coarse bright patches.
    pub(super) fn emitters(&self) -> impl Iterator<Item = Emitter> + '_ {
        let header = self.data[0];
        self.data[1..]
            .as_chunks::<STRIDE>()
            .0
            .iter()
            .take(header.x as usize)
            .filter_map(move |entry| {
                let power = entry[1].truncate() * header.y;
                (entry[2].x >= 2. && power.max_element() > 0.).then_some((
                    entry[0].xy(),
                    entry[2].x,
                    power,
                ))
            })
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
        .add_systems(
            PostUpdate,
            (player_light.before(gather), gather, bloom)
                .after(TransformSystems::Propagate)
                .after(super::update_sky),
        );
}

// Fade the player's light with the same sky that will be sampled this frame.
fn player_light(
    sky: Res<super::Sky>,
    player: Single<(&Visibility, &mut LocalLight), With<crate::player::Player>>,
) {
    let (visibility, mut light) = player.into_inner();
    (light.radius, light.intensity) = if sky.layer.underground() {
        (52., 1.35)
    } else {
        (
            65.,
            1.45 * (1. - super::smoothstep(-0.23, 0.12, sky.sun.direction.z)),
        )
    };
    light.enabled = *visibility != Visibility::Hidden && light.intensity > 0.;
}

fn bloom(
    mut commands: Commands,
    (settings, gi): (Res<Settings>, Res<super::gi::Settings>),
    #[cfg(feature = "debug-tools")] light: Res<super::Lighting>,
    camera: Single<(Entity, Option<&Bloom>), With<TerrainCamera>>,
) {
    let (entity, current) = *camera;
    let enabled =
        settings.bloom && settings.view == 0 && (gi.mode == 0 || (gi.mode != 1 && gi.view == 0));
    #[cfg(feature = "debug-tools")]
    let enabled = enabled
        && matches!(light.hdr_view, super::HdrView::Off | super::HdrView::Split)
        && light.sprite_view == super::SpriteView::Lit;
    if !enabled {
        if current.is_some() {
            commands.entity(entity).remove::<Bloom>();
        }
    } else if current.is_none_or(|b| b.intensity != settings.bloom_strength) {
        commands.entity(entity).insert(Bloom {
            intensity: settings.bloom_strength,
            composite_mode: BloomCompositeMode::Additive,
            low_frequency_boost: 0.,
            high_pass_frequency: 0.33,
            max_mip_dimension: 256,
            prefilter: BloomPrefilter {
                threshold: 1.15,
                threshold_softness: 0.04,
            },
            ..default()
        });
    }
}

pub(super) fn gather(
    lights: Query<(Entity, &GlobalTransform, &LocalLight)>,
    shores: Query<&Shore>,
    camera: Single<&Transform, With<TerrainCamera>>,
    floor: Res<FloorTarget>,
    (water, reflections): (
        Res<WaterSettings>,
        Option<Res<crate::rendering::reflection::Frame>>,
    ),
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
    let hardware = water
        .reflections
        .effective(reflections.as_ref().is_some_and(|r| r.supported))
        == crate::rendering::reflection::Mode::Hardware;
    let reach = if hardware {
        water.reflections.distance * 16.
    } else {
        0.
    };
    let mut candidates = Vec::new();
    let mut consider = |id: u64, xy: Vec2, light: LocalLight, fade: f32| {
        let radius = light.radius * settings.radius;
        let outside = ((xy - center).abs() - half).max(Vec2::ZERO);
        let mut margin = radius + reach;
        if let Some(gi) = gi.as_deref()
            && gi.mode != 0
            && light.core > 0.
        {
            margin = margin.max(((gi.range * 2 + 8) * gi.cell) as f32 + light.core);
        }
        if light.core > 0. && !hardware {
            // Environment rays can see a luminous core beyond its light radius.
            margin = margin.max(water.reflections.distance * 16. + light.core);
        }
        if radius <= 0. || outside.length_squared() > margin * margin {
            return;
        }
        let color = Vec3::from_array(light.color.to_f32_array_no_alpha());
        let strength = color.max_element() * light.intensity * fade;
        let distance = xy.distance_squared(center);
        let visible = 1. - super::smoothstep(0., margin, outside.length());
        let contribution = strength * radius * radius / (radius * radius + distance) * visible;
        if contribution <= 0. {
            return;
        }
        let key = (-contribution, distance, id);
        let index = candidates.partition_point(|(old, _, _, _, _)| *old < key);
        if index <= LIMIT {
            candidates.insert(index, (key, xy, radius, light, fade));
            candidates.truncate(LIMIT + 1);
        }
    };
    for (entity, transform, light) in &lights {
        if light.enabled {
            consider(
                entity.to_bits(),
                transform.translation().truncate(),
                *light,
                1.,
            );
        }
    }
    for shore in shores
        .iter()
        .filter(|s| s.nearby(center, half + 108. * settings.radius + reach))
    {
        for (xy, lantern) in shore.lamps() {
            consider(
                xy.x.to_bits() as u64 | (u64::from(xy.y.to_bits()) << 32),
                xy,
                LocalLight {
                    height: 14.,
                    color: if lantern {
                        LinearRgba::rgb(1., 0.81, 0.46)
                    } else {
                        LinearRgba::rgb(1., 0.43, 0.105)
                    },
                    intensity: if lantern { 1.8 } else { 1.2 },
                    radius: if lantern { 108. } else { 68. },
                    enabled: true,
                    casts_shadows: true,
                    // Keep the authored sprite. A core of two draws a procedural frame.
                    core: 1.5,
                },
                1.,
            );
        }
    }
    let lava_radius = 76.;
    let lava_margin = lava_radius * settings.radius + reach;
    for shore in shores
        .iter()
        .filter(|s| s.nearby(center, half + lava_margin))
    {
        for (xy, gain) in shore.lava_sources() {
            consider(
                0,
                xy,
                LocalLight {
                    height: 17.,
                    color: LinearRgba::rgb(1., 0.19, 0.025),
                    intensity: 2. * gain,
                    radius: lava_radius,
                    enabled: true,
                    casts_shadows: true,
                    core: 0.,
                },
                1.,
            );
        }
    }
    // At a tie the outgoing source and its replacement must both reach
    // zero. Keep this spatial so a frozen pan is independent of frame rate.
    let selected = |score: f32, cutoff: f32| {
        if cutoff > 0. {
            super::smoothstep(cutoff, cutoff * 1.08, score)
        } else {
            1.
        }
    };
    let cutoff = candidates.get(LIMIT).map_or(0., |c| -c.0.0);
    let shadow_cutoff = candidates
        .iter()
        .filter(|c| c.3.casts_shadows)
        .nth(3)
        .map_or(0., |c| -c.0.0);
    let mut shadowed = 0;
    candidates.truncate(LIMIT);
    next.data[0] = Vec4::new(
        candidates.len() as f32,
        settings.emission * f32::from(settings.emit),
        f32::from(settings.enabled),
        settings.falloff,
    );
    for (i, ((score, ..), xy, radius, light, fade)) in candidates.into_iter().enumerate() {
        let base = 1 + i * STRIDE;
        let fade = fade * selected(-score, cutoff);
        next.data[base] = xy.extend(light.height).extend(radius);
        next.data[base + 1] = (Vec3::from_array(light.color.to_f32_array_no_alpha()) * fade)
            .extend(light.intensity * settings.intensity);
        let mut count = 0;
        let mut occlusion = 0.;
        if shadowed < 3 && settings.enabled && settings.shadows && light.casts_shadows {
            shadowed += 1;
            occlusion = selected(-score, shadow_cutoff);
            let slots = &mut next.data[base + 3..base + STRIDE];
            for (_, proxy) in shores
                .iter()
                .filter(|s| s.nearby(xy, Vec2::splat(radius + 8.)))
                .flat_map(Shore::local_blockers)
            {
                let d = proxy.xy().distance_squared(xy);
                if d > (radius + proxy.z).powi(2) {
                    continue;
                }
                let idx = slots[..count].partition_point(|p| {
                    (p.xy().distance_squared(xy), p.x, p.y) < (d, proxy.x, proxy.y)
                });
                if idx < BLOCKERS {
                    slots[idx..].rotate_right(1);
                    slots[idx] = proxy;
                    count = (count + 1).min(BLOCKERS);
                }
            }
        }
        next.data[base + 2] = Vec4::new(light.core, count as f32, fade, occlusion);
    }
    field.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_does_not_spawn_demo_lights() {
        let mut app = App::new();
        app.init_schedule(Startup);
        install(&mut app);
        app.world_mut().run_schedule(Startup);
        let world = app.world_mut();
        assert_eq!(world.query::<&LocalLight>().iter(world).count(), 0);
    }

    #[test]
    fn field_tracks_motion_edges_and_capacity_without_using_render_depth() {
        let mut app = App::new();
        app.init_resource::<Settings>()
            .init_resource::<Field>()
            .init_resource::<WaterSettings>()
            .init_resource::<crate::lighting::Sky>()
            .init_resource::<crate::lighting::Weather>()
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
        let last = 2 + (LIMIT - 1) * STRIDE;
        assert!((0.0..1.0).contains(&field.data[last].x));
        app.world_mut().spawn(source(-108.));
        app.update();
        // Equal contributions either side of the camera meet at the cutoff.
        assert_eq!(app.world().resource::<Field>().data[last].x, 0.);
        app.world_mut().get_mut::<LocalLight>(id).unwrap().enabled = true;
        *app.world_mut().get_mut::<GlobalTransform>(id).unwrap() =
            GlobalTransform::from_xyz(-100., 0., 0.);
        app.update();
        assert_eq!(app.world().resource::<Field>().data[1].x, -100.);
    }
}
