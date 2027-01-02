use super::*;
use crate::world;
use Action::{Interact, Remove, Use};

fn field() -> (Game, Stream, Player) {
    let settings = world::Settings {
        frequency: 0.,
        vegetation: 0.,
        ..default()
    };
    let mut stream = Stream::default();
    for x in -1..=0 {
        stream.loaded.insert(
            IVec2::new(x, 0),
            (
                Entity::PLACEHOLDER,
                world::generate(&settings, x, 0).unwrap(),
            ),
        );
    }
    let player = Player {
        feet: DVec2::new(8., 168.),
        facing: IVec2::NEG_X,
        revision: Some(stream.revision),
        ..default()
    };
    (Game::default(), stream, player)
}

fn press(game: &mut Game, stream: &mut Stream, player: &Player, key: Action) {
    let mut keys = ButtonInput::default();
    keys.press(key);
    if !game.interact(&keys, player, stream, &mut default(), &mut default()) {
        game.act(&keys, stream, player);
    }
}

#[test]
fn shovel_digs_and_wears_without_overwriting_features() {
    let (mut game, mut stream, player) = field();
    let cell = Game::facing(&player);
    game.bag.slots[0] = Some(Stack::new(Item::WoodShovel, 1));
    stream.set_terrain(cell, Terrain::Grass);
    let stamina = game.stats.stamina;
    press(&mut game, &mut stream, &player, Use);
    assert_eq!(stream.tile(cell).unwrap().terrain, Terrain::Dirt);
    assert_eq!(game.stats.stamina, stamina - 6.);
    assert_eq!(
        game.bag.held().unwrap().uses,
        Item::WoodShovel.durability() - 1
    );
    press(&mut game, &mut stream, &player, Use);
    assert_eq!(stream.tile(cell).unwrap().terrain, Terrain::Hole);
    assert!(game.drops.iter().any(|drop| drop.stack.item == Item::Dirt));
    assert!(!passable(stream.tile(cell).unwrap()));
    let before = game.bag.held();
    press(&mut game, &mut stream, &player, Use);
    assert_eq!(game.bag.held(), before);
    stream.set_terrain(cell, Terrain::Sand);
    press(&mut game, &mut stream, &player, Use);
    assert_eq!(stream.tile(cell).unwrap().terrain, Terrain::Hole);
    assert!(game.drops.iter().any(|drop| drop.stack.item == Item::Sand));
}

#[test]
fn shovel_requires_stamina_and_breaks_on_last_use() {
    for item in [
        Item::WoodShovel,
        Item::StoneShovel,
        Item::IronShovel,
        Item::GoldShovel,
        Item::GemShovel,
    ] {
        let (mut game, mut stream, player) = field();
        let cell = Game::facing(&player);
        stream.set_terrain(cell, Terrain::Grass);
        game.bag.slots[0] = Some(Stack {
            uses: 1,
            ..Stack::new(item, 1)
        });
        game.stats.stamina = 0.;
        press(&mut game, &mut stream, &player, Use);
        assert_eq!(stream.tile(cell).unwrap().terrain, Terrain::Grass);
        assert_eq!(game.bag.held().unwrap().uses, 1);
        game.stats.stamina = STAMINA;
        game.stats.exhausted = false;
        press(&mut game, &mut stream, &player, Use);
        assert_eq!(stream.tile(cell).unwrap().terrain, Terrain::Dirt);
        assert!(game.bag.held().is_none());
    }
}

#[test]
fn every_shovel_and_hoe_tier_uses_the_shared_soil_actions() {
    for (shovel, hoe, cost) in [
        (Item::WoodShovel, Item::Hoe, 6.),
        (Item::StoneShovel, Item::StoneHoe, 5.),
        (Item::IronShovel, Item::IronHoe, 3.),
        (Item::GoldShovel, Item::GoldHoe, 2.5),
        (Item::GemShovel, Item::GemHoe, 2.),
    ] {
        let (mut game, mut stream, player) = field();
        let cell = Game::facing(&player);
        stream.set_terrain(cell, Terrain::Grass);
        game.bag.slots[0] = Some(Stack::new(shovel, 1));
        press(&mut game, &mut stream, &player, Use);
        assert_eq!(stream.tile(cell).unwrap().terrain, Terrain::Dirt);
        assert_eq!(game.stats.stamina, STAMINA - cost);
        assert_eq!(game.bag.held().unwrap().uses, shovel.durability() - 1);
        game.stats.stamina = STAMINA;
        game.bag.slots[0] = Some(Stack::new(hoe, 1));
        press(&mut game, &mut stream, &player, Use);
        assert!(game.farm.plot(cell).is_some());
        assert_eq!(game.stats.stamina, STAMINA - cost);
        assert_eq!(game.bag.held().unwrap().uses, hoe.durability() - 1);
    }
}

