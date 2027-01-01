//! One local player. Simulation owns all transfers; rendering only reads the result.
mod building;
mod combat;
pub(super) use combat::MAX_SHOTS;
mod crafting;
pub(crate) mod creatures;
mod effects;
mod farming;
mod hud;
mod items;
#[cfg(test)]
mod tests;

use super::*;
use crate::world::{Layer, Structure};
use crate::{
    lighting::{Weather, WorldClock},
    streaming::{self, WorldConfig},
};
use building::Menu;
use effects::Effects;
pub(crate) use effects::ToolShadow;
#[cfg(test)]
use items::DURABILITY;
pub(crate) use items::{Bag, Item, Stack};
use std::collections::HashMap;

const MAX_DROPS: usize = 128;
const REACH: i32 = 19;

pub(crate) fn install(app: &mut App) {
    #[cfg(target_os = "linux")]
    input::install_receiver_fix(app);
    std::sync::LazyLock::force(&crafting::RECIPES);
    app.init_resource::<Game>()
        .init_resource::<Buttons>()
        .init_resource::<Controls>()
        .init_resource::<ToolShadow>()
        .add_systems(PostStartup, (hud::setup, effects::setup))
        .add_systems(
            Update,
            (input::sample, hud::pointer).chain().before(super::control),
        )
        .add_systems(
            Update,
            (
                creatures::view.after(streaming::stream_chunks),
                play.before(super::draw),
                streaming::refresh,
                (effects::draw, effects::flash, hud::draw, creatures::draw),
            )
                .chain(),
        );
}

#[derive(Debug)]
pub(crate) struct Vitals {
    pub(crate) health: u8,
    pub(crate) stamina: f32,
    pub(crate) hunger: f32,
    pub(crate) exhausted: bool,
    rest: f32,
    recovery: f32,
    injury: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: 10,
            stamina: 100.,
            hunger: 100.,
            exhausted: false,
            rest: 0.,
            recovery: 0.,
            injury: 0.,
        }
    }
}

impl Vitals {
    fn spend(&mut self, cost: f32) {
        self.stamina = (self.stamina - cost).max(0.);
        self.exhausted |= self.stamina == 0.;
        self.rest = 0.65;
        self.hunger = (self.hunger - cost * 0.10).max(0.);
    }

    fn damage(&mut self) {
        if self.injury <= 0. {
            self.health = self.health.saturating_sub(1);
            self.injury = 1.25;
            self.recovery = 0.;
        }
    }

