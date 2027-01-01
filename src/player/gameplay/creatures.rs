//! A site's identity stays put when its occupant crosses a chunk boundary.
use super::*;
use crate::save::{AnimalSave, CareSave, LivestockSave};
use combat::Arrow;
use husbandry::Care;
use std::collections::VecDeque;

mod husbandry;
#[cfg(feature = "debug-tools")]
pub(crate) mod inspector;
mod movement;
mod population;
pub(super) use population::view;
#[cfg(test)]
mod tests;

pub(crate) const LIMIT: usize = 48;
const SITE: i32 = 6;
pub(crate) const ACTOR_LIMIT: usize = LIMIT + 1; // One Sky boss alongside ordinary creatures.
pub(super) const ACTIVE: f64 = 288.;
const SITE_BUDGET: usize = 512;

#[derive(Component)]
pub(crate) struct Actor;

pub(super) fn draw(
    game: Res<Game>,
    stream: Res<Stream>,
    mut pool: Query<(&mut Transform, &mut MeshTag, &mut Visibility), With<Actor>>,
) {
    let mut poses = pool.iter_mut();
    if game.enabled {
        for mob in &game.wild.mobs {
            let Some((mut transform, mut tag, mut visible)) = poses.next() else {
                break;
            };
            let p = mob.pixel() - stream.origin_pixels();
            let young = mob.care.adult > game.farm.now;
            transform.scale = Vec3::splat(if young { 0.75 } else { 1. });
            let y = if mob.wet {
                3
            } else if young {
                4
            } else {
                6
            };
            transform.translation = (p + IVec2::Y * y)
                .as_vec2()
                .extend(2. - p.y as f32 * 0.0001);
            tag.value = mob.frame();
            transform.rotation = Quat::IDENTITY;
            *visible = Visibility::Inherited;
        }
        if let Some(boss) = game.encounter
            && let Some((mut transform, mut tag, mut visible)) = poses.next()
        {
            *visible = Visibility::Inherited;
            let p = boss.pixel() - stream.origin_pixels();
            transform.translation = (p + IVec2::Y * (6 + boss.lift())).as_vec2().extend(3.);
            transform.scale = Vec3::ONE;
            transform.rotation = Quat::IDENTITY;
            tag.value = boss.frame();
        }
        for shot in &game.wild.shots {
            let Some((mut transform, mut tag, mut visible)) = poses.next() else {
                break;
            };
            let height = shot.height().round() as i32;
            transform.scale = Vec3::ONE;
            let p = shot.pos.round().as_ivec2() - stream.origin_pixels();
            let angle = shot.direction.to_angle() as f32 / std::f32::consts::FRAC_PI_4;
            transform.rotation = Quat::from_rotation_z(angle.round() * std::f32::consts::FRAC_PI_4);
            transform.translation = (p + IVec2::Y * height).as_vec2().extend(5.);
            tag.value = ((art::MOB_ROWS as u32 + 1) << 6) | 8 | ((height as u32) << 12);
            *visible = Visibility::Inherited;
        }
    }
    for (_, _, mut visibility) in poses {
        *visibility = Visibility::Hidden;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
            Layer::Sky => (&[Slime, Slime, Skeleton], 3),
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
            && !matches!(tile.terrain, Terrain::Lava | Terrain::Void)
            && !(tile.terrain == Terrain::DeepWater && matches!(self, Self::Knight | Self::Creeper))
    }
}

