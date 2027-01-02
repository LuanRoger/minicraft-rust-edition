use super::*;

#[test]
fn audio_event_queue_is_bounded_and_keeps_important_events() {
    let mut game = Game::default();
    for _ in 0..40 {
        game.sound(crate::audio::Sound::Pickup, None);
    }
    assert_eq!(game.audio.len(), 32);
    game.sound(crate::audio::Sound::Death, None);
    assert_eq!(game.audio.len(), 32);
    assert!(
        game.audio
            .iter()
            .any(|event| matches!(event.sound, crate::audio::Sound::Death))
    );
}

#[test]
fn inventory_audio_only_follows_actual_navigation_changes() {
    let mut game = Game::default();
    let mut keys = Buttons::default();
    game.navigate_bag(&keys);
    assert!(game.audio.is_empty());
    keys.press(Action::Bag);
    game.navigate_bag(&keys);
    assert!(matches!(game.audio[0].sound, crate::audio::Sound::Confirm));
    game.audio.clear();
    keys.reset_all();
    keys.press(Action::Right);
    game.navigate_bag(&keys);
    assert!(matches!(game.audio[0].sound, crate::audio::Sound::Select));
}
use crate::world;
use std::time::Duration;

mod journey;

fn recipe(id: &str) -> &'static crafting::Recipe {
    crafting::RECIPES.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn wooden_recipes_require_discovery_wood_and_workbench() {
    let seen = 1 << Item::Wood as u8;
    let mut bag = Bag::default();
    bag.slots[0] = Some(Stack::new(Item::Wood, 5));
    for (id, item) in [
        ("wood_sword", Item::WoodSword),
        ("wood_axe", Item::WoodAxe),
        ("wood_pick", Item::WoodPick),
        ("wood_shovel", Item::WoodShovel),
        ("hoe", Item::Hoe),
    ] {
        let r = recipe(id);
        assert_eq!(r.station, Some(Item::Bench));
        assert_eq!(r.inputs, [(Item::Wood, 5)]);
        assert_eq!(r.craft(bag, 1, 0), Err("LOCKED"));
        let distant = crafting::Book {
            station: None,
            nearby: 0,
            category: None,
            selected: 0,
            times: 1,
        };
        assert!(!distant.available(r));
        assert!(
            crafting::Book {
                nearby: 1 << Item::Bench as u8,
                ..distant
            }
            .available(r)
        );
        let crafted = r.craft(bag, 1, seen).unwrap();
        assert_eq!(crafted.count(Item::Wood), 0);
        assert_eq!(crafted.count(item), 1);
        assert_eq!(r.craft(crafted, 1, seen), Err("NEED ITEMS"));
        assert_eq!(item.limit(), 1);
    }
}

#[test]
fn soil_tools_follow_existing_tier_recipes_and_discovery() {
    use Item::*;
    for (id, item, station, ingredients, discover) in [
        (
            "stone_shovel",
            StoneShovel,
            None,
            vec![(Stone, 3), (Wood, 1)],
            None,
        ),
        (
            "stone_hoe",
            StoneHoe,
            None,
            vec![(Stone, 2), (Wood, 1)],
            None,
        ),
        (
            "iron_shovel",
            IronShovel,
            Some(Anvil),
            vec![(Ingot, 2), (Wood, 1)],
            None,
        ),
        (
            "gem_shovel",
            GemShovel,
            Some(Anvil),
            vec![(Gem, 2), (Bullion, 1), (Ingot, 1)],
            Some(Gem),
        ),
        (
            "gem_hoe",
            GemHoe,
            Some(Anvil),
            vec![(Gem, 2), (Bullion, 1), (Ingot, 1)],
            Some(Gem),
        ),
    ] {
        let r = recipe(id);
        assert_eq!(r.output, (item, 1));
        assert_eq!(r.station, station);
        assert_eq!(r.inputs, ingredients);
        assert_eq!(r.discover, discover);
        let book = crafting::Book {
            station: None,
            nearby: 0,
            category: None,
            selected: 0,
            times: 1,
        };
        assert_eq!(book.available(r), station.is_none());
        if let Some(station) = station {
            assert!(
                crafting::Book {
                    nearby: 1 << station as u8,
                    ..book
                }
                .available(r)
            );
        }
        let mut bag = Bag::default();
        for (i, &(part, n)) in r.inputs.iter().enumerate() {
            bag.slots[i] = Some(Stack::new(part, n));
        }
        if discover.is_some() {
            assert_eq!(r.craft(bag, 1, 0), Err("LOCKED"));
        }
        let made = r.craft(bag, 1, u128::MAX).unwrap();
        assert_eq!(made.count(item), 1);
        for &(part, _) in &r.inputs {
            assert_eq!(made.count(part), 0);
        }
        assert_eq!(r.craft(made, 1, u128::MAX), Err("NEED ITEMS"));
    }
}

#[test]
fn gold_recipes_require_anvil_gold_discovery_and_ingredients() {
    use Item::*;
    for (id, item, bars) in [
        ("gold_sword", GoldSword, 3),
        ("gold_axe", GoldAxe, 2),
        ("gold_pick", GoldPick, 2),
        ("gold_shovel", GoldShovel, 2),
        ("gold_hoe", GoldHoe, 1),
    ] {
        let r = recipe(id);
        assert_eq!(r.station, Some(Anvil));
        assert_eq!(r.discover, Some(Bullion));
        assert_eq!(r.inputs, [(Bullion, bars), (Wood, 1)]);
        let book = crafting::Book {
            station: None,
            nearby: 0,
            category: None,
            selected: 0,
            times: 1,
        };
        assert!(!book.available(r));
        assert!(
            crafting::Book {
                nearby: 1 << Anvil as u8,
                ..book
            }
            .available(r)
        );
        let mut bag = Bag::default();
        bag.slots[0] = Some(Stack::new(Bullion, bars));
        bag.slots[1] = Some(Stack::new(Wood, 1));
        assert_eq!(r.craft(bag, 1, 0), Err("LOCKED"));
        let made = r.craft(bag, 1, 1 << Bullion as u8).unwrap();
        assert_eq!(made.count(item), 1);
        assert_eq!(made.count(Bullion), 0);
        assert_eq!(made.count(Wood), 0);
        assert_eq!(r.craft(made, 1, 1 << Bullion as u8), Err("NEED ITEMS"));
    }
}

