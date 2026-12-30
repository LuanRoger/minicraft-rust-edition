use super::*;
use crate::world;
use Kind::*;

fn field() -> (Stream, Player) {
    let mut stream = Stream::default();
    let settings = world::Settings {
        frequency: 0.,
        vegetation: 0.,
        ..default()
    };
    for x in -1..=0 {
        let chunk = world::generate(&settings, x, 0).unwrap();
        stream
            .loaded
            .insert(IVec2::new(x, 0), (Entity::PLACEHOLDER, chunk));
    }
    let player = Player {
        feet: DVec2::new(8., 168.),
        facing: IVec2::X,
        revision: Some(stream.revision),
        ..default()
    };
    (stream, player)
}

fn encounter(kind: Kind, x: i32) -> Game {
    let mut game = Game::default();
    let pixel = IVec2::new(x, 168);
    game.wild.mobs.push(Mob::new(
        kind,
        0,
        pixel.div_euclid(IVec2::splat(96)),
        pixel,
        0,
    ));
    game.wild.scan = 100.;
    game
}

fn advance(game: &mut Game, stream: &Stream, player: &mut Player, ticks: u32) {
    let weather = Weather::default();
    for _ in 0..ticks {
        game.stats.update(1. / 60., false, false);
        game.simulate(player, stream, &WorldClock::default(), &weather, 1. / 60.);
    }
}

fn press(game: &mut Game, stream: &mut Stream, player: &Player) {
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Space);
    game.act(&keys, stream, player);
}

#[test]
fn wandering_flight_pursuit_and_contact_across_signed_border() {
    let (stream, mut player) = field();
    let mut game = encounter(Cow, 24);
    advance(&mut game, &stream, &mut player, 120);
    assert_ne!(game.wild.mobs[0].pixel(), IVec2::new(24, 168));
    game.wild.mobs[0].pos = DVec2::new(24., 168.);
    game.wild.mobs[0].hit(&stream, 1, DVec2::X);
    advance(&mut game, &stream, &mut player, 40);
    assert!(game.wild.mobs[0].pos.x > 44.);
    let mut game = encounter(Zombie, -44);
    advance(&mut game, &stream, &mut player, 110);
    assert!(game.wild.mobs[0].pos.x > -10.);
    assert_eq!(game.stats.health, 8);
    assert!(player.feet.x > 8.);
    advance(&mut game, &stream, &mut player, 10);
    assert_eq!(game.stats.health, 8);
    player.feet.x = 266.;
    advance(&mut game, &stream, &mut player, 160);
    assert!(game.wild.mobs[0].pursuit <= 0.);
}

#[test]
fn closed_doors_block_aggro_impulses_projectiles_and_building_on_occupants() {
    let (mut stream, mut player) = field();
    let door = IVec2::new(1, 10);
    let mut game = encounter(Zombie, 42);
    for structure in [
        Structure::Door,
        Structure::Wall,
        Structure::Fence,
        Structure::Chest,
    ] {
        stream.build(door, Some(structure));
        assert!(!combat::clear(&stream, player.feet, game.wild.mobs[0].pos));
        game.wild.mobs[0].shift(&stream, DVec2::NEG_X * 60.);
        assert!(game.wild.mobs[0].pos.x >= 35.);
        game.wild
            .shots
            .push(Arrow::new(player.feet, DVec2::X, 50, true));
        game.projectiles(&mut player, &stream, 0.5);
        assert!(game.wild.shots.is_empty());
        assert_eq!(game.wild.mobs[0].hp, 9);
    }
    stream.build(door, Some(Structure::OpenDoor));
    advance(&mut game, &stream, &mut player, 30);
    assert!(game.wild.mobs[0].pos.x < 32.);
    assert!(!game.valid(&player, &stream, Structure::Wall));
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyR);
    game.interact(&keys, &player, &mut stream, &mut default(), &mut default());
    assert_eq!(
        stream.tile(door).unwrap().structure(),
        Some(Structure::OpenDoor)
    );
}