pub(super) struct Mob {
    care: husbandry::Care,
    pub(super) pos: DVec2,
    pub(super) kind: Kind,
    pub(super) hp: u8,
    rank: u8,
    home: IVec2,
    roll: u32,
    direction: DVec2,
    facing: IVec2,
    shore: IVec2,
    wet: bool,
    hop: f32,
    #[cfg(feature = "debug-tools")]
    pub(super) test: bool,
    #[cfg(feature = "debug-tools")]
    inspected: bool,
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
            Slime => u32::from(self.hop < 0.34 && !self.wet && self.direction != DVec2::ZERO),
            Creeper => u32::from(step),
            _ if self.facing.x != 0 => 2 + u32::from(step),
            _ => u32::from(self.facing.y > 0),
        };
        let flip = match self.kind {
            Slime => self.facing.x > 0,
            _ => self.facing.x < 0 || (self.facing.x == 0 && step),
        };
        let flash = self.hurt > 0. || self.fuse > 0. && self.fuse % 0.2 < 0.1;
        ((row + 1) << 6)
            | column
            | (u32::from(self.wet) << 2)
            | (u32::from(flip) << 4)
            | (u32::from(flash) << 5)
    }

    pub(super) fn new(kind: Kind, rank: u8, home: IVec2, pixel: IVec2, roll: u32) -> Self {
        use Kind::*;
        let health = match kind {
            Pig | Sheep | Snake | Creeper => 6,
            Cow => 8,
            Slime => 4,
            Skeleton => 7,
            Zombie => 9,
            Knight => 13,
        };
        Self {
            care: default(),
            kind,
            rank,
            home,
            roll,
            pos: pixel.as_dvec2(),
            hp: health + rank * 3,
            direction: DVec2::ZERO,
            facing: IVec2::NEG_Y,
            shore: pixel,
            wet: false,
            hop: (roll % 85) as f32 / 100.,
            #[cfg(feature = "debug-tools")]
            test: false,
            #[cfg(feature = "debug-tools")]
            inspected: false,
            stride: 0.,
            think: if kind.passive() {
                (roll % 45) as f32 * 0.1
            } else {
                (roll % 20) as f32 * 0.01
            },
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
            Zombie => (Cloth, 1, self.roll.is_multiple_of(5).then_some(Arrow)),
            Skeleton => (Item::Arrow, 4 + self.rank, None),
            Creeper => (Torch, 2 + self.rank, None),
            Snake => (Scale, 1, None),
            Knight => (Item::Arrow, 6, self.roll.is_multiple_of(4).then_some(Scale)),
        };
        [
            Some(Stack::new(item, count)),
            extra.map(|item| Stack::new(item, 1)),
        ]
    }

    pub(super) fn hit(&mut self, stream: &Stream, damage: u8, impulse: DVec2) -> Option<IVec2> {
        self.hp = self.hp.saturating_sub(damage);
        self.hurt = 0.2;
        self.pursuit = 2.;
        self.think = 0.;
        if self.hp > 0 {
            let start = self.pixel();
            self.shift(
                stream,
                impulse * if self.kind == Kind::Knight { 3. } else { 8. },
            );
            return self.update_water(stream, start);
        }
        None
    }

    fn shift(&mut self, stream: &Stream, delta: DVec2) {
        slide(&mut self.pos, delta, |p| {
            fits_where(stream, p, |tile| self.kind.walks(tile)) == Some(true)
        });
    }

    fn update_water(&mut self, stream: &Stream, start: IVec2) -> Option<IVec2> {
        let end = self.pixel();
        if start == end {
            return None;
        }
        let wet = tile_at(stream, end).is_some_and(water);
        if self.wet == wet {
            return None;
        }
        self.wet = wet;
        if wet {
            self.shore = start;
        }
        Some(if wet { end } else { start })
    }
}

#[derive(Default)]
pub(super) struct Wildlife {
    pub(super) herd: Vec<(Layer, Mob)>,
    next_id: u64,
    pub(super) mobs: Vec<Mob>,
    pub(super) shots: Vec<Arrow>,
    sleeping: VecDeque<(Layer, Mob)>,
    spent: VecDeque<(f64, Layer, IVec2)>,
    elapsed: f64,
    pub(super) scan: f32,
    next: [f64; 2],
    initialized: bool,
    last_scan: IVec2,
    view: population::View,
    budgets: [usize; 2],
    #[cfg(feature = "debug-tools")]
    controls: inspector::Controls,
    #[cfg(feature = "debug-tools")]
    pub(super) staged: bool,
}

fn animal_save(layer: Layer, mob: &Mob) -> AnimalSave {
    AnimalSave {
        layer,
        kind: mob.kind,
        pos: mob.pos.to_array(),
        hp: mob.hp,
        rank: mob.rank,
        home: mob.home.to_array(),
        roll: mob.roll,
        care: CareSave {
            id: mob.care.id,
            anchor: mob.care.anchor.to_array(),
            fed_until: mob.care.fed_until,
            ready: mob.care.ready,
            adult: mob.care.adult,
            fleece: mob.care.fleece,
        },
    }
}