#[test]
fn gold_tools_harvest_with_reduced_stamina_and_preserve_ore_gates() {
    for (item, target_tool, loot) in [
        (Item::GoldAxe, Item::Axe, Item::Wood),
        (Item::GoldPick, Item::Pick, Item::Stone),
    ] {
        let (mut stream, _) = fixture();
        let mut game = Game::default();
        game.bag.slots[0] = Some(Stack::new(item, 1));
        game.target = Some(Target {
            cell: IVec2::ZERO,
            loot,
            tool: Some(target_tool),
            hits: 8,
        });
        game.strike(&mut stream);
        assert_eq!(game.hits, 6);
        assert_eq!(game.stats.stamina, STAMINA - 6.);
        assert_eq!(game.bag.held().unwrap().uses, item.durability() - 1);
    }
}

#[test]
fn gold_tools_break_after_their_last_use() {
    for item in [
        Item::GoldSword,
        Item::GoldAxe,
        Item::GoldPick,
        Item::GoldShovel,
        Item::GoldHoe,
    ] {
        let mut game = Game::default();
        game.bag.slots[0] = Some(Stack {
            uses: 1,
            ..Stack::new(item, 1)
        });
        game.wear();
        assert!(game.bag.held().is_none());
        assert_eq!(game.broken.unwrap().0, item);
    }
}

#[test]
#[ignore = "opt-in release transfer benchmark"]
fn inventory_cpu() {
    use std::{hint::black_box, time::Instant};
    let mut source = Bag::default();
    source.slots[0] = Some(Stack::new(Item::Wood, 8));
    let mut target = items::Chest::default();
    target.slots.fill(Some(Stack::new(Item::Stone, 8)));
    target.slots[11] = Some(Stack::new(Item::Wood, 1));
    let mut samples = [0.; 101];
    for t in &mut samples {
        let start = Instant::now();
        for _ in 0..10000 {
            let (mut from, mut to) = black_box((source, target));
            from.transfer(&mut to, false).unwrap();
            black_box((from, to));
        }
        *t = start.elapsed().as_secs_f64() * 1e5;
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "transfer median / p95 ns = {} / {}",
        samples[50], samples[95]
    );
}

#[test]
#[ignore = "opt-in release crafting benchmark"]
fn crafting_cpu() {
    use std::{hint::black_box, time::Instant};
    let mut bag = Bag::default();
    bag.slots[3] = Some(Stack::new(Item::Wood, 9));
    bag.slots[4] = Some(Stack::new(Item::Stone, 7));
    let book = crafting::Book {
        nearby: 1 << Item::Bench as u8,
        station: Some(Item::Bench),
        category: None,
        selected: 0,
        times: 1,
    };
    let mut samples = [0.; 101];
    for t in &mut samples {
        let start = Instant::now();
        for _ in 0..1000 {
            let craftable: u16 = book.recipes().map(|r| r.max(black_box(bag), 0)).sum();
            black_box(craftable);
        }
        *t = start.elapsed().as_secs_f64() * 1000.;
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "bench availability median / p95 us = {} / {}",
        samples[50], samples[95]
    );
}

#[test]
fn batches_use_post_consumption_capacity_and_never_partially_commit() {
    use Item::*;
    let mut bag = Bag::default();
    bag.slots.fill(Some(Stack::new(Stone, 9)));
    bag.slots[0] = Some(Stack::new(Wood, 2));
    let split = recipe("split");
    assert_eq!(split.craft(bag, 1, 0), Err("BAG FULL"));
    assert_eq!(split.max(bag, 0), 2);
    assert_eq!(
        split.craft(bag, 2, 0).unwrap().held(),
        Some(Stack::new(Plank, 8))
    );
    assert_eq!(split.craft(bag, 3, 0), Err("NEED ITEMS"));
    assert_eq!(split.craft(bag, 0, 0), Err("INVALID COUNT"));
    assert_eq!(bag.held(), Some(Stack::new(Wood, 2)));
    bag.slots[0] = Some(Stack::new(Wood, 3));
    assert_eq!(split.max(bag, 0), 3);
    bag.slots[1] = Some(Stack::new(Wood, 1));
    assert_eq!(split.craft(bag, 1, 0).unwrap().count(Plank), 4);
    bag.slots[1] = Some(Stack::new(Plank, 6));
    assert_eq!(split.craft(bag, 3, 0).unwrap().count(Plank), 18);
    bag.slots[0] = Some(Stack::new(Plank, 2));
    bag.slots[1] = Some(Stack::new(Plank, 2));
    let chest = recipe("chest").craft(bag, 1, 0).unwrap();
    assert_eq!(chest.count(Plank), 0);
    assert_eq!(chest.count(Chest), 1);
}

#[test]
fn max_crafts_a_batch_that_frees_its_own_slot() {
    let (mut stream, player) = fixture();
    let mut game = Game::default();
    game.bag.slots.fill(Some(Stack::new(Item::Stone, 9)));
    game.bag.slots[0] = Some(Stack::new(Item::Wood, 2));
    let before = game.bag;
    for key in [
        Action::Craft,
        Action::Right,
        Action::Left,
        Action::Confirm,
        Action::Maximum,
        Action::Confirm,
    ] {
        let mut keys = ButtonInput::default();
        keys.press(key);
        assert!(game.interact(&keys, &player, &mut stream, &mut default(), &mut default()));
        if key == Action::Maximum {
            assert_eq!(game.bag, before);
            let Some(Menu::Craft(book)) = game.menu else {
                panic!("expected recipe list")
            };
            assert_eq!(book.times, 2);
        }
    }
    assert_eq!(game.bag.held(), Some(Stack::new(Item::Plank, 8)));
    assert_eq!(game.bag.count(Item::Wood), 0);
}