#[test]
fn alerted_enemy_rounds_a_new_wall_but_cannot_enter_sealed_room() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Zombie, 58);
    advance(&mut game, &stream, &mut player, 8);
    assert!(game.wild.mobs[0].pursuit > 0.);
    stream.build(IVec2::new(1, 10), Some(Structure::Wall));
    advance(&mut game, &stream, &mut player, 200);
    assert!(game.stats.health < 10);
    let mut game = encounter(Snake, 48);
    player.feet = DVec2::new(8., 168.);
    for y in 9..=11 {
        for x in -1..=1 {
            if x != 0 || y != 10 {
                stream.build(IVec2::new(x, y), Some(Structure::Fence));
            }
        }
    }
    game.wild.mobs[0].pursuit = 2.;
    advance(&mut game, &stream, &mut player, 240);
    assert_eq!(game.stats.health, 10);
    assert!(game.wild.mobs[0].pos.distance(player.feet) > 15.);
}

#[test]
fn bare_hands_tools_and_projectile_lifetime() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Zombie, 20);
    game.bag.slots[0] = None;
    press(&mut game, &mut stream, &player);
    assert_eq!(game.wild.mobs[0].hp, 8);
    assert!(game.wild.mobs[0].pos.x > 20.);
    game.wild.mobs[0].pos.x = 20.;
    game.wild.mobs[0].hurt = 0.;
    game.cooldown = 0.;
    game.bag.slots[0] = Some(Stack::new(Item::IronAxe, 1));
    press(&mut game, &mut stream, &player);
    assert_eq!(game.wild.mobs[0].hp, 5);
    assert_eq!(
        game.bag.held().unwrap().uses,
        Item::IronAxe.durability() - 1
    );
    game.wild
        .shots
        .push(Arrow::new(player.feet, DVec2::Y, 1, true));
    game.projectiles(&mut player, &stream, 2.);
    assert!(game.wild.shots.is_empty());
}

#[test]
fn enemy_arrows_fuse_escape_and_blast() {
    let (stream, mut player) = field();
    let mut game = encounter(Skeleton, 90);
    advance(&mut game, &stream, &mut player, 54);
    assert_eq!(game.wild.shots.len(), 1);
    advance(&mut game, &stream, &mut player, 47);
    assert_eq!(game.stats.health, 8);
    let mut game = encounter(Creeper, 26);
    advance(&mut game, &stream, &mut player, 50);
    assert!(game.wild.mobs[0].fuse > 0.);
    let before = player.feet;
    player.feet.x -= 70.;
    advance(&mut game, &stream, &mut player, 3);
    assert_eq!(game.wild.mobs[0].fuse, 0.);
    player.feet = before;
    advance(&mut game, &stream, &mut player, 135);
    assert!(game.wild.mobs.is_empty() && game.drops.is_empty());
    assert_eq!(game.stats.health, 6);
}

#[test]
fn direction_stamina_wear_cooldown_and_loot_are_atomic() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Cow, 24);
    game.bag.slots[0] = Some(Stack::new(Item::IronSword, 1));
    let fresh = game.bag.held().unwrap();
    player.facing = IVec2::NEG_X;
    press(&mut game, &mut stream, &player);
    player.facing = IVec2::X;
    press(&mut game, &mut stream, &player);
    assert_eq!(game.bag.held(), Some(fresh));
    game.cooldown = 0.;
    game.drops.resize_with(MAX_DROPS - 1, || Drop {
        stack: Stack::new(Item::Wood, 1),
        age: 0.,
        pos: IVec2::ZERO,
        manual: false,
    });
    press(&mut game, &mut stream, &player);
    assert_eq!(game.wild.mobs[0].hp, 6);
    assert_eq!(game.bag.held(), Some(fresh));
    game.drops.clear();
    press(&mut game, &mut stream, &player);
    assert_eq!(game.stats.stamina, 84.);
    assert!(game.wild.mobs.is_empty());
    assert_eq!(game.bag.held().unwrap().uses, fresh.uses - 1);
    assert_eq!(game.drops.len(), 2);
    assert_ne!(game.drops[0].pos, game.drops[1].pos);
    game.bag.slots.fill(Some(Stack::new(Item::Stone, 99)));
    game.collect(player.feet.as_ivec2(), 1.);
    assert_eq!(game.drops.len(), 2);
    game.enter(Layer::Sky);
    assert!(game.drops.is_empty());
    game.enter(Layer::Surface);
    game.bag.slots.fill(None);
    for _ in 0..2 {
        game.collect(player.feet.as_ivec2(), 1.);
    }
    assert_eq!(game.bag.count(Item::Beef), 1);
    assert_eq!(game.bag.count(Item::Hide), 1);
}

