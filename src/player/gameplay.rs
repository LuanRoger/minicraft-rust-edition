//! One local player. Simulation owns all transfers; rendering only reads the result.
mod bosses;
mod building;
mod combat;
pub(super) use combat::MAX_SHOTS;
mod crafting;
pub(crate) mod creatures;
mod effects;
mod farming;
pub(crate) mod frontend;
mod hud;
mod items;
mod loading;
pub(super) mod pause;
mod settings_menu;
mod text;
#[cfg(feature = "debug-tools")]
pub(crate) use pause::startup_load;
#[cfg(test)]
mod tests;

use super::*;
use crate::save::{ChestSave, DropSave, GameSave, VitalsSave};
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

pub(crate) const MAX_DROPS: usize = 128;
const REACH: i32 = 19;
pub(crate) const HEARTS: u8 = 20;
pub(crate) const STAMINA: f32 = 120.;

pub(crate) fn install(app: &mut App) {
    #[cfg(target_os = "linux")]
    input::install_receiver_fix(app);
    std::sync::LazyLock::force(&crafting::RECIPES);
    app.init_resource::<Game>()
        .init_resource::<Buttons>()
        .init_resource::<Controls>()
        .init_resource::<ToolShadow>()
        .init_resource::<pause::PauseMenu>()
        .init_resource::<frontend::Menu>()
        .init_resource::<loading::Loading>()
        .init_resource::<loading::Fade>()
        .add_systems(PostStartup, (hud::setup, effects::setup))
        .add_systems(PostStartup, frontend::setup)
        .add_systems(PostStartup, loading::setup_fade)
        .add_systems(OnEnter(crate::lifecycle::AppState::Title), frontend::enter)
        .add_systems(
            PostStartup,
            frontend::enter
                .after(crate::player::spawn)
                .run_if(in_state(crate::lifecycle::AppState::Title)),
        )
        .add_systems(
            OnEnter(crate::lifecycle::AppState::Gameplay),
            loading::activate,
        )
        .add_systems(
            Update,
            (input::sample, hud::pointer).chain().before(super::control),
        )
        .add_systems(
            Update,
            pause::handle
                .run_if(in_state(crate::lifecycle::AppState::Pause))
                .after(input::sample)
                .before(super::control),
        )
        .add_systems(Update, frontend::input.after(input::sample))
        .add_systems(Update, frontend::render_failure)
        .add_systems(
            Update,
            crate::settings::sync_graphics
                .after(frontend::input)
                .after(pause::handle)
                .before(streaming::stream_chunks),
        )
        .add_systems(
            Update,
            crate::settings::sync_display
                .after(frontend::input)
                .after(pause::handle)
                .before(streaming::stream_chunks),
        )
        .add_systems(
            Update,
            loading::poll
                .after(streaming::stream_chunks)
                .before(super::draw)
                .before(frontend::draw),
        )
        .add_systems(Update, frontend::draw.after(input::sample))
        .add_systems(Update, loading::fade)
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
    meal: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: HEARTS,
            stamina: STAMINA,
            hunger: 100.,
            exhausted: false,
            rest: 0.,
            recovery: 0.,
            injury: 0.,
            meal: 0.,
        }
    }
}