#[test]
fn registry_is_reachable_and_forge_unlocks_better_tools() {
    use Item::*;
    let mut reachable = vec![
        Wood, Stone, Iron, Gold, Cactus, Flower, Seeds, Lapis, Cloud, Gem, Obsidian, Apple, Hide,
        Scale, Beef, Pork, Acorn, Wheat, Carrot, Potato, Tomato, Fish, Dirt, Sand, GrassSeeds,
    ];
    for _ in 0..Item::ALL.len() {
        for r in crafting::RECIPES.iter() {
            if r.station.is_none_or(|s| reachable.contains(&s))
                && r.discover.is_none_or(|s| reachable.contains(&s))
                && r.inputs.iter().all(|(item, _)| reachable.contains(item))
                && !reachable.contains(&r.output.0)
            {
                reachable.push(r.output.0);
            }
        }
    }
    for &item in Item::ALL {
        assert!(reachable.contains(&item), "{item:?}");
        if let Some(kind) = item.structure() {
            assert_eq!(Item::recovered(kind), item);
        }
        assert!(!item.station() || crafting::RECIPES.iter().any(|r| r.station == Some(item)));
    }
    let mut bag = Bag::default();
    for (i, (item, n)) in [(Wood, 7), (Iron, 3), (Stone, 8)].into_iter().enumerate() {
        bag.slots[3 + i] = Some(Stack::new(item, n));
    }
    for (id, n) in [
        ("split", 1),
        ("bench", 1),
        ("furnace", 1),
        ("smelt_iron", 3),
    ] {
        bag = recipe(id).craft(bag, n, 0).unwrap();
    }
    assert_eq!(recipe("anvil").craft(bag, 1, 0), Err("LOCKED"));
    let seen = 1 << Ingot as u8;
    let bag = recipe("anvil").craft(bag, 1, seen).unwrap();
    let bag = recipe("iron_pick").craft(bag, 1, seen).unwrap();
    assert_eq!(bag.count(IronPick), 1);
    assert!(IronPick.durability() > Pick.durability());
}

#[test]
fn developer_input_blocks_menu_and_menu_consumes_harvest_and_drop() {
    let (stream, player) = fixture();
    let mut app = App::new();
    app.world_mut().spawn(player);
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(20));
    app.insert_resource(stream)
        .init_resource::<WorldConfig>()
        .insert_resource(Game {
            blocked: true,
            ..default()
        })
        .init_resource::<Buttons>()
        .init_resource::<Weather>()
        .init_resource::<WorldClock>()
        .insert_resource(time)
        .add_systems(Update, play);
    app.world_mut()
        .resource_mut::<Buttons>()
        .press(Action::Craft);
    app.update();
    assert!(app.world().resource::<Game>().menu.is_none());
    app.world_mut().resource_mut::<Game>().blocked = false;
    app.update();
    assert!(app.world().resource::<Game>().menu.is_some());
    let mut keys = app.world_mut().resource_mut::<Buttons>();
    keys.reset_all();
    keys.press(Action::Use);
    keys.press(Action::Drop);
    keys.press(Action::Switch);
    app.update();
    let game = app.world().resource::<Game>();
    assert_eq!(game.bag, Bag::default());
    assert_eq!(game.hits, 0);
    assert!(game.drops.is_empty());
    let Some(Menu::Craft(book)) = game.menu else {
        panic!("expected recipe list")
    };
    assert_eq!(book.category, Some(crafting::Category::Supplies));
}

#[test]
fn ore_gates_and_power_use_the_equipped_tool() {
    let (mut stream, _) = fixture();
    let mut game = Game::default();
    let mut target = Target {
        cell: IVec2::ZERO,
        loot: Item::Gem,
        tool: Some(Item::Pick),
        hits: 3,
    };
    game.bag.selected = 1;
    assert_eq!(target.needs(&game.bag), Some("NEED IRON PICK"));
    game.bag.slots[1] = Some(Stack::new(Item::IronPick, 1));
    assert_eq!(target.needs(&game.bag), None);
    game.target = Some(target);
    game.strike(&mut stream);
    assert_eq!(game.hits, 2);
    assert_eq!(game.bag.held().unwrap().uses, 55);
    target.loot = Item::Obsidian;
    assert_eq!(target.needs(&game.bag), Some("NEED GEM PICK"));
    game.bag.slots[1] = Some(Stack::new(Item::GemPick, 1));
    assert_eq!(target.needs(&game.bag), None);
}

#[test]
fn sleeping_at_night_advances_front_and_vitals_once() {
    let mut game = Game::default();
    let (mut stream, mut player) = fixture();
    let cell = (1..60)
        .map(|x| IVec2::new(x, 2))
        .find(|&p| stream.tile(p).unwrap().feature.is_none())
        .unwrap();
    stream.build(cell, Some(Structure::Bed));
    player.facing = IVec2::NEG_Y;
    player.feet = ((cell + IVec2::Y) * 16 + 8).as_dvec2();
    let mut keys = ButtonInput::default();
    keys.press(Action::Interact);
    let mut weather = Weather::default();
    let mut clock = WorldClock::default();
    clock.seek(12.);
    game.interact(&keys, &player, &mut stream, &mut clock, &mut weather);
    assert_eq!(weather.tick, 0);
    game.stats.health = 4;
    game.stats.stamina = 0.;
    clock.seek(21.);
    game.interact(&keys, &player, &mut stream, &mut clock, &mut weather);
    assert_eq!(clock.fraction, 0.25);
    assert!(weather.tick > 0);
    assert_eq!(
        (game.stats.hunger, game.stats.health, game.stats.stamina),
        (90., 9, STAMINA)
    );
}

#[test]
fn maximum_matches_exhaustive_transactions_with_fragmented_stacks() {
    for recipe in crafting::RECIPES.iter() {
        for empty in 0..=3 {
            let mut bag = Bag::default();
            bag.slots.fill(None);
            for (i, slot) in bag.slots.iter_mut().enumerate().skip(empty) {
                let item = if i % 5 == 0 {
                    recipe.output.0
                } else {
                    recipe.inputs[i % recipe.inputs.len()].0
                };
                *slot = Some(Stack::new(item, 1 + (i as u8 * 7) % item.limit()));
            }
            let bound = recipe
                .inputs
                .iter()
                .map(|&(item, n)| bag.count(item) / u16::from(n))
                .min()
                .unwrap();
            let expected = (1..=bound)
                .rev()
                .find(|&n| recipe.craft(bag, n, u128::MAX).is_ok())
                .unwrap_or(0);
            assert_eq!(recipe.max(bag, u128::MAX), expected, "{}", recipe.id);
        }
    }
}

