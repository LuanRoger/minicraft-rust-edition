//! The full route uses generated resources and real recipes without grants.
//! Skip travel between sites; smaller tests stage individual failure cases.
use super::*;
use world::SIDE;

struct Journey {
    game: Game,
    stream: Stream,
    away: [Stream; Layer::ALL.len()],
    player: Player,
    workshop: IVec2,
}

impl Journey {
    fn new(seed: i32) -> Self {
        let mut run = Self {
            game: Game {
                settings: Some(world::Settings { seed, ..default() }),
                ..default()
            },
            stream: default(),
            away: default(),
            player: Player {
                facing: IVec2::NEG_Y,
                ..default()
            },
            workshop: IVec2::ZERO,
        };
        run.load(Layer::Surface);
        assert!(run.game.bag.slots.iter().all(Option::is_none));
        run.workshop = cells()
            .find(|&cell| {
                [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y]
                    .iter()
                    .all(|&d| {
                        run.stream
                            .tile(cell + d)
                            .is_some_and(|t| t.feature.is_none() && t.terrain == Terrain::Grass)
                    })
            })
            .unwrap();
        run
    }

    fn load(&mut self, layer: Layer) {
        self.game.enter(layer);
        let previous = self.stream.layer;
        self.away[previous as usize] = std::mem::take(&mut self.stream);
        self.stream = std::mem::take(&mut self.away[layer as usize]);
        if !self.stream.loaded.is_empty() {
            return;
        }
        self.stream.layer = layer;
        let settings = self.game.settings.unwrap();
        for y in -1..=0 {
            for x in -1..=0 {
                let chunk = world::generate_layer(&settings, layer, x, y).unwrap().0;
                self.stream
                    .loaded
                    .insert(IVec2::new(x, y), (Entity::PLACEHOLDER, chunk));
            }
        }
    }

    fn select(&mut self, item: Item) {
        self.game.bag.selected = self
            .game
            .bag
            .slots
            .iter()
            .position(|s| s.is_some_and(|s| s.item == item))
            .unwrap_or_else(|| panic!("missing {item:?}: {:?}", self.game.bag));
    }

    fn press(&mut self, action: Action) {
        let mut keys = Buttons::default();
        keys.press(action);
        if !self.game.interact(
            &keys,
            &self.player,
            &mut self.stream,
            &mut default(),
            &mut default(),
        ) {
            self.game.act(&keys, &mut self.stream, &self.player);
        }
    }

    fn gather(&mut self, item: Item, tool: Option<Item>, units: u16) {
        let start = self.game.bag.count(item);
        for p in cells() {
            if self.game.bag.count(item) >= start + units {
                return;
            }
            if Target::at(&self.stream, p).is_none_or(|t| t.loot != item) {
                continue;
            }
            let Some(direction) = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
                .into_iter()
                .find(|&d| {
                    self.stream
                        .tile(p - d)
                        .is_some_and(|t| passable(t) && !water(t) && t.terrain != Terrain::Lava)
                })
            else {
                continue;
            };
            self.player.feet = ((p - direction) * TILE + 8).as_dvec2();
            self.player.facing = direction;
            if let Some(tool) = tool {
                self.select(tool);
            } else {
                self.game.bag.selected = items::SLOTS - 1;
            }
            self.game.target = Target::find(&self.player, &self.stream);
            self.game.hits = 0;
            for _ in 0..300 {
                let dt = 1. / 60.;
                self.game.stats.update(dt, false, false);
                self.game.cooldown -= dt;
                self.game.fx.age(dt);
                if self.game.cooldown <= 0. && self.game.target.is_some() {
                    self.press(Action::Use);
                }
                self.game.collect(self.player.feet.as_ivec2(), dt);
                if self.game.target.is_none() && self.game.drops.is_empty() {
                    break;
                }
            }
            assert!(self.game.target.is_none(), "{item:?} {}", self.game.notice);
        }
        panic!("not enough {item:?} on {:?}", self.game.layer);
    }

