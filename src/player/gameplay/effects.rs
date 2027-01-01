use super::*;

// Between terrain (0) and opaque player pixels (2), regardless of arc height.
const STEP_Z: f32 = 1.;

#[derive(Default)]
pub(crate) struct Effects {
    numbers: Vec<(IVec2, u8, f32)>,
    pub(super) blast: Option<(IVec2, f32)>,
    previous: Option<(IVec2, bool, bool)>,
    swing: Option<Swing>,
    chips: Vec<Chip>,
    wakes: [(IVec2, f32, f32); 4],
}

#[derive(Clone, Copy)]
struct Swing {
    cell: IVec2,
    dir: IVec2,
    tool: Option<Item>,
    age: f32,
}

struct Chip {
    pos: IVec2,
    z: f32,
    velocity: Vec2,
    color: Color,
    age: f32,
}

impl Effects {
    pub(super) fn damage(&mut self, pos: IVec2, amount: u8) {
        if self.numbers.len() < 12 {
            self.numbers.push((pos, amount.min(99), 0.));
        }
    }

    pub(super) fn age(&mut self, dt: f32) {
        self.numbers.retain_mut(|(_, _, age)| {
            *age += dt;
            *age < 0.55
        });
        if let Some((_, life)) = &mut self.blast {
            *life -= dt;
            if *life <= 0. {
                self.blast = None;
            }
        }
        self.chips.retain_mut(|chip| {
            chip.age += dt;
            chip.age < 0.32
        });
        if let Some(swing) = &mut self.swing {
            swing.age += dt;
            if swing.age > 0.23 {
                self.swing = None;
            }
        }
        for (_, age, power) in &mut self.wakes {
            *age += dt;
            if *age >= 0.72 {
                *power = 0.;
            }
        }
    }

    pub(super) fn burst(&mut self, pos: IVec2, rgb: [u8; 3], count: usize) {
        self.burst_at(pos, rgb, count, 8.);
    }

    fn burst_at(&mut self, pos: IVec2, rgb: [u8; 3], count: usize, z: f32) {
        let [r, g, b] = rgb;
        for i in 0..count.min(64 - self.chips.len()) {
            let v = Vec2::from_angle(2.4 * i as f32 + pos.x.rem_euclid(11) as f32);
            self.chips.push(Chip {
                pos,
                z,
                velocity: v * if count > 4 { 39. } else { 18. } + Vec2::Y * 25.,
                color: if i % 4 == 3 {
                    Color::WHITE
                } else {
                    Color::srgb_u8(r, g, b)
                },
                age: 0.,
            });
        }
    }

    pub(super) fn swing(&mut self, cell: IVec2, tool: Option<Item>, dir: IVec2) {
        self.swing = Some(Swing {
            cell,
            dir,
            tool,
            age: 0.,
        });
    }

    pub(super) fn impact(&mut self, target: Target, tool: Option<Item>, done: bool) {
        self.swing(target.cell, tool, IVec2::ZERO);
        let color = match target.loot {
            Item::Wood => [252, 184, 96],
            Item::Stone => [197, 190, 206],
            Item::Iron => [235, 169, 107],
            Item::Gold => [255, 209, 45],
            Item::Lapis => [65, 152, 253],
            Item::Gem | Item::Obsidian => [219, 97, 255],
            Item::Cloud => [231, 249, 255],
            _ => [154, 226, 74],
        };
        self.burst(target.cell * TILE + 8, color, if done { 12 } else { 5 });
    }

    pub(super) fn pickup(&mut self, pos: IVec2, item: Item) {
        let color = if item == Item::Apple {
            [255, 126, 90]
        } else {
            [255, 219, 96]
        };
        self.burst(pos, color, 4);
    }

    pub(super) fn step(&mut self, player: &Player, tile: Tile, weather: &Weather) {
        let pos = player.feet.round().as_ivec2();
        let wet = player.swimming;
        let left = player.stride < 8.;
        let Some((prev, was_wet, was_left)) = self.previous.replace((pos, wet, left)) else {
            return;
        };
        if !player.walking || (prev - pos).abs().max_element() > 30 {
            return;
        }
        let crossing = was_wet != wet;
        if !crossing && left == was_left {
            return;
        }
        if wet || crossing {
            self.wakes.rotate_right(1);
            self.wakes[0] = (
                if wet { pos } else { prev },
                0.,
                if crossing { 1. } else { 0.67 },
            );
            self.burst_at(pos, [136, 226, 255], if crossing { 10 } else { 4 }, STEP_Z);
        } else {
            self.track(pos - player.facing * 3, tile, weather);
        }
    }