impl Vitals {
    fn spend(&mut self, cost: f32) {
        self.stamina = (self.stamina - cost).max(0.);
        self.exhausted |= self.stamina == 0.;
        self.rest = 0.32;
        self.hunger = (self.hunger - cost * 0.05).max(0.);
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
        self.meal = (self.meal - dt).max(0.);
        self.hunger = (self.hunger - dt * 0.09).max(0.);
        if swimming || (sprinting && !self.exhausted) {
            self.spend(dt * if swimming { 10. } else { 18. });
        } else if self.rest <= 0. {
            self.stamina =
                (self.stamina + dt * if self.hunger > 0. { 38. } else { 18. }).min(STAMINA);
            if self.stamina >= 12. {
                self.exhausted = false;
            }
        }
        if (swimming && self.exhausted) || self.hunger == 0. {
            self.damage();
        } else if self.health < HEARTS && self.hunger >= 65. && self.injury <= 0. {
            self.recovery += dt;
            if self.recovery >= 6. {
                self.health += 1;
                self.hunger -= 3.;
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
    fn tool(self, bag: &Bag) -> Option<Item> {
        use Item::*;
        let held = bag.held()?.item;
        match (self.tool?, held) {
            (Axe, WoodAxe | Axe | IronAxe) | (Pick, WoodPick | Pick | IronPick | GemPick) => {
                Some(held)
            }
            _ => None,
        }
    }

    fn needs(self, bag: &Bag) -> Option<&'static str> {
        use Item::*;
        let tier = self
            .tool(bag)
            .filter(|&item| item != WoodPick)
            .map_or(0, Item::power);
        match self.loot {
            Iron if tier < 1 => Some("NEED PICKAXE"),
            Gold | Lapis | Gem if tier < 2 => Some("NEED IRON PICK"),
            Obsidian | Cloud if tier < 3 => Some("NEED GEM PICK"),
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
                (Item::Wood, Some(Item::Axe), 6)
            }
            Some(Feature::Plant(Plant::Cactus)) => (Item::Cactus, Some(Item::Axe), 4),
            Some(Feature::Plant(Plant::Fern)) => (Item::Seeds, None, 1),
            Some(Feature::Plant(_)) => (Item::Flower, None, 1),
            None if tile.terrain == Terrain::Rock => (Item::Stone, Some(Item::Pick), 6),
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
    pub(crate) audio: Vec<crate::audio::SoundEvent>,
    wild: creatures::Wildlife,
    pub(crate) sky_defeated: bool,
    encounter: Option<bosses::Encounter>,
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
    grass_tick: u64,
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
    broken: Option<(Item, f32)>,
    pub(crate) fx: Effects,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            audio: Vec::new(),
            wild: default(),
            sky_defeated: false,
            encounter: None,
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
            grass_tick: 0,
            hint: "",
            drops: Vec::new(),
            layer: default(),
            inactive: default(),
            stairs: None,
            target: None,
            hits: 0,
            cooldown: 0.,
            respawn: 0.,
            notice: "",
            notice_time: 0.,
            broken: None,
            fx: default(),
        }
    }
}

impl Game {
    pub(super) fn sound(&mut self, sound: crate::audio::Sound, position: Option<IVec2>) {
        let event = crate::audio::SoundEvent {
            sound,
            position,
            audition: false,
        };
        if self.audio.len() < 32 {
            self.audio.push(event);
        } else if sound.important()
            && let Some(slot) = self.audio.iter_mut().find(|event| !event.sound.important())
        {
            *slot = event;
        }
    }

    pub(super) fn navigate_bag(&mut self, keys: &Buttons) {
        let before = (self.bag.open, self.bag.selected, self.bag.moving);
        self.bag.navigate(keys);
        if before.0 != self.bag.open || before.2 != self.bag.moving {
            self.sound(crate::audio::Sound::Confirm, None);
        } else if before.1 != self.bag.selected {
            self.sound(crate::audio::Sound::Select, None);
        }
    }

