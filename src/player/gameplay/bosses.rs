//! Only the milestone belongs to the world. A duel lives on one loaded flight.
use super::*;
use combat::{Arrow, clear};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Progress {
    #[default]
    Bound,
    SkyOpen,
    Dawn,
}

impl Progress {
    pub(super) fn won(self) -> bool {
        self == Self::Dawn
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Boss {
    Kilnback,
    Daykite,
}

impl Boss {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Kilnback => "KILNBACK",
            Self::Daykite => "DAYKITE",
        }
    }

    pub(super) fn health(self) -> u8 {
        match self {
            Self::Kilnback => 108,
            Self::Daykite => 144,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Seek,
    Aim(DVec2),
    Rush(DVec2),
    Quake,
    Volley(DVec2),
    Lightning(DVec2),
    Recover,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Encounter {
    pub(super) kind: Boss,
    pub(super) pos: DVec2,
    pub(super) hp: u8,
    anchor: DVec2,
    phase: Phase,
    time: f32,
    age: f32,
    flash: f32,
    turn: u32,
    // Lock the pattern when the warning starts, even across half health.
    empowered: bool,
}

const COURT: f64 = 96.;
const QUAKE: f64 = 40.;
const BOLT: f64 = 23.;

impl Encounter {
    pub(super) fn pixel(self) -> IVec2 {
        self.pos.round().as_ivec2()
    }

    fn enraged(self) -> bool {
        self.hp <= self.kind.health() / 2
    }

    pub(super) fn lift(self) -> i32 {
        if self.kind == Boss::Kilnback || self.phase == Phase::Recover {
            6
        } else {
            11 + (2. * (self.age * 6.).sin()).round() as i32
        }
    }

    pub(super) fn frame(self) -> u32 {
        let wing = (self.age * 6.) as u32 & 1;
        let pose = match self.kind {
            Boss::Kilnback => u32::from(self.phase == Phase::Recover || self.warning()),
            Boss::Daykite => {
                2 + if self.phase == Phase::Recover {
                    1
                } else {
                    wing
                }
            }
        };
        ((art::MOB_ROWS as u32) << 6) | pose | (u32::from(self.flash > 0.) << 5)
    }

    pub(super) fn warning(self) -> bool {
        matches!(
            self.phase,
            Phase::Aim(_) | Phase::Quake | Phase::Volley(_) | Phase::Lightning(_)
        )
    }

    pub(super) fn hint(self) -> &'static str {
        match self.phase {
            Phase::Seek => "KEEP MOVING",
            Phase::Aim(_) | Phase::Rush(_) => "CHARGE  SIDESTEP",
            Phase::Quake => "QUAKE  BACK AWAY",
            Phase::Volley(_) => "VOLLEY  FIND THE GAP",
            Phase::Lightning(_) => "LIGHTNING  LEAVE RING",
            Phase::Recover => "EXPOSED  STRIKE",
        }
    }

    fn enter(&mut self, phase: Phase, seconds: f32) {
        self.phase = phase;
        self.time = seconds;
    }

    fn rays(self, toward: DVec2) -> impl Iterator<Item = DVec2> {
        let sides = if self.empowered { 3 } else { 2 };
        (-sides..=sides).map(move |i| DVec2::from_angle(f64::from(i) * 0.42).rotate(toward))
    }

    fn bolts(self, target: DVec2) -> impl Iterator<Item = DVec2> {
        let offset = if self.turn % 4 == 1 {
            DVec2::X
        } else {
            DVec2::Y
        } * 48.;
        [target, target - offset, target + offset]
            .into_iter()
            .take(if self.empowered { 3 } else { 1 })
    }

    pub(super) fn telegraph(self, mut paint: impl FnMut(Sprite, IVec2, f32)) {
        let tint = if self.kind == Boss::Kilnback {
            Color::srgb_u8(255, 113, 48)
        } else {
            Color::srgb_u8(117, 248, 255)
        };
        let mut mark = |p: DVec2| {
            let color = if self.time < 0.22 { Color::WHITE } else { tint };
            paint(
                Sprite::from_color(color, Vec2::splat(2.)),
                p.round().as_ivec2(),
                1.8,
            );
        };
        match self.phase {
            Phase::Aim(dir) => {
                for i in 1..=16 {
                    let p = self.pos + dir * (6. * f64::from(i));
                    if (p - self.anchor).abs().max_element() <= COURT {
                        mark(p);
                    }
                }
            }
            Phase::Volley(dir) => {
                for ray in self.rays(dir) {
                    for i in 2..=6 {
                        mark(self.pos + ray * (f64::from(i) * 7.));
                    }
                }
            }
            Phase::Lightning(_) | Phase::Quake => {
                let mut ring = |center, radius: f64| {
                    for i in 0..24 {
                        mark(
                            center
                                + DVec2::from_angle(f64::from(i) * std::f64::consts::TAU / 24.)
                                    * radius,
                        );
                    }
                };
                if let Phase::Lightning(target) = self.phase {
                    for p in self.bolts(target) {
                        ring(p, BOLT);
                    }
                } else {
                    ring(self.pos, QUAKE);
                }
            }
            _ => (),
        }
        paint(
            Sprite::from_color(Color::BLACK.with_alpha(0.5), Vec2::new(14., 4.)),
            self.pixel(),
            1.2,
        );
        for side in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            let edge = self.anchor.as_ivec2() + side * (COURT as i32 + 8);
            for offset in -6..=6 {
                paint(
                    Sprite::from_color(tint.with_alpha(0.7), Vec2::splat(2.)),
                    edge + side.perp() * offset * TILE,
                    1.2,
                );
            }
        }
    }
}

impl Game {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn duel(&self) -> Option<(IVec2, &'static str, u8, f32)> {
        self.encounter.map(|b| (b.pixel(), b.hint(), b.hp, b.age))
    }

