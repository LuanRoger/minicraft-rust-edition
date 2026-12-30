use super::*;
use crate::world;
use std::time::Duration;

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
        assert_eq!(game.stats.health, 9);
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
    keys.press(KeyCode::Space);
    game.bag.selected = 1;
    game.act(&keys, &mut stream, &player);
    assert_eq!(game.notice, "NEED AXE");
    assert_eq!(game.stats.stamina, 100.);
    game.bag.selected = 0;
    for _ in 0..2 {
        game.cooldown = 0.;
        for _ in 0..20 {
            game.act(&keys, &mut stream, &player);
        }
    }
    assert_eq!(game.hits, 2);
    assert_eq!(game.bag.held().unwrap().uses, DURABILITY - 2);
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
    assert_eq!(game.stats.stamina, 76.);
    assert_eq!(fits(&stream, center), Some(false));
    game.drops.clear();
    game.act(&keys, &mut stream, &player);
    assert_eq!(fits(&stream, center), Some(true));
    assert_eq!(game.drops.len(), 2);
    assert_eq!(Target::find(&player, &stream), None);
    game.collect(center.as_ivec2(), 0.1);
    assert_eq!(game.drops.len(), 2);
    game.collect(center.as_ivec2(), 0.3);
    assert!(game.drops.is_empty());
    assert_eq!(game.bag.slots[3], Some(Stack::new(Item::Wood, 3)));
    assert_eq!(game.bag.slots[2], Some(Stack::new(Item::Apple, 3)));
}

#[test]
fn worn_tools_need_a_deliberate_repair_and_drop_with_remaining_uses() {
    let (mut stream, player) = fixture();
    let mut game = Game {
        target: Target::find(&player, &stream),
        ..default()
    };
    game.bag.slots[0].as_mut().unwrap().uses = 1;
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Space);
    game.act(&keys, &mut stream, &player);
    keys.clear();
    game.cooldown = 0.;
    game.act(&keys, &mut stream, &player);
    assert_eq!(game.bag.held().unwrap().uses, 0);
    keys.reset_all();
    keys.press(KeyCode::Space);
    game.act(&keys, &mut stream, &player);
    assert_eq!(game.bag.held().unwrap().uses, DURABILITY);
    assert_eq!(game.stats.stamina, 58.);
    keys.reset_all();
    keys.press(KeyCode::KeyQ);
    game.act(&keys, &mut stream, &player);
    assert!(game.bag.held().is_none());
    let pos = game.drops[0].pos;
    game.collect(pos, 0.9);
    assert!(game.bag.held().is_none());
    game.collect(pos, 0.2);
    assert_eq!(game.bag.held().unwrap().item, Item::Axe);
}

#[test]
fn abandoned_tool_waits_for_space_and_returns_once_with_its_wear() {
    let mut game = Game::default();
    let mut axe = game.bag.slots[0].take().unwrap();
    axe.uses = 7;
    game.drops.push(Drop {
        stack: axe,
        pos: IVec2::splat(-5000),
        age: 179.,
        manual: true,
    });
    game.collect(IVec2::ZERO, 0.5);
    assert!(game.bag.held().is_none());
    game.bag.slots.fill(Some(Stack::new(Item::Stone, 9)));
    game.collect(IVec2::ZERO, 1.);
    assert_eq!(game.drops.len(), 1);
    game.bag.slots[4] = None;
    game.collect(IVec2::ZERO, 0.1);
    assert!(game.drops.is_empty());
    assert_eq!(game.bag.slots[4], Some(axe));
}

#[test]
fn hunger_exhaustion_damage_and_recovery() {
    let mut game = Game::default();
    game.bag.selected = 2;
    game.eat();
    assert_eq!(game.bag.held().unwrap().count, 2);
    for _ in 0..60 {
        game.stats.update(0.1, false, true);
    }
    assert!(game.stats.exhausted);
    assert!(game.speed(false, &default()) < 1.);
    for _ in 0..30 {
        game.stats.update(0.1, false, false);
    }
    assert!(!game.stats.exhausted);
    game.stats.hunger = 0.;
    game.stats.update(0.1, false, false);
    game.stats.damage();
    assert_eq!(game.stats.health, 9);
    game.eat();
    assert_eq!(game.bag.held().unwrap().count, 1);
    assert_eq!((game.stats.health, game.stats.hunger), (10, 28.));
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
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Game>()
        .init_resource::<Weather>()
        .init_resource::<WorldConfig>()
        .add_systems(Update, play);
    for _ in 0..2 {
        app.update();
        let g = app.world().resource::<Game>();
        assert_eq!(g.stats.health, 9);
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
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<WorldConfig>()
        .init_resource::<Weather>()
        .init_resource::<Game>()
        .add_systems(Update, play);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Space);
    app.update();
    assert_eq!(app.world().resource::<Game>().hits, 1);
    app.world_mut().get_mut::<Player>(entity).unwrap().facing = IVec2::Y;
    app.update();
    assert_eq!(app.world().resource::<Game>().hits, 0);
    let bag = app.world().resource::<Game>().bag;
    let mut game = app.world_mut().resource_mut::<Game>();
    game.stats.health = 1;
    game.stats.hunger = 0.;
    app.update();
    assert!(app.world().resource::<Game>().dead());
    for _ in 0..18 {
        app.update();
    }
    let game = app.world().resource::<Game>();
    assert_eq!(game.stats.health, 10);
    assert_eq!(game.bag, bag);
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
        fx.impact(target, true);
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
        .insert_resource(game)
        .insert_resource(stream)
        .add_systems(PostStartup, hud::setup)
        .add_systems(Update, effects::draw);
    app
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
            game.fx.impact(target, true);
        }
        app.update();
        let world = app.world_mut();
        let count = world.query::<&effects::Effect>().iter(world).count();
        assert_eq!(count, 2 * MAX_DROPS + 64 + 1);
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