    fn enter(&mut self, layer: Layer) {
        self.encounter = None;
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

    pub(crate) fn modal(&self) -> bool {
        self.enabled && (self.bag.open || self.menu.is_some())
    }
    pub(super) fn speed(&self, swimming: bool, keys: &Buttons) -> f64 {
        if self.enabled && !self.stats.exhausted && !swimming && keys.pressed(Action::Sprint) {
            1.55
        } else {
            1.
        }
    }

    pub(super) fn hurt(&self) -> bool {
        self.stats.injury > 1.05
            || (self.stats.injury > 0. && (self.stats.injury * 10.) as u32 % 3 == 1)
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
        if self.stats.meal > 0. {
            return self.say("FINISH EATING FIRST");
        }
        if self.stats.hunger > 99.
            && self.stats.health == HEARTS
            && self.stats.stamina > STAMINA - 1.
        {
            return self.say("ALREADY FULL");
        }
        let food = self.bag.remove_one().unwrap().item;
        self.stats.meal = 0.8;
        self.stats.hunger = (self.stats.hunger + f32::from(food.food())).min(100.);
        self.stats.stamina = (self.stats.stamina + 35.).min(STAMINA);
        self.stats.exhausted = false;
        self.stats.health = (self.stats.health + 1 + food.food() / 20).min(HEARTS);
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

    fn wear(&mut self) {
        let slot = &mut self.bag.slots[self.bag.selected];
        let tool = slot.as_mut().unwrap();
        tool.uses -= 1;
        if tool.uses == 0 && tool.item != Item::Can {
            self.broken = Some((tool.item, 1.6));
            *slot = None;
        }
    }

    fn strike(&mut self, stream: &mut Stream) {
        let Some(target) = self.target else {
            return self.say("FACE A TREE ROCK OR PLANT");
        };
        if let Some(hint) = target.needs(&self.bag) {
            return self.say(hint);
        }
        let tool = target.tool(&self.bag);
        let cost = if target.tool.is_none() {
            4.
        } else if tool.is_some() {
            8.
        } else {
            12.
        };
        if self.stats.exhausted || self.stats.stamina < cost {
            return self.say("REST A MOMENT");
        }
        if self.notice == "REST A MOMENT" {
            self.notice = "";
        }
        let ordinary = matches!(target.loot, Item::Wood | Item::Stone | Item::Cactus);
        let power = tool.map_or(1, |item| {
            item.power()
                * if ordinary && !matches!(item, Item::WoodAxe | Item::WoodPick) {
                    2
                } else {
                    1
                }
        });
        let done = self.hits + power >= target.hits;
        let apple = target.loot == Item::Wood;
        if done && self.drops.len() + 1 + 2 * usize::from(apple) > MAX_DROPS {
            return self.say("COLLECT DROPS FIRST");
        }
        if done && !stream.harvest(target.cell) {
            return;
        }
        self.stats.spend(cost);
        if tool.is_some() {
            self.wear();
        } else if target.loot == Item::Cactus {
            let health = self.stats.health;
            self.stats.damage();
            if self.stats.health < health {
                self.sound(crate::audio::Sound::PlayerHurt, None);
            }
        }
        self.hits += power;
        self.cooldown = 0.28;
        self.sound(
            crate::audio::Sound::MonsterHurt,
            Some(target.cell * TILE + 8),
        );
        self.fx.impact(target, tool, done);
        if done {
            let pos = target.cell * TILE + 8;
            self.drops.push(Drop {
                stack: Stack::new(
                    target.loot,
                    if ordinary {
                        target.hits / 2
                    } else {
                        target.hits
                    },
                ),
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
                    Item::Hoe
                        | Item::IronHoe
                        | Item::Rod
                        | Item::IronRod
                        | Item::Shears
                        | Item::WoodShovel
                ) =>
            {
                if pressed {
                    if matches!(s.item, Item::Hoe | Item::WoodShovel)
                        && self.melee_target(player, stream)
                    {
                        if self.cooldown <= 0. {
                            self.attack(player, stream, pressed);
                        }
                    } else {
                        self.farm_tool(s.item, player, stream);
                    }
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
                return false;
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
                    Item::Acorn if message == Some("+ WOOD AND APPLE") => "+ WOOD  APPLE  ACORN",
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
                    Item::Cloud => "+ SKY ORE",
                    Item::Obsidian => "+ OBSIDIAN",
                    _ => "PICKED UP",
                });
            }
            full |= drop.stack.count > 0;
            drop.stack.count > 0
        });
        if message.is_some() {
            self.sound(crate::audio::Sound::Pickup, Some(feet));
        }
        if full {
            self.say("BAG FULL");
        } else if let Some(message) = message {
            self.say(message);
        }
    }
}

impl Game {
    pub(crate) fn save_state(&self, layer: Layer) -> GameSave {
        let mut chests: Vec<ChestSave> = self
            .chests
            .iter()
            .map(|(&(layer, cell), chest)| ChestSave {
                layer,
                cell: cell.to_array(),
                inventory: items::inventory_save(chest),
            })
            .collect();
        chests.sort_by_key(|chest| (chest.layer as u8, chest.cell));
        let mut drops = Vec::new();
        for &drop_layer in &Layer::ALL {
            let list = if drop_layer == layer {
                &self.drops
            } else {
                &self.inactive[drop_layer as usize]
            };
            for drop in list {
                drops.push(DropSave {
                    layer: drop_layer,
                    stack: items::stack_save(drop.stack),
                    pos: drop.pos.to_array(),
                    age: drop.age,
                    manual: drop.manual,
                });
            }
        }
        GameSave {
            vitals: VitalsSave {
                health: self.stats.health,
                stamina: self.stats.stamina,
                hunger: self.stats.hunger,
                exhausted: self.stats.exhausted,
                rest: self.stats.rest,
                recovery: self.stats.recovery,
                injury: self.stats.injury,
                meal: self.stats.meal,
            },
            armor: self.armor.map(items::stack_save),
            bag: items::inventory_save(&self.bag),
            seen: [self.seen as u64, (self.seen >> 64) as u64],
            sky_defeated: self.sky_defeated,
            grace: self.grace,
            chests,
            farm: self.farm.save_state(),
            drops,
            livestock: self.wild.save_state(layer),
        }
    }

