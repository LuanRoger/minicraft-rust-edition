use super::*;
use combat::{MAX_SHOTS, clear};

// A short detour to the player's tile. Search only when direct steering fails.
fn detour(stream: &Stream, mob: &Mob, target: DVec2) -> Option<DVec2> {
    const R: i32 = 8;
    const WIDTH: i32 = R * 2 + 1;
    const N: usize = (WIDTH * WIDTH) as usize;
    let cell = mob.pixel().div_euclid(IVec2::splat(TILE));
    let goal = target.round().as_ivec2().div_euclid(IVec2::splat(TILE)) - cell;
    if goal.abs().max_element() > R {
        return None;
    }
    let index = |p: IVec2| ((p.y + R) * WIDTH + p.x + R) as usize;
    let mut visited = [false; N];
    let mut queue = [(IVec2::ZERO, IVec2::ZERO); N];
    visited[index(IVec2::ZERO)] = true;
    let mut len = 1;
    for head in 0..N {
        if head == len {
            break;
        }
        let (here, first) = queue[head];
        if here == goal {
            let center = (cell * TILE + 8).as_dvec2();
            let mut delta = center + (first * TILE).as_dvec2() - mob.pos;
            // Center on the open lane before turning through a one-tile door.
            if first.x != 0 && delta.y.abs() > 4. {
                delta.x = 0.;
            }
            if first.y != 0 && delta.x.abs() > 4. {
                delta.y = 0.;
            }
            return Some(delta.normalize_or_zero());
        }
        for axis in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            let next = here + axis;
            if next.abs().max_element() > R || visited[index(next)] {
                continue;
            }
            visited[index(next)] = true;
            if stream.tile(cell + next).is_some_and(|t| mob.kind.walks(t)) {
                queue[len] = (next, if head == 0 { next } else { first });
                len += 1;
            }
        }
    }
    None
}

impl Mob {
    fn decide(&mut self, stream: &Stream, feet: DVec2, threat: Option<DVec2>, visible: bool) {
        let delta = feet - self.pos;
        let distance = delta.length();
        let toward = delta.normalize_or_zero();
        self.think = 0.18;
        if self.kind.passive() {
            if self.pursuit > 0. || threat.is_some() {
                self.direction = (self.pos - threat.unwrap_or(feet)).normalize_or_zero();
                return;
            }
            if !self.wet && (self.direction != DVec2::ZERO || self.roll.is_multiple_of(4)) {
                self.roll = hash(self.roll.wrapping_add(1));
                self.direction = DVec2::ZERO;
                self.think = 2. + (self.roll % 64) as f32 * 0.1;
                return;
            }
        } else {
            if visible && distance < 158. {
                if self.pursuit <= 0. {
                    self.attack = self.attack.max(0.55);
                }
                self.pursuit = 2.2;
            }
            if self.pursuit > 0. && distance < 200. {
                if !visible || !self.kind.walks_ahead(stream, self.pos, toward) {
                    if let Some(dir) = detour(stream, self, feet) {
                        self.direction = dir;
                        return;
                    }
                } else {
                    self.direction = match self.kind {
                        Kind::Skeleton if distance < 52. => -toward,
                        Kind::Skeleton if distance < 108. => DVec2::ZERO,
                        _ if distance <= 10. => DVec2::ZERO,
                        _ => toward,
                    };
                    self.face(toward);
                    return;
                }
            }
        }
        self.roll = hash(self.roll.wrapping_add(1));
        self.think = 0.55 + (self.roll % 64) as f32 * 0.012;
        // Keep the recruitment site stable even after the animal is led home.
        let home = if self.care.id == 0 {
            (self.home * SITE + SITE / 2) * TILE
        } else {
            self.care.anchor
        }
        .as_dvec2();
        self.direction = if self.wet && self.kind.passive() {
            (self.shore.as_dvec2() - self.pos).normalize_or_zero()
        } else if !self.kind.passive() && distance < ACTIVE && self.roll.is_multiple_of(5) {
            // Occasional approaches from beyond sight; still require line of sight to attack.
            toward
        } else if self.pos.distance(home) > 82. {
            (home - self.pos).normalize_or_zero()
        } else if self.roll & 3 == 0 {
            DVec2::ZERO
        } else {
            DVec2::from_angle(f64::from(self.roll >> 16) * 0.001)
        };
    }

    fn face(&mut self, d: DVec2) {
        if self.kind == Kind::Slime {
            if d.x.abs() > 0.001 {
                self.facing = IVec2::X * d.x.signum() as i32;
            }
            return;
        }
        if d != DVec2::ZERO {
            self.facing = if d.x.abs() > d.y.abs() {
                IVec2::X * d.x.signum() as i32
            } else {
                IVec2::Y * d.y.signum() as i32
            };
        }
    }

    fn walk(&mut self, stream: &Stream, dt: f32, weather: &Weather, fx: &mut Effects) {
        use Kind::*;
        let speed = match self.kind {
            Slime if self.wet => 38.,
            Slime if self.hop >= 0.34 => 0.,
            Slime => 59.,
            Snake => 52.,
            Knight => 34.,
            Creeper => 36.,
            Zombie | Skeleton => 28.,
            _ if self.pursuit > 0. => 58.,
            _ => 18.,
        };
        let start = self.pos;
        let delta = self.direction * speed * f64::from(dt) * if self.wet { 0.6 } else { 1. };
        self.shift(stream, delta);
        if self.pos == start {
            self.stride = 0.;
            if delta != DVec2::ZERO {
                self.direction = self.direction.perp() * if self.roll & 1 == 0 { 1. } else { -1. };
                self.think = 0.24;
            }
            return;
        }
        if self.kind != Skeleton || self.pursuit <= 0. {
            self.face(self.pos - start);
        }
        self.stride += self.pos.distance(start);
        if self.stride >= 16. {
            self.stride -= 16.;
            if let Some(tile) = tile_at(stream, self.pixel()) {
                fx.track(self.pixel(), tile, weather);
            }
        }
    }
}