    fn update(&mut self, dt: f32, swimming: bool, sprinting: bool) {
        if dt <= 0. {
            return;
        }
        self.injury -= dt;
        self.rest -= dt;
        self.hunger = (self.hunger - dt * 0.15).max(0.);
        if swimming || (sprinting && !self.exhausted) {
            self.spend(dt * if swimming { 8. } else { 18. });
        } else if self.rest <= 0. {
            self.stamina = (self.stamina + dt * if self.hunger > 0. { 22. } else { 9. }).min(100.);
            if self.stamina >= 30. {
                self.exhausted = false;
            }
        }
        if (swimming && self.exhausted) || self.hunger == 0. {
            self.damage();
        } else if self.health < 10 && self.hunger >= 65. && self.injury <= 0. {
            self.recovery += dt;
            if self.recovery >= 6. {
                self.health += 1;
                self.hunger -= 4.;
                self.recovery = 0.;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Target {
    cell: IVec2,
    loot: Item,
    tool: Option<Item>,
    hits: u8,
}

impl Target {
    fn needs(self, bag: &Bag) -> Option<&'static str> {
        use Item::*;
        let held = bag.held().map(|s| s.item);
        match self.tool? {
            Axe if !matches!(held, Some(Axe | IronAxe)) => Some("NEED AXE"),
            Pick if self.loot == Obsidian && held != Some(GemPick) => Some("NEED GEM PICK"),
            Pick if self.loot == Gem && !matches!(held, Some(IronPick | GemPick)) => {
                Some("NEED IRON PICK")
            }
            Pick if !matches!(held, Some(Pick | IronPick | GemPick)) => Some("NEED PICKAXE"),
            _ => None,
        }
    }

    fn at(stream: &Stream, cell: IVec2) -> Option<Self> {
        let tile = stream.tile(cell)?;
        let (loot, tool, hits) = match tile.feature {
            Some(Feature::IronOre) => (Item::Iron, Some(Item::Pick), 2),
            Some(Feature::GoldOre) => (Item::Gold, Some(Item::Pick), 2),
            Some(Feature::GemOre) => (Item::Gem, Some(Item::Pick), 3),
            Some(Feature::LapisOre) => (Item::Lapis, Some(Item::Pick), 2),
            Some(Feature::CloudOre) => (Item::Cloud, Some(Item::Pick), 2),
            Some(Feature::ObsidianOre) => (Item::Obsidian, Some(Item::Pick), 3),
            Some(Feature::Plant(Plant::Oak | Plant::Birch | Plant::Spruce)) => {
                (Item::Wood, Some(Item::Axe), 3)
            }
            Some(Feature::Plant(Plant::Cactus)) => (Item::Cactus, Some(Item::Axe), 2),
            Some(Feature::Plant(Plant::Fern)) => (Item::Seeds, None, 1),
            Some(Feature::Plant(_)) => (Item::Flower, None, 1),
            None if tile.terrain == Terrain::Rock => (Item::Stone, Some(Item::Pick), 3),
            _ => return None,
        };
        Some(Self {
            cell,
            loot,
            tool,
            hits,
        })
    }

    fn find(player: &Player, stream: &Stream) -> Option<Self> {
        let feet = player.feet.round().as_ivec2();
        let cell = feet.div_euclid(IVec2::splat(TILE));
        let next = cell + player.facing;
        let distance = (next * TILE + 8 - feet).dot(player.facing);
        if distance <= REACH
            && let Some(target) = Self::at(stream, next)
        {
            return Some(target);
        }
        Self::at(stream, cell)
    }
}

pub(crate) struct Drop {
    pub(crate) stack: Stack,
    pos: IVec2,
    age: f32,
    manual: bool,
}

#[derive(Resource)]
pub(crate) struct Game {
    wild: creatures::Wildlife,
    armor: Option<Stack>,
    pub(crate) grace: f32,
    pub(crate) enabled: bool,
    pub(super) blocked: bool,
    settings: Option<crate::world::Settings>,
    pub(crate) stats: Vitals,
    pub(crate) bag: Bag,
    pub(super) menu: Option<Menu>,
    chests: HashMap<(Layer, IVec2), items::Chest>,
    seen: u128,
    farm: farming::Farm,
    hint: &'static str,
    pub(crate) drops: Vec<Drop>,
    layer: Layer,
    inactive: [Vec<Drop>; Layer::ALL.len()],
    stairs: Option<Feature>,
    target: Option<Target>,
    hits: u8,
    cooldown: f32,
    respawn: f32,
    pub(crate) notice: &'static str,
    notice_time: f32,
    pub(crate) fx: Effects,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            wild: default(),
            armor: None,
            grace: 0.,
            enabled: true,
            blocked: false,
            settings: None,
            stats: default(),
            bag: default(),
            menu: None,
            chests: default(),
            seen: 0,
            farm: default(),
            hint: "",
            drops: Vec::new(),
            layer: default(),
            inactive: default(),
            stairs: None,
            target: None,
            hits: 0,
            cooldown: 0.,
            respawn: 0.,
            notice: Self::INTRO,
            notice_time: 6.,
            fx: default(),
        }
    }
}

impl Game {
    fn enter(&mut self, layer: Layer) {
        self.wild.leave(self.layer);
        self.farm.cancel_cast();
        self.grace = self.grace.max(1.);
        self.menu = None;
        self.inactive[self.layer as usize] = std::mem::take(&mut self.drops);
        self.drops = std::mem::take(&mut self.inactive[layer as usize]);
        self.layer = layer;
        self.fx = default();
        self.stairs = None;
        self.target = None;
        self.hits = 0;
        self.cooldown = 0.;
        self.say(match layer {
            Layer::Sky => "SKY",
            Layer::Surface => "SURFACE",
            Layer::Iron => "IRON CAVES",
            Layer::Gold => "GOLD GROTTO",
            Layer::Lava => "LAVA DEPTHS",
            Layer::Dungeon => "OBSIDIAN DUNGEON",
        });
    }

    pub(super) fn context(&self) -> input::Context {
        match self.menu {
            Some(Menu::Craft(_)) => input::Context::Craft,
            Some(Menu::Storage { .. }) => input::Context::Storage,
            None if self.bag.open => input::Context::Inventory,
            None => input::Context::World,
        }
    }

