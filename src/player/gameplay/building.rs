use super::*;
use crafting::Book;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::player) enum Menu {
    Craft(Book),
    Storage { cell: IVec2, storing: bool },
}

fn occupies(feet: IVec2, cell: IVec2) -> bool {
    let p = feet - cell * TILE;
    (-3..TILE + 3).contains(&p.x) && (-2..TILE + 2).contains(&p.y)
}

impl Game {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn storage_open(&self) -> bool {
        matches!(self.menu, Some(Menu::Storage { .. }))
    }

    pub(super) fn occupied(&self, player: &Player, cell: IVec2) -> bool {
        occupies(player.feet.round().as_ivec2(), cell)
            || self.encounter.is_some_and(|b| occupies(b.pixel(), cell))
            || self.wild.mobs.iter().any(|mob| occupies(mob.pixel(), cell))
            || self
                .wild
                .herd
                .iter()
                .any(|(layer, mob)| *layer == self.layer && occupies(mob.pixel(), cell))
    }

    pub(super) fn facing(player: &Player) -> IVec2 {
        player
            .feet
            .round()
            .as_ivec2()
            .div_euclid(IVec2::splat(TILE))
            + player.facing
    }

    pub(super) fn valid(&self, player: &Player, stream: &Stream, kind: Structure) -> bool {
        let cell = Self::facing(player);
        !player.swimming
            && !self.occupied(player, cell)
            && stream.tile(cell).is_some_and(|tile| {
                !matches!(
                    tile.terrain,
                    Terrain::Void
                        | Terrain::Rock
                        | Terrain::Lava
                        | Terrain::DeepWater
                        | Terrain::ShallowWater
                ) && (tile.feature.is_none()
                    || (kind != Structure::Floor
                        && tile.feature == Some(Feature::Built(Structure::Floor))))
            })
            && !self
                .drops
                .iter()
                .any(|d| d.pos.div_euclid(IVec2::splat(TILE)) == cell)
    }

    pub(super) fn place(&mut self, player: &Player, stream: &mut Stream, kind: Structure) {
        if !self.valid(player, stream, kind) {
            return self.say("BLOCKED");
        }
        let cell = Self::facing(player);
        self.bag.remove_one();
        stream.build(cell, Some(kind));
        self.sound(crate::audio::Sound::Craft, Some(cell * TILE + 8));
        self.fx.burst(cell * TILE + 8, [208, 169, 105], 5);
        self.say(
            if Item::recovered(kind).station()
                || matches!(
                    kind,
                    Structure::Chest | Structure::Bed | Structure::BlueBed | Structure::Door
                )
            {
                "PLACED  [Interact] USE  [Remove] REMOVE"
            } else {
                "PLACED  [Remove] REMOVE"
            },
        );
    }

    fn remove(&mut self, stream: &mut Stream, cell: IVec2, kind: Structure) {
        let key = (self.layer, cell);
        if self
            .chests
            .get(&key)
            .is_some_and(|bag| bag.slots.iter().any(Option::is_some))
        {
            return self.say("EMPTY CHEST FIRST");
        }
        let mut stack = Stack::new(Item::recovered(kind), 1);
        self.bag.take(&mut stack);
        if stack.count != 0 {
            return self.say("BAG FULL");
        }
        self.chests.remove(&key);
        stream.build(cell, None);
        self.sound(crate::audio::Sound::MonsterHurt, Some(cell * TILE + 8));
        self.fx.burst(cell * TILE + 8, [220, 183, 121], 10);
        self.say("RECOVERED");
    }

    fn rest(&mut self, clock: &mut WorldClock, weather: &mut Weather) {
        let hour = clock.fraction * 24.;
        if (6.0..18.0).contains(&hour) {
            return self.say("REST AFTER SUNSET");
        }
        if self.stats.hunger < 15. {
            return self.say("EAT BEFORE SLEEP");
        }
        let skipped = (0.25 - clock.fraction).rem_euclid(1.) * clock.day_seconds;
        if clock.fraction > 0.25 {
            clock.day = clock.day.saturating_add(1);
        }
        self.farm.advance(skipped, false);
        weather.sleep(skipped);
        clock.fraction = 0.25;
        if self.layer == Layer::Surface {
            self.wild.mobs.retain(|m| m.kind.passive());
            self.wild.shots.clear();
        }
        self.stats.hunger -= 10.;
        self.stats.stamina = STAMINA;
        self.stats.exhausted = false;
        self.stats.health = (self.stats.health + 5).min(HEARTS);
        self.say("RESTED UNTIL DAWN");
    }