    fn make(&mut self, id: &str, times: u16) {
        self.player.feet = (self.workshop * TILE + 8).as_dvec2();
        self.press(Action::Craft);
        let Some(Menu::Craft(mut book)) = self.game.menu else {
            panic!("no book")
        };
        book.selected = book.recipes().position(|r| r.id == id).unwrap();
        book.times = times;
        self.game.menu = Some(Menu::Craft(book));
        self.press(Action::Confirm);
        assert_eq!(self.game.notice, "CRAFTED", "{id} {:?}", self.game.bag);
        self.press(Action::Cancel);
    }

    fn build(&mut self, item: Item, direction: IVec2) {
        self.player.facing = direction;
        self.select(item);
        self.press(Action::Use);
        assert_eq!(
            self.stream
                .tile(self.workshop + direction)
                .unwrap()
                .structure(),
            item.structure()
        );
    }

    fn arrive(&mut self) {
        self.player.revision = Some(self.stream.revision);
        let center = self
            .stream
            .nearest_stair(IVec2::ZERO, Feature::StairsDown)
            .unwrap();
        self.player.feet = (center * TILE + 8).as_dvec2();
        self.game.boss_step(&self.player, &self.stream, 0.02);
        let boss = self.game.encounter.unwrap();
        assert!(!boss.engaged);
        assert_eq!(boss.hp, bosses::HEALTH);
    }

    fn fight(&mut self) {
        self.select(Item::GemSword);
        let dt = 1. / 60.;
        for _ in 0..3600 {
            let Some(boss) = self.game.encounter else {
                return;
            };
            let delta = boss.pos - self.player.feet;
            self.game.grace -= dt as f32;
            self.player.advance(
                &self.stream,
                if delta.length() > 17. {
                    delta.normalize()
                } else {
                    DVec2::ZERO
                },
                dt,
            );
            self.player.facing = input::cardinal(delta.as_vec2(), IVec2::Y);
            self.game.stats.update(dt as f32, false, false);
            self.game.cooldown -= dt as f32;
            if delta.length() < 24. && self.game.cooldown <= 0. {
                self.press(Action::Use);
            }
            if self.game.encounter.is_none() {
                return;
            }
            self.game.boss_step(&self.player, &self.stream, dt as f32);
            self.game
                .projectiles(&mut self.player, &self.stream, dt as f32);
            assert!(self.game.stats.health > 0, "defeat: {boss:?}");
        }
        panic!(
            "duel stalled at {:?}: {:?}",
            self.player.feet, self.game.encounter
        );
    }
}

fn cells() -> impl Iterator<Item = IVec2> {
    (-SIDE..SIDE).flat_map(|y| (-SIDE..SIDE).map(move |x| IVec2::new(x, y)))
}

#[test]
fn empty_start_reaches_wooden_stone_and_iron_tools() {
    use Item::*;
    let mut run = Journey::new(42);
    run.gather(Wood, None, 30);
    run.make("split", 1);
    run.make("bench", 1);
    run.build(Bench, IVec2::X);
    for id in ["wood_sword", "wood_axe", "wood_pick", "wood_shovel", "hoe"] {
        run.make(id, 1);
    }
    run.gather(Stone, Some(WoodPick), 9);
    run.make("pick", 1);
    run.gather(Stone, Some(Pick), 3);
    run.make("furnace", 1);
    run.build(Furnace, IVec2::NEG_X);
    run.gather(Wood, None, 9);
    run.load(Layer::Iron);
    run.gather(Iron, Some(Pick), 4);
    run.load(Layer::Surface);
    run.make("smelt_iron", 4);
    run.make("anvil", 1);
    run.build(Anvil, IVec2::Y);
    run.make("iron_pick", 1);
    assert_eq!(run.game.bag.count(IronPick), 1);
}