#[test]
fn bows_consume_exactly_one_arrow_and_armor_wears_only_on_damage() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Sheep, 92);
    game.bag.slots[0] = Some(Stack::new(Item::IronBow, 1));
    press(&mut game, &mut stream, &player);
    assert_eq!(game.notice, "NEED ARROWS");
    assert_eq!(game.stats.stamina, 100.);
    game.bag.slots[6] = Some(Stack::new(Item::Arrow, 1));
    press(&mut game, &mut stream, &player);
    assert!(game.bag.slots[6].is_none());
    assert_eq!(game.wild.shots.len(), 1);
    game.projectiles(&mut player, &stream, 0.6);
    assert!(game.wild.shots.is_empty() && game.wild.mobs.is_empty());
    assert_eq!(game.drops[0].stack.item, Item::Cloth);
    game.bag.slots[0] = Some(Stack::new(Item::IronArmor, 1));
    press(&mut game, &mut stream, &player);
    assert!(game.bag.held().is_none());
    for _ in 0..2 {
        game.incoming(&mut player, &stream, 5, DVec2::X);
    }
    assert_eq!(game.stats.health, 7);
    assert_eq!(game.armor.unwrap().uses, Item::IronArmor.durability() - 1);
    game.stats.injury = 0.;
    game.armor.as_mut().unwrap().uses = 1;
    game.incoming(&mut player, &stream, 12, DVec2::X);
    assert!(game.armor.is_none());
    assert_eq!(game.stats.health, 0);
}

#[test]
fn usable_rewards_and_armor_swap_conserve_items() {
    let (mut stream, player) = field();
    let mut game = Game::default();
    game.bag.slots[0] = Some(Stack::new(Item::Beef, 1));
    let recipe = crafting::RECIPES
        .iter()
        .find(|r| r.output.0 == Item::Steak)
        .unwrap();
    game.bag = recipe.craft(game.bag, 1, 0).unwrap();
    assert_eq!(game.bag.count(Item::Beef), 0);
    game.stats.hunger = 20.;
    press(&mut game, &mut stream, &player);
    assert_eq!(game.stats.hunger, 90.);
    assert_eq!(game.notice, "ATE STEAK");
    assert_eq!(game.bag.count(Item::Steak), 0);

    let mut worn = Stack::new(Item::Leather, 1);
    worn.uses = 3;
    game.bag.slots[0] = Some(worn);
    press(&mut game, &mut stream, &player);
    let mail = Stack::new(Item::IronArmor, 1);
    game.bag.slots.fill(Some(mail));
    press(&mut game, &mut stream, &player);
    assert_eq!(game.armor, Some(mail));
    assert_eq!(game.bag.held(), Some(worn));
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyU);
    game.act(&keys, &mut stream, &player);
    assert_eq!(game.armor, Some(mail));
    game.bag.slots[2] = None;
    game.act(&keys, &mut stream, &player);
    assert!(game.armor.is_none());
    assert_eq!(game.bag.slots[2], Some(mail));
    assert_eq!(game.bag.held(), Some(worn));
}

#[test]
fn habitats_water_construction_day_night_and_reload() {
    let (mut stream, player) = field();
    let mut wild = Wildlife::default();
    let feet = player.feet.as_ivec2();
    wild.populate(&stream, feet, 42, false);
    assert!(!wild.mobs.is_empty() && wild.mobs.iter().all(|m| m.kind.passive()));
    let home = wild.mobs[0].home;
    wild.retire(0, Layer::Surface);
    wild.leave();
    wild.populate(&stream, feet, 42, true);
    assert!(wild.mobs.iter().any(|m| !m.kind.passive()));
    assert!(!wild.mobs.iter().any(|m| m.home == home));
    for (i, mob) in wild.mobs.iter().enumerate() {
        assert!(mob.pos.distance(player.feet) >= if mob.kind.passive() { 72. } else { 136. });
        assert!(!wild.mobs[..i].iter().any(|m| m.home == mob.home));
    }
    stream.build(IVec2::new(-1, 10), Some(Structure::Floor));
    wild.leave();
    wild.populate(&stream, feet, 42, true);
    assert!(
        wild.mobs
            .iter()
            .all(|m| !stream.near_construction(m.pixel().div_euclid(IVec2::splat(TILE))))
    );
    for layer in Layer::ALL {
        let (kind, rank) = Kind::habitat(layer, 0, true).unwrap();
        if layer.underground() {
            assert!(!kind.passive());
        }
        assert!(rank <= 3);
    }
    let mut tile = stream.tile(IVec2::new(0, 10)).unwrap();
    tile.terrain = Terrain::ShallowWater;
    assert!(Snake.walks(tile) && Slime.walks(tile) && !Cow.walks(tile));
    for terrain in [Terrain::Lava, Terrain::Void, Terrain::DeepWater] {
        tile.terrain = terrain;
        assert!(!Snake.walks(tile) && !Knight.walks(tile));
    }
}

