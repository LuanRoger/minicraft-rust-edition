use crate::{
    lighting::{LightMap, local::LocalLight},
    rendering::{TILE_SIZE, TerrainCamera, presentation::Zoom},
    save::PlayerSave,
    streaming::{CAMERA_LIMIT, Stream},
    world::{Feature, Plant, SIDE, Terrain, Tile},
};
use bevy::{
    math::DVec2, mesh::MeshTag, prelude::*, render::render_resource::AsBindGroup,
    shader::ShaderRef, sprite_render::Material2d,
};

pub(crate) mod art;
pub(crate) mod gameplay;
mod input;
use input::{Action, Buttons, Controls};

const TILE: i32 = TILE_SIZE as i32;

#[derive(Component, Default)]
pub(crate) struct Player {
    feet: DVec2,
    facing: IVec2,
    stride: f64,
    walking: bool,
    pub(crate) swimming: bool,
    #[cfg(feature = "debug-tools")]
    scout: Option<DVec2>,
    revision: Option<u32>,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct PlayerMaterial {
    #[texture(0)]
    sheet: Handle<Image>,
    #[texture(7, filterable = false)]
    light: Handle<Image>,
    #[texture(8)]
    pub shadow: Option<Handle<Image>>,
    #[texture(9)]
    pub indirect: Option<Handle<Image>>,
}

impl Material2d for PlayerMaterial {
    fn fragment_shader() -> ShaderRef {
        crate::shaders::player()
    }
}

pub(crate) fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PlayerMaterial>>,
    light: Res<LightMap>,
) {
    let material = materials.add(PlayerMaterial {
        sheet: images.add(art::sheet()),
        light: light.0.clone(),
        shadow: None,
        indirect: None,
    });
    let mesh = meshes.add(Rectangle::from_length(art::FRAME as f32));
    for _ in 0..gameplay::creatures::ACTOR_LIMIT + gameplay::MAX_SHOTS {
        commands.spawn((
            gameplay::creatures::Actor,
            Mesh2d(mesh.clone()),
            MeshMaterial2d(material.clone()),
            MeshTag::default(),
            Visibility::Hidden,
        ));
    }
    commands.spawn((
        Player::default(),
        Mesh2d(mesh),
        MeshMaterial2d(material),
        MeshTag::default(),
        LocalLight {
            height: 21.,
            color: LinearRgba::rgb(1., 0.53, 0.18),
            intensity: 0.,
            radius: 65.,
            enabled: false,
            casts_shadows: true,
            core: 0.,
        },
        Visibility::Hidden,
    ));
}

pub(crate) fn reset_menu(
    mut controls: ResMut<Controls>,
    mut buttons: ResMut<Buttons>,
    mut pause: ResMut<gameplay::pause::PauseMenu>,
) {
    controls.paused = false;
    buttons.reset_all();
    *pause = default();
}

fn tile_at(stream: &Stream, pixels: IVec2) -> Option<Tile> {
    stream.tile(pixels.div_euclid(IVec2::splat(TILE)))
}

pub(crate) fn passable(tile: Tile) -> bool {
    match tile.feature {
        Some(Feature::StairsDown | Feature::StairsUp) => true,
        _ if matches!(tile.terrain, Terrain::Rock | Terrain::Void | Terrain::Hole) => false,
        Some(Feature::Built(kind) | Feature::OnFloor(kind)) => !kind.solid(),
        Some(
            Feature::Dry(_)
            | Feature::Wet(_)
            | Feature::Sapling
            | Feature::CactusBud
            | Feature::Plant(Plant::Poppy | Plant::Fern | Plant::Daisy)
            | Feature::RuinFloor,
        )
        | None => true,
        _ => false,
    }
}

fn fits(stream: &Stream, feet: DVec2) -> Option<bool> {
    fits_where(stream, feet, passable)
}

fn fits_where(stream: &Stream, feet: DVec2, allowed: impl Fn(Tile) -> bool) -> Option<bool> {
    let feet = feet.round().as_ivec2();
    for (x, y) in [(-3, -2), (3, -2), (-3, 2), (3, 2)] {
        if !allowed(tile_at(stream, feet + IVec2::new(x, y))?) {
            return Some(false);
        }
    }
    Some(true)
}

