//! Input-only continuation of the seed 42 replay. No world or inventory grants.
use super::*;
use crate::{
    player::gameplay::{Game, Item},
    world::{Feature, Layer, Plant, Terrain},
};
use std::collections::{HashMap, VecDeque};

#[derive(Default)]
pub(super) struct Run {
    stage: u8,
    tick: u32,
    path: VecDeque<IVec2>,
    target: Option<(IVec2, IVec2)>,
    wait: u32,
}

fn count(game: &Game, item: Item) -> u16 {
    game.bag
        .slots
        .iter()
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| u16::from(s.count))
        .sum()
}

fn equip(game: &Game, keys: &mut ButtonInput<KeyCode>, item: Option<Item>, tick: u32) -> bool {
    use KeyCode::*;
    let target = game
        .bag
        .slots
        .iter()
        .position(|s| s.map(|s| s.item) == item)
        .unwrap_or_else(|| panic!("missing {item:?}"));
    let current = game.bag.selected;
    if current == target && !game.bag.open {
        return true;
    }
    if !tick.is_multiple_of(4) {
        return false;
    }
    if !game.bag.open {
        keys.press(KeyE);
    } else if current == target {
        keys.press(Enter);
    } else if current % 6 != target % 6 {
        keys.press(if current % 6 < target % 6 { KeyD } else { KeyA });
    } else {
        keys.press(if current / 6 < target / 6 { KeyS } else { KeyW });
    }
    false
}

fn search(
    stream: &Stream,
    start: IVec2,
    goal: impl Fn(IVec2) -> Option<(IVec2, IVec2)>,
) -> (VecDeque<IVec2>, (IVec2, IVec2)) {
    let mut queue = VecDeque::from([start]);
    let mut previous = HashMap::from([(start, start)]);
    let (mut cell, result) = loop {
        let cell = queue
            .pop_front()
            .expect("no walkable route to replay target");
        if let Some(result) = goal(cell) {
            break (cell, result);
        }
        for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            let next = cell + d;
            if previous.contains_key(&next)
                || !stream.tile(next).is_some_and(|t| {
                    crate::player::passable(t)
                        && !matches!(
                            t.terrain,
                            Terrain::Lava | Terrain::DeepWater | Terrain::ShallowWater
                        )
                })
            {
                continue;
            }
            previous.insert(next, cell);
            queue.push_back(next);
        }
        assert!(previous.len() < 150_000, "replay route too large");
    };
    let mut path = VecDeque::new();
    while cell != start {
        path.push_front(cell);
        cell = previous[&cell];
    }
    (path, result)
}

fn walk(path: &mut VecDeque<IVec2>, player: &Player, keys: &mut ButtonInput<KeyCode>) -> bool {
    use KeyCode::*;
    while let Some(&cell) = path.front() {
        let delta = cell * 16 + 8 - player.position();
        if delta.abs().max_element() <= 1 {
            path.pop_front();
            continue;
        }
        keys.press(if delta.x.abs() > 1 {
            if delta.x > 0 { KeyD } else { KeyA }
        } else if delta.y > 0 {
            KeyW
        } else {
            KeyS
        });
        return false;
    }
    true
}

fn aim(direction: IVec2) -> KeyCode {
    match direction {
        IVec2::X => KeyCode::ArrowRight,
        IVec2::NEG_X => KeyCode::ArrowLeft,
        IVec2::Y => KeyCode::ArrowUp,
        _ => KeyCode::ArrowDown,
    }
}

fn resource(stream: &Stream, cell: IVec2, item: Item) -> bool {
    stream.tile(cell).is_some_and(|tile| match item {
        Item::Wood => matches!(
            tile.feature,
            Some(Feature::Plant(Plant::Oak | Plant::Birch | Plant::Spruce))
        ),
        Item::Stone => tile.feature.is_none() && tile.terrain == Terrain::Rock,
        Item::Iron => tile.feature == Some(Feature::IronOre),
        Item::Gold => tile.feature == Some(Feature::GoldOre),
        _ => false,
    })
}

impl Run {
    pub(super) fn gold_recipe_visible(&self) -> bool {
        self.stage == 28 && self.tick == 88
    }

    fn next(&mut self) {
        self.stage += 1;
        println!("native progression stage {}", self.stage);
        self.tick = 0;
        self.path.clear();
        self.target = None;
        self.wait = 0;
    }