#[test]
fn large_batches_and_protected_deposits_conserve_stacks() {
    use Action::{Deposit, Half, Matching, Sort};
    use Item::*;
    let mut game = Game::default();
    game.bag.slots.fill(Some(Stack::new(Wood, 99)));
    assert_eq!(game.bag.count(Wood), 2376);
    let split = recipe("split");
    assert_eq!(split.max(game.bag, 0), 0);
    game.bag.slots[6..].fill(None);
    assert_eq!(split.max(game.bag, 0), 594);
    assert_eq!(split.craft(game.bag, 594, 0).unwrap().count(Plank), 2376);
    assert!(split.craft(game.bag, u16::MAX, 0).is_err());
    let (mut stream, player) = fixture();
    let cell = IVec2::ZERO;
    let mut chest = items::Chest::default();
    chest.slots[35] = Some(Stack::new(Wood, 98));
    game.chests.insert((game.layer, cell), chest);
    game.menu = Some(Menu::Storage {
        cell,
        storing: true,
    });
    game.bag.slots[6] = Some(Stack::new(Wood, 99));
    game.bag.slots[7] = Some(Stack::new(Stone, 30));
    game.bag.slots[8] = Some(Stack::new(Axe, 1));
    game.bag.selected = 6;
    for key in [Half, Sort, Matching, Deposit] {
        let mut keys = ButtonInput::default();
        keys.press(key);
        game.interact(&keys, &player, &mut stream, &mut default(), &mut default());
        let chest = game.storage().unwrap();
        assert_eq!(game.bag.count(Wood) + chest.count(Wood), 791);
        assert_eq!(game.bag.count(Axe), 1);
        assert_eq!(game.bag.count(Stone), if key == Deposit { 0 } else { 30 });
        if key == Half {
            assert_eq!(game.bag.held().unwrap().count, 50);
        }
        if key == Matching {
            assert_eq!(chest.slots[35].unwrap().count, 99);
        }
    }
    assert_eq!(game.bag.count(Wood), 594);
}

#[test]
fn storage_moves_only_what_fits_and_preserves_wear() {
    let mut bag = Bag::default();
    bag.slots[0] = Some(Stack::new(Item::Axe, 1));
    bag.slots[2] = Some(Stack::new(Item::Apple, 2));
    bag.slots[0].as_mut().unwrap().uses = 2;
    let mut chest = items::Chest::default();
    chest.slots.fill(Some(Stack::new(Item::Stone, 99)));
    assert_eq!(chest.count(Item::Stone), 3564);
    assert_eq!(bag.transfer(&mut chest, false), Err("NO SPACE"));
    chest.slots[4] = None;
    bag.transfer(&mut chest, false).unwrap();
    chest.selected = 4;
    assert!(bag.held().is_none());
    assert_eq!(chest.held().unwrap().uses, 2);
    chest.transfer(&mut bag, true).unwrap();
    assert_eq!(bag.held().unwrap().uses, 2);
    chest.slots[4] = Some(Stack::new(Item::Apple, 29));
    bag.selected = 2;
    bag.transfer(&mut chest, false).unwrap();
    assert_eq!((chest.count(Item::Apple), bag.count(Item::Apple)), (30, 1));
    chest.transfer(&mut bag, true).unwrap();
    assert_eq!((chest.count(Item::Apple), bag.count(Item::Apple)), (29, 2));
}

#[test]
fn fence_requires_clear_ground_and_recovery_space() {
    let (mut stream, mut player) = fixture();
    let mut game = Game::default();
    game.bag.slots[0] = Some(Stack::new(Item::Fence, 1));
    player.facing = IVec2::NEG_Y;
    let at = |predicate: fn(Tile) -> bool| {
        (1..60)
            .flat_map(|x| (1..60).map(move |y| IVec2::new(x, y)))
            .find(|&p| predicate(stream.tile(p).unwrap()))
            .unwrap()
    };
    let water = at(super::super::water);
    let ground = at(|t| t.terrain == Terrain::Grass && t.feature.is_none());
    player.feet = ((water + IVec2::Y) * 16 + 8).as_dvec2();
    game.place(&player, &mut stream, Structure::Fence);
    assert_eq!(game.bag.count(Item::Fence), 1);
    player.feet = ((ground + IVec2::Y) * 16 + IVec2::new(8, 1)).as_dvec2();
    assert!(!game.valid(&player, &stream, Structure::Fence));
    player.feet.y += 7.;
    game.place(&player, &mut stream, Structure::Fence);
    assert_eq!(game.bag.count(Item::Fence), 0);
    assert!(!passable(stream.tile(ground).unwrap()));
    game.bag.slots.fill(Some(Stack::new(Item::Stone, 9)));
    let mut keys = ButtonInput::default();
    keys.press(Action::Remove);
    game.interact(&keys, &player, &mut stream, &mut default(), &mut default());
    assert_eq!(game.notice, "BAG FULL");
    assert_eq!(
        stream.tile(ground).unwrap().structure(),
        Some(Structure::Fence)
    );
}

#[test]
fn village_chests_store_items_but_cannot_be_recovered() {
    use Action::{Cancel, Confirm, Interact, Remove};
    let mut stream = Stream::default();
    let cell = (-2..=2)
        .flat_map(|y| (-2..=2).map(move |x| IVec2::new(x, y)))
        .find_map(|key| {
            let chunk = world::generate(&default(), key.x, key.y).unwrap();
            let local = (0..SIDE * SIDE)
                .map(|i| IVec2::new(i % SIDE, i / SIDE))
                .find(|p| chunk.tile(p.x, p.y).feature == Some(Feature::Chest))?;
            stream.loaded.insert(key, (Entity::PLACEHOLDER, chunk));
            Some(key * SIDE + local)
        })
        .unwrap();
    let player = Player {
        feet: ((cell + IVec2::Y) * TILE + 8).as_dvec2(),
        facing: IVec2::NEG_Y,
        ..default()
    };
    let mut game = Game::default();
    for key in [Remove, Interact, Confirm, Cancel, Interact] {
        let mut keys = ButtonInput::default();
        keys.press(key);
        game.interact(&keys, &player, &mut stream, &mut default(), &mut default());
    }
    assert_eq!(game.bag.count(Item::Torch), 4);
    assert_eq!(game.storage().unwrap().count(Item::Torch), 0);
    assert_eq!(game.storage().unwrap().count(Item::Bread), 2);
    assert_eq!(game.bag.count(Item::Chest), 0);
    assert_eq!(stream.tile(cell).unwrap().feature, Some(Feature::Chest));
}