    pub(super) fn splash(&mut self, pos: IVec2, crossing: bool) {
        self.wakes.rotate_right(1);
        self.wakes[0] = (pos, 0., if crossing { 0.6 } else { 0.35 });
        self.burst_at(pos, [136, 226, 255], if crossing { 4 } else { 2 }, STEP_Z);
    }

    pub(super) fn track(&mut self, pos: IVec2, tile: Tile, weather: &Weather) {
        if water(tile) {
            self.splash(pos, false);
        } else {
            // A bare open doorway exposes terrain; a paid threshold stays paved.
            if matches!(
                tile.feature,
                Some(
                    Feature::OnFloor(_)
                        | Feature::Built(Structure::Floor)
                        | Feature::RuinFloor
                        | Feature::StairsUp
                        | Feature::StairsDown
                )
            ) {
                return;
            }
            let color = match tile.terrain {
                Terrain::Lava => [255, 119, 29],
                Terrain::Cloud => [229, 246, 255],
                Terrain::Dirt | Terrain::Ash => [153, 128, 115],
                Terrain::Grass | Terrain::Sand
                    if weather.wet_ground(tile.terrain == Terrain::Sand) =>
                {
                    [132, 195, 219]
                }
                Terrain::Grass => [145, 198, 52],
                Terrain::Sand => [255, 222, 148],
                Terrain::Rock
                | Terrain::Obsidian
                | Terrain::Void
                | Terrain::ShallowWater
                | Terrain::DeepWater => return,
            };
            self.burst_at(
                pos,
                color,
                if tile.plant().is_some() { 5 } else { 2 },
                STEP_Z,
            );
        }
    }

    pub(crate) fn water(&self, origin: IVec2) -> [Vec4; 4] {
        self.wakes.map(|(p, age, power)| {
            if power == 0. {
                Vec4::ZERO
            } else {
                (p - origin).as_vec2().extend(age).extend(power)
            }
        })
    }

    pub(crate) fn contact(&self, origin: IVec2) -> Vec4 {
        if let Some(Swing {
            cell,
            age,
            dir: IVec2::ZERO,
            ..
        }) = self.swing
        {
            let center = cell * TILE + 8 - origin;
            return center
                .as_vec2()
                .extend((age * 39.).cos() * 3. * (1. - age / 0.23))
                .extend(1.);
        }
        if let Some((feet, false, _)) = self.previous {
            return (feet - origin).as_vec2().extend(0.).extend(0.5);
        }
        Vec4::ZERO
    }
}

#[derive(Component)]
pub(super) struct Effect;

// Position relative to the feet and two words of 8x8 sprite coverage.
#[derive(Resource, Default)]
pub(crate) struct ToolShadow(pub IVec4);

#[derive(Component)]
pub(super) struct Flash;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        Flash,
        Transform::default(),
        LocalLight {
            color: LinearRgba::rgb(1., 0.42, 0.11),
            height: 12.,
            intensity: 0.,
            radius: 84.,
            casts_shadows: true,
            core: 0.,
            enabled: false,
        },
    ));
}

pub(super) fn flash(
    game: Res<Game>,
    stream: Res<Stream>,
    flash: Single<(&mut Transform, &mut LocalLight), With<Flash>>,
) {
    let (mut transform, mut light) = flash.into_inner();
    light.enabled = game.enabled && (game.fx.blast.is_some() || game.encounter.is_some());
    light.color = LinearRgba::rgb(1., 0.42, 0.11);
    light.radius = 80.;
    if let Some((p, life)) = game.fx.blast {
        transform.translation = (p - stream.origin_pixels()).as_vec2().extend(0.);
        light.intensity = life * 20.;
    } else if let Some(boss) = game.encounter {
        if boss.kind == bosses::Boss::Daykite {
            light.color = LinearRgba::rgb(0.2, 0.85, 1.);
        }
        light.radius = if boss.warning() { 84. } else { 60. };
        light.intensity = if boss.warning() { 3.2 } else { 1.8 };
        transform.translation = (boss.pixel() - stream.origin_pixels()).as_vec2().extend(0.);
    }
}

