//! Only the Surface supports cultivation. Timers belong to the session;
//! streamed chunks cache the last visible stage, never the harvest.
use super::*;
use crate::save::{CastSave, FarmSave, PlotSave};
use crate::world::Field;

pub(super) fn validate_save(save: &FarmSave) -> Result<(), String> {
    if !save.now.is_finite()
        || !save.rain_until.is_finite()
        || !save.wet_seconds.is_finite()
        || save.wet_seconds < 0.
    {
        return Err("invalid farm clock".into());
    }
    if let Some(cast) = save.cast
        && (!matches!(cast.rod, Item::Rod | Item::IronRod) || !cast.bite.is_finite())
    {
        return Err("invalid fishing cast".into());
    }
    let mut seen = std::collections::HashSet::new();
    for plot in &save.plots {
        if !seen.insert(plot.cell) {
            return Err("duplicate farm plot".into());
        }
        if let Some(seed) = plot.crop
            && !is_crop_seed(seed)
        {
            return Err("unknown crop seed".into());
        }
        if !plot.planted.is_finite()
            || !plot.rain_at_planting.is_finite()
            || !plot.watered_until.is_finite()
            || !plot.watered_seconds.is_finite()
            || plot.watered_seconds < 0.
        {
            return Err("invalid farm plot timer".into());
        }
    }
    Ok(())
}

pub(super) fn is_crop_seed(item: Item) -> bool {
    CROPS.iter().any(|crop| crop.seed == item)
}

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
struct Crop {
    seed: Item,
    seconds: f64,
    stages: &'static [Field],
    harvest: &'static [(Item, u8)],
}

const CROPS: &[Crop] = &[
    Crop {
        seed: Item::Seeds,
        seconds: 150.,
        harvest: &[(Item::Wheat, 2), (Item::Seeds, 2)],
        stages: &[
            Field::WheatSprout,
            Field::WheatLeaf,
            Field::WheatEar,
            Field::Wheat,
        ],
    },
    Crop {
        seed: Item::Carrot,
        seconds: 120.,
        harvest: &[(Item::Carrot, 3)],
        stages: &[Field::CarrotSprout, Field::CarrotLeaf, Field::Carrot],
    },
    Crop {
        seed: Item::Potato,
        seconds: 180.,
        harvest: &[(Item::Potato, 2)],
        stages: &[Field::PotatoSprout, Field::PotatoLeaf, Field::Potato],
    },
    Crop {
        seed: Item::Tomato,
        seconds: 135.,
        harvest: &[(Item::Tomato, 4)],
        stages: &[Field::TomatoSprout, Field::TomatoLeaf, Field::Tomato],
    },
    Crop {
        seed: Item::Acorn,
        seconds: 300.,
        harvest: &[],
        stages: &[],
    },
    Crop {
        seed: Item::Cactus,
        seconds: 240.,
        harvest: &[],
        stages: &[],
    },
];

#[derive(Default, Clone, Copy)]
pub(super) struct Plot {
    crop: Option<&'static Crop>,
    planted: f64,
    rain_at_planting: f64,
    watered_until: f64,
    watered_seconds: f64,
    irrigated: bool,
    fertilized: bool,
}

#[derive(Default)]
pub(super) struct Farm {
    pub(super) now: f64,
    rain_until: f64,
    wet_seconds: f64,
    next_refresh: f64,
    generated: u64,
    chunks: HashMap<IVec2, HashMap<IVec2, Plot>>,
    cast: Option<(IVec2, Item, f64)>,
}

fn owner(cell: IVec2) -> IVec2 {
    cell.div_euclid(IVec2::splat(SIDE))
}

impl Plot {
    fn wet(self, farm: &Farm) -> bool {
        self.irrigated || self.watered_until.max(farm.rain_until) > farm.now
    }

    fn progress(self, farm: &Farm) -> f64 {
        let Some(crop) = self.crop else { return 0. };
        let age = farm.now - self.planted;
        let watered = (self.watered_seconds - (self.watered_until - farm.now).max(0.)).max(0.);
        // Rain and a can share a single boost. Use the longer exposure
        // without retaining a weather history for every absent farm.
        let wet = if self.irrigated {
            age
        } else {
            watered.max(farm.wet_seconds - self.rain_at_planting)
        };
        let boost = if self.fertilized { 0.45 } else { 0. };
        ((age + wet) / crop.seconds + boost).min(1.)
    }