#[test]
fn gold_tools_are_crafted_from_gathered_ore() {
    use Item::*;
    let mut run = Journey::new(42);
    run.gather(Wood, None, 30);
    run.gather(Stone, None, 15);
    run.make("split", 1);
    run.make("bench", 1);
    run.build(Bench, IVec2::X);
    run.make("pick", 1);
    run.make("furnace", 1);
    run.build(Furnace, IVec2::NEG_X);
    run.load(Layer::Iron);
    run.gather(Iron, Some(Pick), 4);
    run.load(Layer::Surface);
    run.make("smelt_iron", 4);
    run.make("anvil", 1);
    run.build(Anvil, IVec2::Y);
    run.make("iron_pick", 1);
    run.load(Layer::Gold);
    run.gather(Gold, Some(IronPick), 6);
    run.load(Layer::Surface);
    run.make("smelt_gold", 5);
    for id in [
        "gold_sword",
        "gold_axe",
        "gold_pick",
        "gold_shovel",
        "gold_hoe",
    ] {
        run.make(id, 1);
    }
    run.load(Layer::Gold);
    run.gather(Gold, Some(GoldPick), 2);
}

#[test]
fn from_hands_to_victory_on_generated_layers() {
    use Item::*;
    use Layer::{Dungeon, Lava, Sky, Surface};
    for seed in [42, -173, 9191] {
        let mut run = Journey::new(seed);
        assert_eq!(Surface.travel(Feature::StairsUp), Some(Sky));
        run.gather(Wood, None, 3);
        run.gather(Stone, None, 3);
        run.make("pick", 1);
        run.gather(Stone, Some(Pick), 15);
        run.make("axe", 1);
        run.gather(Wood, Some(Axe), 21);
        run.gather(Seeds, None, 1);
        run.make("torch", 1);
        run.make("split", 2);
        run.make("bench", 1);
        run.build(Bench, IVec2::X);
        run.make("furnace", 1);
        run.build(Furnace, IVec2::NEG_X);
        run.load(Layer::Iron);
        run.gather(Iron, Some(Pick), 4);
        run.load(Surface);
        run.make("smelt_iron", 4);
        run.make("anvil", 1);
        run.build(Anvil, IVec2::Y);
        run.make("iron_pick", 1);
        run.load(Layer::Gold);
        run.gather(Gold, Some(IronPick), 4);
        run.gather(Lapis, Some(IronPick), 4);
        run.load(Lava);
        run.gather(Gem, Some(IronPick), 12);
        run.load(Surface);
        run.make("smelt_gold", 4);
        run.make("gem_pick", 1);
        run.make("gem_sword", 1);
        run.load(Dungeon);
        run.gather(Obsidian, Some(GemPick), 6);
        run.load(Surface);
        run.make("gem_mail", 1);
        run.select(GemArmor);
        run.press(Action::Use);
        run.load(Sky);
        run.gather(Cloud, Some(GemPick), 4);
        run.arrive();
        run.fight();
        assert!(run.game.sky_defeated);
        run.load(Surface);
        run.make("arrows", 1);
        run.load(Sky);
        run.game.simulate(
            &mut run.player,
            &mut run.stream,
            &WorldClock::default(),
            &Weather::default(),
            0.02,
        );
        assert!(run.game.encounter.is_none());
        assert!(run.game.sky_defeated);
    }
}

#[test]
fn ore_requirements_reject_every_lower_tier_without_spending() {
    use Item::*;
    let mut run = Journey::new(42);
    for (loot, tier) in [
        (Iron, 1),
        (Gold, 2),
        (Lapis, 2),
        (Gem, 2),
        (Cloud, 3),
        (Obsidian, 3),
    ] {
        let target = Target {
            cell: run.workshop,
            loot,
            tool: Some(Pick),
            hits: 3,
        };
        for item in [
            None,
            Some(Axe),
            Some(IronAxe),
            Some(GemSword),
            Some(WoodPick),
            Some(Pick),
            Some(IronPick),
            Some(GoldPick),
            Some(GemPick),
        ] {
            run.game.bag.slots[0] = item.map(|item| Stack::new(item, 1));
            let power = match item {
                Some(Pick) => 1,
                Some(IronPick) => 2,
                Some(GoldPick) => 2,
                Some(GemPick) => 3,
                _ => 0,
            };
            assert_eq!(target.needs(&run.game.bag).is_some(), power < tier);
            if power < tier {
                let before = run.game.bag;
                run.game.target = Some(target);
                run.game.strike(&mut run.stream);
                assert_eq!(run.game.stats.stamina, STAMINA);
                assert_eq!(run.game.bag, before);
                assert_eq!(run.game.hits, 0);
            }
        }
    }
}