    pub(in crate::player) fn can_travel(&mut self, destination: Layer) -> bool {
        if destination == Layer::Sky && self.progress == Progress::Bound {
            self.say("SKY SEALED  DEFEAT KILNBACK");
            return false;
        }
        true
    }

    pub(super) fn objective(&self) -> &'static str {
        let found = |item: Item| self.seen & (1 << item as u8) != 0;
        match self.progress {
            Progress::Dawn => "VICTORY  DAYKITE FELL  SWIFT SPRINT",
            Progress::SkyOpen if self.bag.count(Item::Prism) > 0 => {
                "HOLD PRISM ON SKY STAIRS  [Interact] CALL"
            }
            Progress::SkyOpen if !found(Item::Cloud) => "SKY OPEN  MINE SKY ORE WITH GEM PICK",
            Progress::SkyOpen => "ANVIL  FORGE DAWN PRISM",
            _ if self.bag.count(Item::Ember) > 0 => "HOLD CORE ON DUNGEON STAIRS  [Interact] CALL",
            _ if !found(Item::Wood) => "HOLD [Use] AT TREES AND ROCKS",
            _ if !found(Item::Bench) => "CRAFT PLANKS THEN A WORKBENCH",
            _ if !found(Item::Iron) => "STONE PICK AND TORCHES  DESCEND",
            _ if !found(Item::Ingot) => "SMELT IRON IN A FURNACE",
            _ if !found(Item::IronPick) => "ANVIL  FORGE AN IRON PICK",
            _ if !found(Item::Gold) || !found(Item::Lapis) => "GOLD CAVES  MINE GOLD AND LAPIS",
            _ if !found(Item::Gem) => "LAVA CAVES  MINE GEMS",
            _ if !found(Item::GemPick) => "ANVIL  FORGE A GEM PICK",
            _ if !found(Item::Obsidian) => "DUNGEON  MINE OBSIDIAN",
            _ => "ANVIL  FORGE EMBER CORE",
        }
    }

    pub(super) fn call_boss(&mut self, player: &Player, stream: &Stream) -> bool {
        if self.encounter.is_some() {
            return false;
        }
        let (kind, relic) = match (self.progress, self.layer, self.stairs) {
            (Progress::Bound, Layer::Dungeon, Some(Feature::StairsUp)) => {
                (Boss::Kilnback, Item::Ember)
            }
            (Progress::SkyOpen, Layer::Sky, Some(Feature::StairsDown)) => {
                (Boss::Daykite, Item::Prism)
            }
            _ => return false,
        };
        if self.bag.held().map(|s| s.item) != Some(relic) {
            return false;
        }
        let center = player
            .feet
            .round()
            .as_ivec2()
            .div_euclid(IVec2::splat(TILE));
        // The attack lanes need the same clearance as a fresh landing.
        for y in -6..=6 {
            for x in -6..=6 {
                if !stream.tile(center + IVec2::new(x, y)).is_some_and(|tile| {
                    passable(tile) && tile.structure() != Some(Structure::OpenDoor)
                }) {
                    self.say("[Remove] CLEAR 6 TILES AROUND STAIRS");
                    return true;
                }
            }
        }
        let anchor = (center * TILE + 8).as_dvec2();
        self.wild.leave(self.layer);
        self.encounter = Some(Encounter {
            kind,
            anchor,
            hp: kind.health(),
            pos: anchor + DVec2::Y * 68.,
            phase: Phase::Seek,
            time: 1.6,
            age: 0.,
            flash: 0.,
            turn: 0,
            empowered: false,
        });
        self.say(kind.name());
        true
    }