#[test]
fn build_open_store_travel_and_recover_floor() {
    use Action::{Cancel, Confirm, Interact, Remove, Switch};
    let (mut stream, mut player) = fixture();
    let cell = (1..60)
        .map(|x| IVec2::new(x, 2))
        .find(|&p| {
            stream
                .tile(p)
                .is_some_and(|t| t.feature.is_none() && t.terrain == Terrain::Grass)
        })
        .unwrap();
    player.feet = ((cell + IVec2::Y) * 16 + 8).as_dvec2();
    player.facing = IVec2::NEG_Y;
    let mut game = Game::default();
    let mut clock = WorldClock::default();
    let mut weather = Weather::default();
    let mut press = |game: &mut Game, stream: &mut Stream, key| {
        let mut keys = ButtonInput::default();
        keys.press(key);
        if !game.interact(&keys, &player, stream, &mut clock, &mut weather) {
            game.act(&keys, stream, &player);
        }
    };
    game.bag.selected = 3;
    for item in [Item::Plank, Item::Door] {
        game.bag.slots[3] = Some(Stack::new(item, 1));
        press(&mut game, &mut stream, Action::Use);
        assert!(game.bag.held().is_none());
    }
    assert!(!passable(stream.tile(cell).unwrap()));
    press(&mut game, &mut stream, Interact);
    assert!(passable(stream.tile(cell).unwrap()));
    press(&mut game, &mut stream, Remove);
    assert_eq!(game.bag.count(Item::Door), 1);
    assert_eq!(
        stream.tile(cell).unwrap().feature,
        Some(Feature::Built(Structure::Floor))
    );
    game.bag.selected = 4;
    game.bag.slots[4] = Some(Stack::new(Item::Chest, 2));
    press(&mut game, &mut stream, Action::Use);
    press(&mut game, &mut stream, Action::Use);
    assert_eq!(game.bag.count(Item::Chest), 1);
    press(&mut game, &mut stream, Interact);
    game.bag.selected = 0;
    game.bag.slots[0] = Some(Stack::new(Item::Axe, 1));
    press(&mut game, &mut stream, Confirm);
    assert_eq!(game.storage().unwrap().count(Item::Axe), 1);
    game.enter(Layer::Iron);
    assert!(game.menu.is_none());
    game.enter(Layer::Surface);
    press(&mut game, &mut stream, Remove);
    assert_eq!(game.notice, "EMPTY CHEST FIRST");
    for key in [Interact, Switch, Confirm, Cancel, Remove, Remove, Remove] {
        press(&mut game, &mut stream, key);
    }
    assert_eq!(game.bag.count(Item::Axe), 1);
    assert_eq!(game.bag.count(Item::Chest), 2);
    assert_eq!(game.bag.count(Item::Plank), 1);
    assert!(game.chests.is_empty());
    assert!(stream.tile(cell).unwrap().feature.is_none());
}

fn fixture() -> (Stream, Player) {
    let mut stream = Stream::default();
    stream.loaded.insert(
        IVec2::ZERO,
        (
            Entity::PLACEHOLDER,
            world::generate(&default(), 0, 0).unwrap(),
        ),
    );
    let player = Player {
        feet: DVec2::splat(40.),
        facing: IVec2::NEG_Y,
        revision: Some(stream.revision),
        ..default()
    };
    (stream, player)
}

#[test]
fn restored_managed_animal_wakes_once_on_the_active_layer() {
    use crate::save::{AnimalSave, CareSave, LivestockSave};
    let (stream, _) = fixture();
    let position = (2..world::SIDE - 2)
        .flat_map(|y| (2..world::SIDE - 2).map(move |x| IVec2::new(x, y) * 16 + 8))
        .find(|pixel| {
            fits_where(&stream, pixel.as_dvec2(), |tile| {
                tile.terrain == Terrain::Grass && tile.feature.is_none()
            }) == Some(true)
        })
        .expect("generated chunk has room for livestock");
    let save = LivestockSave {
        elapsed: 300.,
        next_id: 7,
        animals: vec![AnimalSave {
            layer: Layer::Surface,
            kind: creatures::Kind::Cow,
            pos: position.as_dvec2().to_array(),
            hp: 4,
            rank: 0,
            home: (position / 16).to_array(),
            roll: 1,
            care: CareSave {
                id: 7,
                anchor: position.to_array(),
                fed_until: 340.,
                ready: 360.,
                adult: 100.,
                fleece: 0.,
            },
        }],
    };
    let mut wild = creatures::Wildlife::default();
    wild.restore_state(&save);
    assert_eq!(wild.herd.len(), 1);
    wild.populate(&stream, position, 42, 0.);
    assert!(wild.herd.is_empty());
    assert_eq!(wild.save_state(Layer::Surface).animals.len(), 1);
    wild.populate(&stream, position, 42, 0.);
    assert_eq!(wild.save_state(Layer::Surface).animals.len(), 1);
}

#[test]
fn mine_collect_and_leave_drops_on_their_own_layer() {
    let mut stream = Stream::default();
    let chunk = world::generate_layer(&default(), Layer::Gold, 0, 0)
        .unwrap()
        .0;
    stream.layer = Layer::Gold;
    stream
        .loaded
        .insert(IVec2::ZERO, (Entity::PLACEHOLDER, chunk));
    let target = (0..SIDE * SIDE)
        .filter_map(|i| Target::at(&stream, IVec2::new(i % SIDE, i / SIDE)))
        .find(|t| t.loot == Item::Gold)
        .unwrap();
    assert!(!passable(stream.tile(target.cell).unwrap()));
    let mut game = Game::default();
    game.enter(Layer::Gold);
    game.bag.selected = 1;
    game.bag.slots[1] = Some(Stack::new(Item::IronPick, 1));
    game.target = Some(target);
    for _ in 0..target.hits {
        game.strike(&mut stream);
    }
    assert!(passable(stream.tile(target.cell).unwrap()));
    game.stats.damage();
    let stamina = game.stats.stamina;
    let pos = game.drops[0].pos;
    let bag = game.bag.slots;
    for layer in Layer::ALL {
        if layer == Layer::Gold {
            continue;
        }
        game.enter(layer);
        game.collect(pos, 181.);
        assert!(game.drops.is_empty());
        assert_eq!(game.fx.contact(IVec2::ZERO), Vec4::ZERO);
        assert_eq!(game.stats.health, HEARTS - 1);
        assert_eq!(game.stats.stamina, stamina);
        assert_eq!(game.bag.slots, bag);
    }
    game.enter(Layer::Gold);
    game.collect(pos, 1.);
    assert!(
        game.bag
            .slots
            .iter()
            .flatten()
            .any(|s| s.item == Item::Gold)
    );
    assert!(game.drops.is_empty());
}