#[test]
fn exhausted_tools_can_be_replaced_from_scratch() {
    use Item::*;
    let mut run = Journey::new(42);
    run.gather(Wood, None, 3);
    run.gather(Stone, None, 3);
    run.make("axe", 1);
    run.gather(Wood, Some(Axe), 24);
    assert_eq!(run.game.bag.count(Axe), 0);
    run.gather(Stone, None, 3);
    run.make("axe", 1);
    run.select(Axe);
    assert_eq!(run.game.bag.held(), Some(Stack::new(Axe, 1)));
}

#[test]
fn distant_recipes_are_visible_but_require_the_station() {
    let mut run = Journey::new(42);
    run.gather(Item::Stone, None, 6);
    run.player.feet = (run.workshop * TILE + 8).as_dvec2();
    run.press(Action::Craft);
    let Some(Menu::Craft(mut book)) = run.game.menu else {
        panic!("no recipe guide");
    };
    book.selected = book.recipes().position(|r| r.id == "furnace").unwrap();
    assert_eq!(book.current().station, Some(Item::Bench));
    assert!(!book.available(book.current()));
    run.game.menu = Some(Menu::Craft(book));
    let before = run.game.bag;
    run.press(Action::Confirm);
    assert_eq!(run.game.bag, before);
    assert_eq!(run.game.notice, "STATION TOO FAR");
    run.press(Action::Cancel);
    run.gather(Item::Wood, None, 3);
    run.make("split", 1);
    run.make("bench", 1);
    run.build(Item::Bench, IVec2::X);
    run.make("furnace", 1);
    assert_eq!(run.game.bag.count(Item::Furnace), 1);
}

#[test]
fn interruption_and_death_allow_retry_without_losing_equipment() {
    let mut run = Journey::new(42);
    run.load(Layer::Sky);
    run.game.bag.slots[0] = Some(Stack::new(Item::GemSword, 1));
    run.arrive();
    let hp = run.game.encounter.unwrap().hp;
    run.game.hit_boss(7);
    run.player.feet += DVec2::X * 400.;
    run.game.boss_step(&run.player, &run.stream, 0.02);
    assert!(!run.game.encounter.unwrap().engaged);
    run.arrive();
    assert_eq!(run.game.encounter.unwrap().hp, hp);
    run.game.hit_boss(7);
    run.game
        .wild
        .shots
        .push(combat::Arrow::new(run.player.feet, DVec2::X, 4, true));
    run.game.enter(Layer::Surface);
    assert!(run.game.encounter.is_none());
    assert!(run.game.wild.shots.is_empty());
    run.game.enter(Layer::Sky);
    run.arrive();
    run.game.hit_boss(7);
    run.game.grace = 0.;
    run.game.stats.health = 1;
    let mut app = App::new();
    run.player.revision = Some(run.stream.revision);
    app.world_mut().spawn(run.player);
    app.insert_resource(run.stream)
        .insert_resource(run.game)
        .insert_resource(WorldConfig {
            layer: Layer::Sky,
            ..default()
        })
        .init_resource::<Weather>()
        .init_resource::<WorldClock>()
        .init_resource::<Buttons>()
        .init_resource::<Time>()
        .add_systems(Update, play);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(50));
    app.world_mut().resource_mut::<Game>().bag.open = true;
    let before = app.world().resource::<Game>().encounter.unwrap().pos;
    for _ in 0..80 {
        app.update();
    }
    let game = app.world().resource::<Game>();
    assert_eq!(game.encounter.unwrap().pos, before);
    assert_eq!(game.stats.hunger, 100.);
    app.world_mut().resource_mut::<Game>().bag.open = false;
    for _ in 0..100 {
        app.update();
        if app.world().resource::<Game>().dead() {
            break;
        }
    }
    let game = app.world().resource::<Game>();
    assert!(game.dead() && game.encounter.is_none() && game.wild.shots.is_empty());
    for _ in 0..33 {
        app.update();
    }
    let game = app.world().resource::<Game>();
    assert_eq!(game.stats.health, HEARTS);
    assert!(!game.sky_defeated);
    assert_eq!(game.bag.count(Item::GemSword), 1);
    assert_eq!(app.world().resource::<WorldConfig>().layer, Layer::Surface);
}

