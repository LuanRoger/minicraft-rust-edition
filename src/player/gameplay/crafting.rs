use super::*;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub(super) enum Category {
    Supplies,
    Tools,
    Build,
    Home,
    Workshop,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    pub(super) id: String,
    pub station: Option<Item>,
    pub category: Category,
    pub inputs: Vec<(Item, u8)>,
    pub output: (Item, u8),
    pub discover: Option<Item>,
}

pub(super) static RECIPES: LazyLock<Vec<Recipe>> = LazyLock::new(|| {
    let recipes: Vec<Recipe> = ron::from_str(include_str!("../../../resources/recipes.ron"))
        .expect("resources/recipes.ron");
    for (i, r) in recipes.iter().enumerate() {
        let id = &r.id;
        assert!(
            !id.is_empty() && !recipes[..i].iter().any(|prev| prev.id == *id),
            "duplicate or empty recipe: {id}"
        );
        assert!(r.station.is_none_or(Item::station), "invalid station: {id}");
        assert!(
            !recipes[..i].iter().any(|other| other.station == r.station
                && other.output == r.output
                && other.inputs.len() == r.inputs.len()
                && other.inputs.iter().all(|input| r.inputs.contains(input))),
            "duplicate recipe definition: {id}"
        );
        assert!(
            (1..=3).contains(&r.inputs.len()) && r.output.1 > 0 && r.output.1 <= r.output.0.limit(),
            "invalid recipe quantities: {id}"
        );
        for (j, &(item, n)) in r.inputs.iter().enumerate() {
            assert!(
                n > 0
                    && usize::from(n) <= items::SLOTS * usize::from(item.limit())
                    && item != r.output.0
                    && !r.inputs[..j].iter().any(|&(other, _)| other == item),
                "invalid ingredient {item:?}: {id}"
            );
        }
    }
    for station in
        std::iter::once(None).chain(Item::ALL.iter().copied().filter(|s| s.station()).map(Some))
    {
        assert!(
            recipes.iter().any(|r| r.station == station),
            "no recipes for {station:?}"
        );
    }
    recipes
});

impl Recipe {
    pub(super) fn unlocked(&self, seen: u128) -> bool {
        self.discover
            .is_none_or(|item| seen & (1 << item as u8) != 0)
    }

    fn consume(&self, mut bag: Bag, times: u16, seen: u128) -> Result<Bag, &'static str> {
        if !self.unlocked(seen) {
            return Err("LOCKED");
        }
        if times == 0 {
            return Err("INVALID COUNT");
        }
        for &(item, n) in &self.inputs {
            let mut need = u16::from(n).checked_mul(times).ok_or("NEED ITEMS")?;
            // Empty smaller stacks first so a full bag gains every possible slot.
            while need > 0 {
                let slot = bag
                    .slots
                    .iter_mut()
                    .filter(|s| s.is_some_and(|stack| stack.item == item))
                    .min_by_key(|s| s.unwrap().count)
                    .ok_or("NEED ITEMS")?;
                let mut stack = slot.unwrap();
                let take = need.min(u16::from(stack.count)) as u8;
                need -= u16::from(take);
                stack.count -= take;
                *slot = (stack.count > 0).then_some(stack);
            }
        }
        Ok(bag)
    }

    /// The live bag is replaced only after every output fits.
    pub(super) fn craft(&self, bag: Bag, times: u16, seen: u128) -> Result<Bag, &'static str> {
        let mut bag = self.consume(bag, times, seen)?;
        let (item, count) = self.output;
        let mut left = u16::from(count).checked_mul(times).ok_or("BAG FULL")?;
        while left > 0 {
            let n = left.min(u16::from(item.limit())) as u8;
            left -= u16::from(n);
            let mut result = Stack::new(item, n);
            bag.take(&mut result);
            if result.count != 0 {
                return Err("BAG FULL");
            }
        }
        Ok(bag)
    }

    pub(super) fn max(&self, bag: Bag, seen: u128) -> u16 {
        if !self.unlocked(seen) {
            return 0;
        }
        let bound = self
            .inputs
            .iter()
            .map(|&(item, n)| bag.count(item) / u16::from(n))
            .min()
            .unwrap();
        // Availability is not monotone: a larger batch can empty a slot.
        let (item, count) = self.output;
        let capacity = items::SLOTS as u16 * u16::from(item.limit()) / u16::from(count);
        let mut n = bound.min(capacity);
        while n > 0 {
            let Ok(after) = self.consume(bag, n, seen) else {
                return 0;
            };
            // Smaller batches free at most this much room. Inputs never include the output.
            let room: u16 = after
                .slots
                .iter()
                .map(|slot| {
                    u16::from(match slot {
                        None => item.limit(),
                        Some(s) if s.item == item => item.limit() - s.count,
                        _ => 0,
                    })
                })
                .sum();
            let fits = room / u16::from(count);
            if fits >= n {
                return n;
            }
            n = fits;
        }
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::player) struct Book {
    pub station: Option<Item>,
    pub nearby: u128,
    pub(super) category: Option<Category>,
    pub selected: usize,
    pub times: u16,
}

impl Book {
    pub(super) fn available(self, recipe: &Recipe) -> bool {
        recipe
            .station
            .is_none_or(|s| self.nearby & (1 << s as u8) != 0)
    }

    pub(super) fn recipes(self) -> impl Iterator<Item = &'static Recipe> {
        // Direct interaction focuses a single workshop. The field guide also
        // lists distant stations, after everything usable at this location.
        [true, false].into_iter().flat_map(move |available| {
            RECIPES.iter().filter(move |r| {
                self.station.is_none_or(|s| r.station == Some(s))
                    && self.available(r) == available
                    && self.category.is_none_or(|c| c == r.category)
            })
        })
    }

    pub(super) fn current(self) -> &'static Recipe {
        self.recipes().nth(self.selected).unwrap()
    }

    pub(super) fn navigate(&mut self, keys: &Buttons, bag: Bag, seen: u128) {
        let dy =
            i32::from(keys.just_pressed(Action::Down)) - i32::from(keys.just_pressed(Action::Up));
        if keys.just_pressed(Action::Switch) {
            use Category::*;
            let mut list = [Supplies, Build, Home, Workshop, Tools]
                .into_iter()
                .map(Some)
                .chain([None])
                .cycle();
            list.find(|c| *c == self.category);
            self.category = list
                .find(|&category| (Self { category, ..*self }).recipes().next().is_some())
                .unwrap();
            self.selected = 0;
            self.times = 1;
        } else if dy != 0 {
            self.selected =
                (self.selected as i32 + dy).rem_euclid(self.recipes().count() as i32) as usize;
            self.times = 1;
        } else if !self.available(self.current()) {
            self.times = 1;
        } else if keys.just_pressed(Action::Maximum) {
            self.times = self.current().max(bag, seen).max(1);
        } else if keys.just_pressed(Action::Right) {
            self.times = (self.times + 1).min(self.current().max(bag, seen).max(1));
        } else if keys.just_pressed(Action::Left) {
            self.times = self.times.saturating_sub(1).max(1);
        }
    }
}