#[test]
fn first_garden_from_empty_bag_generated_ferns_and_normal_survival_ticks() {
    use Item::*;
    let mut s = Stream::default();
    for y in -1..=1 {
        for x in -1..=1 {
            s.loaded.insert(
                IVec2::new(x, y),
                (
                    Entity::PLACEHOLDER,
                    world::generate(&default(), x, y).unwrap(),
                ),
            );
        }
    }
    let mut p = Player {
        facing: IVec2::NEG_Y,
        ..default()
    };
    let mut g = Game::default();
    let select = |g: &mut Game, item| {
        g.bag.selected = g
            .bag
            .slots
            .iter()
            .position(|s| s.is_some_and(|s| s.item == item))
            .unwrap()
    };
    let tick = |g: &mut Game, seconds: u32| {
        for _ in 0..seconds * 60 {
            g.farm.advance(1. / 60., false);
            g.stats.update(1. / 60., false, false);
            g.cooldown -= 1. / 60.;
        }
    };
    let craft = |g: &mut Game, id: &str| {
        let recipe = crafting::RECIPES.iter().find(|r| r.id == id).unwrap();
        g.bag = recipe.craft(g.bag, 1, g.seen).unwrap();
    };
    let cells = || (-55..55).flat_map(|y| (-55..55).map(move |x| IVec2::new(x, y)));
    for item in [Wood, Wood, Wood, Stone, Stone, Seeds, Seeds] {
        let cell = cells()
            .find(|&p| {
                Target::at(&s, p).is_some_and(|t| t.loot == item)
                    && s.tile(p + IVec2::Y)
                        .is_some_and(|t| t.feature.is_none() && t.terrain == Terrain::Grass)
            })
            .unwrap();
        p.feet = ((cell + IVec2::Y) * TILE + 8).as_dvec2();
        g.bag.selected = items::SLOTS - 1;
        g.target = Target::find(&p, &s);
        for _ in 0..g.target.unwrap().hits {
            press(&mut g, &mut s, &p, Use);
            tick(&mut g, 1);
        }
        g.collect(p.feet.as_ivec2(), 1.);
        assert!(g.drops.is_empty());
    }
    for recipe in ["split", "bench", "split"] {
        craft(&mut g, recipe);
    }
    let base = cells()
        .find(|&p| {
            (0..5).all(|x| {
                (0..2).all(|y| {
                    s.tile(p + IVec2::new(x, y))
                        .is_some_and(|t| t.feature.is_none() && t.terrain == Terrain::Grass)
                })
            })
        })
        .unwrap();
    let face = |x| ((base + IVec2::new(x, 1)) * TILE + 8).as_dvec2();
    p.feet = face(2);
    select(&mut g, Bench);
    press(&mut g, &mut s, &p, Use);
    assert_eq!(
        s.tile(Game::facing(&p)).unwrap().structure(),
        Some(Structure::Bench)
    );
    craft(&mut g, "hoe");
    for x in 0..2 {
        p.feet = face(x);
        select(&mut g, Hoe);
        press(&mut g, &mut s, &p, Use);
        select(&mut g, Seeds);
        press(&mut g, &mut s, &p, Interact);
    }
    craft(&mut g, "oven");
    p.feet = face(3);
    select(&mut g, Oven);
    press(&mut g, &mut s, &p, Use);
    assert_eq!(
        s.tile(Game::facing(&p)).unwrap().structure(),
        Some(Structure::Oven)
    );
    tick(&mut g, 151);
    g.refresh_farm(&mut s, &p);
    for x in 0..2 {
        p.feet = face(x);
        press(&mut g, &mut s, &p, Interact);
        select(&mut g, Seeds);
        press(&mut g, &mut s, &p, Interact);
    }
    assert_eq!(g.bag.count(Wheat), 4);
    assert_eq!(g.bag.count(Seeds), 2);
    craft(&mut g, "bread");
    select(&mut g, Bread);
    let before = g.stats.hunger;
    press(&mut g, &mut s, &p, Use);
    assert!(before < 80. && g.stats.hunger > before);
    assert_eq!(g.stats.health, HEARTS);
}