    pub(crate) fn validate_state(save: &GameSave) -> Result<(), String> {
        let vitals = &save.vitals;
        if vitals.health > HEARTS
            || !vitals.stamina.is_finite()
            || !(0.0..=STAMINA).contains(&vitals.stamina)
            || !vitals.hunger.is_finite()
            || !(0.0..=100.0).contains(&vitals.hunger)
            || [vitals.rest, vitals.recovery, vitals.injury, vitals.meal]
                .iter()
                .any(|value| !value.is_finite() || value.abs() > 1_000_000.)
        {
            return Err("invalid player vitals".into());
        }
        if let Some(armor) = &save.armor {
            items::validate_stack(armor)?;
            if !armor.item.armor() || armor.count != 1 {
                return Err("invalid equipped armor".into());
            }
        }
        items::validate_inventory(&save.bag, items::SLOTS)?;
        let mut chest_keys = std::collections::HashSet::new();
        for chest in &save.chests {
            if !crate::save::cell_in_bounds(chest.cell) {
                return Err("chest outside world bounds".into());
            }
            if !chest_keys.insert((chest.layer as u8, chest.cell)) {
                return Err("duplicate chest".into());
            }
            items::validate_inventory(&chest.inventory, 36)?;
        }
        if !save.grace.is_finite() || save.grace.abs() > 1_000_000. {
            return Err("invalid combat grace".into());
        }
        let mut per_layer = [0usize; Layer::ALL.len()];
        for drop in &save.drops {
            items::validate_stack(&drop.stack)?;
            if !crate::save::pixel_in_bounds(drop.pos) {
                return Err("dropped item outside world bounds".into());
            }
            if !drop.age.is_finite() || !(0.0..=181.0).contains(&drop.age) {
                return Err("invalid dropped item age".into());
            }
            let count = &mut per_layer[drop.layer as usize];
            *count += 1;
            if *count > MAX_DROPS {
                return Err("too many dropped items".into());
            }
        }
        farming::validate_save(&save.farm)?;
        for plot in &save.farm.plots {
            if !crate::save::cell_in_bounds(plot.cell) {
                return Err("farm plot outside world bounds".into());
            }
        }
        if let Some(cast) = save.farm.cast
            && !crate::save::cell_in_bounds(cast.cell)
        {
            return Err("fishing cast outside world bounds".into());
        }
        creatures::Wildlife::validate_save(&save.livestock)?;
        Ok(())
    }

