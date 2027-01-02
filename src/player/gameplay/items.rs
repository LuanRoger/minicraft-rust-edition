use super::*;
use crate::save::{InventorySave, StackSave};

pub(super) const SLOTS: usize = 24;
pub(crate) type Bag = Inventory<SLOTS>;
pub(super) type Chest = Inventory<36>;
pub(super) const DURABILITY: u8 = 24;

// Recipe identifiers, labels, icons, placement and tool stats share one registry.
macro_rules! items {
    ($($item:ident: $name:literal, $icon:literal $(=> $kind:ident)? $(tool($uses:expr, $power:literal))?;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        pub(crate) enum Item { $($item,)+ }
        impl Item {
            pub(super) const ALL: &[Self] = &[$(Self::$item,)+];
            pub(super) fn name(self) -> &'static str {
                match self { $(Self::$item => $name,)+ }
            }
            pub(super) fn icon(self) -> &'static [u8] {
                match self { $(Self::$item => include_bytes!(concat!("../../../resources/assets/textures/item/", $icon, ".png")),)+ }
            }
            pub(super) fn structure(self) -> Option<Structure> {
                match self { $($(Self::$item => Some(Structure::$kind),)?)+ _ => None }
            }
            pub(super) fn recovered(kind: Structure) -> Self {
                match kind {
                    Structure::OpenDoor => Self::Door,
                    $($(Structure::$kind => Self::$item,)?)+
                }
            }
            pub(super) fn durability(self) -> u8 {
                match self { $($(Self::$item => $uses,)?)+ _ => 0 }
            }
            pub(super) fn power(self) -> u8 {
                match self { $($(Self::$item => $power,)?)+ _ => 1 }
            }
        }
    };
}

