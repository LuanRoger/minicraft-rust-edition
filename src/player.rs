use crate::{
    lighting::Sky,
    rendering::{TILE_SIZE, TerrainCamera, presentation::Zoom},
    streaming::{CAMERA_LIMIT, Stream},
    world::{Feature, Plant, SIDE, Terrain, Tile},
};
use bevy::{math::DVec2, prelude::*};

mod art;

const TILE: i32 = TILE_SIZE as i32;

#[derive(Component, Default)]
pub(crate) struct Player {
    feet: DVec2,
    facing: IVec2,
    stride: f64,
    walking: bool,
    swimming: bool,
    #[cfg(feature = "debug-tools")]
    scout: Option<DVec2>,
    revision: Option<u32>,
}

pub(crate) fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        Player::default(),
        Sprite::from_image(images.add(art::sheet())),
        Visibility::Hidden,
    ));
}

fn tile_at(stream: &Stream, pixels: IVec2) -> Option<Tile> {
    let cell = pixels.div_euclid(IVec2::splat(TILE));
    let side = IVec2::splat(SIDE);
    let (_, chunk) = stream.loaded.get(&cell.div_euclid(side))?;
    let local = cell.rem_euclid(side);
    Some(chunk.tile(local.x, local.y))
}

fn passable(tile: Tile) -> bool {
    match tile.feature {
        Some(Feature::StairsDown) => true,
        Some(Feature::RuinWall | Feature::Chest) => false,
        Some(Feature::Plant(Plant::Oak | Plant::Birch | Plant::Spruce | Plant::Cactus)) => false,
        _ => tile.terrain != Terrain::Rock,
    }
}

fn fits(stream: &Stream, feet: DVec2) -> Option<bool> {
    let feet = feet.round().as_ivec2();
    for (x, y) in [(-3, -2), (3, -2), (-3, 2), (3, 2)] {
        if !passable(tile_at(stream, feet + IVec2::new(x, y))?) {
            return Some(false);
        }
    }
    Some(true)
}

fn water(tile: Tile) -> bool {
    matches!(tile.terrain, Terrain::DeepWater | Terrain::ShallowWater)
}

impl Player {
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
        if self.facing != IVec2::ZERO {
            match fits(stream, self.feet) {
                None => return,
                Some(true) => {
                    self.revision = Some(stream.revision);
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
                (passable(t) && p.abs().max_element() <= CAMERA_LIMIT as i32).then_some((
                    water(t),
                    (p - pos).length_squared(),
                    p,
                ))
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
        self.facing = if direction.x != 0. {
            IVec2::X * direction.x as i32
        } else {
            direction.as_ivec2()
        };
        let speed = if self.swimming { 36. } else { 64. };
        let delta = direction.normalize() * speed * dt;
        let steps = (delta.length() / 2.).ceil() as i32;
        let start = self.feet;
        // Short, axis-separated steps slide along walls without tunneling.
        for _ in 0..steps {
            for axis in 0..2 {
                let mut next = self.feet;
                next[axis] += delta[axis] / f64::from(steps);
                if next[axis].abs() <= f64::from(CAMERA_LIMIT) && fits(stream, next) == Some(true) {
                    self.feet = next;
                }
            }
        }
        self.walking = start != self.feet;
        self.stride = (self.stride + start.distance(self.feet)) % 16.;
        self.swimming = tile_at(stream, self.feet.round().as_ivec2()).is_some_and(water);
    }
}

pub(crate) fn control(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut player: Single<&mut Player>,
    stream: Res<Stream>,
    mut zoom: ResMut<Zoom>,
    mut camera: Single<&mut Transform, With<TerrainCamera>>,
    #[cfg(feature = "debug-tools")] input: Res<bevy_egui::input::EguiWantsInput>,
) {
    #[cfg(feature = "debug-tools")]
    if input.wants_any_keyboard_input() {
        return;
    }
    use KeyCode::*;
    if keys.just_pressed(Minus) {
        zoom.0 = (zoom.0 - 1).max(-1);
    } else if keys.just_pressed(Equal) {
        zoom.0 = (zoom.0 + 1).min(2);
    } else if keys.just_pressed(Digit0) {
        zoom.0 = 0;
    }
    let held = |key| f64::from(keys.pressed(key));
    let direction = DVec2::new(held(KeyD) - held(KeyA), held(KeyW) - held(KeyS));
    #[cfg(feature = "debug-tools")]
    let scout_focus = player.scout.as_mut().map(|pos| {
        let limit = DVec2::splat(f64::from(CAMERA_LIMIT));
        *pos = (*pos + direction.normalize_or_zero() * 480. * time.delta_secs_f64())
            .clamp(-limit, limit);
        *pos
    });
    let follow_player = || {
        player.advance(&stream, direction, time.delta_secs_f64());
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
    stream: Res<Stream>,
    sky: Res<Sky>,
    player: Single<(&Player, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let (player, mut sprite, mut transform, mut visibility) = player.into_inner();
    let feet = player.feet.round().as_ivec2();
    if player.revision != Some(stream.revision)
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
        .extend(2.);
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
    sprite.flip_x = player.facing.x < 0 || (player.facing.x == 0 && step);
    let frame = art::FRAME as f32;
    let start = Vec2::new(column as f32, row as f32) * frame;
    sprite.rect = Some(Rect::from_corners(start, start + Vec2::splat(frame)));
    let tint =
        (sky.ambient + sky.sun.color * sky.sun.intensity + sky.moon.color * sky.moon.intensity)
            .clamp(Vec3::new(0.24, 0.28, 0.42), Vec3::ONE);
    sprite.color = Color::linear_rgb(tint.x, tint.y, tint.z);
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
