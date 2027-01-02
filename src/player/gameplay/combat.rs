use super::*;

pub(in crate::player) const MAX_SHOTS: usize = 32;

pub(super) struct Arrow {
    pub(super) pos: DVec2,
    pub(super) direction: DVec2,
    pub(super) remaining: f64,
    pub(super) speed: f64,
    #[cfg(feature = "debug-tools")]
    pub(super) test: bool,
    damage: u8,
    friendly: bool,
    pub(super) boss: bool,
}

impl Arrow {
    // h(t) = 6 + 18t - 24t². Crosses the ground at one second.
    pub(super) fn height(&self) -> f64 {
        let t = 1. - self.remaining;
        6. + t * (18. - 24. * t)
    }

    pub(super) fn speed(damage: u8, friendly: bool) -> f64 {
        if friendly {
            144. + 8. * f64::from(damage.min(8))
        } else {
            136.
        }
    }

    pub(super) fn new(pos: DVec2, direction: DVec2, damage: u8, friendly: bool) -> Self {
        Self {
            pos,
            direction: direction.normalize_or_zero(),
            damage,
            friendly,
            boss: false,
            remaining: 1.,
            speed: Self::speed(damage, friendly),
            #[cfg(feature = "debug-tools")]
            test: false,
        }
    }
}

// Check both sides of a diagonal tile crossing so shots cannot cut sealed corners.
pub(super) fn clear(stream: &Stream, start: DVec2, end: DVec2) -> bool {
    let mut prev = start.round().as_ivec2().div_euclid(IVec2::splat(TILE));
    let steps = (start.distance(end) / 4.).ceil() as i32;
    let open = |cell| stream.tile(cell).is_some_and(passable);
    for i in 1..=steps {
        let p = start.lerp(end, f64::from(i) / f64::from(steps));
        let cell = p.round().as_ivec2().div_euclid(IVec2::splat(TILE));
        if cell != prev {
            if !open(cell)
                || (prev.x != cell.x
                    && prev.y != cell.y
                    && (!open(IVec2::new(prev.x, cell.y)) || !open(IVec2::new(cell.x, prev.y))))
            {
                return false;
            }
            prev = cell;
        }
    }
    true
}

impl Game {
    pub(super) fn explode(
        &mut self,
        player: &mut Player,
        stream: &mut Stream,
        pos: IVec2,
        damage: u8,
    ) {
        self.sound(crate::audio::Sound::Explode, Some(pos));
        let origin = pos.as_dvec2();
        self.fx.blast = Some((pos, 0.22));
        self.fx.burst(pos, [255, 161, 54], 23);
        if player.feet.distance(origin) <= 43. && clear(stream, origin, player.feet) {
            self.incoming(player, stream, damage, player.feet - origin);
        }
        for i in (0..self.wild.mobs.len()).rev() {
            let target = self.wild.mobs[i].pos;
            if origin.distance(target) <= 36. && clear(stream, origin, target) {
                self.hit(i, stream, damage, (target - origin).normalize_or_zero());
            }
        }
        // Decide against the intact scene: destroying a wall must not expose its far side.
        let center = pos.div_euclid(IVec2::splat(TILE));
        let mut debris = Vec::new();
        for y in -2..=2 {
            for x in -2..=2 {
                let cell = center + IVec2::new(x, y);
                let Some(tile) = stream.tile(cell) else {
                    continue;
                };
                let p = cell * TILE + 8;
                let distance = origin.distance(p.as_dvec2());
                if distance > 34. {
                    continue;
                }
                let salvage = match tile.structure() {
                    Some(
                        kind @ (Structure::Fence
                        | Structure::Door
                        | Structure::OpenDoor
                        | Structure::Torch),
                    ) => Some(Item::recovered(kind)),
                    Some(kind @ (Structure::Floor | Structure::Wall)) if distance <= 22. => {
                        Some(Item::recovered(kind))
                    }
                    None if tile.plant().is_some()
                        || (stream.layer == Layer::Surface && self.farm.plot(cell).is_some()) =>
                    {
                        None
                    }
                    _ => continue,
                };
                // Stop the visibility ray just before the impact face.
                let delta = p.as_dvec2() - origin;
                let end = p.as_dvec2() - delta * (9. / delta.abs().max_element().max(9.));
                if clear(stream, origin, end) {
                    debris.push((cell, salvage));
                }
            }
        }
        for (cell, salvage) in debris {
            let p = cell * TILE + 8;
            if let Some(item) = salvage {
                if self.drops.len() >= MAX_DROPS {
                    continue;
                }
                stream.build(cell, None);
                self.drops.push(Drop {
                    stack: Stack::new(item, 1),
                    pos: p,
                    age: 0.,
                    manual: false,
                });
            } else if !self.farm.remove(stream, cell) && !stream.harvest(cell) {
                continue;
            }
            if self.target.is_some_and(|t| t.cell == cell) {
                self.target = None;
                self.hits = 0;
            }
            self.fx.burst(p, [187, 138, 85], 4);
        }
    }

