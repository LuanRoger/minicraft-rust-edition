use super::*;

pub(super) const HERD_LIMIT: usize = 24;
const _: () = assert!(HERD_LIMIT < LIMIT);

#[derive(Default)]
pub(super) struct Care {
    pub(super) id: u64,
    pub(super) anchor: IVec2,
    pub(super) fed_until: f64,
    pub(super) ready: f64,
    pub(super) adult: f64,
    pub(super) fleece: f64,
}

impl Kind {
    pub(super) fn likes(self, item: Option<Item>) -> bool {
        matches!(
            (self, item),
            (Self::Cow | Self::Sheep, Some(Item::Wheat))
                | (Self::Pig, Some(Item::Carrot | Item::Potato))
        )
    }
}

impl Wildlife {
    fn register(&mut self, index: usize) {
        self.mobs[index].care.anchor = self.mobs[index].pixel();
        if self.mobs[index].care.id == 0 {
            self.next_id += 1;
            self.mobs[index].care.id = self.next_id;
        }
    }

    fn managed(&self) -> usize {
        self.herd.len() + self.mobs.iter().filter(|m| m.care.id != 0).count()
    }
}

impl Game {
    fn animal(
        &self,
        player: &Player,
        stream: &Stream,
        eligible: impl Fn(Kind) -> bool,
    ) -> Option<usize> {
        self.wild
            .mobs
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                let delta = m.pos - player.feet;
                eligible(m.kind)
                    && delta.length_squared() <= 28. * 28.
                    && delta.dot(player.facing.as_dvec2()) >= 0.
                    && combat::clear(stream, player.feet, m.pos)
            })
            .min_by_key(|(_, m)| {
                let aim = player.feet + player.facing.as_dvec2() * 16.;
                (m.pos.distance_squared(aim) * 100.) as u32
            })
            .map(|(i, _)| i)
    }

    pub(in crate::player::gameplay) fn shear(&mut self, player: &Player, stream: &Stream) {
        let Some(i) = self.animal(player, stream, |k| k == Kind::Sheep) else {
            return self.say("FACE A SHEEP");
        };
        let m = &self.wild.mobs[i];
        if m.care.fleece.max(m.care.adult) > self.farm.now {
            return self.say("WOOL GROWING");
        }
        if m.care.id == 0 && self.wild.managed() >= HERD_LIMIT {
            return self.say("HERD FULL");
        }
        let pos = m.pixel();
        if !self.produce(pos, &[(Item::Cloth, 2)]) {
            return;
        }
        self.wild.register(i);
        self.wild.mobs[i].care.fleece = self.farm.now + 180.;
        self.wear_farm_tool(5.);
        self.fx
            .swing(Self::facing(player), Some(Item::Shears), player.facing);
        self.fx.burst(pos, [240, 235, 212], 8);
        self.say("SHEARED - 2 CLOTH");
    }

    pub(in crate::player::gameplay) fn feed(
        &mut self,
        player: &Player,
        stream: &Stream,
        pressed: bool,
    ) -> bool {
        let food = self.bag.held().map(|s| s.item);
        if !matches!(food, Some(Item::Wheat | Item::Carrot | Item::Potato)) {
            return false;
        }
        let Some(i) = self.animal(player, stream, |k| k.likes(food)) else {
            return false;
        };
        let now = self.farm.now;
        let m = &self.wild.mobs[i];
        let kind = m.kind;
        let pos = m.pixel();
        let unavailable = if m.care.adult > now {
            Some("STILL YOUNG")
        } else if m.care.ready > now {
            Some("PARENT RESTING")
        } else if m.care.fed_until > now {
            Some("FED - FIND A MATE")
        } else if m.wet || m.pursuit > 0. {
            Some("NEEDS CALM DRY LAND")
        } else {
            None
        };
        self.hint = unavailable.unwrap_or("[Interact] FEED");
        if !pressed || unavailable.is_some() {
            return true;
        }
        let mate = self.wild.mobs.iter().position(|other| {
            other.kind == kind
                && other.care.fed_until > now
                && !other.wet
                && other.pursuit <= 0.
                && other.pos.distance(m.pos) < 56.
                && combat::clear(stream, m.pos, other.pos)
        });
        let required = usize::from(m.care.id == 0) + usize::from(mate.is_some());
        if self.wild.managed() + required > HERD_LIMIT
            || (mate.is_some() && self.wild.mobs.len() == LIMIT)
        {
            self.say("HERD FULL");
            return true;
        }
        let birth = if let Some(j) = mate {
            let cell = pos.div_euclid(IVec2::splat(TILE));
            let Some(at) = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
                .into_iter()
                .map(|d| (cell + d) * TILE + 8)
                .find(|&p| {
                    let point = p.as_dvec2();
                    fits_where(stream, point, |t| kind.walks(t) && !water(t)) == Some(true)
                        && combat::clear(stream, m.pos, point)
                        && player.feet.distance(point) > 10.
                        && self.wild.mobs.iter().all(|a| a.pos.distance(point) > 11.)
                })
            else {
                self.say("NEED ROOM FOR YOUNG");
                return true;
            };
            Some((j, at))
        } else {
            None
        };
        self.bag.remove_one();
        self.wild.register(i);
        self.fx.burst(pos, [252, 126, 123], 8);
        if let Some((j, at)) = birth {
            for parent in [i, j] {
                let care = &mut self.wild.mobs[parent].care;
                care.fed_until = 0.;
                care.ready = now + 180.;
            }
            let index = self.wild.mobs.len();
            let mut young = Mob::new(
                kind,
                0,
                at.div_euclid(IVec2::splat(TILE * SITE)),
                at,
                hash(self.wild.next_id as u32),
            );
            young.care.adult = now + 240.;
            self.wild.mobs.push(young);
            self.wild.register(index);
            self.fx.burst(at, [255, 212, 143], 12);
            self.say(match kind {
                Kind::Pig => "PIGLET BORN",
                Kind::Sheep => "LAMB BORN",
                _ => "CALF BORN",
            });
        } else {
            self.wild.mobs[i].care.fed_until = now + 60.;
            self.say("FED - FEED A MATE");
        }
        true
    }
}