    pub(super) fn hit_boss(&mut self, damage: u8) {
        let boss = self.encounter.as_mut().unwrap();
        let damage = if boss.kind == Boss::Kilnback && boss.phase != Phase::Recover {
            damage.div_ceil(3)
        } else {
            damage
        };
        let pos = boss.pixel();
        self.fx.damage(pos, damage.min(boss.hp));
        boss.hp = boss.hp.saturating_sub(damage);
        boss.flash = 0.13;
        self.fx.burst(pos, [255, 224, 156], 6);
        if boss.hp > 0 {
            return;
        }
        let kind = boss.kind;
        self.encounter = None;
        self.wild.shots.clear();
        self.fx.blast = Some((pos, 0.25));
        self.fx.burst(pos, [144, 245, 255], 30);
        self.progress = match kind {
            Boss::Kilnback => Progress::SkyOpen,
            Boss::Daykite => Progress::Dawn,
        };
        self.celebration = 8.;
        self.grace = 4.;
        self.say(if self.progress.won() {
            "VICTORY  SWIFT SPRINT EARNED"
        } else {
            "KILNBACK FELL  SKY OPEN"
        });
    }

    pub(super) fn check_retreat(&mut self, player: &Player) {
        if self
            .encounter
            .is_some_and(|boss| (player.feet - boss.anchor).abs().max_element() > COURT + 8.)
        {
            self.encounter = None;
            self.wild.shots.clear();
            self.say("DUEL ENDED  RETURN TO STAIRS");
        }
    }

    pub(super) fn boss_step(&mut self, player: &mut Player, stream: &Stream, dt: f32) {
        let mut boss = self.encounter.unwrap();
        boss.age += dt;
        boss.time -= dt;
        boss.flash = (boss.flash - dt).max(0.);
        let delta = player.feet - boss.pos;
        let dir = delta.try_normalize().unwrap_or(DVec2::Y);
        let fast = boss.enraged();
        let ground = boss.kind == Boss::Kilnback;
        let start = boss.pos;
        let mut steer = |motion: DVec2| {
            slide(&mut boss.pos, motion * f64::from(dt), |p| {
                (p - boss.anchor).abs().max_element() <= COURT && fits(stream, p) == Some(true)
            });
        };
        match boss.phase {
            Phase::Seek if boss.time > 0. => {
                if ground {
                    if delta.length() > 14. {
                        steer(dir * if fast { 58. } else { 44. });
                    }
                } else {
                    // Cross the court after landing so a melee attacker has to pursue.
                    let perch =
                        [DVec2::X, DVec2::NEG_Y, DVec2::NEG_X, DVec2::Y][boss.turn as usize % 4];
                    let travel = boss.anchor + perch * 56. - start;
                    steer((travel * 6.).clamp_length_max(if fast { 110. } else { 84. }));
                }
            }
            Phase::Seek => {
                boss.empowered = fast;
                let second = !boss.turn.is_multiple_of(2);
                let attack = match (ground, second) {
                    (true, true) => Phase::Quake,
                    (true, false) => Phase::Aim(dir),
                    (false, true) => Phase::Lightning(player.feet),
                    (false, false) => Phase::Volley(dir),
                };
                boss.enter(attack, if fast { 0.74 } else { 0.96 });
            }
            Phase::Rush(ray) => {
                steer(ray * 240.);
                if player.feet.distance(boss.pos) <= 13. && clear(stream, boss.pos, player.feet) {
                    self.incoming(player, stream, 7, ray);
                }
                if boss.time <= 0.
                    || start == boss.pos
                    || (boss.pos - boss.anchor).abs().max_element() >= COURT - 1.
                {
                    boss.enter(Phase::Recover, 1.45);
                    self.fx.burst(boss.pixel(), [255, 142, 84], 12);
                }
            }
            _ if boss.time > 0. => (),
            Phase::Aim(ray) => boss.enter(Phase::Rush(ray), 0.4),
            Phase::Recover => {
                boss.turn = boss.turn.wrapping_add(1);
                boss.enter(Phase::Seek, if fast { 0.9 } else { 1.35 });
            }
            Phase::Volley(ray) => {
                for direction in boss.rays(ray) {
                    if self.wild.shots.len() < MAX_SHOTS {
                        self.wild
                            .shots
                            .push(Arrow::new(boss.pos, direction, 6, false));
                    }
                }
                boss.enter(Phase::Recover, 1.2);
            }
            Phase::Quake | Phase::Lightning(_) => {
                let mut impact = |p: DVec2, radius: f64| {
                    let pixel = p.round().as_ivec2();
                    if player.feet.distance(p) <= radius && clear(stream, p, player.feet) {
                        self.incoming(player, stream, 8, player.feet - p);
                    }
                    self.fx.burst(
                        pixel,
                        if ground {
                            [255, 128, 45]
                        } else {
                            [122, 237, 255]
                        },
                        18,
                    );
                };
                if let Phase::Lightning(target) = boss.phase {
                    for p in boss.bolts(target) {
                        impact(p, BOLT);
                    }
                    self.fx.blast = Some((target.round().as_ivec2(), 0.2));
                } else {
                    impact(boss.pos, QUAKE);
                    self.fx.blast = Some((boss.pixel(), 0.2));
                }
                boss.enter(Phase::Recover, 1.35);
            }
        }
        self.encounter = Some(boss);
        self.check_retreat(player);
    }
}