#[test]
fn unloading_sky_terrain_allows_another_encounter() {
    let mut run = Journey::new(42);
    run.load(Layer::Sky);
    run.arrive();
    let pos = run.game.encounter.unwrap().pixel();
    let chunk = pos.div_euclid(IVec2::splat(TILE * SIDE));
    let loaded = run.stream.loaded.remove(&chunk).unwrap();
    run.game.boss_step(&run.player, &run.stream, 0.02);
    assert!(run.game.encounter.is_none());
    assert!(!run.game.sky_defeated);
    run.stream.loaded.insert(chunk, loaded);
    run.arrive();
    let boss = run.game.encounter.unwrap();
    run.game.hit_boss(1);
    run.game.boss_step(&run.player, &run.stream, 0.25);
    let flying = run.game.encounter.unwrap();
    assert_ne!(boss.pos, flying.pos);
    assert_ne!(boss.frame(), flying.frame());
}

#[test]
fn saving_sky_encounter_resets_fight_but_preserves_victory() {
    let mut run = Journey::new(42);
    run.load(Layer::Sky);
    run.arrive();
    run.game.hit_boss(10);
    let active = run.game.save_state(Layer::Sky);
    let settings = run.game.settings.unwrap();
    run.game.restore_state(&active, settings, Layer::Sky);
    assert!(run.game.encounter.is_none());
    run.game.simulate(
        &mut run.player,
        &mut run.stream,
        &default(),
        &default(),
        0.02,
    );
    assert_eq!(run.game.encounter.unwrap().hp, bosses::HEALTH);
    run.game.hit_boss(bosses::HEALTH);
    let victory = run.game.save_state(Layer::Sky);
    for _ in 0..2 {
        run.game.restore_state(&victory, settings, Layer::Sky);
        run.game.simulate(
            &mut run.player,
            &mut run.stream,
            &default(),
            &default(),
            0.02,
        );
        assert!(run.game.sky_defeated);
        assert!(run.game.encounter.is_none());
        assert!(run.game.drops.is_empty());
    }
}

#[test]
fn ranged_hits_engage_and_only_boss_shots_are_removed_on_victory() {
    let mut run = Journey::new(42);
    run.load(Layer::Sky);
    run.arrive();
    run.game.encounter.as_mut().unwrap().pos = run.player.feet + DVec2::X * 20.;
    run.player.facing = IVec2::X;
    run.game.bag.slots[0] = Some(Stack::new(Item::GemBow, 1));
    run.game.bag.slots[1] = Some(Stack::new(Item::Arrow, 1));
    run.press(Action::Use);
    for _ in 0..10 {
        run.game.projectiles(&mut run.player, &run.stream, 0.01);
    }
    let boss = run.game.encounter.as_mut().unwrap();
    assert!(boss.engaged);
    assert_eq!(boss.hp, bosses::HEALTH - Item::GemBow.power());
    boss.cooldown = 0.;
    run.game.boss_step(&run.player, &run.stream, 0.02);
    assert!(run.game.wild.shots[0].boss);
    run.game
        .wild
        .shots
        .push(combat::Arrow::new(run.player.feet, DVec2::Y, 2, false));
    run.game.hit_boss(bosses::HEALTH);
    assert!(run.game.sky_defeated);
    assert_eq!(run.game.wild.shots.len(), 1);
    assert!(!run.game.wild.shots[0].boss);
}

