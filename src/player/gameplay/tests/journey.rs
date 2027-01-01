//! The full route uses generated resources and real recipes without grants.
//! Skip travel between sites; smaller tests stage individual failure cases.
use super::*;
use bosses::Progress;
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
        assert!(self.game.can_travel(layer));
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

    fn call(&mut self, item: Item) {
        let flight = if self.game.layer == Layer::Sky {
            Feature::StairsDown
        } else {
            Feature::StairsUp
        };
        let center = self.stream.nearest_stair(IVec2::ZERO, flight).unwrap();
        self.game.stairs = Some(flight);
        self.player.feet = (center * TILE + 8).as_dvec2();
        self.select(item);
        self.press(Action::Interact);
        assert!(self.game.encounter.is_some(), "{}", self.game.notice);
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
            self.game
                .boss_step(&mut self.player, &self.stream, dt as f32);
            self.game
                .projectiles(&mut self.player, &self.stream, dt as f32);
            assert!(self.game.stats.health > 0, "defeat: {boss:?}");
        }
        panic!("duel stalled");
    }
}

fn cells() -> impl Iterator<Item = IVec2> {
    (-SIDE..SIDE).flat_map(|y| (-SIDE..SIDE).map(move |x| IVec2::new(x, y)))
}

#[test]
fn from_hands_to_dawn_on_generated_layers() {
    use Item::*;
    use Layer::{Dungeon, Lava, Sky, Surface};
    for seed in [42, -173, 9191] {
        let mut run = Journey::new(seed);
        assert!(!run.game.can_travel(Sky));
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
        run.make("ember", 1);
        run.select(Apple);
        run.press(Action::Use);
        run.load(Dungeon);
        run.call(Ember);
        run.fight();
        assert_eq!(run.game.progress, Progress::SkyOpen);
        run.load(Surface);
        run.load(Sky);
        run.gather(Cloud, Some(GemPick), 4);
        run.load(Surface);
        run.make("prism", 1);
        for _ in 0..4 {
            run.select(Apple);
            run.press(Action::Use);
            run.game.stats.update(1., false, false);
        }
        run.load(Sky);
        run.call(Prism);
        run.fight();
        assert_eq!(run.game.progress, Progress::Dawn);
        run.select(Prism);
        assert!(!run.game.call_boss(&run.player, &run.stream));
        run.load(Surface);
        run.make("arrows", 1);
        assert_eq!(run.game.progress, Progress::Dawn);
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
            Some(Pick),
            Some(IronPick),
            Some(GemPick),
        ] {
            run.game.bag.slots[0] = item.map(|item| Stack::new(item, 1));
            let power = match item {
                Some(Pick) => 1,
                Some(IronPick) => 2,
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
fn interruption_and_death_reset_duel_but_not_seals_or_items() {
    let mut run = Journey::new(42);
    run.game.progress = Progress::SkyOpen;
    run.load(Layer::Sky);
    run.game.bag.slots[0] = Some(Stack::new(Item::Prism, 1));
    run.call(Item::Prism);
    let hp = run.game.encounter.unwrap().hp;
    run.game.hit_boss(7);
    run.player.feet += DVec2::X * 110.;
    run.game.boss_step(&mut run.player, &run.stream, 0.02);
    assert!(run.game.encounter.is_none());
    run.call(Item::Prism);
    assert_eq!(run.game.encounter.unwrap().hp, hp);
    run.game.enter(Layer::Surface);
    assert!(run.game.encounter.is_none());
    run.game.enter(Layer::Sky);
    run.call(Item::Prism);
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
    assert_eq!(game.progress, Progress::SkyOpen);
    assert_eq!(game.bag.count(Item::Prism), 1);
    assert_eq!(app.world().resource::<WorldConfig>().layer, Layer::Surface);
}

#[test]
fn a_station_on_the_court_can_be_recovered_before_summoning() {
    let mut run = Journey::new(42);
    run.load(Layer::Dungeon);
    let center = run
        .stream
        .nearest_stair(IVec2::ZERO, Feature::StairsUp)
        .unwrap();
    run.player.feet = (center * TILE + 8).as_dvec2();
    run.player.facing = IVec2::X;
    run.game.stairs = Some(Feature::StairsUp);
    run.game.bag.slots[0] = Some(Stack::new(Item::Ember, 1));
    run.stream.build(center + IVec2::X, Some(Structure::Anvil));
    run.press(Action::Interact);
    assert!(run.game.encounter.is_none() && run.game.menu.is_none());
    run.press(Action::Remove);
    assert_eq!(run.game.bag.count(Item::Anvil), 1);
    run.press(Action::Interact);
    assert!(run.game.encounter.is_some());
    assert!(!run.game.valid(&run.player, &run.stream, Structure::Anvil));
    assert!(run.game.valid(&run.player, &run.stream, Structure::Torch));
}

#[test]
fn simultaneous_projectiles_commit_one_victory_even_with_full_inventory() {
    let mut run = Journey::new(42);
    run.game.progress = Progress::SkyOpen;
    run.load(Layer::Sky);
    run.game.bag.slots.fill(Some(Stack::new(Item::Stone, 99)));
    run.game.bag.slots[0] = Some(Stack::new(Item::Prism, 1));
    run.call(Item::Prism);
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
    assert_eq!(run.game.progress, Progress::Dawn);
    assert!(run.game.speed(false, &sprint) > before_speed);
    assert!(run.game.wild.shots.is_empty() && run.game.drops.is_empty());
    assert_eq!(before, run.game.bag);
    assert!(!run.game.call_boss(&run.player, &run.stream));
    assert!(run.game.encounter.is_none());
}

#[test]
fn daykite_locks_the_warning_before_crossing_half_health() {
    let mut run = Journey::new(42);
    run.game.progress = Progress::SkyOpen;
    run.load(Layer::Sky);
    run.game.bag.slots[0] = Some(Stack::new(Item::Prism, 1));
    run.call(Item::Prism);
    run.game.grace = 0.;
    let mut volley = 0;
    let mut dodged = false;
    for _ in 0..700 {
        let boss = run.game.encounter.unwrap();
        if boss.warning() && volley == 0 && boss.hp > 72 {
            run.game.hit_boss(75);
        }
        if boss.hint().starts_with("LIGHTNING") && !dodged {
            run.player.feet += DVec2::new(33., 33.);
            dodged = true;
        }
        run.game.boss_step(&mut run.player, &run.stream, 1. / 60.);
        if !run.game.wild.shots.is_empty() {
            volley += 1;
            assert_eq!(run.game.wild.shots.len(), if volley == 1 { 5 } else { 7 });
            if volley == 2 {
                break;
            }
            run.game.wild.shots.clear();
        }
    }
    assert!(dodged && volley >= 2);
    assert_eq!(run.game.stats.health, HEARTS);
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