fn hash(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}

impl Wildlife {
    pub(super) fn save_state(&self, layer: Layer) -> LivestockSave {
        let mut animals: Vec<AnimalSave> = self
            .herd
            .iter()
            .filter(|(_, mob)| mob.care.id != 0)
            .map(|&(home_layer, ref mob)| animal_save(home_layer, mob))
            .collect();
        animals.extend(
            self.mobs
                .iter()
                .filter(|mob| mob.care.id != 0)
                .map(|mob| animal_save(layer, mob)),
        );
        animals.sort_by_key(|animal| (animal.layer as u8, animal.care.id));
        LivestockSave {
            next_id: self.next_id,
            elapsed: self.elapsed,
            animals,
        }
    }

    pub(super) fn restore_state(&mut self, save: &LivestockSave) {
        *self = Self::default();
        self.elapsed = save.elapsed;
        self.next_id = save.next_id;
        for animal in &save.animals {
            let pos = DVec2::from_array(animal.pos);
            let home = IVec2::from_array(animal.home);
            let mut mob = Mob::new(
                animal.kind,
                animal.rank,
                home,
                pos.round().as_ivec2(),
                animal.roll,
            );
            mob.pos = pos;
            mob.hp = animal.hp;
            mob.care = Care {
                id: animal.care.id,
                anchor: IVec2::from_array(animal.care.anchor),
                fed_until: animal.care.fed_until,
                ready: animal.care.ready,
                adult: animal.care.adult,
                fleece: animal.care.fleece,
            };
            self.next_id = self.next_id.max(mob.care.id);
            self.herd.push((animal.layer, mob));
        }
    }

    pub(super) fn validate_save(save: &LivestockSave) -> Result<(), String> {
        if !save.elapsed.is_finite() || save.elapsed < 0. {
            return Err("invalid wildlife elapsed time".into());
        }
        if save.animals.len() > husbandry::HERD_LIMIT {
            return Err("too many managed animals".into());
        }
        let mut ids = std::collections::HashSet::new();
        for animal in &save.animals {
            if animal.care.id == 0 || !ids.insert(animal.care.id) {
                return Err("invalid or duplicate animal id".into());
            }
            if !animal.kind.passive() {
                return Err("managed animal has hostile kind".into());
            }
            if animal.hp == 0 {
                return Err("invalid animal health".into());
            }
            if !crate::save::pixel_finite_in_bounds(animal.pos)
                || !crate::save::pixel_finite_in_bounds([
                    f64::from(animal.care.anchor[0]),
                    f64::from(animal.care.anchor[1]),
                ])
            {
                return Err("animal position outside world bounds".into());
            }
            if animal.home.iter().any(|c| c.unsigned_abs() > 12_000_000) {
                return Err("animal home outside world bounds".into());
            }
            for timer in [
                animal.care.fed_until,
                animal.care.ready,
                animal.care.adult,
                animal.care.fleece,
            ] {
                if !timer.is_finite() {
                    return Err("invalid animal timer".into());
                }
            }
        }
        Ok(())
    }

    pub(super) fn leave(&mut self, layer: Layer) {
        while let Some(mob) = self.mobs.pop() {
            self.sleep(layer, mob);
        }
        self.shots.clear();
        self.scan = 0.;
        self.next = [0.; 2];
        self.initialized = false;
    }

    pub(super) fn retire(&mut self, index: usize, layer: Layer) {
        let mob = self.mobs.swap_remove(index);
        #[cfg(feature = "debug-tools")]
        if mob.test || self.staged {
            return;
        }
        if self.spent.len() == SITE_BUDGET {
            self.spent.pop_front();
        }
        self.spent.push_back((self.elapsed + 120., layer, mob.home));
    }
}