    fn feature(self, farm: &Farm) -> Feature {
        let field = match self.crop {
            None => Field::Empty,
            Some(crop) => {
                let progress = self.progress(farm);
                match crop.seed {
                    Item::Acorn => {
                        return if progress < 1. {
                            Feature::Sapling
                        } else {
                            Feature::Plant(Plant::Oak)
                        };
                    }
                    Item::Cactus => {
                        return if progress < 1. {
                            Feature::CactusBud
                        } else {
                            Feature::Plant(Plant::Cactus)
                        };
                    }
                    _ => crop.stages[(progress * (crop.stages.len() - 1) as f64) as usize],
                }
            }
        };
        if self.wet(farm) {
            Feature::Wet(field)
        } else {
            Feature::Dry(field)
        }
    }
}

impl Farm {
    pub(super) fn save_state(&self) -> FarmSave {
        let mut plots: Vec<PlotSave> = self
            .chunks
            .values()
            .flat_map(|plots| plots.iter())
            .map(|(&cell, plot)| PlotSave {
                cell: cell.to_array(),
                crop: plot.crop.map(|crop| crop.seed),
                planted: plot.planted,
                rain_at_planting: plot.rain_at_planting,
                watered_until: plot.watered_until,
                watered_seconds: plot.watered_seconds,
                irrigated: plot.irrigated,
                fertilized: plot.fertilized,
            })
            .collect();
        plots.sort_by_key(|plot| plot.cell);
        FarmSave {
            now: self.now,
            rain_until: self.rain_until,
            wet_seconds: self.wet_seconds,
            cast: self.cast.map(|(cell, rod, bite)| CastSave {
                cell: cell.to_array(),
                rod,
                bite,
            }),
            plots,
        }
    }

    pub(super) fn restore_state(&mut self, save: &FarmSave) {
        self.now = save.now;
        self.rain_until = save.rain_until;
        self.wet_seconds = save.wet_seconds;
        self.next_refresh = 0.;
        self.generated = 0;
        self.chunks.clear();
        for saved in &save.plots {
            let cell = IVec2::from_array(saved.cell);
            let crop = saved
                .crop
                .and_then(|seed| CROPS.iter().find(|crop| crop.seed == seed));
            let plot = Plot {
                crop,
                planted: saved.planted,
                rain_at_planting: saved.rain_at_planting,
                watered_until: saved.watered_until,
                watered_seconds: saved.watered_seconds,
                irrigated: saved.irrigated,
                fertilized: saved.fertilized,
            };
            self.chunks
                .entry(owner(cell))
                .or_default()
                .insert(cell, plot);
        }
        self.cast = save
            .cast
            .map(|cast| (IVec2::from_array(cast.cell), cast.rod, cast.bite));
    }

    pub(super) fn cancel_cast(&mut self) {
        self.cast = None;
    }

    #[cfg(feature = "debug-tools")]
    pub(super) fn inspect(&self, cell: IVec2) -> String {
        let Some(plot) = self.plot(cell) else {
            return format!("Surface gardens: {} chunks", self.chunks.len());
        };
        format!(
            "Surface {cell:?}: {:?}   {:.0}%   {}",
            plot.feature(self),
            100. * plot.progress(self),
            if plot.irrigated {
                "irrigated"
            } else if plot.wet(self) {
                "moist"
            } else {
                "dry"
            }
        )
    }

    pub(super) fn advance(&mut self, seconds: f64, raining: bool) {
        if raining {
            self.rain_until = self.now + seconds + 45.;
        }
        self.wet_seconds += (self.rain_until - self.now).clamp(0., seconds);
        self.now += seconds;
    }

    pub(super) fn plot(&self, cell: IVec2) -> Option<Plot> {
        self.chunks.get(&owner(cell))?.get(&cell).copied()
    }

    fn store(&mut self, stream: &mut Stream, cell: IVec2, plot: Plot) {
        let feature = plot.feature(self);
        self.chunks
            .entry(owner(cell))
            .or_default()
            .insert(cell, plot);
        if matches!(feature, Feature::Plant(_)) {
            // Fertilizer can finish growth immediately. Only refresh checks occupancy.
            self.next_refresh = self.now;
            return;
        }
        stream.cultivate(cell, Some(feature));
    }

    fn forget(&mut self, cell: IVec2) -> bool {
        let Some(chunk) = self.chunks.get_mut(&owner(cell)) else {
            return false;
        };
        if chunk.remove(&cell).is_none() {
            return false;
        }
        if chunk.is_empty() {
            self.chunks.remove(&owner(cell));
        }
        true
    }