// Shared by walking, lunges and combat impulses. Never skip a thin corner.
fn slide(feet: &mut DVec2, delta: DVec2, allowed: impl Fn(DVec2) -> bool) {
    let steps = (delta.length() / 2.).ceil() as i32;
    for _ in 0..steps {
        for axis in 0..2 {
            if delta[axis] == 0. {
                continue;
            }
            let mut next = *feet;
            next[axis] += delta[axis] / f64::from(steps);
            if next[axis].abs() <= f64::from(CAMERA_LIMIT) && allowed(next) {
                *feet = next;
            }
        }
    }
}

fn water(tile: Tile) -> bool {
    matches!(tile.terrain, Terrain::DeepWater | Terrain::ShallowWater)
}

impl Player {
    pub(crate) fn save_state(&self) -> PlayerSave {
        PlayerSave {
            feet: self.feet.to_array(),
            facing: self.facing.to_array(),
            swimming: self.swimming,
        }
    }

    pub(crate) fn restore_state(&mut self, save: &PlayerSave) {
        self.feet = DVec2::from_array(save.feet);
        self.facing = IVec2::from_array(save.facing);
        self.stride = 0.;
        self.walking = false;
        self.swimming = save.swimming;
        self.revision = None;
        #[cfg(feature = "debug-tools")]
        {
            self.scout = None;
        }
    }

    pub(crate) fn validate_state(save: &PlayerSave) -> Result<(), String> {
        let limit = f64::from(CAMERA_LIMIT);
        if !save.feet.iter().all(|v| v.is_finite() && v.abs() <= limit) {
            return Err("player position outside world bounds".into());
        }
        let [x, y] = save.facing;
        let cardinal = x == 0 && y == 0 || (x == 0 && y.abs() == 1) || (y == 0 && x.abs() == 1);
        if !cardinal {
            return Err("invalid player facing".into());
        }
        Ok(())
    }

    pub(crate) fn position(&self) -> IVec2 {
        self.feet.round().as_ivec2()
    }