    pub(super) fn storage(&self) -> Option<items::Chest> {
        match self.menu? {
            Menu::Storage { cell, .. } => self.chests.get(&(self.layer, cell)).copied(),
            _ => None,
        }
    }

    fn navigate(&mut self, menu: Menu, keys: &Buttons, cell: IVec2) {
        if keys.any_just_pressed([Action::Cancel, Action::Bag]) {
            self.menu = None;
            self.notice = "";
            return;
        }
        match menu {
            Menu::Craft(mut book) => {
                let before = book;
                book.navigate(keys, self.bag, self.seen);
                if before != book {
                    self.notice = "";
                    self.sound(crate::audio::Sound::Select, None);
                }
                if keys.just_pressed(Action::Confirm) {
                    if !book.available(book.current()) {
                        self.menu = Some(Menu::Craft(book));
                        return self.say("STATION TOO FAR");
                    }
                    match book.current().craft(self.bag, book.times, self.seen) {
                        Ok(next) => {
                            self.bag = next;
                            self.sound(crate::audio::Sound::Craft, None);
                            self.discover();
                            if matches!(
                                book.current().station,
                                Some(Item::Furnace | Item::Oven | Item::Anvil)
                            ) {
                                self.fx.burst(cell * TILE + 8, [255, 154, 49], 9);
                            }
                            self.say("CRAFTED");
                            book.times = 1;
                        }
                        Err(reason) => self.say(reason),
                    }
                }
                self.menu = Some(Menu::Craft(book));
            }
            Menu::Storage { cell, mut storing } => {
                if keys.just_pressed(Action::Switch) {
                    storing = !storing;
                    self.menu = Some(Menu::Storage { cell, storing });
                }
                let chest = self.chests.get_mut(&(self.layer, cell)).unwrap();
                let selection_changed = if storing {
                    let before = self.bag.selected;
                    self.bag.select(keys);
                    self.bag.organize(keys, 6);
                    self.bag.selected != before
                } else {
                    let before = chest.selected;
                    chest.select(keys);
                    chest.organize(keys, 0);
                    chest.selected != before
                };
                if keys.any_just_pressed([Action::Matching, Action::Deposit]) {
                    let mut moved = false;
                    for slot in &mut self.bag.slots[6..] {
                        let Some(stack) = slot else { continue };
                        if stack.item.tool()
                            || (keys.just_pressed(Action::Matching) && chest.count(stack.item) == 0)
                        {
                            continue;
                        }
                        let before = stack.count;
                        chest.take(stack);
                        moved |= stack.count != before;
                        if stack.count == 0 {
                            *slot = None;
                        }
                    }
                    if moved {
                        self.sound(crate::audio::Sound::Confirm, None);
                    }
                    self.say(if moved { "MOVED" } else { "NOTHING MOVED" });
                } else if keys.any_just_pressed([Action::Confirm, Action::Single]) {
                    let single = keys.just_pressed(Action::Single);
                    let result = if storing {
                        self.bag.transfer(chest, single)
                    } else {
                        chest.transfer(&mut self.bag, single)
                    };
                    if result.is_ok() {
                        self.sound(crate::audio::Sound::Confirm, None);
                    }
                    self.say(result.err().unwrap_or("MOVED"));
                }
                if selection_changed {
                    self.sound(crate::audio::Sound::Select, None);
                }
            }
        }
    }

    fn discover(&mut self) {
        for stack in self.bag.slots.iter().flatten() {
            self.seen |= 1 << stack.item as u8;
        }
    }