#[test]
fn signed_plot_respects_builds_water_stages_overflow_replant_and_restoration() {
    let (mut g, mut s, p) = field();
    let cell = Game::facing(&p);
    assert_eq!(cell, IVec2::new(-1, 10));
    g.bag.slots[0] = Some(Stack::new(Item::Hoe, 1));
    s.build(cell, Some(Structure::Floor));
    press(&mut g, &mut s, &p, Use);
    assert_eq!(g.bag.held().unwrap().uses, 18);
    s.build(cell, None);
    press(&mut g, &mut s, &p, Use);
    assert_eq!(g.bag.held().unwrap().uses, 17);
    assert_eq!(
        s.tile(cell).unwrap().feature,
        Some(Feature::Dry(Field::Empty))
    );
    assert!(!g.valid(&p, &s, Structure::Fence));
    assert!(passable(s.tile(cell).unwrap()));
    g.bag.slots[0] = Some(Stack::new(Item::Seeds, 2));
    press(&mut g, &mut s, &p, Interact);
    press(&mut g, &mut s, &p, Remove);
    assert_eq!(g.bag.count(Item::Seeds), 1);
    let sprout = Some(Feature::Dry(Field::WheatSprout));
    assert_eq!(s.loaded[&IVec2::ZERO].1.tile(-1, 10).feature, sprout);
    g.farm.advance(40., false);
    g.bag.slots[0] = Some(Stack::new(Item::Can, 1));
    press(&mut g, &mut s, &p, Use);
    press(&mut g, &mut s, &p, Use);
    assert_eq!(g.bag.held().unwrap().uses, 11);
    g.farm.advance(20., false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(
        s.tile(cell).unwrap().feature,
        Some(Feature::Wet(Field::WheatLeaf))
    );
    g.farm.advance(35., false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(
        s.tile(cell).unwrap().feature,
        Some(Feature::Wet(Field::Wheat))
    );
    g.bag.slots.fill(Some(Stack::new(Item::Wood, 99)));
    g.bag.slots[1] = Some(Stack::new(Item::Wheat, 98));
    g.drops.resize_with(MAX_DROPS - 1, || Drop {
        pos: IVec2::ZERO,
        age: 0.,
        manual: false,
        stack: Stack::new(Item::Wood, 1),
    });
    let before = g.bag;
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(g.bag, before);
    assert_eq!(g.drops.len(), MAX_DROPS - 1);
    g.drops.pop();
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(g.bag.count(Item::Wheat), 99);
    assert_eq!(g.drops.len(), MAX_DROPS);
    assert_eq!(g.drops.last().unwrap().stack, Stack::new(Item::Seeds, 2));
    g.bag.slots[0] = Some(Stack::new(Item::Seeds, 1));
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(
        s.tile(cell).unwrap().feature,
        Some(Feature::Wet(Field::WheatSprout))
    );
    g.farm.advance(500., false);
    g.drops.clear();
    press(&mut g, &mut s, &p, Interact);
    press(&mut g, &mut s, &p, Remove);
    assert!(s.tile(cell).unwrap().feature.is_none());
    assert!(g.farm.chunks.is_empty());
}

#[test]
fn rain_compost_sleep_and_blast_never_resurrect_a_crop() {
    let (mut g, mut s, mut p) = field();
    let cell = Game::facing(&p);
    for (item, key) in [(Item::Hoe, Use), (Item::Potato, Interact)] {
        g.bag.slots[0] = Some(Stack::new(item, 1));
        press(&mut g, &mut s, &p, key);
    }
    let recipe = crafting::RECIPES
        .iter()
        .find(|r| r.id == "compost")
        .unwrap();
    g.bag.slots[0] = Some(Stack::new(Item::Seeds, 8));
    assert_eq!(recipe.craft(g.bag, 3, 0), Err("NEED ITEMS"));
    g.bag = recipe.craft(g.bag, 2, 0).unwrap();
    for _ in 0..2 {
        press(&mut g, &mut s, &p, Interact);
    }
    assert_eq!(g.bag.count(Item::Fertilizer), 1);
    g.farm.advance(5., true);
    g.farm.advance(35., false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(
        s.tile(cell).unwrap().feature,
        Some(Feature::Wet(Field::PotatoLeaf))
    );
    s.build(IVec2::new(1, 10), Some(Structure::Bed));
    p.facing = IVec2::X;
    let mut clock = WorldClock::default();
    clock.seek(22.);
    let mut keys = ButtonInput::default();
    keys.press(Interact);
    assert!(g.interact(&keys, &p, &mut s, &mut clock, &mut default()));
    g.refresh_farm(&mut s, &p);
    assert_eq!(
        s.tile(cell).unwrap().feature,
        Some(Feature::Dry(Field::Potato))
    );
    g.explode(&mut p, &mut s, cell * TILE + 8, 4);
    g.farm.advance(10000., true);
    g.refresh_farm(&mut s, &p);
    assert!(s.tile(cell).unwrap().feature.is_none());
    assert!(g.farm.chunks.is_empty());
}

#[test]
fn irrigation_and_rod_use_generated_water() {
    let mut s = Stream::default();
    for x in -1..=1 {
        for y in -1..=1 {
            s.loaded.insert(
                IVec2::new(x, y),
                (
                    Entity::PLACEHOLDER,
                    world::generate(&default(), x, y).unwrap(),
                ),
            );
        }
    }
    let cell = (-60..60)
        .flat_map(|y| (-60..60).map(move |x| IVec2::new(x, y)))
        .find(|&p| {
            s.tile(p)
                .is_some_and(|t| t.feature.is_none() && t.terrain == Terrain::Grass)
                && (1..=3).any(|x| s.tile(p + IVec2::X * x).is_some_and(water))
        })
        .unwrap();
    let mut p = Player {
        facing: IVec2::X,
        feet: ((cell - IVec2::X) * TILE + 8).as_dvec2(),
        ..default()
    };
    let mut g = Game::default();
    g.bag.slots[0] = Some(Stack::new(Item::Hoe, 1));
    press(&mut g, &mut s, &p, Use);
    assert!(g.farm.plot(cell).unwrap().irrigated);
    while !s.tile(Game::facing(&p)).is_some_and(water) {
        p.feet.x += 16.;
    }
    g.bag.slots[0] = Some(Stack::new(Item::Rod, 1));
    press(&mut g, &mut s, &p, Use);
    press(&mut g, &mut s, &p, Use);
    assert_eq!(g.bag.held().unwrap().uses, 16);
    g.farm.advance(5., false);
    press(&mut g, &mut s, &p, Use);
    assert_eq!(g.bag.count(Item::Fish), 1);
    assert_eq!(g.bag.held().unwrap().uses, 15);
    g.bag.slots[0] = Some(Stack {
        uses: 0,
        ..Stack::new(Item::Can, 1)
    });
    press(&mut g, &mut s, &p, Use);
    assert_eq!(g.bag.held().unwrap().uses, 12);
}

#[test]
fn dormant_sapling_matures_once_and_becomes_a_normal_tree() {
    let (mut g, mut s, p) = field();
    let cell = Game::facing(&p);
    g.bag.slots[0] = Some(Stack::new(Item::Acorn, 1));
    s.build(cell - IVec2::X, Some(Structure::Fence));
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(g.bag.count(Item::Acorn), 1);
    s.build(cell - IVec2::X, None);
    press(&mut g, &mut s, &p, Interact);
    assert!(passable(s.tile(cell).unwrap()));
    let chunk = s.loaded.remove(&owner(cell)).unwrap();
    g.farm.advance(1e6, false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(s.loaded.len(), 1);
    s.loaded.insert(owner(cell), chunk);
    g.farm.advance(1., false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(s.tile(cell).unwrap().plant(), Some(Plant::Oak));
    assert_eq!(Target::at(&s, cell).unwrap().loot, Item::Wood);
    assert!(s.harvest(cell));
    g.farm.advance(1e6, true);
    g.refresh_farm(&mut s, &p);
    assert!(g.farm.chunks.is_empty());
    assert!(s.tile(cell).unwrap().feature.is_none());
}

#[test]
fn fertilized_tree_waits_for_the_whole_footprint_to_leave() {
    let (mut g, mut s, mut p) = field();
    let cell = Game::facing(&p);
    g.bag.slots[0] = Some(Stack::new(Item::Acorn, 1));
    press(&mut g, &mut s, &p, Interact);
    g.farm.advance(180., false);
    p.advance(&s, DVec2::NEG_X, 6. / 64.);
    assert_eq!(p.feet.x, 2.);
    g.bag.slots[0] = Some(Stack::new(Item::Fertilizer, 1));
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(g.bag.count(Item::Fertilizer), 0);
    g.refresh_farm(&mut s, &p);
    assert_eq!(s.tile(cell).unwrap().feature, Some(Feature::Sapling));
    p.advance(&s, DVec2::NEG_X, 0.5);
    assert_eq!(p.feet.x, -30.);
    g.farm.advance(1., false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(s.tile(cell).unwrap().plant(), Some(Plant::Oak));
    p.advance(&s, DVec2::X, 0.5);
    assert!(p.feet.x < -16.);
}

#[test]
fn cactus_and_flower_replanting_respect_terrain_and_layers() {
    let (mut g, mut s, mut p) = field();
    let cell = Game::facing(&p);
    g.bag.slots[0] = Some(Stack::new(Item::Cactus, 1));
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(g.bag.count(Item::Cactus), 1);
    g.bag.slots[1] = Some(Stack::new(Item::Flower, 1));
    g.bag.selected = 1;
    s.layer = Layer::Iron;
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(g.bag.count(Item::Flower), 1);
    s.layer = Layer::Surface;
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(s.tile(cell).unwrap().plant(), Some(Plant::Daisy));
    assert!(s.harvest(cell));
    let sand = world::Settings {
        frequency: 0.,
        vegetation: 0.,
        thresholds: [0.1, 0.2, 0.7, 0.8],
        ..default()
    };
    for (&k, (_, chunk)) in &mut s.loaded {
        *chunk = world::generate(&sand, k.x, k.y).unwrap();
    }
    g.bag.selected = 0;
    press(&mut g, &mut s, &p, Interact);
    assert_eq!(s.tile(cell).unwrap().feature, Some(Feature::CactusBud));
    p.advance(&s, DVec2::NEG_X, 0.25);
    assert_eq!(p.feet.x, -8.);
    g.farm.advance(240., false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(s.tile(cell).unwrap().feature, Some(Feature::CactusBud));
    p.advance(&s, DVec2::X, 0.25);
    g.farm.advance(1., false);
    g.refresh_farm(&mut s, &p);
    assert_eq!(s.tile(cell).unwrap().plant(), Some(Plant::Cactus));
    assert_eq!(Target::at(&s, cell).unwrap().loot, Item::Cactus);
    assert!(g.farm.chunks.is_empty());
}

#[test]
#[ignore = "release farm timing"]
fn farm_cpu() {
    use std::time::Instant;
    for count in [16, 512, 2048] {
        let (mut game, mut stream, player) = field();
        let mut samples = [0.; 51];
        let mut planting = samples;
        let mut rebuild = samples;
        for (index, t) in samples.iter_mut().enumerate() {
            let farm = &mut game.farm;
            let plot = Plot {
                crop: Some(&CROPS[0]),
                planted: farm.now,
                ..default()
            };
            let start = Instant::now();
            for i in 0..count {
                let p = IVec2::new(i % SIDE, i / SIDE + 10);
                if stream
                    .tile(p)
                    .is_some_and(|t| matches!(t.feature, None | Some(Feature::Dry(_))))
                {
                    farm.store(&mut stream, p, plot);
                }
            }
            planting[index] = start.elapsed().as_secs_f64() * 1e6;
            let start = Instant::now();
            farm.advance(86400., false);
            game.refresh_farm(&mut stream, &player);
            *t = start.elapsed().as_secs_f64() * 1e6;
            let start = Instant::now();
            let chunk = &stream.loaded[&IVec2::ZERO].1;
            let image = crate::rendering::tile_image(chunk, false);
            let shore = crate::rendering::reflection::Shore::new(chunk, IVec2::ZERO);
            let sites = crate::rendering::Sites::new(chunk, IVec2::ZERO, 42, 0);
            rebuild[index] = start.elapsed().as_secs_f64() * 1e6;
            std::hint::black_box((image, shore, sites));
        }
        samples.sort_by(f64::total_cmp);
        planting.sort_by(f64::total_cmp);
        rebuild.sort_by(f64::total_cmp);
        println!(
            "farm_cpu,{count},{:.2},{:.2},plant,{:.2},{:.2},rebuild,{:.2},{:.2},plot_bytes={}",
            samples[25],
            samples[48],
            planting[25],
            planting[48],
            rebuild[25],
            rebuild[48],
            size_of::<Plot>()
        );
    }
    let (mut game, mut stream, player) = field();
    let farm = &mut game.farm;
    for x in 10..1010 {
        let key = IVec2::new(x, 0);
        let plots = farm.chunks.entry(key).or_default();
        for y in 0..64 {
            plots.insert(
                key * SIDE + IVec2::Y * y,
                Plot {
                    crop: Some(&CROPS[0]),
                    ..default()
                },
            );
        }
    }
    let start = Instant::now();
    for _ in 0..10000 {
        game.farm.advance(100., true);
        game.refresh_farm(&mut stream, &player);
    }
    println!(
        "dormant_cpu,{:.3} us/refresh",
        start.elapsed().as_secs_f64() * 100.
    );
    assert_eq!(stream.loaded.len(), 2);
    assert_eq!(game.farm.chunks.len(), 1000);
}

#[test]
fn paused_clock_respawn_and_layer_change_preserve_livestock_and_farm_timers() {
    let (mut g, mut s, p) = field();
    let cell = Game::facing(&p);
    g.settings = Some(default());
    g.bag.slots[0] = Some(Stack::new(Item::Hoe, 1));
    press(&mut g, &mut s, &p, Use);
    g.bag.slots[0] = Some(Stack::new(Item::Tomato, 1));
    press(&mut g, &mut s, &p, Interact);
    g.wild.mobs.push(creatures::Mob::new(
        creatures::Kind::Cow,
        0,
        IVec2::ZERO,
        cell * TILE + 8,
        9,
    ));
    g.bag.slots[0] = Some(Stack::new(Item::Wheat, 1));
    assert!(g.feed(&p, &s, true));
    g.stats.health = 1;
    g.stats.hunger = 0.;
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_millis(100));
    let mut app = App::new();
    app.world_mut().spawn(p);
    app.insert_resource(s)
        .insert_resource(g)
        .insert_resource(time)
        .insert_resource(WorldClock {
            paused: true,
            ..default()
        })
        .init_resource::<Weather>()
        .init_resource::<WorldConfig>()
        .init_resource::<Buttons>()
        .add_systems(Update, play);
    app.update();
    assert!(app.world().resource::<Game>().dead());
    for _ in 0..18 {
        app.update();
    }
    let mut g = app.world_mut().resource_mut::<Game>();
    assert_eq!(g.stats.health, HEARTS);
    assert_eq!(g.farm.now, 0.);
    g.enter(Layer::Iron);
    assert_eq!(g.wild.herd.len(), 1);
    assert_eq!(g.wild.herd[0].1.pixel(), cell * TILE + 8);
    assert_eq!(g.farm.plot(cell).unwrap().progress(&g.farm), 0.);
    app.world_mut().resource_mut::<Stream>().layer = Layer::Iron;
    let mut clock = app.world_mut().resource_mut::<WorldClock>();
    clock.paused = false;
    clock.speed = 60.;
    for _ in 0..24 {
        app.update();
    }
    app.world_mut().resource_mut::<Stream>().layer = Layer::Surface;
    app.update();
    assert_eq!(
        app.world().resource::<Stream>().tile(cell).unwrap().feature,
        Some(Feature::Dry(Field::Tomato))
    );
}
