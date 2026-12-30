//! A site's identity stays put when its occupant crosses a chunk boundary.
use super::*;
use combat::Arrow;
use std::collections::VecDeque;

mod movement;
#[cfg(test)]
mod tests;

pub(crate) const LIMIT: usize = 48;
const SITE: i32 = 6;
const ACTIVE: f64 = 288.;
const SITE_BUDGET: usize = 512;

#[derive(Component)]
pub(crate) struct Actor;

pub(super) fn draw(
    game: Res<Game>,
    stream: Res<Stream>,
    mut pool: Query<(&mut Transform, &mut MeshTag, &mut Visibility), With<Actor>>,
) {
    let mut poses = pool.iter_mut();
    if game.enabled && !game.dead() {
        for mob in &game.wild.mobs {
            let Some((mut transform, mut tag, mut visible)) = poses.next() else {
                break;
            };
            let p = mob.pixel() - stream.origin_pixels();
            transform.translation = (p + IVec2::Y * 6)
                .as_vec2()
                .extend(2. - p.y as f32 * 0.0001);
            tag.value = mob.frame();
            *visible = Visibility::Inherited;
        }
    }
    for (_, _, mut visibility) in poses {
        *visibility = Visibility::Hidden;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Cow,
    Pig,
    Sheep,
    Slime,
    Creeper,
    Zombie,
    Skeleton,
    Snake,
    Knight,
}

impl Kind {
    pub(super) fn passive(self) -> bool {
        matches!(self, Self::Cow | Self::Pig | Self::Sheep)
    }

    fn habitat(layer: Layer, roll: u32, night: bool) -> Option<(Self, u8)> {
        use Kind::*;
        let (kinds, rank): (&[Kind], _) = match layer {
            Layer::Sky => (&[Sheep, Slime, Slime, Skeleton], 2),
            Layer::Surface if roll % 5 < 3 => (&[Cow, Pig, Sheep], 0),
            Layer::Surface if night => (&[Zombie, Zombie, Slime, Creeper, Skeleton], 0),
            Layer::Surface => return None,
            Layer::Iron => (&[Slime, Zombie, Zombie, Skeleton], 0),
            Layer::Gold => (&[Zombie, Skeleton, Creeper, Snake], 1),
            Layer::Lava => (&[Slime, Creeper, Snake, Skeleton, Knight], 2),
            Layer::Dungeon => (&[Knight, Knight, Skeleton, Snake, Zombie], 3),
        };
        let kind = kinds[(roll >> 8) as usize % kinds.len()];
        Some((kind, if kind.passive() { 0 } else { rank }))
    }

    fn walks(self, tile: Tile) -> bool {
        passable(tile)
            && match tile.terrain {
                Terrain::DeepWater | Terrain::Lava => false,
                Terrain::ShallowWater => matches!(self, Self::Snake | Self::Slime),
                _ => true,
            }
    }
}

pub(super) struct Mob {
    pub(super) pos: DVec2,
    pub(super) kind: Kind,
    pub(super) hp: u8,
    rank: u8,
    home: IVec2,
    roll: u32,
    direction: DVec2,
    facing: IVec2,
    stride: f64,
    think: f32,
    attack: f32,
    pursuit: f32,
    fuse: f32,
    pub(super) hurt: f32,
}

impl Mob {
    // Low bits retain the player's column, mirror and injury flags.
    fn frame(&self) -> u32 {
        use Kind::*;
        let row = match self.kind {
            Cow => 0,
            Pig => 1,
            Sheep => 2,
            Slime => 3,
            Creeper => 7,
            Zombie => 11,
            Skeleton => 15,
            Snake => 19,
            Knight => 23,
        } + u32::from(self.rank);
        let step = self.stride >= 8.;
        let column = match self.kind {
            Slime => u32::from(self.attack.rem_euclid(0.85) <= 0.34),
            Creeper => u32::from(step),
            _ if self.facing.x != 0 => 2 + u32::from(step),
            _ => u32::from(self.facing.y > 0),
        };
        let flip = self.facing.x < 0 || (self.facing.x == 0 && step);
        let flash = self.hurt > 0. || self.fuse > 0. && self.fuse % 0.2 < 0.1;
        ((row + 1) << 6) | column | (u32::from(flip) << 4) | (u32::from(flash) << 5)
    }

    pub(super) fn new(kind: Kind, rank: u8, home: IVec2, pixel: IVec2, roll: u32) -> Self {
        use Kind::*;
        let health = match kind {
            Pig | Sheep | Slime => 4,
            Cow | Snake | Creeper => 6,
            Skeleton => 7,
            Zombie => 9,
            Knight => 13,
        };
        Self {
            kind,
            rank,
            home,
            roll,
            pos: pixel.as_dvec2(),
            hp: health + rank * 3,
            direction: DVec2::ZERO,
            facing: IVec2::NEG_Y,
            stride: 0.,
            think: (roll % 20) as f32 * 0.01,
            attack: 0.65,
            pursuit: 0.,
            fuse: 0.,
            hurt: 0.,
        }
    }

    pub(super) fn pixel(&self) -> IVec2 {
        self.pos.round().as_ivec2()
    }

    pub(super) fn loot(&self) -> [Option<Stack>; 2] {
        use Item::*;
        use Kind::*;
        let (item, count, extra) = match self.kind {
            Cow => (Beef, 1, Some(Hide)),
            Pig => (Pork, 2, None),
            Sheep => (Cloth, 2, None),
            Slime => (Seeds, 2 + self.rank, None),
            Zombie => (Cloth, 1, self.roll.is_multiple_of(5).then_some(Iron)),
            Skeleton => (Item::Arrow, 4 + self.rank, None),
            Creeper => (Torch, 2 + self.rank, None),
            Snake => (Scale, 1, None),
            Knight => (Bullion, 1, self.roll.is_multiple_of(4).then_some(Gem)),
        };
        [
            Some(Stack::new(item, count)),
            extra.map(|item| Stack::new(item, 1)),
        ]
    }

    pub(super) fn hit(&mut self, stream: &Stream, damage: u8, impulse: DVec2) {
        self.hp = self.hp.saturating_sub(damage);
        self.hurt = 0.2;
        self.pursuit = 2.;
        self.think = 0.;
        if self.hp > 0 {
            self.shift(
                stream,
                impulse * if self.kind == Kind::Knight { 3. } else { 8. },
            );
        }
    }

    fn shift(&mut self, stream: &Stream, delta: DVec2) {
        slide(&mut self.pos, delta, |p| {
            fits_where(stream, p, |tile| self.kind.walks(tile)) == Some(true)
        });
    }
}

#[derive(Default)]
pub(super) struct Wildlife {
    pub(super) mobs: Vec<Mob>,
    pub(super) shots: Vec<Arrow>,
    // Only recent kills need to outlive the active layer. Expiry uses play time.
    spent: VecDeque<(f64, Layer, IVec2)>,
    elapsed: f64,
    scan: f32,
    #[cfg(feature = "debug-tools")]
    pub(super) staged: bool,
}

fn hash(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}

impl Wildlife {
    pub(super) fn leave(&mut self) {
        self.mobs.clear();
        self.shots.clear();
        self.scan = 0.;
    }

    pub(super) fn retire(&mut self, index: usize, layer: Layer) {
        let mob = self.mobs.swap_remove(index);
        self.spent.push_back((self.elapsed + 120., layer, mob.home));
    }

    fn populate(&mut self, stream: &Stream, feet: IVec2, seed: i32, night: bool) {
        let center = feet.div_euclid(IVec2::splat(TILE * SITE));
        let layer = stream.layer;
        self.mobs.retain(|m| {
            ((m.home - center).abs().max_element() <= 4
                || m.pos.distance_squared(feet.as_dvec2()) <= ACTIVE * ACTIVE)
                && (night || layer != Layer::Surface || m.kind.passive())
                && tile_at(stream, m.pixel()).is_some_and(|t| m.kind.walks(t))
        });
        let salt = hash(seed as u32 ^ (layer as u32 + 1).wrapping_mul(0x9e3779b9));
        for y in -3..=3 {
            for x in -3..=3 {
                if self.mobs.len() == LIMIT || self.mobs.len() + self.spent.len() >= SITE_BUDGET {
                    return;
                }
                let home = center + IVec2::new(x, y);
                let roll = hash(salt ^ hash(home.x as u32) ^ hash(home.y as u32).rotate_left(16));
                let Some((kind, rank)) = Kind::habitat(layer, roll, night) else {
                    continue;
                };
                if self.mobs.iter().any(|m| m.home == home)
                    || self.spent.iter().any(|&(_, l, h)| l == layer && h == home)
                {
                    continue;
                }
                for i in 1..=4 {
                    let r = hash(roll.wrapping_add(i));
                    let cell = home * SITE + IVec2::new((r & 255) as i32, (r >> 24) as i32) % SITE;
                    let pixel = cell * TILE + 8;
                    let safe = if kind.passive() { 72 } else { 136 };
                    if pixel.abs().max_element() > CAMERA_LIMIT as i32
                        || (feet - pixel).length_squared() < safe * safe
                        || !stream
                            .tile(cell)
                            .is_some_and(|t| t.feature.is_none() && !water(t) && kind.walks(t))
                        || stream.near_construction(cell)
                        || self
                            .mobs
                            .iter()
                            .any(|m| m.pos.distance_squared(pixel.as_dvec2()) < 24. * 24.)
                    {
                        continue;
                    }
                    self.mobs.push(Mob::new(kind, rank, home, pixel, roll));
                    break;
                }
            }
        }
    }
}

impl Game {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn stage(&mut self, actors: &[(Kind, IVec2)]) {
        assert!(actors.len() <= LIMIT);
        self.wild.staged = true;
        self.wild.leave();
        for &(kind, pixel) in actors {
            let home = pixel.div_euclid(IVec2::splat(TILE * SITE));
            self.wild.mobs.push(Mob::new(kind, 0, home, pixel, 42));
        }
    }

    pub(super) fn simulate(
        &mut self,
        player: &mut Player,
        stream: &Stream,
        clock: &WorldClock,
        weather: &Weather,
        dt: f32,
    ) {
        let wild = &mut self.wild;
        wild.elapsed += f64::from(dt);
        while wild
            .spent
            .front()
            .is_some_and(|&(until, ..)| until <= wild.elapsed)
        {
            wild.spent.pop_front();
        }
        wild.scan -= dt;
        #[cfg(feature = "debug-tools")]
        if wild.staged {
            wild.scan = 1.;
        }
        if wild.scan <= 0. {
            wild.scan = 0.5;
            let night = !(0.25..0.75).contains(&clock.fraction);
            wild.populate(
                stream,
                player.feet.round().as_ivec2(),
                self.settings.unwrap_or_default().seed,
                night,
            );
        }
        // Emulate the same small collision and contact steps after a slow frame.
        let steps = (dt * 30.).ceil() as u32;
        for _ in 0..steps {
            let step = dt / steps as f32;
            self.projectiles(player, stream, step);
            self.behave(player, stream, weather, step);
            if self.stats.health == 0 {
                break;
            }
        }
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn population(&self) -> (usize, usize, usize) {
        let mobs = &self.wild.mobs;
        (
            mobs.len(),
            mobs.iter().filter(|m| m.pursuit > 0.).count(),
            self.wild.shots.len(),
        )
    }
}