items! {
    Axe: "AXE", "stone_axe" tool(DURABILITY, 1);
    Pick: "PICKAXE", "stone_pickaxe" tool(DURABILITY, 1);
    Apple: "APPLE", "apple";
    Wood: "WOOD", "wood";
    Stone: "STONE", "stone";
    Cactus: "CACTUS", "cactus";
    Flower: "FLOWER", "oxeye_daisy";
    Seeds: "SEEDS", "seed";
    Iron: "IRON ORE", "iron_ore";
    Gold: "GOLD ORE", "gold_ore";
    Gem: "GEM", "gem";
    Lapis: "LAPIS", "lapis";
    Cloud: "SKY ORE", "cloud_ore";
    Obsidian: "OBSIDIAN", "obsidian";
    Plank: "PLANK", "plank" => Floor;
    Wall: "WALL", "plank_wall" => Wall;
    StoneWall: "MASONRY", "stone_wall" => StoneWall;
    Door: "DOOR", "wood_door" => Door;
    Fence: "FENCE", "wood_fence" => Fence;
    Chest: "CHEST", "chest" => Chest;
    Bench: "WORKBENCH", "workbench" => Bench;
    Furnace: "FURNACE", "furnace" => Furnace;
    Anvil: "ANVIL", "anvil" => Anvil;
    Oven: "OVEN", "oven" => Oven;
    Loom: "LOOM", "loom" => Loom;
    DyeVat: "DYE VAT", "dyevat" => DyeVat;
    Bed: "BED", "red_bed" => Bed;
    BlueBed: "BLUE BED", "blue_bed" => BlueBed;
    Torch: "TORCH", "torch" => Torch;
    Lantern: "LANTERN", "gold_lantern" => Lantern;
    Ingot: "IRON BAR", "iron_ingot";
    Bullion: "GOLD BAR", "gold_ingot";
    IronAxe: "IRON AXE", "iron_axe" tool(56, 2);
    IronPick: "IRON PICK", "iron_pickaxe" tool(56, 2);
    GemPick: "GEM PICK", "gem_pickaxe" tool(96, 3);
    Bread: "BREAD", "bread";
    Cloth: "CLOTH", "cloth";
    Sword: "SWORD", "stone_sword" tool(36, 4);
    IronSword: "IRON SWORD", "iron_sword" tool(64, 6);
    GemSword: "GEM SWORD", "gem_sword" tool(96, 9);
    Bow: "BOW", "wooden_bow" tool(32, 3);
    IronBow: "IRON BOW", "iron_bow" tool(56, 5);
    GemBow: "GEM BOW", "gem_bow" tool(88, 8);
    Arrow: "ARROW", "arrow";
    Hide: "HIDE", "leather";
    Scale: "SCALE", "scale";
    Leather: "LEATHER", "leather_armor" tool(18, 1);
    IronArmor: "IRON MAIL", "iron_armor" tool(32, 2);
    SnakeArmor: "SCALE MAIL", "snake_armor" tool(44, 3);
    GemArmor: "GEM MAIL", "gem_armor" tool(60, 4);
    Beef: "RAW BEEF", "beef";
    Pork: "RAW PORK", "pork";
    Steak: "STEAK", "cooked_beef";
    Roast: "ROAST", "cooked_pork";
    Hoe: "WOOD HOE", "wooden_hoe" tool(18,1);
    IronHoe: "IRON HOE", "iron_hoe" tool(72,2);
    Can: "WATER CAN", "watering_can_filled" tool(12,1);
    Acorn: "ACORN", "acorn";
    Wheat: "WHEAT", "wheat";
    Carrot: "CARROT", "carrot";
    Potato: "POTATO", "potato";
    Tomato: "TOMATO", "tomato";
    Baked: "BAKED SPUD", "baked_potato";
    Composter: "COMPOSTER", "composter" => Composter;
    Fertilizer: "FERTILIZER", "fertilizer";
    Shears: "SHEARS", "shears" tool(32,1);
    Rod: "WOOD ROD", "wooden_fishing_rod" tool(16,1);
    IronRod: "IRON ROD", "iron_fishing_rod" tool(48,2);
    Fish: "FISH", "fish";
    Fillet: "FISH MEAL", "cooked_fish";
    WoodSword: "WOOD SWORD", "wooden_sword" tool(24, 3);
    WoodAxe: "WOOD AXE", "wooden_axe" tool(18, 1);
    WoodPick: "WOOD PICK", "wooden_pickaxe" tool(18, 1);
    WoodShovel: "WOOD SPADE", "wooden_shovel" tool(18, 1);
    Dirt: "DIRT", "dirt";
    Sand: "SAND", "sand";
    GrassSeeds: "GRASS SEED", "seed";
    StoneShovel: "ROCK SPADE", "stone_shovel" tool(24, 1);
    IronShovel: "IRON SPADE", "iron_shovel" tool(56, 2);
    GemShovel: "GEM SPADE", "gem_shovel" tool(96, 3);
    StoneHoe: "STONE HOE", "stone_hoe" tool(36, 1);
    GemHoe: "GEM HOE", "gem_hoe" tool(96, 3);
    GoldSword: "GOLD SWORD", "gold_sword" tool(80, 7);
    GoldAxe: "GOLD AXE", "gold_axe" tool(76, 3);
    GoldPick: "GOLD PICK", "gold_pickaxe" tool(76, 3);
    GoldShovel: "GOLD SPADE", "gold_shovel" tool(76, 3);
    GoldHoe: "GOLD HOE", "gold_hoe" tool(84, 3);
}
const _: () = assert!(Item::ALL.len() <= 128);

impl Item {
    pub(super) fn hoe(self) -> bool {
        matches!(
            self,
            Self::Hoe | Self::StoneHoe | Self::IronHoe | Self::GoldHoe | Self::GemHoe
        )
    }

    pub(super) fn shovel(self) -> bool {
        matches!(
            self,
            Self::WoodShovel
                | Self::StoneShovel
                | Self::IronShovel
                | Self::GoldShovel
                | Self::GemShovel
        )
    }

    pub(super) fn armor(self) -> bool {
        matches!(
            self,
            Self::Leather | Self::IronArmor | Self::SnakeArmor | Self::GemArmor
        )
    }

    pub(super) fn bow(self) -> bool {
        matches!(self, Self::Bow | Self::IronBow | Self::GemBow)
    }