pub(super) fn draw(
    mut commands: Commands,
    game: Res<Game>,
    stream: Res<Stream>,
    player: Single<&Player>,
    art: Res<hud::Art>,
    mut shadow: ResMut<ToolShadow>,
    mut pool: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<Effect>>,
) {
    let origin = stream.origin_pixels();
    shadow.0 = IVec4::ZERO;
    let mut sprites = pool.iter_mut();
    let mut paint = |sprite: Sprite, pos: IVec2, z: f32| {
        let transform = Transform::from_translation((pos - origin).as_vec2().extend(z));
        if let Some((mut s, mut t, mut v)) = sprites.next() {
            *s = sprite;
            *t = transform;
            *v = Visibility::Inherited;
        } else {
            commands.spawn((Effect, sprite, transform));
        }
    };
    if game.enabled {
        let feet = player.feet.round().as_ivec2();
        if let Some(boss) = game.encounter {
            boss.telegraph(&mut paint);
        }
        for &(pos, n, age) in &game.fx.numbers {
            let p = pos + IVec2::Y * (21 + (age * 22.).round() as i32);
            if n >= 10 {
                paint(art.number(n / 10), p - IVec2::X * 5, 9.);
            }
            paint(art.number(n % 10), p, 9.);
        }
        for shot in &game.wild.shots {
            let h = shot.height() as f32;
            let size = if shot.direction.x.abs() > shot.direction.y.abs() {
                Vec2::new(6., 2.)
            } else {
                Vec2::new(2., 6.)
            };
            paint(
                Sprite::from_color(Color::BLACK.with_alpha(0.55 - h * 0.024), size),
                shot.pos.round().as_ivec2() + IVec2::X * (h * 0.28).round() as i32,
                STEP_Z,
            );
        }
        for drop in &game.drops {
            if (drop.pos - feet).abs().max_element() > 2048 {
                continue;
            }
            let t = (drop.age / 0.32).min(1.);
            let height = 3. + 22. * t * (1. - t) + (drop.age * 5.).sin();
            let mut pos = drop.pos;
            if !drop.manual
                && drop.age > 0.23
                && drop.age < 0.35
                && (feet - pos).as_vec2().length() <= 23.
                && game.bag.has_space(drop.stack.item)
            {
                pos += ((feet - pos).as_vec2() * ((drop.age - 0.23) / 0.12))
                    .round()
                    .as_ivec2();
            }
            paint(
                Sprite::from_color(Color::BLACK.with_alpha(0.42), Vec2::new(8., 2.)),
                pos,
                1.,
            );
            paint(
                art.sprite(drop.stack.item),
                pos + IVec2::Y * height.round() as i32,
                4.,
            );
        }
        if !game.dead()
            && !game.bag.open
            && game.menu.is_none()
            && !player.swimming
            && let Some(stack) = game.bag.held()
            && let Some(kind) = stack.item.structure()
        {
            let center = Game::facing(&player) * TILE + 8;
            let color = if game.valid(&player, &stream, kind) {
                Color::srgb_u8(115, 255, 154)
            } else {
                Color::srgb_u8(255, 85, 76)
            };
            let mut ghost = art.sprite(stack.item);
            ghost.color = Color::WHITE.with_alpha(0.8);
            paint(ghost, center, 4.);
            for sign in [-1, 1] {
                paint(
                    Sprite::from_color(color, Vec2::new(15., 1.)),
                    center + IVec2::Y * sign * 7,
                    4.,
                );
                paint(
                    Sprite::from_color(color, Vec2::new(1., 15.)),
                    center + IVec2::X * sign * 7,
                    4.,
                );
            }
        }
        if let Some(target) = game.target {
            let center = target.cell * TILE + 8;
            let correct = target.needs(&game.bag).is_none();
            let color = if correct {
                Color::srgb_u8(255, 235, 138)
            } else {
                Color::srgb_u8(255, 124, 87)
            };
            for sign in [
                IVec2::ONE,
                IVec2::NEG_ONE,
                IVec2::new(-1, 1),
                IVec2::new(1, -1),
            ] {
                for size in [IVec2::new(4, 2), IVec2::new(2, 4)] {
                    let p = center + sign * (IVec2::splat(9) - size / 2);
                    paint(
                        Sprite::from_color(Color::BLACK.with_alpha(0.7), size.as_vec2()),
                        p - IVec2::Y,
                        5.,
                    );
                    paint(Sprite::from_color(color, size.as_vec2()), p, 6.);
                }
            }
            if game.hits > 0 {
                let p = center + IVec2::Y * 11;
                let width = 12 * i32::from(game.hits) / i32::from(target.hits);
                paint(Sprite::from_color(Color::BLACK, Vec2::new(14., 4.)), p, 5.);
                paint(
                    Sprite::from_color(color, Vec2::new(width as f32, 2.)),
                    p + IVec2::X * (width / 2 - 6),
                    6.,
                );
            }
        }
        if !game.dead()
            && let Some(Swing {
                dir,
                tool: None,
                age,
                ..
            }) = game.fx.swing
        {
            let reach = 10 - (age * 25.) as i32;
            paint(
                Sprite::from_color(Color::srgb_u8(255, 216, 168), Vec2::splat(3.)),
                feet + dir * reach + IVec2::Y * 5,
                7.,
            );
        }
        if !game.dead()
            && let Some(Swing {
                cell,
                dir,
                tool: Some(tool),
                age,
            }) = game.fx.swing
        {
            let delta = cell * TILE + 8 - feet;
            let dir = if dir != IVec2::ZERO {
                dir
            } else if delta.x.abs() > delta.y.abs() {
                IVec2::X * delta.x.signum()
            } else {
                IVec2::Y * delta.y.signum()
            };
            let mut sprite = art.sprite(tool);
            sprite.flip_x = dir.x < 0;
            let lift = ((1. - age / 0.23) * 6.).round() as i32;
            let side = if dir.x == 0 {
                IVec2::X * 7
            } else {
                IVec2::ZERO
            };
            let offset = dir * 9 + side + IVec2::Y * (3 + lift);
            shadow.0 = (offset, art.icon_mask(tool, sprite.flip_x)).into();
            paint(sprite, feet + offset, 7.);
            if !tool.bow() && age < 0.18 {
                let radius = if tool.sword() { 18 } else { 14 };
                let color = if tool.sword() {
                    Color::srgb_u8(218, 250, 255)
                } else {
                    Color::srgb_u8(255, 222, 154)
                };
                let phase = (age * 60.).round() as i32 - 5;
                for i in -4_i32..=4 {
                    let t = phase + i;
                    let p =
                        feet + IVec2::Y * 6 + dir * (radius - (t * t + 5) / 11) + dir.perp() * t;
                    paint(
                        Sprite::from_color(
                            color.with_alpha(0.88 - i.abs() as f32 * 0.16),
                            Vec2::splat(if i.abs() < 3 { 2. } else { 1. }),
                        ),
                        p,
                        6.5,
                    );
                }
            }
        }
        for chip in &game.fx.chips {
            let t = chip.age;
            let offset = chip.velocity * t - Vec2::Y * 110. * t * t;
            paint(
                Sprite::from_color(chip.color, Vec2::splat(if t < 0.18 { 2. } else { 1. })),
                chip.pos + offset.round().as_ivec2(),
                chip.z,
            );
        }
    }
    for (_, _, mut visibility) in sprites {
        *visibility = Visibility::Hidden;
    }
}