    fn navigate(
        &mut self,
        player: &Player,
        stream: &Stream,
        keys: &mut ButtonInput<KeyCode>,
        destination: IVec2,
    ) -> bool {
        if self.target.is_none() {
            let start = player.position().div_euclid(IVec2::splat(16));
            let (path, goal) = search(stream, start, |cell| {
                (cell == destination).then_some((cell, IVec2::ZERO))
            });
            self.path = path;
            self.target = Some(goal);
        }
        if self.tick.is_multiple_of(30) {
            return false;
        }
        walk(&mut self.path, player, keys)
    }

    fn gather(
        &mut self,
        game: &Game,
        player: &Player,
        stream: &Stream,
        keys: &mut ButtonInput<KeyCode>,
        item: Item,
        required: u16,
    ) -> bool {
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        if count(game, item) >= required {
            return true;
        }
        let tool = if item == Item::Wood {
            (count(game, Item::WoodAxe) > 0).then_some(Item::WoodAxe)
        } else if item == Item::Gold {
            Some(Item::IronPick)
        } else if item == Item::Stone && count(game, Item::GoldPick) > 0 {
            Some(Item::GoldPick)
        } else {
            Some(Item::Pick)
        };
        if !equip(game, keys, tool, self.tick) {
            return false;
        }
        if self.target.is_none() {
            let start = player.position().div_euclid(IVec2::splat(16));
            let (path, goal) = search(stream, start, |cell| {
                [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
                    .into_iter()
                    .find(|&d| resource(stream, cell + d, item))
                    .map(|d| (cell + d, d))
            });
            self.path = path;
            self.target = Some(goal);
        }
        if self.tick.is_multiple_of(30) || !walk(&mut self.path, player, keys) {
            return false;
        }
        let (cell, direction) = self.target.unwrap();
        if !resource(stream, cell, item) {
            self.target = None;
            self.wait = 30;
        } else {
            keys.press(aim(direction));
            keys.press(KeyCode::Space);
        }
        false
    }

    pub(super) fn drive(
        &mut self,
        game: &Game,
        player: &Player,
        stream: &Stream,
        keys: &mut ButtonInput<KeyCode>,
        gold: bool,
    ) -> bool {
        use KeyCode::*;
        self.tick += 1;
        assert!(
            self.tick < 2_400,
            "native progression stalled at stage {}",
            self.stage
        );
        let stage = self.stage;
        match stage {
            0 => {
                if self.gather(game, player, stream, keys, Item::Wood, 7) {
                    self.next();
                }
            }
            1 => {
                if self.tick <= 30 {
                    match self.tick {
                        1 => keys.press(KeyC),
                        5 | 9 | 13 | 17 => keys.press(KeyS),
                        21 => keys.press(Enter),
                        25 => keys.press(Escape),
                        30 => assert_eq!(count(game, Item::Pick), 1, "stone pick crafting failed"),
                        _ => (),
                    }
                } else if self.gather(game, player, stream, keys, Item::Stone, 9) {
                    self.next();
                }
            }
            2 => {
                if self.navigate(player, stream, keys, IVec2::new(6, 4)) {
                    self.next();
                }
            }
            3 => match self.tick {
                2 => keys.press(ArrowRight),
                6 => keys.press(KeyR),
                10..=34 if (self.tick - 10).is_multiple_of(4) => keys.press(KeyS),
                38 => keys.press(Enter),
                42 => keys.press(Escape),
                46 => {
                    assert!(count(game, Item::Furnace) == 1);
                    self.next();
                }
                _ => (),
            },
            4 if equip(game, keys, Some(Item::Furnace), self.tick) => self.next(),
            5 => {
                match self.tick {
                    2 => keys.press(ArrowDown),
                    6 => keys.press(Space),
                    12 => {
                        assert!(stream.tile(IVec2::new(6, 3)).is_some_and(
                            |t| t.structure() == Some(crate::world::Structure::Furnace)
                        ));
                        self.next();
                    }
                    _ => (),
                }
            }
            6 => {
                let stair = stream
                    .nearest_stair(player.position(), Feature::StairsDown)
                    .expect("surface staircase");
                if self.navigate(player, stream, keys, stair) {
                    self.next();
                }
            }
            7 => {
                if stream.layer == Layer::Iron {
                    self.next();
                } else if self.tick.is_multiple_of(30) {
                    keys.press(KeyF);
                }
            }
            8 => {
                if self.gather(game, player, stream, keys, Item::Iron, 4) {
                    self.next();
                }
            }
            9 => {
                let stair = stream
                    .nearest_stair(player.position(), Feature::StairsUp)
                    .expect("iron staircase");
                if self.navigate(player, stream, keys, stair) {
                    self.next();
                }
            }
            10 => {
                if stream.layer == Layer::Surface {
                    self.next();
                } else if self.tick.is_multiple_of(30) {
                    keys.press(KeyF);
                }
            }
            11 => {
                if self.navigate(player, stream, keys, IVec2::new(6, 4)) {
                    self.next();
                }
            }
            12 => match self.tick {
                2 => keys.press(ArrowDown),
                6 => keys.press(KeyR),
                10 | 14 | 18 => keys.press(KeyD),
                22 => keys.press(Enter),
                26 => keys.press(Escape),
                30 => {
                    assert!(count(game, Item::Ingot) >= 8, "iron smelting failed");
                    self.next();
                }
                _ => (),
            },
            13 => match self.tick {
                2 => keys.press(ArrowRight),
                6 => keys.press(KeyR),
                10..=38 if (self.tick - 10).is_multiple_of(4) => keys.press(KeyS),
                42 => keys.press(Enter),
                46 => keys.press(Escape),
                50 => {
                    assert_eq!(count(game, Item::Anvil), 1);
                    self.next();
                }
                _ => (),
            },
            14 if equip(game, keys, Some(Item::Anvil), self.tick) => self.next(),
            15 => match self.tick {
                2 => keys.press(ArrowUp),
                6 => keys.press(Space),
                12 => {
                    assert!(
                        stream
                            .tile(IVec2::new(6, 5))
                            .is_some_and(|t| t.structure() == Some(crate::world::Structure::Anvil))
                    );
                    self.next();
                }
                _ => (),
            },
            16 => match self.tick {
                2 => keys.press(KeyR),
                6 => keys.press(Enter),
                10 => keys.press(Escape),
                14 => {
                    assert_eq!(count(game, Item::IronPick), 1);
                    if gold {
                        self.next();
                    } else {
                        return true;
                    }
                }
                _ => (),
            },
            17 => {
                let stair = stream
                    .nearest_stair(player.position(), Feature::StairsDown)
                    .expect("surface staircase");
                if self.navigate(player, stream, keys, stair) {
                    self.next();
                }
            }
            18 => {
                if stream.layer == Layer::Iron {
                    self.next();
                } else if self.tick.is_multiple_of(30) {
                    keys.press(KeyF);
                }
            }
            19 => {
                let stair = stream
                    .nearest_stair(player.position(), Feature::StairsDown)
                    .expect("iron down staircase");
                if self.navigate(player, stream, keys, stair) {
                    self.next();
                }
            }
            20 => {
                if stream.layer == Layer::Gold {
                    self.next();
                } else if self.tick.is_multiple_of(30) {
                    keys.press(KeyF);
                }
            }
            21 => {
                if self.gather(game, player, stream, keys, Item::Gold, 2) {
                    self.next();
                }
            }
            22 => {
                let stair = stream
                    .nearest_stair(player.position(), Feature::StairsUp)
                    .expect("gold staircase");
                if self.navigate(player, stream, keys, stair) {
                    self.next();
                }
            }
            23 => {
                if stream.layer == Layer::Iron {
                    self.next();
                } else if self.tick.is_multiple_of(30) {
                    keys.press(KeyF);
                }
            }
            24 => {
                let stair = stream
                    .nearest_stair(player.position(), Feature::StairsUp)
                    .expect("iron up staircase");
                if self.navigate(player, stream, keys, stair) {
                    self.next();
                }
            }
            25 => {
                if stream.layer == Layer::Surface {
                    self.next();
                } else if self.tick.is_multiple_of(30) {
                    keys.press(KeyF);
                }
            }
            26 => {
                if self.navigate(player, stream, keys, IVec2::new(6, 4)) {
                    self.next();
                }
            }
            27 => match self.tick {
                2 => keys.press(ArrowDown),
                6 => keys.press(KeyR),
                10 => keys.press(KeyS),
                14 => keys.press(Enter),
                18 => keys.press(Escape),
                22 => {
                    assert_eq!(count(game, Item::Bullion), 2);
                    self.next();
                }
                _ => (),
            },
            28 => match self.tick {
                2 => keys.press(ArrowUp),
                6 => keys.press(KeyR),
                10..=86 if (self.tick - 10).is_multiple_of(4) => keys.press(KeyS),
                90 => keys.press(Enter),
                94 => keys.press(Escape),
                98 => {
                    assert_eq!(count(game, Item::GoldPick), 1);
                    self.next();
                }
                _ => (),
            },
            29 if self.gather(game, player, stream, keys, Item::Stone, 4) => {
                assert_eq!(count(game, Item::GoldPick), 1);
                self.stage = u8::MAX;
                return true;
            }
            _ => (),
        }
        false
    }
}