    pub(super) fn remove(&mut self, stream: &mut Stream, cell: IVec2) -> bool {
        if stream.layer != Layer::Surface || !self.forget(cell) {
            return false;
        }
        stream.cultivate(cell, None);
        true
    }
}

impl Game {
    pub(super) fn refresh_farm(&mut self, stream: &mut Stream, player: &Player) {
        let farm = &mut self.farm;
        if farm.chunks.is_empty()
            || stream.layer != Layer::Surface
            || (farm.now < farm.next_refresh && farm.generated == stream.generated)
        {
            return;
        }
        farm.generated = stream.generated;
        farm.next_refresh = farm.now + 1.;
        let mut changes = Vec::new();
        for (key, (_, chunk)) in &stream.loaded {
            let Some(plots) = farm.chunks.get(key) else {
                continue;
            };
            for (&cell, &plot) in plots {
                let feature = plot.feature(farm);
                let local = cell - *key * SIDE;
                if chunk.tile(local.x, local.y).feature != Some(feature) {
                    changes.push((cell, feature));
                }
            }
        }
        for (cell, feature) in changes {
            if matches!(feature, Feature::Plant(_)) {
                if self.occupied(player, cell) {
                    continue;
                }
                self.farm.forget(cell);
            }
            stream.cultivate(cell, Some(feature));
        }
    }

    pub(super) fn wear_farm_tool(&mut self, cost: f32) {
        self.stats.spend(cost);
        self.wear();
    }

    pub(super) fn farm_tool(&mut self, item: Item, player: &Player, stream: &mut Stream) {
        let cell = Self::facing(player);
        let Some(tile) = stream.tile(cell) else {
            return;
        };
        let cost = match item {
            Item::StoneHoe | Item::StoneShovel => 5.,
            Item::IronHoe | Item::IronShovel => 3.,
            Item::GoldHoe | Item::GoldShovel => 2.5,
            Item::GemHoe | Item::GemShovel => 2.,
            Item::Shears => 5.,
            _ => 6.,
        };
        if self.stats.stamina < cost || self.stats.exhausted {
            return self.say("REST FIRST");
        }
        if item.shovel() {
            let (ground, drop) = match (tile.terrain, tile.feature) {
                (Terrain::Grass, None) => {
                    let roll = (cell.x as u32).wrapping_mul(0x9e3779b9)
                        ^ (cell.y as u32).wrapping_mul(0x85ebca6b)
                        ^ self.farm.now.to_bits() as u32;
                    (
                        Terrain::Dirt,
                        roll.is_multiple_of(5).then_some(Item::GrassSeeds),
                    )
                }
                (Terrain::Dirt, None) => (Terrain::Hole, Some(Item::Dirt)),
                (Terrain::Sand, None) => (Terrain::Hole, Some(Item::Sand)),
                (_, Some(Feature::Dry(Field::Empty) | Feature::Wet(Field::Empty))) => {
                    (Terrain::Dirt, None)
                }
                _ => return self.say("FACE CLEAR SOIL"),
            };
            if drop.is_some() && self.drops.len() >= MAX_DROPS {
                return self.say("COLLECT DROPS FIRST");
            }
            if matches!(tile.feature, Some(Feature::Dry(_) | Feature::Wet(_))) {
                self.farm.remove(stream, cell);
            }
            stream.set_terrain(cell, ground);
            if let Some(item) = drop {
                self.drops.push(Drop {
                    stack: Stack::new(item, 1),
                    pos: cell * TILE + 8,
                    age: 0.,
                    manual: false,
                });
            }
            self.wear_farm_tool(cost);
            self.fx.swing(cell, Some(item), player.facing);
            self.fx.burst(cell * TILE + 8, [178, 124, 68], 7);
            self.sound(crate::audio::Sound::MonsterHurt, Some(cell * TILE + 8));
            return self.say("DUG");
        }
        if item == Item::Shears {
            return self.shear(player, stream);
        }
        if matches!(item, Item::Rod | Item::IronRod) {
            if !water(tile) {
                return self.say("FACE WATER");
            }
            let pos = cell * TILE + 8;
            if let Some((at, rod, bite)) = self.farm.cast
                && at == cell
                && rod == item
                && self.farm.now < bite + 6.
            {
                if self.farm.now < bite {
                    return self.say("WAIT FOR A BITE");
                }
                if !self.produce(pos, &[(Item::Fish, 1)]) {
                    return;
                }
                self.farm.cast = None;
                self.wear_farm_tool(6.);
                self.fx.splash(pos, true);
                return self.say("CAUGHT FISH");
            }
            self.farm.cast = Some((
                cell,
                item,
                self.farm.now + if item == Item::Rod { 5. } else { 3. },
            ));
            self.fx.splash(pos, false);
            return self.say("CAST - WAIT FOR BITE");
        }
        if stream.layer != Layer::Surface
            || !matches!(tile.terrain, Terrain::Grass | Terrain::Dirt)
            || tile.feature.is_some()
        {
            return self.say("TILL CLEAR GRASS OR DIRT");
        }
        let mut irrigated = false;
        for y in -3..=3 {
            for x in -3..=3 {
                if x * x + y * y > 9 {
                    continue;
                }
                let Some(near) = stream.tile(cell + IVec2::new(x, y)) else {
                    return self.say("WAIT FOR LAND");
                };
                irrigated |= water(near);
            }
        }
        self.farm.store(
            stream,
            cell,
            Plot {
                irrigated,
                ..default()
            },
        );
        self.wear_farm_tool(cost);
        self.sound(crate::audio::Sound::MonsterHurt, Some(cell * TILE + 8));
        self.fx.swing(cell, Some(item), player.facing);
        self.fx.burst(cell * TILE + 8, [178, 124, 68], 7);
        self.say("TILLED - [Interact] PLANT");
    }