#[test]
fn simultaneous_projectiles_commit_one_victory_even_with_full_inventory() {
    let mut run = Journey::new(42);
    run.load(Layer::Sky);
    run.game.bag.slots.fill(Some(Stack::new(Item::Stone, 99)));
    run.arrive();
    let mut sprint = Buttons::default();
    sprint.press(Action::Sprint);
    let before_speed = run.game.speed(false, &sprint);
    let pos = run.game.encounter.unwrap().pos;
    for _ in 0..3 {
        run.game
            .wild
            .shots
            .push(combat::Arrow::new(pos, DVec2::X, 150, true));
    }
    let before = run.game.bag;
    run.game.projectiles(&mut run.player, &run.stream, 0.01);
    assert!(run.game.sky_defeated);
    assert_eq!(run.game.speed(false, &sprint), before_speed);
    assert!(run.game.wild.shots.len() == 2 && run.game.drops.is_empty());
    assert_eq!(before, run.game.bag);
    assert!(run.game.encounter.is_none());
}

#[test]
fn first_night_food_and_bed_from_empty_inventory() {
    use Item::*;
    let mut run = Journey::new(42);
    run.gather(Wood, None, 9);
    run.gather(Flower, None, 4);
    run.make("split", 3);
    run.make("bench", 1);
    run.build(Bench, IVec2::X);
    run.make("loom", 1);
    run.build(Loom, IVec2::Y);
    run.make("weave", 2);
    run.make("bed", 1);
    run.build(Bed, IVec2::NEG_X);
    run.select(Apple);
    let mut app = App::new();
    app.insert_resource(run.game)
        .insert_resource(run.stream)
        .init_resource::<Time>()
        .init_resource::<WorldConfig>()
        .init_resource::<Time<Virtual>>()
        .add_plugins(crate::lighting::LightingPlugin)
        .init_resource::<Buttons>()
        .add_systems(Update, play);
    run.player.revision = Some(app.world().resource::<Stream>().revision);
    app.world_mut().spawn(run.player);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(100));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .advance_by(Duration::from_millis(100));
    app.world_mut()
        .resource_mut::<Buttons>()
        .press(Action::Craft);
    app.update();
    app.world_mut().resource_mut::<Buttons>().reset_all();
    let start = app.world().resource::<Game>().farm.now;
    for _ in 0..100 {
        app.update();
    }
    assert_eq!(app.world().resource::<Game>().farm.now, start);
    assert_eq!(app.world().resource::<WorldClock>().fraction, 0.5);
    assert_eq!(app.world().resource::<Weather>().tick, 0);
    app.world_mut()
        .resource_mut::<Buttons>()
        .press(Action::Cancel);
    app.update();
    app.world_mut().resource_mut::<Buttons>().reset_all();
    for _ in 0..2101 {
        app.update();
    }
    let before = app.world().resource::<Game>().stats.hunger;
    assert!(before < 90.);
    app.world_mut().resource_mut::<Buttons>().press(Action::Use);
    app.update();
    assert!(app.world().resource::<Game>().stats.hunger > before);
    app.world_mut().resource_mut::<Buttons>().reset_all();
    app.world_mut()
        .resource_mut::<Buttons>()
        .press(Action::Interact);
    app.update();
    let clock = app.world().resource::<WorldClock>();
    assert!(clock.day == 1 && (clock.fraction - 0.25).abs() < 0.001);
    let game = app.world().resource::<Game>();
    assert!(game.stats.health > 0 && game.stats.hunger > 0.);
}