impl Game {
    pub(crate) fn active_fuse(&self, position: IVec2) -> bool {
        self.wild
            .mobs
            .iter()
            .any(|mob| mob.kind == Kind::Creeper && mob.fuse > 0. && mob.pixel() == position)
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn pasture(&mut self, positions: &[IVec2]) {
        self.wild.controls.disable = true;
        self.wild.mobs.retain(|m| m.care.id != 0);
        for &p in positions {
            self.wild.mobs.push(Mob::new(
                Kind::Cow,
                0,
                p.div_euclid(IVec2::splat(TILE * SITE)),
                p,
                42,
            ));
        }
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn livestock(&self) -> (usize, usize) {
        (
            self.wild.mobs.iter().filter(|m| m.care.id != 0).count(),
            self.wild.herd.len(),
        )
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn stage(&mut self, actors: &[(Kind, IVec2)]) {
        assert!(actors.len() <= LIMIT);
        self.wild.staged = true;
        self.wild.mobs.clear();
        self.wild.shots.clear();
        for &(kind, pixel) in actors {
            let home = pixel.div_euclid(IVec2::splat(TILE * SITE));
            self.wild.mobs.push(Mob::new(kind, 0, home, pixel, 42));
        }
    }

    pub(super) fn simulate(
        &mut self,
        player: &mut Player,
        stream: &mut Stream,
        clock: &WorldClock,
        weather: &Weather,
        dt: f32,
    ) {
        let wild = &mut self.wild;
        #[cfg(feature = "debug-tools")]
        let start = std::time::Instant::now();
        #[cfg(feature = "debug-tools")]
        let dt = if wild.controls.paused {
            if !std::mem::take(&mut wild.controls.step) {
                return;
            }
            1. / 60.
        } else {
            dt
        };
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
            let altitude = crate::lighting::Sky::evaluate(clock).sun.direction.z;
            let darkness = ((0.08 - f64::from(altitude)) / 0.58).clamp(0., 1.);
            wild.populate(
                stream,
                player.feet.round().as_ivec2(),
                self.settings.unwrap_or_default().seed,
                darkness,
            );
        }
        // Emulate the same small collision and contact steps after a slow frame.
        let steps = (dt * 30.).ceil() as u32;
        for _ in 0..steps {
            let step = dt / steps as f32;
            if self.layer == Layer::Sky && !self.sky_defeated {
                self.boss_step(player, stream, step);
            }
            if self.stats.health == 0 {
                break;
            }
            self.projectiles(player, stream, step);
            if self.stats.health > 0 {
                self.behave(player, stream, weather, step);
            }
            if self.stats.health == 0 {
                break;
            }
        }
        #[cfg(feature = "debug-tools")]
        {
            self.wild.controls.micros = start.elapsed().as_secs_f32() * 1e6;
        }
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn simulation_us(&self) -> f32 {
        self.wild.controls.micros
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn census(&self, p: IVec2, size: UVec2) -> (usize, usize, usize, usize) {
        let mobs = &self.wild.mobs;
        let passive = mobs.iter().filter(|m| m.kind.passive()).count();
        let visible = mobs
            .iter()
            .filter(|m| (m.pixel() - p).abs().cmple((size / 2).as_ivec2()).all())
            .count();
        let resting = mobs
            .iter()
            .filter(|m| {
                m.kind.passive()
                    && m.direction == DVec2::ZERO
                    && self.wild.view.active(m, p.as_dvec2())
            })
            .count();
        (passive, mobs.len() - passive, visible, resting)
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn nearest_enemy(&self, p: IVec2) -> Option<IVec2> {
        self.wild
            .mobs
            .iter()
            .filter(|m| !m.kind.passive())
            .map(|m| m.pixel() - p)
            .min_by_key(|d| d.length_squared())
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn activity(&self, p: IVec2) -> (usize, usize, usize, usize) {
        let mobs = &self.wild.mobs;
        let active_animals = mobs
            .iter()
            .filter(|m| m.kind.passive() && self.wild.view.active(m, p.as_dvec2()))
            .count();
        let grouped = mobs
            .iter()
            .filter(|m| m.kind.passive() && mobs.iter().filter(|o| o.home == m.home).count() > 1)
            .count();
        (
            active_animals,
            grouped,
            mobs.iter().filter(|m| m.wet).count(),
            self.wild.sleeping.len(),
        )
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