#[test]
fn cooldown_wrong_tool_and_full_drop_budget_cannot_duplicate_a_harvest() {
    let (mut stream, player) = fixture();
    let target = Target::find(&player, &stream).unwrap();
    assert_eq!(target.loot, Item::Wood);
    let mut game = Game {
        target: Some(target),
        ..default()
    };
    let mut keys = ButtonInput::default();
    keys.press(Action::Use);
    game.bag.selected = 1;
    game.act(&keys, &mut stream, &player);
    assert_eq!(game.hits, 1);
    assert_eq!(game.bag.slots, Bag::default().slots);
    game.bag.slots[1] = Some(Stack::new(Item::Pick, 1));
    game.strike(&mut stream);
    assert_eq!(game.hits, 2);
    assert_eq!(game.bag.held().unwrap().uses, DURABILITY);
    game.bag.selected = 0;
    game.bag.slots[0] = Some(Stack::new(Item::Axe, 1));
    game.cooldown = 0.;
    for _ in 0..20 {
        game.act(&keys, &mut stream, &player);
    }
    assert_eq!(game.hits, 4);
    assert_eq!(game.bag.held().unwrap().uses, DURABILITY - 1);
    let center = (target.cell * TILE + 8).as_dvec2();
    assert_eq!(fits(&stream, center), Some(false));
    game.drops.resize_with(MAX_DROPS - 1, || Drop {
        stack: Stack::new(Item::Seeds, 1),
        pos: IVec2::ZERO,
        age: 0.,
        manual: false,
    });
    game.cooldown = 0.;
    game.act(&keys, &mut stream, &player);
    assert_eq!(game.stats.stamina, STAMINA - 32.);
    assert_eq!(fits(&stream, center), Some(false));
    game.drops.clear();
    game.act(&keys, &mut stream, &player);
    assert_eq!(fits(&stream, center), Some(true));
    assert_eq!(game.drops.len(), 3);
    assert_eq!(Target::find(&player, &stream), None);
    game.collect(center.as_ivec2(), 0.1);
    assert_eq!(game.drops.len(), 3);
    game.collect(center.as_ivec2(), 0.3);
    assert!(game.drops.is_empty());
    assert_eq!(game.bag.count(Item::Wood), 3);
    assert_eq!(game.bag.count(Item::Apple), 1);
}

#[test]
fn last_use_breaks_tool_and_hands_can_finish_the_tree() {
    let (mut stream, player) = fixture();
    let mut game = Game {
        target: Target::find(&player, &stream),
        ..default()
    };
    game.bag.slots[0] = Some(Stack {
        uses: 1,
        ..Stack::new(Item::Axe, 1)
    });
    let mut keys = ButtonInput::default();
    keys.press(Action::Use);
    game.act(&keys, &mut stream, &player);
    keys.clear();
    game.cooldown = 0.;
    game.act(&keys, &mut stream, &player);
    assert!(game.bag.held().is_none());
    assert_eq!(game.broken.unwrap().0, Item::Axe);
    assert_eq!(game.hits, 3);
    for _ in 0..3 {
        game.cooldown = 0.;
        game.act(&keys, &mut stream, &player);
    }
    game.collect(player.feet.as_ivec2(), 1.);
    assert_eq!(game.bag.count(Item::Wood), 3);
}

#[test]
fn dropped_tool_keeps_wear_and_never_teleports_to_player() {
    let mut game = Game::default();
    let mut axe = Stack::new(Item::Axe, 1);
    axe.uses = 7;
    game.drops.push(Drop {
        stack: axe,
        pos: IVec2::splat(-5000),
        age: 170.,
        manual: true,
    });
    game.collect(IVec2::ZERO, 0.5);
    assert!(game.bag.held().is_none());
    game.bag.slots.fill(Some(Stack::new(Item::Stone, 9)));
    game.collect(IVec2::ZERO, 1.);
    assert_eq!(game.drops.len(), 1);
    game.bag.slots[4] = None;
    game.collect(IVec2::ZERO, 0.1);
    assert_eq!(game.drops.len(), 1);
    game.collect(IVec2::splat(-5000), 0.1);
    assert!(game.drops.is_empty());
    assert_eq!(game.bag.slots[4], Some(axe));
}

#[test]
fn meals_restore_energy_and_health_but_cannot_be_spammed() {
    let mut game = Game::default();
    game.stats.health = HEARTS - 6;
    game.stats.stamina = 0.;
    game.stats.hunger = 20.;
    game.bag.slots[0] = Some(Stack::new(Item::Bread, 2));
    game.eat();
    game.eat();
    assert_eq!(game.stats.health, HEARTS - 3);
    assert_eq!(game.stats.stamina, 35.);
    assert_eq!(game.stats.hunger, 75.);
    assert_eq!(game.bag.count(Item::Bread), 1);
    game.stats.update(0.81, false, false);
    game.eat();
    assert_eq!(game.stats.health, HEARTS);
    assert_eq!(game.stats.hunger, 100.);
    assert_eq!(game.bag.count(Item::Bread), 0);
}