    pub(super) fn incoming(
        &mut self,
        player: &mut Player,
        stream: &Stream,
        damage: u8,
        delta: DVec2,
    ) {
        if self.stats.injury > 0. || self.grace > 0. || self.stats.health == 0 {
            return;
        }
        let mut amount = damage;
        if let Some(armor) = &mut self.armor {
            amount = damage.saturating_sub(armor.item.power()).max(1);
            armor.uses -= 1;
            if armor.uses == 0 {
                self.broken = Some((armor.item, 1.6));
                self.armor = None;
            }
        }
        self.stats.health = self.stats.health.saturating_sub(amount);
        self.sound(crate::audio::Sound::PlayerHurt, None);
        self.stats.injury = 1.2;
        self.stats.recovery = 0.;
        slide(&mut player.feet, delta.normalize_or_zero() * 9., |p| {
            fits(stream, p) == Some(true)
        });
        player.swimming = tile_at(stream, player.feet.round().as_ivec2()).is_some_and(water);
        self.fx
            .burst(player.feet.round().as_ivec2(), [242, 83, 72], 6);
    }

    fn hit(&mut self, index: usize, stream: &Stream, damage: u8, direction: DVec2) -> bool {
        let mob = &mut self.wild.mobs[index];
        let pos = mob.pixel();
        let dealt = damage.min(mob.hp);
        if mob.hurt > 0. {
            return false;
        }
        if damage >= mob.hp {
            let loot = mob.loot();
            #[cfg(feature = "debug-tools")]
            let loot = if mob.test { [None; 2] } else { loot };
            if self.drops.len() + loot.iter().flatten().count() > MAX_DROPS {
                self.say("COLLECT DROPS FIRST");
                return false;
            }
            self.wild.retire(index, stream.layer);
            for (i, stack) in loot.into_iter().flatten().enumerate() {
                // Spread paired drops across the footprint, keeping both on walkable ground.
                let offset = if loot[1].is_some() {
                    i as i32 * 6 - 3
                } else {
                    0
                };
                self.drops.push(Drop {
                    stack,
                    pos: pos + IVec2::X * offset,
                    age: 0.,
                    manual: false,
                });
            }
            self.fx.burst(pos, [255, 223, 156], 13);
        } else {
            if let Some(p) = mob.hit(stream, damage, direction) {
                self.fx.splash(p, true);
            }
            self.fx.burst(pos, [247, 112, 92], 5);
        }
        self.fx.damage(pos, dealt);
        self.sound(crate::audio::Sound::MonsterHurt, Some(pos));
        true
    }