#[test]
fn steps_follow_the_walkable_surface_on_each_contact() {
    use Terrain::*;
    let weather = Weather::default();
    let mut player = Player {
        walking: true,
        ..default()
    };
    let mut fx = Effects::default();
    let mut tile = Tile {
        terrain: Grass,
        feature: None,
        elevation: 0.45,
    };
    fx.step(&player, tile, &weather);
    for (terrain, feature, count) in [
        (Grass, None, 2),
        (Grass, Some(Feature::Built(Structure::Floor)), 0),
        (Grass, Some(Feature::OnFloor(Structure::OpenDoor)), 0),
        (Grass, Some(Feature::Built(Structure::OpenDoor)), 2),
        (Grass, Some(Feature::Plant(Plant::Fern)), 5),
        (Sand, Some(Feature::RuinFloor), 0),
        (Sand, None, 2),
        (Dirt, None, 2),
        (Rock, Some(Feature::StairsDown), 0),
        (Ash, None, 2),
        (Obsidian, None, 0),
        (Cloud, None, 2),
        (Lava, None, 2),
        (Grass, None, 2),
    ] {
        tile.terrain = terrain;
        tile.feature = feature;
        player.stride = 8. - player.stride;
        fx.step(&player, tile, &weather);
        assert_eq!(fx.chips.len(), count, "{tile:?}");
        fx.age(0.4);
    }
}