    const INTRO: &'static str = "[Move] MOVE  [Use] USE  [Craft] CRAFT";
    pub(super) fn speed(&self, swimming: bool, keys: &Buttons) -> f64 {
        if !self.enabled {
            1.
        } else if self.stats.exhausted {
            0.6
        } else if !swimming && keys.pressed(Action::Sprint) {
            1.55
        } else {
            1.
        }
    }

    pub(super) fn hurt(&self) -> bool {
        self.stats.injury > 1.05
    }

    pub(super) fn armor_tier(&self) -> u32 {
        self.armor.map_or(0, |stack| u32::from(stack.item.power()))
    }
    pub(crate) fn dead(&self) -> bool {
        self.respawn > 0.
    }

    fn say(&mut self, text: &'static str) {
        self.notice = text;
        self.notice_time = 1.35;
    }

    fn eat(&mut self) {
        if self.stats.hunger > 99. && self.stats.health == 10 && self.stats.stamina > 99. {
            return self.say("ALREADY FULL");
        }
        let food = self.bag.remove_one().unwrap().item;
        self.stats.hunger = (self.stats.hunger + f32::from(food.food())).min(100.);
        self.stats.stamina = (self.stats.stamina + 35.).min(100.);
        self.stats.exhausted = false;
        self.stats.health = (self.stats.health + 1).min(10);
        self.say(match food {
            Item::Apple => "ATE APPLE",
            Item::Bread => "ATE BREAD",
            Item::Beef => "ATE RAW BEEF",
            Item::Pork => "ATE RAW PORK",
            Item::Steak => "ATE STEAK",
            Item::Roast => "ATE ROAST",
            Item::Carrot => "ATE CARROT",
            Item::Tomato => "ATE TOMATO",
            Item::Potato => "ATE POTATO",
            Item::Baked => "ATE BAKED POTATO",
            Item::Fillet => "ATE FISH",
            _ => unreachable!("food checked before eating"),
        });
    }

    fn strike(&mut self, stream: &mut Stream) {
        let Some(target) = self.target else {
            return self.say("FACE A TREE ROCK OR PLANT");
        };
        if let Some(hint) = target.needs(&self.bag) {
            if target.loot == Item::Cactus {
                self.stats.damage();
            }
            return self.say(hint);
        }
        let cost = if target.tool.is_none() { 4. } else { 12. };
        if self.stats.exhausted || self.stats.stamina < cost {
            return self.say("REST A MOMENT");
        }
        let power = self.bag.held().map_or(1, |s| s.item.power());
        let done = self.hits + power >= target.hits;
        let apple = target.loot == Item::Wood;
        if done && self.drops.len() + 1 + 2 * usize::from(apple) > MAX_DROPS {
            return self.say("COLLECT DROPS FIRST");
        }
        if done && !stream.harvest(target.cell) {
            return;
        }
        self.stats.spend(cost);
        let tool = target.tool.map(|_| {
            let held = self.bag.slots[self.bag.selected].as_mut().unwrap();
            held.uses -= 1;
            held.item
        });
        self.hits += power;
        self.cooldown = 0.28;
        self.notice = "";
        self.fx.impact(target, tool, done);
        if done {
            let pos = target.cell * TILE + 8;
            self.drops.push(Drop {
                stack: Stack::new(target.loot, target.hits),
                pos,
                age: 0.,
                manual: false,
            });
            if apple {
                self.drops.push(Drop {
                    stack: Stack::new(Item::Apple, 1),
                    pos: pos + IVec2::X * 6,
                    age: 0.,
                    manual: false,
                });
                self.drops.push(Drop {
                    stack: Stack::new(Item::Acorn, 1),
                    pos: pos - IVec2::X * 6,
                    age: 0.,
                    manual: false,
                });
            }
            self.target = None;
            self.hits = 0;
        }
    }