#[test]
fn eviction_revisit_preserves_site_identity_and_suppression() {
    let (mut stream, player) = field();
    let mut game = Game::default();
    let feet = player.feet.as_ivec2();
    game.wild.populate(&stream, feet, 42, true);
    let old = game
        .wild
        .mobs
        .iter()
        .map(|m| (m.home, m.pixel(), m.kind))
        .collect::<Vec<_>>();
    let dead = old[0].0;
    game.wild.retire(0, Layer::Surface);
    let chunks = std::mem::take(&mut stream.loaded);
    game.wild.populate(&stream, feet, 42, true);
    assert!(game.wild.mobs.is_empty());
    game.enter(Layer::Iron);
    game.enter(Layer::Surface);
    stream.loaded.extend(chunks);
    game.wild.populate(&stream, feet, 42, true);
    assert!(!game.wild.mobs.iter().any(|m| m.home == dead));
    assert!(
        game.wild
            .mobs
            .iter()
            .all(|m| old.contains(&(m.home, m.pixel(), m.kind)))
    );
    let count = game.wild.mobs.len();
    game.wild.populate(&stream, feet, 42, true);
    assert_eq!(count, game.wild.mobs.len());
    game.wild.populate(&stream, feet, 42, false);
    assert!(game.wild.mobs.iter().all(|m| m.kind.passive()));
}

#[test]
fn long_exploration_bounds_residents_and_expires_kills() {
    let (stream, mut player) = field();
    let mut game = Game::default();
    for i in 0..1500 {
        player.feet.x = f64::from(i % 120 - 60) * 16.;
        game.wild.scan = 0.;
        advance(&mut game, &stream, &mut player, 1);
        assert!(game.wild.mobs.len() <= LIMIT);
        if !game.wild.mobs.is_empty() && i % 10 == 0 {
            game.wild.retire(0, Layer::Surface);
        }
        game.wild.elapsed += 0.5;
        assert!(game.wild.spent.len() <= 25);
    }
    game.wild.elapsed += 121.;
    advance(&mut game, &stream, &mut player, 1);
    assert!(game.wild.spent.is_empty());
}

#[test]
#[ignore = "release simulation benchmark"]
fn creature_cpu() {
    use std::{hint::black_box, time::Instant};
    let (stream, player) = field();
    for n in [0, 12, 24, LIMIT] {
        for _ in 0..7 {
            let mut elapsed = 0.;
            for _ in 0..16 {
                let mut game = Game {
                    grace: 10.,
                    ..default()
                };
                for i in 0..n {
                    let kind = [Cow, Skeleton, Zombie, Snake, Slime, Knight][i % 6];
                    let p = player.feet
                        + DVec2::from_angle(i as f64 * 2.4) * (48. + (i * 37 % 100) as f64);
                    game.wild
                        .mobs
                        .push(Mob::new(kind, 0, IVec2::ZERO, p.as_ivec2(), i as u32));
                }
                game.wild.scan = 100.;
                let mut player = Player {
                    feet: player.feet,
                    ..default()
                };
                let start = Instant::now();
                advance(&mut game, &stream, &mut player, 180);
                elapsed += start.elapsed().as_secs_f64();
                black_box(&game);
            }
            println!("mob_cpu,{n},{:.3}", elapsed * 1e6 / (16. * 180.));
        }
    }
}
