use super::*;

pub(super) const MAX_SHOTS: usize = 32;

pub(super) struct Arrow {
    pub(super) pos: DVec2,
    pub(super) direction: DVec2,
    remaining: f64,
    damage: u8,
    friendly: bool,
}

impl Arrow {
    pub(super) fn new(pos: DVec2, direction: DVec2, damage: u8, friendly: bool) -> Self {
        Self {
            pos,
            direction: direction.normalize_or_zero(),
            damage,
            friendly,
            remaining: if friendly { 256. } else { 192. },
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
                self.armor = None;
                self.say("ARMOR BROKE");
            }
        }
        self.stats.health = self.stats.health.saturating_sub(amount);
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
        if mob.hurt > 0. {
            return false;
        }
        if damage >= mob.hp {
            let loot = mob.loot();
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
            mob.hit(stream, damage, direction);
            self.fx.burst(pos, [247, 112, 92], 5);
        }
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

    pub(super) fn attack(&mut self, player: &Player, stream: &mut Stream, pressed: bool) {
        let held = self.bag.held().filter(|s| s.item.tool()).map(|s| s.item);
        let ranged = held.is_some_and(Item::bow);
        let sword = held.is_some_and(Item::sword);
        let target = if ranged {
            None
        } else {
            self.aimed(stream, player, if sword { 25. } else { 19. })
        };
        if !sword && !ranged && target.is_none() {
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
            if let Some(index) = self.aimed(stream, player, 224.) {
                direction = self.wild.mobs[index].pos - player.feet;
            }
            self.wild.shots.push(Arrow::new(
                player.feet,
                direction,
                held.unwrap().power(),
                true,
            ));
            wear = true;
        } else if let Some(index) = target {
            let damage = held.map_or(1, |item| {
                if sword {
                    item.power()
                } else {
                    item.power() + 1
                }
            });
            if !self.hit(index, stream, damage, direction) {
                return;
            }
            wear = held.is_some();
        }
        if wear {
            self.bag.slots[self.bag.selected].as_mut().unwrap().uses -= 1;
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
        if held.is_none() {
            self.fx.burst(
                player.feet.round().as_ivec2() + player.facing * 9 + IVec2::Y * 4,
                [255, 216, 168],
                2,
            );
        }
        self.fx.swing(Self::facing(player), held);
    }

    pub(super) fn projectiles(&mut self, player: &mut Player, stream: &Stream, dt: f32) {
        for i in (0..self.wild.shots.len()).rev() {
            let shot = &mut self.wild.shots[i];
            let travel =
                (f64::from(dt) * if shot.friendly { 192. } else { 108. }).min(shot.remaining);
            shot.remaining -= travel;
            let steps = (travel / 2.).ceil() as i32;
            for _ in 0..steps {
                let next = shot.pos + shot.direction * travel / f64::from(steps);
                if !clear(stream, shot.pos, next)
                    || !tile_at(stream, next.round().as_ivec2()).is_some_and(passable)
                {
                    self.fx
                        .burst(shot.pos.round().as_ivec2(), [199, 184, 149], 3);
                    shot.remaining = 0.;
                    break;
                }
                shot.pos = next;
                if shot.friendly {
                    if let Some(target) = self.wild.mobs.iter().position(|m| {
                        m.pos.distance_squared(next) <= 36. && clear(stream, next, m.pos)
                    }) {
                        let (damage, dir) = (shot.damage, shot.direction);
                        shot.remaining = 0.;
                        self.hit(target, stream, damage, dir);
                        break;
                    }
                } else if player.feet.distance_squared(next) <= 36.
                    && clear(stream, next, player.feet)
                {
                    let (damage, dir) = (shot.damage, shot.direction);
                    shot.remaining = 0.;
                    self.incoming(player, stream, damage, dir);
                    break;
                }
            }
            if self.wild.shots[i].remaining <= 0. {
                self.wild.shots.swap_remove(i);
            }
        }
    }
}