    fn act(&mut self, keys: &Buttons, stream: &mut Stream, player: &Player) {
        if self.bag.moving.is_some() {
            return;
        }
        if keys.just_pressed(Action::Unequip) && self.armor.is_some() {
            if let Some(slot) = self.bag.slots.iter_mut().find(|s| s.is_none()) {
                *slot = self.armor.take();
                return self.say("ARMOR REMOVED");
            }
            return self.say("BAG FULL");
        }
        if keys.any_just_pressed([Action::Drop, Action::DropItem]) {
            if self.drops.len() >= MAX_DROPS {
                return self.say("COLLECT DROPS FIRST");
            }
            if let Some(stack) = self.bag.remove_one() {
                let feet = player.feet.round().as_ivec2();
                let ahead = feet + player.facing * 16;
                let pos = if tile_at(stream, ahead).is_some_and(passable) {
                    ahead
                } else {
                    feet
                };
                self.drops.push(Drop {
                    stack,
                    pos,
                    age: 0.,
                    manual: true,
                });
                self.say("DROPPED");
            }
            return;
        }
        let pressed = keys.just_pressed(Action::Use);
        if !pressed && (self.bag.open || !keys.pressed(Action::Use) || self.cooldown > 0.) {
            return;
        }
        match self.bag.held() {
            Some(s) if s.item == Item::Can && !self.bag.open => {
                if player.swimming {
                    return self.say("REACH LAND FIRST");
                }
                if pressed {
                    self.water_plot(stream, Self::facing(player));
                }
            }
            Some(s) if s.item.food() > 0 => {
                if pressed {
                    self.eat();
                }
            }
            Some(s) if s.item.tool() && s.item != Item::Can && s.uses == 0 => {
                if self.stats.stamina < 30. {
                    return self.say("REST TO REPAIR");
                }
                if !pressed {
                    return self.say("[Use] TO REPAIR");
                }
                let stack = self.bag.slots[self.bag.selected].as_mut().unwrap();
                stack.uses = stack.item.durability();
                self.stats.spend(30.);
                self.say("REPAIRED");
            }
            Some(s) if s.item.armor() => {
                if pressed {
                    std::mem::swap(&mut self.armor, &mut self.bag.slots[self.bag.selected]);
                    self.say("ARMOR EQUIPPED");
                }
            }
            _ if self.bag.open => self.bag.open = false,
            _ if player.swimming => self.say("REACH LAND FIRST"),
            Some(s)
                if matches!(
                    s.item,
                    Item::Hoe | Item::IronHoe | Item::Rod | Item::IronRod | Item::Shears
                ) =>
            {
                if pressed {
                    self.farm_tool(s.item, player, stream);
                }
            }
            Some(s) if s.item.structure().is_some() => {
                if pressed {
                    self.place(player, stream, s.item.structure().unwrap());
                }
            }
            _ if self.cooldown <= 0. => self.attack(player, stream, pressed),
            _ => (),
        }
    }

