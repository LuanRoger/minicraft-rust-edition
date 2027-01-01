//! Only defeat persists for the world. The live wizard belongs to loaded Sky terrain.
use super::*;
use combat::{Arrow, clear};

pub(super) const HEALTH: u8 = 144;
const ENGAGE: f64 = 64.;

#[derive(Clone, Copy, Debug)]
pub(super) struct Encounter {
    pub pos: DVec2,
    pub hp: u8,
    pub engaged: bool,
    pub cooldown: f32,
    age: f32,
    flash: f32,
    facing: IVec2,
}

impl Encounter {
    fn spawn(feet: DVec2, stream: &Stream) -> Option<Self> {
        // Prefer a clear approach. Flight also allows crossing gaps between clouds.
        let pos = [DVec2::NEG_Y, DVec2::Y, DVec2::NEG_X, DVec2::X]
            .map(|dir| feet + dir * (ENGAGE + 8.))
            .into_iter()
            .filter(|p| {
                tile_at(stream, p.round().as_ivec2())
                    .is_some_and(|t| passable(t) || t.terrain == Terrain::Void)
            })
            .max_by_key(|&p| {
                (
                    clear(stream, feet, p),
                    clear(stream, feet, feet.lerp(p, 0.4)),
                )
            })?;
        Some(Self {
            pos,
            hp: HEALTH,
            engaged: false,
            cooldown: 1.5,
            age: 0.,
            flash: 0.,
            facing: IVec2::NEG_Y,
        })
    }

    pub fn pixel(self) -> IVec2 {
        self.pos.round().as_ivec2()
    }

    pub fn lift(self) -> i32 {
        3 + (self.age * 5.).sin().round() as i32
    }

    pub fn frame(self) -> u32 {
        let step = (self.age * 5.) as u32 & 1;
        let pose = match self.facing {
            IVec2::Y => 1 | (step << 4),
            IVec2::X => 2 + step,
            IVec2::NEG_X => (2 + step) | 16,
            _ => step << 4,
        };
        ((art::MOB_ROWS as u32) << 6) | pose | (u32::from(self.flash > 0.) << 5)
    }
}

impl Game {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn duel(&self) -> Option<(IVec2, bool, u8)> {
        self.encounter.map(|b| (b.pixel(), b.engaged, b.hp))
    }

    pub(super) fn end_encounter(&mut self) {
        self.encounter = None;
        self.wild.shots.retain(|s| !s.boss);
    }

    pub(super) fn hit_boss(&mut self, damage: u8) {
        let Some(boss) = &mut self.encounter else {
            return;
        };
        boss.engaged = true;
        let pos = boss.pixel();
        self.fx.damage(pos, damage.min(boss.hp));
        boss.hp = boss.hp.saturating_sub(damage);
        boss.flash = 0.13;
        self.fx.burst(pos, [255, 224, 156], 6);
        if boss.hp == 0 {
            self.sound(crate::audio::Sound::BossDeath, Some(pos));
            self.end_encounter();
            self.sky_defeated = true;
            self.fx.burst(pos, [144, 245, 255], 30);
            self.say("VICTORY");
        }
    }

    pub(super) fn boss_step(&mut self, player: &Player, stream: &Stream, dt: f32) {
        if self.encounter.is_none() {
            self.encounter = Encounter::spawn(player.feet, stream);
        }
        let Some(boss) = &mut self.encounter else {
            return;
        };
        let delta = player.feet - boss.pos;
        let distance = delta.length();
        if tile_at(stream, boss.pixel()).is_none() {
            self.end_encounter();
            return;
        }
        if distance > creatures::ACTIVE {
            if boss.engaged {
                boss.engaged = false;
                boss.hp = HEALTH;
                boss.cooldown = 1.5;
                self.wild.shots.retain(|s| !s.boss);
            }
            return;
        }
        boss.age += dt;
        boss.flash = (boss.flash - dt).max(0.);
        boss.facing = input::cardinal(delta.as_vec2(), boss.facing);
        if !boss.engaged && distance > ENGAGE {
            return;
        }
        boss.engaged = true;
        boss.cooldown = (boss.cooldown - dt).max(0.);
        let direction = delta.normalize_or_zero();
        let visible = clear(stream, player.feet, boss.pos);
        let in_range = visible && distance < Arrow::speed(6, false);
        if boss.cooldown <= 0. && in_range && self.wild.shots.len() < MAX_SHOTS {
            let mut shot = Arrow::new(boss.pos, direction, 6, false);
            shot.boss = true;
            self.wild.shots.push(shot);
            boss.cooldown = 1.1 + 0.9 * f32::from(boss.hp) / f32::from(HEALTH);
        }
        // Pause before firing; close to sword reach even against a stationary player.
        if !in_range || boss.cooldown > 0.35 {
            let approach = if visible {
                (distance - 17.).clamp(-12., 30.)
            } else {
                30.
            };
            let drift = direction.perp() * (f64::from(boss.age) * 2.).sin() * 14.;
            boss.pos += (direction * approach + drift) * f64::from(dt);
        }
    }
}