    pub(crate) fn restore_state(
        &mut self,
        save: &GameSave,
        settings: crate::world::Settings,
        layer: Layer,
    ) {
        let enabled = self.enabled;
        *self = Self {
            settings: Some(settings),
            enabled,
            layer,
            ..default()
        };
        self.stats = Vitals {
            health: save.vitals.health,
            stamina: save.vitals.stamina,
            hunger: save.vitals.hunger,
            exhausted: save.vitals.exhausted,
            rest: save.vitals.rest,
            recovery: save.vitals.recovery,
            injury: save.vitals.injury,
            meal: save.vitals.meal,
        };
        self.armor = save.armor.as_ref().map(items::stack_restore);
        self.bag = items::inventory_restore::<{ items::SLOTS }>(&save.bag);
        self.seen = u128::from(save.seen[0]) | (u128::from(save.seen[1]) << 64);
        self.sky_defeated = save.sky_defeated;
        self.grace = save.grace;
        for chest in &save.chests {
            let inventory: items::Chest = items::inventory_restore(&chest.inventory);
            self.chests
                .insert((chest.layer, IVec2::from_array(chest.cell)), inventory);
        }
        self.farm.restore_state(&save.farm);
        for drop in &save.drops {
            let saved = Drop {
                stack: items::stack_restore(&drop.stack),
                pos: IVec2::from_array(drop.pos),
                age: drop.age,
                manual: drop.manual,
            };
            if drop.layer == layer {
                self.drops.push(saved);
            } else {
                self.inactive[drop.layer as usize].push(saved);
            }
        }
        self.wild.restore_state(&save.livestock);
    }
}

pub(crate) fn play(
    mut game: ResMut<Game>,
    mut player: Single<&mut Player>,
    mut stream: ResMut<Stream>,
    mut config: ResMut<WorldConfig>,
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
    let world_dt = if game.modal() { 0. } else { dt };
    if !clock.paused && world_dt > 0. && clock.speed.is_finite() && clock.speed > 0. {
        game.farm.advance(
            time.delta_secs_f64() * clock.speed,
            weather.current.rain >= 0.15,
        );
        let tick = (game.farm.now / 2.) as u64;
        if tick != game.grass_tick {
            game.grass_tick = tick;
            stream.regrow_grass(tick);
        }
    }
    if world_dt > 0. {
        game.refresh_farm(&mut stream, &player);
        game.fx.age(world_dt);
        game.cooldown -= world_dt;
        if let Some((_, remaining)) = &mut game.broken {
            *remaining -= world_dt;
            if *remaining <= 0. {
                game.broken = None;
            }
        }
    }
    game.notice_time -= dt;
    if game.notice_time <= 0. {
        game.notice = "";
    }
    if game.dead() {
        game.respawn -= dt;
        if !game.dead() {
            game.stats = default();
            if config.layer != Layer::Surface {
                config.layer = Layer::Surface;
            }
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
    if game.modal() {
        if game.bag.open && dt > 0. {
            game.act(&keys, &mut stream, &player);
        }
        return;
    }
    let target = (!player.swimming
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
        "NEED PICKAXE" | "NEED IRON PICK" | "NEED GEM PICK"
    ) && target.and_then(|t| t.needs(&game.bag)) != Some(game.notice)
    {
        game.notice = "";
    }
    if game.target != target || game.cooldown < -8. {
        game.hits = 0;
        game.target = target;
    }
    game.grace -= dt;
    let running = player.walking && keys.pressed(Action::Sprint);
    let health = game.stats.health;
    game.stats.update(dt, player.swimming, running);
    if tile.terrain == Terrain::Lava && dt > 0. {
        if game.stats.injury <= 0. {
            game.fx.burst(feet, [255, 105, 30], 10);
            game.say("LAVA");
        }
        game.stats.damage();
    }
    if game.stats.health < health {
        game.sound(crate::audio::Sound::PlayerHurt, None);
    }
    game.fx.step(&player, tile, &weather);
    game.collect(feet, dt);
    let mut defeat = if game.stats.hunger == 0. {
        "STARVED  RESPAWNING"
    } else if player.swimming {
        "DROWNED  RESPAWNING"
    } else if tile.terrain == Terrain::Lava {
        "LAVA  RESPAWNING"
    } else {
        "FELL IN COMBAT  RESPAWNING"
    };
    if game.stats.health > 0 && dt > 0. {
        game.act(&keys, &mut stream, &player);
        defeat = "CACTUS  RESPAWNING";
        if game.stats.health > 0 {
            defeat = "FELL IN COMBAT  RESPAWNING";
            game.simulate(&mut player, &mut stream, &clock, &weather, dt);
        }
    }
    if game.stats.health == 0 {
        game.sound(crate::audio::Sound::Death, None);
        game.encounter = None;
        game.respawn = 1.6;
        game.target = None;
        game.hits = 0;
        game.wild.shots.clear();
        game.notice = defeat;
        game.notice_time = game.respawn;
    }
}