    fn collect(&mut self, feet: IVec2, dt: f32) {
        let mut message = None;
        let mut full = false;
        self.drops.retain_mut(|drop| {
            drop.age += dt;
            if drop.age > 180. {
                if !drop.stack.item.tool() {
                    return false;
                }
                // The starter tools have no other source. Keep them until a slot opens.
                if !self.bag.has_space(drop.stack.item) {
                    return true;
                }
                drop.pos = feet;
            }
            let range = if drop.manual { 10 } else { 23 };
            if drop.age < if drop.manual { 1. } else { 0.35 }
                || (drop.pos - feet).abs().max_element() > range
                || (drop.pos - feet).length_squared() > range * range
            {
                return true;
            }
            let before = drop.stack.count;
            self.bag.take(&mut drop.stack);
            if drop.stack.count < before {
                self.fx.pickup(drop.pos, drop.stack.item);
                message = Some(match drop.stack.item {
                    Item::Axe => "+ AXE",
                    Item::Pick => "+ PICKAXE",
                    Item::Wood => "+ WOOD",
                    Item::Stone => "+ STONE",
                    Item::Apple if message == Some("+ WOOD") => "+ WOOD AND APPLE",
                    Item::Apple => "+ APPLE",
                    Item::Acorn => "+ ACORN",
                    Item::Beef => "+ RAW BEEF",
                    Item::Pork => "+ RAW PORK",
                    Item::Hide if message == Some("+ RAW BEEF") => "+ BEEF AND HIDE",
                    Item::Hide => "+ HIDE",
                    Item::Scale => "+ SCALE",
                    Item::Cloth => "+ CLOTH",
                    Item::Arrow => "+ ARROWS",
                    Item::Bullion => "+ GOLD BAR",
                    Item::Seeds => "+ SEEDS",
                    Item::Flower => "+ FLOWER",
                    Item::Cactus => "+ CACTUS",
                    Item::Iron => "+ IRON ORE",
                    Item::Gold => "+ GOLD ORE",
                    Item::Gem => "+ GEM",
                    Item::Lapis => "+ LAPIS",
                    Item::Cloud => "+ CLOUD ORE",
                    Item::Obsidian => "+ OBSIDIAN",
                    _ => "PICKED UP",
                });
            }
            full |= drop.stack.count > 0;
            drop.stack.count > 0
        });
        if full {
            self.say("BAG FULL");
        } else if let Some(message) = message {
            self.say(message);
        }
    }
}

fn play(
    mut game: ResMut<Game>,
    mut player: Single<&mut Player>,
    mut stream: ResMut<Stream>,
    config: Res<WorldConfig>,
    keys: Res<Buttons>,
    time: Res<Time>,
    (mut weather, mut clock): (ResMut<Weather>, ResMut<WorldClock>),
) {
    if !game.enabled
        || (game.settings != Some(config.settings) && config.settings.validate().is_err())
    {
        return;
    }
    if game.settings != Some(config.settings) {
        *game = Game {
            settings: Some(config.settings),
            blocked: game.blocked,
            ..default()
        };
    }
    if game.layer != stream.layer {
        game.enter(stream.layer);
    }
    let dt = time.delta_secs();
    if !clock.paused && dt > 0. && clock.speed.is_finite() && clock.speed > 0. {
        game.farm.advance(
            time.delta_secs_f64() * clock.speed,
            weather.current.rain >= 0.15,
        );
    }
    game.refresh_farm(&mut stream, &player);
    game.fx.age(dt);
    game.cooldown -= dt;
    game.notice_time -= dt;
    if game.notice_time <= 0. {
        game.notice = "";
    }
    if game.dead() {
        game.respawn -= dt;
        if !game.dead() {
            game.stats = default();
            **player = Player::default();
            game.wild.shots.clear();
            game.wild.scan = 0.;
            game.grace = 5.;
            game.say("RESPAWNED  GEAR KEPT");
        }
        return;
    }
    game.stairs = None;
    game.hint = "";
    if config.elevation_view || player.revision != Some(stream.revision) {
        game.menu = None;
        game.wild.shots.clear();
    }
    if game.blocked
        || config.elevation_view
        || player.facing == IVec2::ZERO
        || player.revision != Some(stream.revision)
    {
        game.target = None;
        game.hits = 0;
        return;
    }
    let feet = player.feet.round().as_ivec2();
    let Some(tile) = tile_at(&stream, feet) else {
        return;
    };
    game.stairs = tile.feature.filter(|&f| stream.layer.travel(f).is_some());
    if !game.bag.open
        && dt > 0.
        && game.interact(&keys, &player, &mut stream, &mut clock, &mut weather)
    {
        game.target = None;
        game.hits = 0;
        return;
    }
    let target = (!game.bag.open
        && game.menu.is_none()
        && !player.swimming
        && game.bag.held().is_none_or(|s| {
            s.item.food() == 0
                && s.item.structure().is_none()
                && !s.item.sword()
                && !s.item.bow()
                && !s.item.armor()
        }))
    .then(|| Target::find(&player, &stream))
    .flatten();
    if matches!(
        game.notice,
        "NEED AXE" | "NEED PICKAXE" | "NEED IRON PICK" | "NEED GEM PICK"
    ) && target.and_then(|t| t.needs(&game.bag)) != Some(game.notice)
    {
        game.notice = "";
    }
    if game.target != target || game.cooldown < -1.5 {
        game.hits = 0;
        game.target = target;
    }
    if !game.bag.open && game.menu.is_none() {
        game.grace -= dt;
        let running = player.walking && keys.pressed(Action::Sprint);
        game.stats.update(dt, player.swimming, running);
        if tile.terrain == Terrain::Lava && dt > 0. {
            if game.stats.injury <= 0. {
                game.fx.burst(feet, [255, 105, 30], 10);
                game.say("LAVA");
            }
            game.stats.damage();
        }
        game.fx.step(&player, tile, &weather);
        game.collect(feet, dt);
    }
    let mut defeat = if game.stats.hunger == 0. {
        "STARVED  RESPAWNING"
    } else if player.swimming {
        "DROWNED  RESPAWNING"
    } else {
        "LAVA  RESPAWNING"
    };
    if game.stats.health > 0 && dt > 0. {
        game.act(&keys, &mut stream, &player);
        defeat = "CACTUS  RESPAWNING";
        if !game.bag.open && game.menu.is_none() && game.stats.health > 0 {
            defeat = "FELL IN COMBAT  RESPAWNING";
            game.simulate(&mut player, &mut stream, &clock, &weather, dt);
        }
    }
    if game.stats.health == 0 {
        game.respawn = 1.6;
        game.target = None;
        game.hits = 0;
        game.wild.shots.clear();
        game.notice = defeat;
        game.notice_time = game.respawn;
    }
}