#[test]
fn hunger_exhaustion_damage_and_recovery() {
    let mut game = Game::default();
    game.bag.selected = 2;
    game.bag.slots[2] = Some(Stack::new(Item::Apple, 2));
    game.eat();
    assert_eq!(game.bag.held().unwrap().count, 2);
    for _ in 0..100 {
        game.stats.update(0.1, false, true);
        if game.stats.exhausted {
            break;
        }
    }
    assert!(game.stats.exhausted);
    assert_eq!(game.speed(false, &default()), 1.);
    for _ in 0..8 {
        game.stats.update(0.1, false, false);
    }
    assert!(!game.stats.exhausted);
    game.stats.hunger = 0.;
    game.stats.update(0.1, false, false);
    game.stats.damage();
    assert_eq!(game.stats.health, HEARTS - 1);
    game.eat();
    assert_eq!(game.bag.held().unwrap().count, 1);
    assert_eq!((game.stats.health, game.stats.hunger), (HEARTS, 18.));
    game.stats.hunger = 80.;
    game.stats.health = 8;
    for _ in 0..80 {
        game.stats.update(0.1, false, false);
    }
    assert_eq!(game.stats.health, 9);
}

#[test]
fn lava_hurts_on_contact_then_respects_injury_cooldown() {
    let (mut stream, mut player) = fixture();
    let chunk = world::generate_layer(&default(), Layer::Lava, 0, 0)
        .unwrap()
        .0;
    let p = (0..SIDE * SIDE)
        .map(|i| IVec2::new(i % SIDE, i / SIDE))
        .find(|p| chunk.tile(p.x, p.y).terrain == Terrain::Lava)
        .unwrap();
    player.feet = (p * TILE + TILE / 2).as_dvec2();
    stream
        .loaded
        .insert(IVec2::ZERO, (Entity::PLACEHOLDER, chunk));
    stream.layer = Layer::Lava;
    assert!(fits(&stream, player.feet).unwrap());
    let mut arrival = Player {
        feet: player.feet,
        facing: player.facing,
        ..default()
    };
    arrival.advance(&stream, DVec2::ZERO, 0.);
    assert_eq!(
        tile_at(&stream, arrival.feet.as_ivec2()).unwrap().terrain,
        Terrain::Ash
    );
    let mut app = App::new();
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(100));
    app.world_mut().spawn(player);
    app.insert_resource(stream)
        .insert_resource(time)
        .init_resource::<Buttons>()
        .init_resource::<Game>()
        .init_resource::<Weather>()
        .init_resource::<WorldClock>()
        .init_resource::<WorldConfig>()
        .add_systems(Update, play);
    for _ in 0..2 {
        app.update();
        let g = app.world().resource::<Game>();
        assert_eq!(g.stats.health, HEARTS - 1);
        assert_eq!(g.notice, "LAVA");
    }
}

#[test]
fn interrupted_work_and_death_reset_progress_and_keep_the_bag() {
    let (stream, player) = fixture();
    let mut app = App::new();
    let entity = app.world_mut().spawn(player).id();
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_secs_f32(0.1));
    app.insert_resource(stream)
        .insert_resource(time)
        .init_resource::<Buttons>()
        .init_resource::<WorldConfig>()
        .init_resource::<Weather>()
        .init_resource::<WorldClock>()
        .init_resource::<Game>()
        .add_systems(Update, play);
    app.world_mut().resource_mut::<Buttons>().press(Action::Use);
    app.update();
    assert_eq!(app.world().resource::<Game>().hits, 1);
    app.world_mut().get_mut::<Player>(entity).unwrap().facing = IVec2::Y;
    app.update();
    assert_eq!(app.world().resource::<Game>().hits, 0);
    let bag = app.world().resource::<Game>().bag;
    let mut game = app.world_mut().resource_mut::<Game>();
    game.wild.mobs.clear();
    let mut survivor =
        creatures::Mob::new(creatures::Kind::Cow, 0, IVec2::ZERO, IVec2::new(40, 40), 4);
    survivor.hp = 2;
    game.wild.mobs.push(survivor);
    game.wild
        .shots
        .push(combat::Arrow::new(DVec2::ZERO, DVec2::X, 1, true));
    game.stats.health = 1;
    game.stats.hunger = 0.;
    app.update();
    assert!(app.world().resource::<Game>().dead());
    for _ in 0..18 {
        app.update();
    }
    let game = app.world().resource::<Game>();
    assert_eq!(game.stats.health, HEARTS);
    assert_eq!(game.bag, bag);
    assert_eq!(game.wild.mobs.len(), 1);
    assert_eq!(game.wild.mobs[0].hp, 2);
    assert_eq!(game.wild.mobs[0].pixel(), IVec2::new(40, 40));
    assert!(game.wild.shots.is_empty() && game.grace > 0.);
    assert!(
        app.world()
            .get::<Player>(entity)
            .unwrap()
            .revision
            .is_none()
    );
}

#[test]
fn repeated_impacts_and_rebased_wakes_stay_bounded_and_expire() {
    let (stream, mut player) = fixture();
    let target = Target::find(&player, &stream).unwrap();
    let mut fx = Effects::default();
    let weather = Weather::default();
    let tile = stream.tile(target.cell).unwrap();
    player.walking = true;
    player.swimming = true;
    for i in 0..1000 {
        player.stride = (i % 2 * 8) as f64;
        fx.step(&player, tile, &weather);
        fx.impact(target, target.tool, true);
    }
    let wakes = fx.water(IVec2::new(128000, -128000));
    assert!(
        wakes
            .iter()
            .all(|w| w.w > 0. && w.xy() == Vec2::new(-127960., 128040.))
    );
    fx.age(1.);
    assert_eq!(fx.water(IVec2::ZERO), [Vec4::ZERO; 4]);
}

fn effects_app(stream: Stream, player: Player, game: Game) -> App {
    let mut app = App::new();
    app.world_mut()
        .spawn(crate::rendering::presentation::Screen);
    app.world_mut().spawn(player);
    app.init_resource::<Assets<Image>>()
        .init_resource::<ToolShadow>()
        .insert_resource(game)
        .insert_resource(stream)
        .add_systems(PostStartup, hud::setup)
        .add_systems(Update, effects::draw);
    app
}

