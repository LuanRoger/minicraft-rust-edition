use super::*;

pub(super) const SLOTS: usize = 12;
pub(super) const DURABILITY: u8 = 24;
const STACK: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Item {
    Axe,
    Pick,
    Apple,
    Wood,
    Stone,
    Cactus,
    Flower,
    Seeds,
    Iron,
    Gold,
    Gem,
    Lapis,
    Cloud,
    Obsidian,
}

impl Item {
    pub(super) fn name(self) -> &'static str {
        [
            "AXE", "PICKAXE", "APPLE", "WOOD", "STONE", "CACTUS", "FLOWER", "SEEDS", "IRON ORE",
            "GOLD ORE", "GEM", "LAPIS", "SKY ORE", "OBSIDIAN",
        ][self as usize]
    }

    pub(super) fn tool(self) -> bool {
        matches!(self, Self::Axe | Self::Pick)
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
        assert!(count > 0 && count <= if item.tool() { 1 } else { STACK });
        Self {
            item,
            count,
            uses: if item.tool() { DURABILITY } else { 0 },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bag {
    pub(crate) slots: [Option<Stack>; SLOTS],
    pub(crate) selected: usize,
    pub(crate) open: bool,
    pub(super) moving: Option<usize>,
}

impl Default for Bag {
    fn default() -> Self {
        let mut slots = [None; SLOTS];
        slots[0] = Some(Stack::new(Item::Axe, 1));
        slots[1] = Some(Stack::new(Item::Pick, 1));
        slots[2] = Some(Stack::new(Item::Apple, 2));
        Self {
            slots,
            selected: 0,
            open: false,
            moving: None,
        }
    }
}

impl Bag {
    pub(super) fn held(&self) -> Option<Stack> {
        self.slots[self.selected]
    }

    pub(super) fn has_space(&self, item: Item) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.is_none_or(|s| s.item == item && !item.tool() && s.count < STACK))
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
        if !incoming.item.tool() {
            for slot in self
                .slots
                .iter_mut()
                .flatten()
                .filter(|s| s.item == incoming.item)
            {
                let n = incoming.count.min(STACK - slot.count);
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

    pub(in crate::player) fn navigate(&mut self, keys: &ButtonInput<KeyCode>) {
        use KeyCode::*;
        let pressed = |a, b| keys.just_pressed(a) || keys.just_pressed(b);
        if self.moving.is_some() && keys.just_pressed(Escape) {
            self.moving = None;
            return;
        }
        if pressed(KeyE, Tab) || (self.open && keys.just_pressed(Escape)) {
            self.open = !self.open;
            self.moving = None;
            return;
        }
        for (i, key) in [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6]
            .iter()
            .enumerate()
        {
            if keys.just_pressed(*key) {
                self.selected = i;
            }
        }
        if !self.open {
            return;
        }
        let dx = i32::from(pressed(KeyD, ArrowRight)) - i32::from(pressed(KeyA, ArrowLeft));
        let dy = i32::from(pressed(KeyS, ArrowDown)) - i32::from(pressed(KeyW, ArrowUp));
        let col = (self.selected as i32 % 6 + dx).rem_euclid(6);
        let row = (self.selected as i32 / 6 + dy).rem_euclid(2);
        self.selected = (row * 6 + col) as usize;
        if keys.just_pressed(KeyM) || (self.moving.is_some() && keys.just_pressed(Enter)) {
            self.move_item();
        } else if keys.just_pressed(Enter) {
            self.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_a_move_never_removes_the_source_and_swaps_are_atomic() {
        use KeyCode::*;
        let mut bag = Bag::default();
        let original = bag.slots;
        let press = |bag: &mut Bag, key| {
            let mut keys = ButtonInput::default();
            keys.press(key);
            bag.navigate(&keys);
        };
        for key in [KeyE, KeyM, ArrowLeft, Escape] {
            press(&mut bag, key);
        }
        assert!(bag.open && bag.moving.is_none());
        assert_eq!(bag.slots, original);
        for key in [Digit1, KeyM, ArrowRight, Enter, Enter] {
            press(&mut bag, key);
        }
        assert!(!bag.open && bag.moving.is_none());
        assert_eq!(bag.held(), original[0]);
        assert_eq!(bag.slots[0], original[1]);
    }

    #[test]
    fn partial_pickups_keep_excess_and_tools_keep_wear() {
        let mut bag = Bag::default();
        bag.slots.fill(Some(Stack::new(Item::Stone, 9)));
        bag.slots[3] = Some(Stack::new(Item::Stone, 8));
        let mut loot = Stack::new(Item::Stone, 3);
        bag.take(&mut loot);
        bag.take(&mut loot);
        assert_eq!(loot.count, 2);
        assert_eq!(bag.slots[3].unwrap().count, 9);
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
}