    pub(crate) fn shadow_center(
        &self,
        transform: &Transform,
        visible: &Visibility,
    ) -> Option<Vec2> {
        (*visible != Visibility::Hidden && !self.swimming).then_some(transform.translation.xy())
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn preview_at(&mut self, feet: IVec2) {
        *self = Self {
            feet: feet.as_dvec2(),
            facing: IVec2::NEG_Y,
            ..default()
        };
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn preview_camera(&mut self, center: IVec2) {
        self.scout = Some(center.as_dvec2());
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn scouting(&self) -> bool {
        self.scout.is_some()
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn toggle_scout(&mut self) {
        self.scout = self.scout.is_none().then_some(self.feet);
        self.walking = false;
    }

    fn place(&mut self, stream: &Stream) {
        let pos = self.feet.round().as_ivec2();
        let coord = pos.div_euclid(IVec2::splat(SIDE * TILE));
        let Some((_, chunk)) = stream.loaded.get(&coord) else {
            return;
        };
        if self.facing != IVec2::ZERO
            && let Some(tile) = tile_at(stream, pos)
            && tile.terrain != Terrain::Lava
        {
            match fits(stream, self.feet) {
                None => return,
                Some(true) => {
                    self.revision = Some(stream.revision);
                    self.swimming = water(tile);
                    return;
                }
                Some(false) => (),
            }
        }
        // Scan once per spawn, preferring dry land even when water is closer.
        let nearest = (0..SIDE * SIDE)
            .filter_map(|i| {
                let local = IVec2::new(i % SIDE, i / SIDE);
                let t = chunk.tile(local.x, local.y);
                let p = (coord * SIDE + local) * TILE + TILE / 2;
                (passable(t)
                    && t.terrain != Terrain::Lava
                    && p.abs().max_element() <= CAMERA_LIMIT as i32)
                    .then_some((water(t), (p - pos).length_squared(), p))
            })
            .min_by_key(|&(wet, distance, _)| (wet, distance));
        self.revision = Some(stream.revision);
        if let Some((wet, _, p)) = nearest {
            self.feet = p.as_dvec2();
            self.facing = IVec2::NEG_Y;
            self.swimming = wet;
        } else {
            self.facing = IVec2::ZERO;
            warn!("No traversable tile in the player chunk; regenerate terrain to respawn");
        }
    }

    fn advance(&mut self, stream: &Stream, direction: DVec2, dt: f64) {
        self.walking = false;
        if self.revision != Some(stream.revision) {
            self.place(stream);
            return;
        }
        if self.facing == IVec2::ZERO {
            return;
        }
        let pos = self.feet.round().as_ivec2();
        let Some(tile) = tile_at(stream, pos) else {
            return;
        };
        self.swimming = water(tile);
        if direction == DVec2::ZERO || dt == 0. {
            return;
        }
        self.facing = input::cardinal(direction.as_vec2(), IVec2::ZERO);
        let speed = if self.swimming || tile.terrain == Terrain::Lava {
            36.
        } else {
            64.
        };
        let delta = direction.clamp_length_max(1.) * speed * dt;
        let start = self.feet;
        slide(&mut self.feet, delta, |next| {
            fits(stream, next) == Some(true)
        });
        self.walking = start != self.feet;
        self.stride = (self.stride + start.distance(self.feet)) % 16.;
        self.swimming = tile_at(stream, self.feet.round().as_ivec2()).is_some_and(water);
    }
}

pub(crate) fn control(
    (keys, controls): (Res<Buttons>, Res<Controls>),
    (mut config, stream): (ResMut<crate::WorldConfig>, Res<Stream>),
    (mut game, time): (ResMut<gameplay::Game>, Res<Time>),
    mut player: Single<&mut Player>,
    (mut zoom, mut preferences): (ResMut<Zoom>, Option<ResMut<crate::settings::Store>>),
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    #[cfg(feature = "debug-tools")] input: Res<bevy_egui::input::EguiWantsInput>,
) {
    #[cfg(feature = "debug-tools")]
    if input.wants_any_keyboard_input() {
        player.walking = false;
        game.blocked = true;
        return;
    }
    game.blocked = false;
    #[cfg(feature = "debug-tools")]
    if player.scouting() {
        game.blocked = true;
    }
    if controls.paused {
        game.blocked = true;
        player.walking = false;
        return;
    }
    if game.enabled && !game.blocked {
        if !game.dead() && game.menu.is_none() {
            game.navigate_bag(&keys);
        }
        if controls.context != game.context() {
            game.blocked = true;
            player.walking = false;
            return;
        }
        if game.bag.open || game.dead() || game.menu.is_some() {
            player.walking = false;
            return;
        }
    }
    if keys.just_pressed(Action::Travel)
        && game.enabled
        && !game.blocked
        && !config.elevation_view
        && !time.delta().is_zero()
        && player.revision == Some(stream.revision)
        && config.layer == stream.layer
        && let Some(stairs) =
            tile_at(&stream, player.feet.round().as_ivec2()).and_then(|tile| tile.feature)
        && let Some(layer) = stream.layer.travel(stairs)
    {
        config.layer = layer;
        let cell = player
            .feet
            .round()
            .as_ivec2()
            .div_euclid(IVec2::splat(TILE));
        player.feet = (cell * TILE + TILE / 2).as_dvec2();
        player.walking = false;
        player.swimming = false;
        player.revision = None;
        camera.translation = (cell * TILE + TILE / 2 - stream.origin_pixels())
            .as_vec2()
            .extend(0.);
        return;
    }
    let next_zoom = if keys.just_pressed(Action::ZoomOut) {
        Some((zoom.0 - 1).max(-1))
    } else if keys.just_pressed(Action::ZoomIn) {
        Some((zoom.0 + 1).min(2))
    } else if keys.just_pressed(Action::ZoomReset) {
        Some(0)
    } else {
        None
    };
    if let Some(next) = next_zoom.filter(|next| *next != zoom.0) {
        let saved = if let Some(store) = &mut preferences {
            let mut next_preferences = store.preferences;
            next_preferences.display.zoom = next;
            store.save(next_preferences).is_ok()
        } else {
            true
        };
        if saved {
            zoom.0 = next;
        } else {
            game.notice = "SETTINGS NOT SAVED";
        }
    }
    let direction = controls.movement.as_dvec2();
    #[cfg(feature = "debug-tools")]
    let scout_focus = player.scout.as_mut().map(|pos| {
        let limit = DVec2::splat(f64::from(CAMERA_LIMIT));
        *pos = (*pos + direction.normalize_or_zero() * 480. * time.delta_secs_f64())
            .clamp(-limit, limit);
        *pos
    });
    let follow_player = || {
        let speed = game.speed(player.swimming, &keys);
        player.advance(&stream, direction, time.delta_secs_f64() * speed);
        if game.enabled && player.facing != IVec2::ZERO && controls.aim != IVec2::ZERO {
            player.facing = controls.aim;
        }
        player.feet
    };
    #[cfg(feature = "debug-tools")]
    let focus = scout_focus.unwrap_or_else(follow_player);
    #[cfg(not(feature = "debug-tools"))]
    let focus = {
        let mut follow_player = follow_player;
        follow_player()
    };
    camera.translation = (focus.round().as_ivec2() - stream.origin_pixels())
        .as_vec2()
        .extend(0.);
}

pub(crate) fn draw(
    game: Res<gameplay::Game>,
    stream: Res<Stream>,
    player: Single<(&Player, &mut MeshTag, &mut Transform, &mut Visibility)>,
) {
    let (player, mut frame, mut transform, mut visibility) = player.into_inner();
    let feet = player.feet.round().as_ivec2();
    if !game.enabled
        || game.dead()
        || player.revision != Some(stream.revision)
        || player.facing == IVec2::ZERO
        || tile_at(&stream, feet).is_none()
    {
        *visibility = Visibility::Hidden;
        return;
    }
    *visibility = Visibility::Inherited;
    let height = if player.swimming { -1 } else { 3 };
    transform.translation = (feet - stream.origin_pixels() + IVec2::Y * height)
        .as_vec2()
        .extend(2. - (feet - stream.origin_pixels()).y as f32 * 0.0001);
    let step = player.walking && player.stride >= 8.;
    let column = if player.facing.x != 0 {
        2 + u32::from(step)
    } else {
        u32::from(player.facing.y > 0)
    };
    let row = if player.swimming {
        1 + u32::from(step)
    } else {
        0
    };
    let flip = player.facing.x < 0 || (player.facing.x == 0 && step);
    // Pass frame and mirror bit with the instance, keeping the material static.
    frame.value = column
        | (row << 2)
        | (u32::from(flip) << 4)
        | (u32::from(game.hurt()) << 5)
        | (game.armor_tier() << 12);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world;

    fn load(stream: &mut Stream, x: i32, thresholds: [f32; 4]) {
        let settings = world::Settings {
            vegetation: 0.,
            thresholds,
            ..default()
        };
        let chunk = world::generate(&settings, x, 0).unwrap();
        stream
            .loaded
            .insert(IVec2::new(x, 0), (Entity::PLACEHOLDER, chunk));
    }

    #[test]
    fn spawn_waits_for_terrain_and_movement_respects_signed_chunk_edges() {
        let mut stream = Stream::default();
        let mut player = Player::default();
        player.advance(&stream, DVec2::X, 0.25);
        assert_eq!(player.revision, None);
        load(&mut stream, 0, [0., 0., 1., 1.]);
        player.advance(&stream, DVec2::ZERO, 0.);
        assert_eq!(player.feet, DVec2::splat(8.));
        player.advance(&stream, DVec2::NEG_X, 0.25);
        assert_eq!(fits(&stream, player.feet), Some(true));
        let edge = player.feet;
        load(&mut stream, -1, [0.; 4]);
        player.advance(&stream, DVec2::NEG_X, 0.25);
        assert_eq!(player.feet, edge);
        load(&mut stream, -1, [1.; 4]);
        player.advance(&stream, DVec2::NEG_X, 0.25);
        assert!(player.feet.x < 0. && player.swimming);
        assert_eq!(
            player.shadow_center(&Transform::default(), &Visibility::Inherited),
            None
        );
        let start = player.feet;
        player.advance(&stream, DVec2::new(-1., 1.), 0.25);
        assert!((player.feet.distance(start) - 9.).abs() < 1e-6);
        let paused = player.feet;
        player.advance(&stream, DVec2::X, 0.);
        assert_eq!(player.feet, paused);
        assert!(!player.walking);
    }

    #[test]
    fn woody_plants_block_and_flowers_allow_movement() {
        for (plant, expected) in [
            (Plant::Oak, false),
            (Plant::Cactus, false),
            (Plant::Daisy, true),
        ] {
            assert_eq!(
                passable(Tile {
                    terrain: Terrain::Grass,
                    elevation: 0.5,
                    feature: Some(Feature::Plant(plant))
                }),
                expected
            );
        }
    }

    #[test]
    fn stairs_and_ruin_floors_are_walkable() {
        for (feature, terrain, expected) in [
            (Feature::StairsDown, Terrain::Rock, true),
            (Feature::RuinFloor, Terrain::Grass, true),
            (Feature::RuinWall, Terrain::Grass, false),
            (Feature::Chest, Terrain::Grass, false),
        ] {
            assert_eq!(
                passable(Tile {
                    elevation: 0.5,
                    terrain,
                    feature: Some(feature)
                }),
                expected
            );
        }
    }
}
