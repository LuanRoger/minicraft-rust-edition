use super::*;

// Between terrain (0) and opaque player pixels (2), regardless of arc height.
const STEP_Z: f32 = 1.;

#[derive(Default)]
pub(crate) struct Effects {
    previous: Option<(IVec2, bool, bool)>,
    swing: Option<(Target, f32)>,
    chips: Vec<Chip>,
    wakes: [(IVec2, f32, f32); 4],
}

struct Chip {
    pos: IVec2,
    z: f32,
    velocity: Vec2,
    color: Color,
    age: f32,
}

impl Effects {
    pub(super) fn age(&mut self, dt: f32) {
        self.chips.retain_mut(|chip| {
            chip.age += dt;
            chip.age < 0.32
        });
        if let Some((_, age)) = &mut self.swing {
            *age += dt;
            if *age > 0.23 {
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

    pub(super) fn impact(&mut self, target: Target, done: bool) {
        self.swing = Some((target, 0.));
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
            let color = if tile.terrain == Terrain::Lava {
                [255, 119, 29]
            } else if tile.terrain == Terrain::Cloud {
                [229, 246, 255]
            } else if matches!(
                tile.terrain,
                Terrain::Dirt | Terrain::Ash | Terrain::Obsidian
            ) {
                [153, 128, 115]
            } else if weather.wet_ground(tile.terrain == Terrain::Sand) {
                [132, 195, 219]
            } else if tile.terrain == Terrain::Sand {
                [255, 222, 148]
            } else {
                [145, 198, 52]
            };
            self.burst_at(
                pos - player.facing * 3,
                color,
                if tile.feature.is_some() { 5 } else { 2 },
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
        if let Some((target, age)) = self.swing {
            let center = target.cell * TILE + 8 - origin;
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

pub(super) fn draw(
    mut commands: Commands,
    game: Res<Game>,
    stream: Res<Stream>,
    player: Single<&Player>,
    art: Res<hud::Art>,
    mut pool: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<Effect>>,
) {
    let origin = stream.origin_pixels();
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
    if game.enabled && !game.dead() {
        let feet = player.feet.round().as_ivec2();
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
        if !game.bag.open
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
        if let Some((target, age)) = game.fx.swing
            && let Some(tool) = target.tool
        {
            let delta = target.cell * TILE + 8 - feet;
            let mut sprite = art.sprite(tool);
            sprite.flip_x = delta.x < 0;
            let lift = ((1. - age / 0.23) * 6.).round() as i32;
            let side = if delta.x.abs() < 8 {
                IVec2::X * 7
            } else {
                IVec2::ZERO
            };
            paint(sprite, feet + delta / 2 + side + IVec2::Y * lift, 7.);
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