    pub(super) fn water_plot(&mut self, stream: &mut Stream, cell: IVec2) {
        if stream.tile(cell).is_some_and(water) {
            self.bag.slots[self.bag.selected].as_mut().unwrap().uses = Item::Can.durability();
            return self.say("CAN FILLED");
        }
        if self.bag.held().unwrap().uses == 0 {
            return self.say("REFILL AT WATER");
        }
        if self.stats.stamina < 3. || self.stats.exhausted {
            return self.say("REST FIRST");
        }
        let Some(mut plot) = self
            .farm
            .plot(cell)
            .filter(|_| stream.layer == Layer::Surface)
        else {
            return self.say("FACE A PLOT OR WATER");
        };
        if plot.wet(&self.farm) {
            return self.say("ALREADY WET");
        }
        plot.watered_until = self.farm.now + 90.;
        plot.watered_seconds += 90.;
        self.farm.store(stream, cell, plot);
        self.wear_farm_tool(3.);
        self.fx.swing(cell, Some(Item::Can), IVec2::ZERO);
        self.fx.burst(cell * TILE + 8, [107, 194, 255], 12);
        self.say("WATERED");
    }

    // Stage all stacks, including partial fits, before committing either side.
    pub(super) fn produce(&mut self, pos: IVec2, items: &[(Item, u8)]) -> bool {
        let mut bag = self.bag;
        let mut overflow = Vec::new();
        for &(item, n) in items {
            let mut stack = Stack::new(item, n);
            bag.take(&mut stack);
            if stack.count > 0 {
                overflow.push(Drop {
                    pos,
                    stack,
                    age: 0.,
                    manual: false,
                });
            }
        }
        if self.drops.len() + overflow.len() > MAX_DROPS {
            self.say("MAKE ROOM FIRST");
            return false;
        }
        self.bag = bag;
        self.drops.extend(overflow);
        true
    }