#[test]
fn misses_draw_the_committed_slash_without_impacts_or_wear() {
    for held in [None, Some(Stack::new(Item::Sword, 1))] {
        let (mut stream, mut player) = fixture();
        let mut game = Game::default();
        player.facing = IVec2::NEG_X;
        game.bag.slots[0] = held;
        game.attack(&player, &mut stream, true);
        assert_eq!(game.bag.held(), held);
        assert!(game.cooldown > 0.);
        game.bag.selected = 1;
        player.facing = IVec2::X;
        let x = player.feet.x as f32;
        let mut app = effects_app(stream, player, game);
        app.update();
        let world = app.world_mut();
        assert_eq!(world.resource::<ToolShadow>().0.x < 0, held.is_some());
        let effects = world
            .query::<(&Transform, &Visibility)>()
            .iter(world)
            .filter(|(_, v)| **v != Visibility::Hidden)
            .map(|(t, _)| t.translation)
            .collect::<Vec<_>>();
        assert_eq!(effects.iter().filter(|p| p.z == 6.5 && p.x < x).count(), 9);
        assert_eq!(effects.iter().any(|p| p.z == 7.), held.is_some());
        assert!(!effects.iter().any(|p| p.z == 8.));
    }
}

#[test]
fn strikes_render_the_tool_that_spent_wear_even_after_switching_slots() {
    use Item::*;
    let (stream, player) = fixture();
    let mut app = effects_app(stream, player, Game::default());
    for (i, item) in [
        Axe, IronAxe, Pick, IronPick, GemPick, Sword, IronSword, GemSword, Bow, IronBow, GemBow,
    ]
    .into_iter()
    .enumerate()
    {
        let dir = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y][i % 4];
        let axe = matches!(item, Axe | IronAxe);
        app.world_mut()
            .resource_scope(|world, mut game: Mut<Game>| {
                game.fx.age(1.);
                game.hits = 0;
                game.bag.selected = 0;
                game.bag.slots[0] = Some(Stack::new(item, 1));
                game.target = Some(Target {
                    cell: IVec2::splat(2) + dir,
                    tool: Some(if axe { Axe } else { Pick }),
                    loot: if axe { Wood } else { Stone },
                    hits: 8,
                });
                if item.sword() || item.bow() {
                    let player = Player {
                        feet: DVec2::splat(40.),
                        facing: dir,
                        ..default()
                    };
                    game.bag.slots[3] = Some(Stack::new(Arrow, 8));
                    game.target = None;
                    game.stats.stamina = STAMINA;
                    game.stats.exhausted = false;
                    // Face a clear tile for the actual melee contact.
                    let stream = &mut world.resource_mut::<Stream>();
                    let pixel = player.feet.as_ivec2() + dir * 4;
                    game.wild.mobs.clear();
                    game.wild.mobs.push(creatures::Mob::new(
                        creatures::Kind::Pig,
                        0,
                        IVec2::ZERO,
                        pixel,
                        1,
                    ));
                    game.attack(&player, stream, true);
                } else {
                    game.strike(&mut world.resource_mut::<Stream>());
                }
                assert_eq!(game.bag.held().unwrap().uses, item.durability() - 1);
                game.bag.selected = 2;
            });
        app.update();
        let world = app.world_mut();
        let art = world.resource::<hud::Art>();
        let expected = art.sprite(item).image;
        let mask = art.icon_mask(item, dir.x < 0);
        let shadow = world.resource::<ToolShadow>().0;
        assert_eq!(shadow.zw(), mask);
        let (sprite, transform, _) = world
            .query::<(&Sprite, &Transform, &Visibility)>()
            .iter(world)
            .find(|(_, t, v)| t.translation.z == 7. && **v != Visibility::Hidden)
            .unwrap();
        assert_eq!(sprite.image, expected);
        assert_eq!(sprite.flip_x, dir.x < 0);
        assert_eq!(
            transform.translation.xy().as_ivec2(),
            IVec2::splat(40) + shadow.xy()
        );
    }
    app.world_mut().resource_mut::<Game>().fx.age(0.24);
    app.update();
    assert_eq!(app.world().resource::<ToolShadow>().0, IVec4::ZERO);
}

#[test]
fn steps_and_splashes_stay_below_player_while_pickups_draw_above() {
    let (stream, mut player) = fixture();
    let tile = Tile {
        elevation: 0.45,
        terrain: Terrain::Sand,
        feature: None,
    };
    let mut game = Game::default();
    let weather = Weather::default();
    let fx = &mut game.fx;
    player.walking = true;
    fx.step(&player, tile, &weather);
    player.stride = 8.;
    fx.step(&player, tile, &weather);
    player.swimming = true;
    fx.step(&player, tile, &weather);
    fx.pickup(IVec2::ZERO, Item::Apple);
    let mut app = effects_app(stream, player, game);
    app.update();
    let world = app.world_mut();
    let mut depths = world.query_filtered::<&Transform, With<effects::Effect>>();
    let z = depths.iter(world).map(|t| t.translation.z);
    assert_eq!(z.clone().filter(|&z| z > 2.).count(), 4);
    assert_eq!(z.filter(|&z| z > 0. && z < 2.).count(), 12);
}

#[test]
fn sprite_pool_reuses_the_peak_without_growing_assets() {
    let (stream, player) = fixture();
    let target = Target::find(&player, &stream).unwrap();
    let mut app = effects_app(stream, player, Game::default());
    let mut peak = None;
    for _ in 0..10 {
        let mut game = app.world_mut().resource_mut::<Game>();
        game.drops.resize_with(MAX_DROPS, || Drop {
            stack: Stack::new(Item::Stone, 1),
            pos: IVec2::ZERO,
            age: 0.,
            manual: false,
        });
        for _ in 0..100 {
            game.fx.impact(target, target.tool, true);
        }
        app.update();
        let world = app.world_mut();
        let count = world.query::<&effects::Effect>().iter(world).count();
        assert_eq!(count, 2 * MAX_DROPS + 64 + 1 + 9);
        let images = world.resource::<Assets<Image>>().len();
        assert_eq!(*peak.get_or_insert(images), images);
        let mut game = world.resource_mut::<Game>();
        game.fx.age(1.);
        game.collect(IVec2::ZERO, 181.);
        assert!(game.drops.is_empty());
        app.update();
        let world = app.world_mut();
        assert!(
            world
                .query_filtered::<&Visibility, With<effects::Effect>>()
                .iter(world)
                .all(|v| *v == Visibility::Hidden)
        );
    }
}