    pub(super) fn interact(
        &mut self,
        keys: &Buttons,
        player: &Player,
        stream: &mut Stream,
        clock: &mut WorldClock,
        weather: &mut Weather,
    ) -> bool {
        self.discover();
        let cell = Self::facing(player);
        if let Some(menu) = self.menu {
            self.navigate(menu, keys, cell);
            return true;
        }
        if player.swimming {
            return false;
        }
        let tile = stream.tile(cell);
        if !keys.just_pressed(Action::Craft) && self.farm_interact(keys, player, stream) {
            return true;
        }
        let ruin_chest = tile.is_some_and(|t| t.feature == Some(Feature::Chest));
        let station = if keys.just_pressed(Action::Craft) {
            None
        } else if let Some(kind) = tile
            .and_then(Tile::structure)
            .or(ruin_chest.then_some(Structure::Chest))
        {
            let item = Item::recovered(kind);
            self.hint = match kind {
                Structure::Floor
                    if self
                        .bag
                        .held()
                        .is_some_and(|s| s.item.structure().is_some()) =>
                {
                    "[Use] PLACE   [Remove] LIFT FLOOR"
                }
                Structure::Door | Structure::OpenDoor => "[Interact] DOOR   [Remove] REMOVE",
                Structure::Bed | Structure::BlueBed => "[Interact] REST   [Remove] REMOVE",
                Structure::Chest if ruin_chest => "[Interact] OPEN CHEST",
                Structure::Chest => "[Interact] OPEN CHEST   [Remove] REMOVE",
                _ if item.station() => "[Interact] CRAFT   [Remove] REMOVE",
                _ => "[Remove] REMOVE",
            };
            if !ruin_chest && keys.just_pressed(Action::Remove) {
                self.remove(stream, cell, kind);
                return true;
            }
            if !keys.just_pressed(Action::Interact) {
                return false;
            }
            match kind {
                Structure::Door | Structure::OpenDoor => {
                    if self.occupied(player, cell) {
                        self.say("STEP BACK");
                    } else {
                        stream.build(
                            cell,
                            Some(if kind == Structure::Door {
                                Structure::OpenDoor
                            } else {
                                Structure::Door
                            }),
                        );
                    }
                    return true;
                }
                Structure::Chest => {
                    self.chests.entry((self.layer, cell)).or_insert_with(|| {
                        let mut chest = items::Chest::default();
                        if ruin_chest {
                            let find =
                                match (cell.x ^ cell.y ^ self.settings.unwrap_or_default().seed)
                                    .rem_euclid(4)
                                {
                                    0 => (Item::Cloth, 3),
                                    1 => (Item::Arrow, 12),
                                    2 => (Item::Pick, 1),
                                    _ => (Item::Hide, 2),
                                };
                            chest.slots[0] = Some(Stack::new(Item::Torch, 4));
                            chest.slots[1] = Some(Stack::new(Item::Bread, 2));
                            chest.slots[2] = Some(Stack::new(find.0, find.1));
                        }
                        chest
                    });
                    self.menu = Some(Menu::Storage {
                        cell,
                        storing: !ruin_chest,
                    });
                    self.notice = "";
                    return true;
                }
                Structure::Bed | Structure::BlueBed => {
                    if self.encounter.is_some_and(|b| b.engaged) {
                        self.say("CANNOT REST IN BATTLE");
                    } else {
                        self.rest(clock, weather);
                    }
                    return true;
                }
                _ if item.station() => Some(item),
                _ => return false,
            }
        } else {
            if self
                .bag
                .held()
                .is_some_and(|s| s.item.structure().is_some())
            {
                self.hint = "[Aim] AIM   [Use] PLACE";
            }
            return false;
        };
        self.notice = "";
        let center = cell - player.facing;
        let mut nearby = 0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(kind) = stream
                    .tile(center + IVec2::new(dx, dy))
                    .and_then(Tile::structure)
                {
                    nearby |= 1 << Item::recovered(kind) as u8;
                }
            }
        }
        self.menu = Some(Menu::Craft(Book {
            station,
            nearby,
            category: None,
            selected: 0,
            times: 1,
        }));
        true
    }
}