    fn aimed(&self, stream: &Stream, player: &Player, range: f64) -> Option<usize> {
        let aim = player.facing.as_dvec2();
        self.wild
            .mobs
            .iter()
            .enumerate()
            .filter_map(|(index, mob)| {
                let delta = mob.pos - player.feet;
                let ahead = delta.dot(aim);
                let distance = delta.length_squared();
                (distance <= range * range
                    && ahead >= -3.
                    && delta.perp_dot(aim).abs() <= 8. + ahead * 0.25
                    && clear(stream, player.feet, mob.pos))
                .then_some((index, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    fn aimed_boss(
        &self,
        player: &Player,
        stream: &Stream,
        range: f64,
        cone: f64,
    ) -> Option<bosses::Encounter> {
        self.encounter.filter(|boss| {
            let delta = boss.pos - player.feet;
            let distance = delta.length();
            distance <= range
                && (distance < 8. || delta.dot(player.facing.as_dvec2()) >= distance * cone)
                && clear(stream, player.feet, boss.pos)
        })
    }

    pub(super) fn melee_target(&self, player: &Player, stream: &Stream) -> bool {
        self.aimed(stream, player, 19.).is_some()
            || self.aimed_boss(player, stream, 20., 0.35).is_some()
    }

    pub(super) fn attack(&mut self, player: &Player, stream: &mut Stream, pressed: bool) {
        let held = self.bag.held().filter(|s| s.item.tool()).map(|s| s.item);
        let ranged = held.is_some_and(Item::bow);
        let sword = held.is_some_and(Item::sword);
        let target = if ranged {
            None
        } else {
            self.aimed(stream, player, if sword { 25. } else { 19. })
        };
        let boss = self.aimed_boss(
            player,
            stream,
            if ranged {
                160.
            } else if sword {
                26.
            } else {
                20.
            },
            if ranged { 0.72 } else { 0.35 },
        );
        if !sword && !ranged && target.is_none() && boss.is_none() {
            if self.target.is_some() {
                return self.strike(stream);
            }
            if !pressed {
                return;
            }
        }
        let cost = if ranged { 12. } else { 8. };
        if self.stats.exhausted || self.stats.stamina < cost {
            return self.say("REST");
        }
        let mut direction = player.facing.as_dvec2();
        let mut wear = false;
        let damage = held.map_or(1, |item| {
            if sword || ranged {
                item.power()
            } else {
                item.power() + 1
            }
        });
        if ranged {
            if self.wild.shots.len() >= MAX_SHOTS {
                return;
            }
            let Some(slot) = self
                .bag
                .slots
                .iter_mut()
                .find(|s| s.is_some_and(|s| s.item == Item::Arrow))
            else {
                return self.say("NEED ARROWS");
            };
            let stack = slot.as_mut().unwrap();
            stack.count -= 1;
            if stack.count == 0 {
                *slot = None;
            }
            if let Some(boss) = boss {
                direction = (boss.pos - player.feet)
                    .try_normalize()
                    .unwrap_or(direction);
            } else if let Some(index) = self.aimed(stream, player, Arrow::speed(damage, true)) {
                direction = self.wild.mobs[index].pos - player.feet;
            }
            self.wild
                .shots
                .push(Arrow::new(player.feet, direction, damage, true));
            wear = true;
        } else if boss.is_some() {
            self.hit_boss(damage);
            wear = held.is_some();
        } else if let Some(index) = target {
            if !self.hit(index, stream, damage, direction) {
                return;
            }
            wear = held.is_some();
        }
        if wear {
            self.wear();
        }
        self.stats.spend(cost);
        self.cooldown = if ranged {
            0.52
        } else if sword {
            0.32
        } else {
            0.39
        };
        self.hits = 0;
        self.fx.swing(Self::facing(player), held, player.facing);
    }

    pub(super) fn projectiles(&mut self, player: &mut Player, stream: &Stream, dt: f32) {
        'flight: for i in (0..self.wild.shots.len()).rev() {
            let shot = &mut self.wild.shots[i];
            let duration = f64::from(dt).min(shot.remaining);
            let travel = duration * shot.speed;
            shot.remaining -= duration;
            let steps = (travel / 2.).ceil() as i32;
            for _ in 0..steps {
                let next = shot.pos + shot.direction * travel / f64::from(steps);
                if !clear(stream, shot.pos, next)
                    || !tile_at(stream, next.round().as_ivec2()).is_some_and(passable)
                {
                    self.fx
                        .burst(shot.pos.round().as_ivec2(), [199, 184, 149], 3);
                    self.wild.shots.swap_remove(i);
                    continue 'flight;
                }
                shot.pos = next;
                if shot.friendly {
                    if self.encounter.is_some_and(|b| {
                        b.pos.distance_squared(next) <= 81. && clear(stream, next, b.pos)
                    }) {
                        let damage = shot.damage;
                        self.wild.shots.swap_remove(i);
                        self.hit_boss(damage);
                        if self.encounter.is_none() {
                            return;
                        }
                        continue 'flight;
                    }
                    if let Some(target) = self.wild.mobs.iter().position(|m| {
                        m.pos.distance_squared(next) <= 36. && clear(stream, next, m.pos)
                    }) {
                        let (damage, dir) = (shot.damage, shot.direction);
                        self.wild.shots.swap_remove(i);
                        self.hit(target, stream, damage, dir);
                        continue 'flight;
                    }
                } else if player.feet.distance_squared(next) <= 36.
                    && clear(stream, next, player.feet)
                {
                    let (damage, dir) = (shot.damage, shot.direction);
                    self.wild.shots.swap_remove(i);
                    self.incoming(player, stream, damage, dir);
                    if self.stats.health == 0 {
                        return;
                    }
                    continue 'flight;
                }
            }
            if shot.remaining <= 0. {
                let p = shot.pos.round().as_ivec2();
                if tile_at(stream, p).is_some_and(water) {
                    self.fx.splash(p, true);
                } else {
                    self.fx.burst(p, [196, 171, 132], 3);
                }
                self.wild.shots.swap_remove(i);
            }
        }
    }
}