    pub(super) fn farm_interact(
        &mut self,
        keys: &Buttons,
        player: &Player,
        stream: &mut Stream,
    ) -> bool {
        let cell = Self::facing(player);
        let held = self.bag.held().map(|s| s.item);
        let use_key = keys.just_pressed(Action::Interact);
        if let Some((at, rod, bite)) = self.farm.cast {
            if at != cell || held != Some(rod) || self.farm.now >= bite + 6. {
                self.farm.cast = None;
            } else {
                self.hint = if self.farm.now >= bite {
                    "BITE! [Use] REEL"
                } else {
                    "FISHING..."
                };
            }
        }
        if self.feed(player, stream, use_key) {
            return use_key;
        }
        let Some(tile) = stream.tile(cell) else {
            return false;
        };
        if matches!(held, Some(Item::Dirt | Item::Sand))
            && tile.terrain == Terrain::Hole
            && tile.feature.is_none()
        {
            self.hint = "[Interact] FILL HOLE";
            if use_key {
                let ground = if held == Some(Item::Dirt) {
                    Terrain::Dirt
                } else {
                    Terrain::Sand
                };
                self.bag.remove_one();
                stream.set_terrain(cell, ground);
                self.say("FILLED");
            }
            return use_key;
        }
        if stream.layer != Layer::Surface {
            return false;
        }
        if held == Some(Item::GrassSeeds) && tile.terrain == Terrain::Dirt && tile.feature.is_none()
        {
            self.hint = "[Interact] PLANT GRASS";
            if use_key {
                self.bag.remove_one();
                stream.set_terrain(cell, Terrain::Grass);
                self.say("PLANTED GRASS");
            }
            return use_key;
        }
        let crop = CROPS.iter().find(|c| Some(c.seed) == held);
        let pos = cell * TILE + 8;
        let existing = self.farm.plot(cell);
        let mut plot = existing.unwrap_or_default();
        if let Some(growing) = plot.crop {
            let ready = plot.progress(&self.farm) >= 1.;
            self.hint = if ready && !growing.stages.is_empty() {
                "[Interact] HARVEST"
            } else if held == Some(Item::Fertilizer) && !plot.fertilized {
                "[Interact] FERTILIZE"
            } else if plot.wet(&self.farm) {
                "GROWING - WET"
            } else {
                "GROWING - DRY"
            };
            if !use_key {
                return false;
            }
            if ready && !growing.harvest.is_empty() {
                if !self.produce(pos, growing.harvest) {
                    return true;
                }
                plot.crop = None;
                plot.fertilized = false;
                self.sound(crate::audio::Sound::MonsterHurt, Some(pos));
                self.fx.burst(pos, [245, 202, 86], 12);
                self.say("HARVESTED");
            } else if !ready && held == Some(Item::Fertilizer) && !plot.fertilized {
                plot.fertilized = true;
                self.bag.remove_one();
                self.fx.burst(pos, [171, 222, 94], 8);
                self.say("FERTILIZED");
            } else {
                self.say("STILL GROWING");
                return true;
            }
            self.farm.store(stream, cell, plot);
            return true;
        } else if existing.is_some() {
            self.hint = if plot.wet(&self.farm) {
                "WET [Interact] PLANT [Remove] RESTORE"
            } else {
                "DRY [Interact] PLANT [Remove] RESTORE"
            };
            if keys.just_pressed(Action::Remove) {
                self.farm.remove(stream, cell);
                self.say("SOIL RESTORED");
                return true;
            }
            if !use_key {
                return false;
            }
            let Some(crop) = crop.filter(|c| !c.stages.is_empty()) else {
                self.say("USE SEEDS OR VEG");
                return true;
            };
            plot.crop = Some(crop);
        } else {
            if tile.feature.is_some() {
                return false;
            }
            if held == Some(Item::Flower) && tile.terrain == Terrain::Grass {
                self.hint = "[Interact] PLANT FLOWER";
                if !use_key {
                    return false;
                }
                self.bag.remove_one();
                stream.cultivate(cell, Some(Feature::Plant(Plant::Daisy)));
                self.fx.burst(pos, [224, 233, 162], 6);
                return true;
            }
            let Some(crop) = crop else { return false };
            if !crop.stages.is_empty() {
                return false;
            }
            self.hint = "[Interact] PLANT";
            if !use_key {
                return false;
            }
            let suitable = if crop.seed == Item::Cactus {
                Terrain::Sand
            } else {
                Terrain::Grass
            };
            if tile.terrain != suitable
                || self.occupied(player, cell)
                || IVec2::AXES.into_iter().any(|axis| {
                    [-1, 1].into_iter().any(|d| {
                        stream.tile(cell + axis * d).is_none_or(|t| {
                            !passable(t)
                                || matches!(t.feature, Some(Feature::Sapling | Feature::CactusBud))
                        })
                    })
                })
            {
                self.say(if crop.seed == Item::Cactus {
                    "NEED OPEN SAND"
                } else {
                    "NEED OPEN GRASS"
                });
                return true;
            }
            plot.crop = Some(crop);
        }
        self.bag.remove_one();
        plot.planted = self.farm.now;
        plot.watered_seconds = (plot.watered_until - self.farm.now).max(0.);
        plot.rain_at_planting = self.farm.wet_seconds;
        self.fx.burst(pos, [122, 195, 77], 6);
        self.say("PLANTED");
        self.farm.store(stream, cell, plot);
        true
    }
}