impl Kind {
    fn walks_ahead(self, stream: &Stream, pos: DVec2, dir: DVec2) -> bool {
        fits_where(stream, pos + dir * 6., |tile| self.walks(tile)) == Some(true)
    }
}

impl Game {
    pub(in crate::player::gameplay) fn behave(
        &mut self,
        player: &mut Player,
        stream: &mut Stream,
        weather: &Weather,
        dt: f32,
    ) {
        use Kind::*;
        let held = self.bag.held().map(|s| s.item);
        for index in (0..self.wild.mobs.len()).rev() {
            let mob = &self.wild.mobs[index];
            let delta = player.feet - mob.pos;
            if !self.wild.view.active(mob, player.feet) {
                let mob = &mut self.wild.mobs[index];
                mob.pursuit = 0.;
                mob.fuse = 0.;
                mob.think = 0.;
                mob.hurt = 0.;
                continue;
            }
            let distance = delta.length();
            let deciding = mob.think <= dt;
            // Long rests can be interrupted without polling every pair on every frame.
            let check_threat =
                deciding || (mob.think * 4.) as u32 != ((mob.think - dt) * 4.) as u32;
            let threat = if mob.kind.passive() && check_threat {
                self.wild
                    .mobs
                    .iter()
                    .find(|other| {
                        !other.kind.passive()
                            && other.pos.distance_squared(mob.pos) < 48. * 48.
                            && clear(stream, mob.pos, other.pos)
                    })
                    .map(|other| other.pos)
            } else {
                None
            };
            let (before, current) = self.wild.mobs.split_at_mut(index);
            let (mob, after) = current.split_first_mut().unwrap();
            mob.think -= dt;
            mob.attack -= dt;
            mob.pursuit -= dt;
            mob.hurt -= dt;
            if mob.kind == Slime {
                mob.hop = (mob.hop + dt) % 0.85;
            }
            if mob.hurt > 0. {
                continue;
            }
            let ready = mob.attack <= 0. && mob.pursuit > 0. && !mob.kind.passive();
            let visible = !mob.kind.passive()
                && distance < 170.
                && (deciding
                    || (ready && (mob.kind == Skeleton || distance < 18.))
                    || mob.fuse > 0.)
                && clear(stream, mob.pos, player.feet);
            if check_threat
                && mob.kind.likes(held)
                && distance < 108.
                && threat.is_none()
                && mob.pursuit <= 0.
                && !mob.wet
            {
                mob.direction = if distance < 17. {
                    DVec2::ZERO
                } else if clear(stream, mob.pos, player.feet) {
                    delta.normalize_or_zero()
                } else {
                    detour(stream, mob, player.feet).unwrap_or_default()
                };
                mob.think = 0.2;
            } else if deciding || threat.is_some() {
                mob.decide(stream, player.feet, threat, visible);
            }
            let damage = 2 + mob.rank + u8::from(mob.kind == Knight);
            if mob.fuse > 0. {
                mob.fuse -= dt;
                if distance > 43. || !visible {
                    mob.fuse = 0.;
                    mob.attack = 1.;
                } else if mob.fuse <= 0. {
                    let pos = mob.pixel();
                    self.wild.retire(index, stream.layer);
                    self.explode(player, stream, pos, damage + 2);
                    // Collateral kills invalidate indices in this tick's traversal.
                    return;
                }
                continue;
            }
            if ready && visible {
                match mob.kind {
                    Creeper if distance < 18. => {
                        mob.fuse = 0.95;
                        let position = mob.pixel();
                        self.sound(crate::audio::Sound::Fuse, Some(position));
                        continue;
                    }
                    Skeleton if distance < 136. && self.wild.shots.len() < MAX_SHOTS => {
                        mob.attack = 1.85;
                        self.wild
                            .shots
                            .push(Arrow::new(mob.pos, delta, damage, false));
                        #[cfg(feature = "debug-tools")]
                        {
                            self.wild.shots.last_mut().unwrap().test = mob.test;
                        }
                    }
                    _ if distance < 15. && mob.kind != Creeper => {
                        mob.attack = if mob.kind == Snake { 0.82 } else { 1.4 };
                        self.incoming(player, stream, damage, delta);
                        continue;
                    }
                    _ => (),
                }
            }
            if mob.direction == DVec2::ZERO {
                mob.stride = 0.;
                continue;
            }
            let start = mob.pos;
            mob.walk(stream, dt, weather, &mut self.fx);
            // Soft spacing keeps groups readable without blocking a player's escape.
            if start != mob.pos {
                for other in before.iter().chain(after.iter()) {
                    let gap = mob.pos - other.pos;
                    if gap.length_squared() < 9. * 9. && gap.dot(mob.pos - start) < 0. {
                        mob.pos = start;
                        mob.direction = mob.direction.perp();
                        mob.think = 0.22;
                        break;
                    }
                }
            }
            if let Some(p) = mob.update_water(stream, start.round().as_ivec2()) {
                self.fx.splash(p, true);
            }
        }
    }
}