    pub(super) fn sword(self) -> bool {
        matches!(
            self,
            Self::WoodSword | Self::Sword | Self::IronSword | Self::GoldSword | Self::GemSword
        )
    }

    pub(super) fn tool(self) -> bool {
        self.durability() > 0
    }

    pub(super) fn limit(self) -> u8 {
        if self.tool() {
            1
        } else if self.food() > 0 {
            30
        } else if self.station()
            || matches!(
                self,
                Self::Chest | Self::Bed | Self::BlueBed | Self::Lantern
            )
        {
            10
        } else {
            99
        }
    }

    pub(super) fn station(self) -> bool {
        matches!(
            self,
            Self::Bench
                | Self::Furnace
                | Self::Anvil
                | Self::Oven
                | Self::Loom
                | Self::DyeVat
                | Self::Composter
        )
    }

    pub(super) fn food(self) -> u8 {
        match self {
            Self::Apple => 18,
            Self::Bread => 55,
            Self::Carrot | Self::Tomato => 10,
            Self::Potato => 5,
            Self::Baked => 32,
            Self::Fillet => 38,
            Self::Beef | Self::Pork => 16,
            Self::Steak | Self::Roast => 70,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stack {
    pub(crate) item: Item,
    pub(crate) count: u8,
    pub(super) uses: u8,
}

impl Stack {
    pub(crate) fn new(item: Item, count: u8) -> Self {
        assert!(count > 0 && count <= item.limit());
        Self {
            item,
            count,
            uses: item.durability(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Inventory<const N: usize> {
    pub(crate) slots: [Option<Stack>; N],
    pub(crate) selected: usize,
    pub(crate) open: bool,
    pub(super) moving: Option<usize>,
}

impl<const N: usize> Default for Inventory<N> {
    fn default() -> Self {
        Self {
            slots: [None; N],
            selected: 0,
            open: false,
            moving: None,
        }
    }
}

impl<const N: usize> Inventory<N> {
    pub(super) fn count(&self, item: Item) -> u16 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| u16::from(s.count))
            .sum()
    }

    pub(super) fn transfer<const M: usize>(
        &mut self,
        to: &mut Inventory<M>,
        single: bool,
    ) -> Result<(), &'static str> {
        let mut source = self.held().ok_or("EMPTY SLOT")?;
        let mut incoming = source;
        if single {
            incoming.count = 1;
        }
        let requested = incoming.count;
        to.take(&mut incoming);
        let moved = requested - incoming.count;
        if moved == 0 {
            return Err("NO SPACE");
        }
        source.count -= moved;
        self.slots[self.selected] = (source.count > 0).then_some(source);
        Ok(())
    }

    pub(super) fn held(&self) -> Option<Stack> {
        self.slots[self.selected]
    }

    pub(super) fn organize(&mut self, keys: &Buttons, start: usize) {
        if self.moving.is_some() {
            return;
        }
        if keys.just_pressed(Action::Half) {
            if let Some(mut stack) = self.held().filter(|s| s.count > 1)
                && let Some(i) = self.slots.iter().position(Option::is_none)
            {
                stack.count /= 2;
                self.slots[self.selected].as_mut().unwrap().count -= stack.count;
                self.slots[i] = Some(stack);
            }
        } else if keys.just_pressed(Action::Sort) {
            let slots = &mut self.slots[start..];
            slots.sort_by_key(|s| s.map_or(u8::MAX, |s| s.item as u8));
            let mut used = 0;
            for i in 0..slots.len() {
                let Some(mut stack) = slots[i].take() else {
                    break;
                };
                if used > 0 {
                    let last: &mut Stack = slots[used - 1].as_mut().unwrap();
                    if last.item == stack.item {
                        let n = stack.count.min(stack.item.limit() - last.count);
                        last.count += n;
                        stack.count -= n;
                    }
                }
                if stack.count > 0 {
                    slots[used] = Some(stack);
                    used += 1;
                }
            }
        }
    }

    pub(super) fn has_space(&self, item: Item) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.is_none_or(|s| s.item == item && s.count < item.limit()))
    }

    pub(super) fn move_item(&mut self) {
        if let Some(source) = self.moving.take() {
            self.slots.swap(source, self.selected);
        } else if self.held().is_some() {
            self.moving = Some(self.selected);
        }
    }

    /// Transfer what fits. The caller keeps the remainder on the ground.
    pub(super) fn take(&mut self, incoming: &mut Stack) {
        if incoming.count == 0 {
            return;
        }
        if !incoming.item.tool() {
            for slot in self
                .slots
                .iter_mut()
                .flatten()
                .filter(|s| s.item == incoming.item)
            {
                let n = incoming.count.min(slot.item.limit() - slot.count);
                slot.count += n;
                incoming.count -= n;
                if incoming.count == 0 {
                    return;
                }
            }
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(*incoming);
            incoming.count = 0;
        }
    }

    pub(super) fn remove_one(&mut self) -> Option<Stack> {
        let mut stack = self.held()?;
        self.slots[self.selected] = (stack.count > 1).then_some(Stack {
            count: stack.count - 1,
            ..stack
        });
        stack.count = 1;
        Some(stack)
    }

    pub(in crate::player) fn navigate(&mut self, keys: &Buttons) {
        if self.moving.is_some() && keys.just_pressed(Action::Cancel) {
            self.moving = None;
            return;
        }
        if keys.just_pressed(Action::Bag) || (self.open && keys.just_pressed(Action::Cancel)) {
            self.open = !self.open;
            self.moving = None;
            return;
        }
        for i in 0..6 {
            if keys.just_pressed(Action::Slot(i)) {
                self.selected = i;
            }
        }
        if !self.open {
            if keys.just_pressed(Action::Next) {
                self.selected = if self.selected >= 5 {
                    0
                } else {
                    self.selected + 1
                };
            } else if keys.just_pressed(Action::Previous) {
                self.selected = if (1..6).contains(&self.selected) {
                    self.selected - 1
                } else {
                    5
                };
            }
            return;
        }
        self.select(keys);
        self.organize(keys, 6);
        if keys.just_pressed(Action::MoveItem)
            || (self.moving.is_some() && keys.just_pressed(Action::Confirm))
        {
            self.move_item();
        } else if keys.just_pressed(Action::Confirm) {
            self.open = false;
        }
    }

    pub(super) fn select(&mut self, keys: &Buttons) {
        let dx = i32::from(keys.just_pressed(Action::Right))
            - i32::from(keys.just_pressed(Action::Left));
        let dy =
            i32::from(keys.just_pressed(Action::Down)) - i32::from(keys.just_pressed(Action::Up));
        let col = (self.selected as i32 % 6 + dx).rem_euclid(6);
        let row = (self.selected as i32 / 6 + dy).rem_euclid(N as i32 / 6);
        self.selected = (row * 6 + col) as usize;
    }
}

pub(super) fn stack_save(stack: Stack) -> StackSave {
    StackSave {
        item: stack.item,
        count: stack.count,
        uses: stack.uses,
    }
}

pub(super) fn inventory_save<const N: usize>(inv: &Inventory<N>) -> InventorySave {
    InventorySave {
        slots: inv.slots.iter().map(|slot| slot.map(stack_save)).collect(),
        selected: inv.selected,
    }
}

pub(super) fn validate_stack(save: &StackSave) -> Result<(), String> {
    if save.count == 0 || save.count > save.item.limit() {
        return Err(format!("invalid stack count for {:?}", save.item));
    }
    if save.item.tool() {
        if save.uses == 0 || save.uses > save.item.durability() {
            return Err(format!("invalid tool durability for {:?}", save.item));
        }
    } else if save.uses != 0 {
        return Err(format!("unexpected durability for {:?}", save.item));
    }
    Ok(())
}

pub(super) fn validate_inventory(save: &InventorySave, len: usize) -> Result<(), String> {
    if save.slots.len() != len {
        return Err(format!(
            "inventory has {} slots, expected {len}",
            save.slots.len()
        ));
    }
    if save.selected >= len {
        return Err(format!(
            "inventory selection {} is outside {len} slots",
            save.selected
        ));
    }
    for slot in save.slots.iter().flatten() {
        validate_stack(slot)?;
    }
    Ok(())
}

pub(super) fn stack_restore(save: &StackSave) -> Stack {
    Stack {
        item: save.item,
        count: save.count,
        uses: save.uses,
    }
}

pub(super) fn inventory_restore<const N: usize>(save: &InventorySave) -> Inventory<N> {
    let mut inv = Inventory::<N> {
        selected: save.selected,
        ..default()
    };
    for (i, slot) in save.slots.iter().enumerate() {
        inv.slots[i] = slot.as_ref().map(stack_restore);
    }
    inv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_a_move_never_removes_the_source_and_swaps_are_atomic() {
        let mut bag = Bag::default();
        bag.slots[0] = Some(Stack::new(Item::Wood, 3));
        bag.slots[1] = Some(Stack::new(Item::Stone, 2));
        let original = bag.slots;
        let press = |bag: &mut Bag, key| {
            let mut keys = ButtonInput::default();
            keys.press(key);
            bag.navigate(&keys);
        };
        for key in [Action::Bag, Action::MoveItem, Action::Left, Action::Cancel] {
            press(&mut bag, key);
        }
        assert!(bag.open && bag.moving.is_none());
        assert_eq!(bag.slots, original);
        for key in [
            Action::Slot(0),
            Action::MoveItem,
            Action::Right,
            Action::Confirm,
            Action::Confirm,
        ] {
            press(&mut bag, key);
        }
        assert!(!bag.open && bag.moving.is_none());
        assert_eq!(bag.held(), original[0]);
        assert_eq!(bag.slots[0], original[1]);
    }

    #[test]
    fn partial_pickups_keep_excess_and_tools_keep_wear() {
        let mut bag = Bag::default();
        bag.slots.fill(Some(Stack::new(Item::Stone, 99)));
        bag.slots[3] = Some(Stack::new(Item::Stone, 98));
        let mut loot = Stack::new(Item::Stone, 3);
        bag.take(&mut loot);
        bag.take(&mut loot);
        assert_eq!(loot.count, 2);
        assert_eq!(bag.slots[3].unwrap().count, 99);
        let mut axe = Stack::new(Item::Axe, 1);
        axe.uses = 3;
        bag.slots[1] = Some(axe);
        bag.take(&mut axe);
        assert_eq!(axe.count, 1);
        bag.slots[0] = None;
        bag.take(&mut axe);
        assert_eq!(axe.count, 0);
        assert_eq!(bag.remove_one().unwrap().uses, 3);
        assert!(bag.remove_one().is_none());
    }

    #[test]
    fn wooden_tools_keep_wear_through_storage_and_save() {
        for item in [
            Item::WoodSword,
            Item::WoodAxe,
            Item::WoodPick,
            Item::WoodShovel,
            Item::Hoe,
            Item::StoneShovel,
            Item::IronShovel,
            Item::GemShovel,
            Item::StoneHoe,
            Item::IronHoe,
            Item::GemHoe,
            Item::GoldSword,
            Item::GoldAxe,
            Item::GoldPick,
            Item::GoldShovel,
            Item::GoldHoe,
        ] {
            let mut bag = Bag::default();
            let mut tool = Stack::new(item, 1);
            tool.uses = 3;
            let encoded = ron::to_string(&stack_save(tool)).unwrap();
            let decoded: StackSave = ron::from_str(&encoded).unwrap();
            validate_stack(&decoded).unwrap();
            assert_eq!(stack_restore(&decoded), tool);
            bag.take(&mut tool);
            let mut chest = Chest::default();
            bag.transfer(&mut chest, false).unwrap();
            assert_eq!(chest.held().unwrap().uses, 3);
            let saved = inventory_save(&chest);
            validate_inventory(&saved, 36).unwrap();
            let mut restored = inventory_restore::<36>(&saved);
            restored.transfer(&mut bag, false).unwrap();
            let dropped = bag.remove_one().unwrap();
            assert_eq!(dropped.uses, 3);
            let mut pickup = dropped;
            bag.take(&mut pickup);
            assert_eq!(bag.held().unwrap().uses, 3);
        }
    }
}
