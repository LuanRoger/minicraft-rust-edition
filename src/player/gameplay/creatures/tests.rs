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

fn advance(game: &mut Game, stream: &mut Stream, player: &mut Player, ticks: u32) {
    let weather = Weather::default();
    for _ in 0..ticks {
        game.stats.update(1. / 60., false, false);
        game.simulate(player, stream, &WorldClock::default(), &weather, 1. / 60.);
    }
}

fn press(game: &mut Game, stream: &mut Stream, player: &Player) {
    let mut keys = ButtonInput::default();
    keys.press(Action::Use);
    game.act(&keys, stream, player);
}

#[test]
fn saplings_reserve_growing_space_and_wait_for_creatures() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Cow, -8);
    let cell = Game::facing(&player);
    game.bag.slots[0] = Some(Stack::new(Item::Acorn, 2));
    let mut buttons = Buttons::default();
    buttons.press(Action::Interact);
    game.farm_interact(&buttons, &player, &mut stream);
    player.feet.x += 16.;
    game.farm_interact(&buttons, &player, &mut stream);
    assert_eq!(game.bag.count(Item::Acorn), 1);
    game.wild.mobs[0].pos = player.feet;
    player.feet.x -= 16.;
    game.farm.advance(300., false);
    game.refresh_farm(&mut stream, &player);
    assert_eq!(stream.tile(cell).unwrap().feature, Some(Feature::Sapling));
    game.wild.mobs[0].shift(&stream, DVec2::X * 16.);
    game.farm.advance(1., false);
    game.refresh_farm(&mut stream, &player);
    assert_eq!(stream.tile(cell).unwrap().plant(), Some(Plant::Oak));
}

#[test]
fn players_and_creatures_cross_lights_and_seedlings_but_stop_at_furniture() {
    use Structure::*;
    let (mut stream, mut player) = field();
    let cell = IVec2::new(0, 10);
    stream.build(cell, Some(Torch));
    stream.build(cell + IVec2::X, Some(Floor));
    stream.build(cell + IVec2::X, Some(Lantern));
    stream.cultivate(cell + IVec2::X * 2, Some(Feature::Sapling));
    stream.cultivate(cell + IVec2::X * 3, Some(Feature::CactusBud));
    let end = cell + IVec2::X * 4;
    for kind in [Chest, Bench, Bed, Furnace, Fence, Wall, StoneWall, Door] {
        stream.build(end, Some(kind));
        player.feet.x = -8.;
        player.advance(&stream, DVec2::X, 2.);
        assert_eq!(player.feet.x, 60., "{kind:?}");
        for species in [Cow, Zombie] {
            let mut game = encounter(species, -8);
            let mob = &mut game.wild.mobs[0];
            mob.shift(&stream, DVec2::X * 128.);
            assert_eq!(mob.pos, player.feet);
        }
        assert_eq!(stream.tile(end).unwrap().structure(), Some(kind));
    }
}

#[test]
fn managed_pair_crosses_zero_breeds_once_and_survives_cache_pressure() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Cow, 24);
    game.wild
        .mobs
        .push(Mob::new(Cow, 0, IVec2::NEG_X, IVec2::new(-8, 168), 5));
    game.bag.slots[0] = Some(Stack::new(Item::Wheat, 5));
    assert!(game.feed(&player, &stream, true));
    assert!(game.feed(&player, &stream, true));
    assert_eq!(game.bag.count(Item::Wheat), 4);
    player.facing = IVec2::NEG_X;
    assert!(game.feed(&player, &stream, true));
    assert_eq!(game.bag.count(Item::Wheat), 3);
    assert_eq!(game.wild.mobs.len(), 3);
    assert_eq!(game.wild.mobs[2].care.adult, 240.);
    assert!(game.feed(&player, &stream, true));
    assert_eq!(game.bag.count(Item::Wheat), 3);
    game.wild.mobs[0].hp = 2;
    game.wild.mobs[0].shift(&stream, DVec2::new(-36., 16.));
    let expected = game.wild.mobs[0].pixel();
    assert!(expected.x < 0);
    game.enter(Layer::Iron);
    for i in 0..256 {
        game.wild.sleep(
            Layer::Iron,
            Mob::new(Slime, 0, IVec2::splat(i), expected, 1),
        );
    }
    assert_eq!(game.wild.herd.len(), 3);
    assert_eq!(game.wild.sleeping.len(), 96);
    game.farm.advance(600., false);
    game.enter(Layer::Surface);
    for _ in 0..LIMIT {
        game.wild
            .mobs
            .push(Mob::new(Pig, 0, IVec2::ZERO, IVec2::new(96, 168), 3));
    }
    for _ in 0..3 {
        game.wild.populate(&stream, IVec2::new(8, 168), 42, 0.);
    }
    assert!(game.wild.herd.is_empty());
    assert_eq!(game.wild.mobs.len(), LIMIT);
    for id in 1..=3 {
        let mut found = game.wild.mobs.iter().filter(|m| m.care.id == id);
        let m = found.next().unwrap();
        assert!(found.next().is_none());
        if id == 1 {
            assert_eq!((m.pixel(), m.hp), (expected, 2));
        }
        assert!(m.care.adult <= game.farm.now && m.care.ready <= game.farm.now);
    }
    stream.loaded.clear();
    game.wild.populate(&stream, IVec2::ZERO, 42, 0.);
    assert_eq!(game.wild.herd.len(), 3);
}

#[test]
fn gates_block_feeding_and_fleece_regrows_without_killing_sheep() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Sheep, 34);
    game.bag.slots[0] = Some(Stack::new(Item::Carrot, 2));
    assert!(!game.feed(&player, &stream, true));
    game.bag.slots[0] = Some(Stack::new(Item::Wheat, 2));
    for kind in [Structure::Fence, Structure::Door] {
        stream.build(IVec2::new(1, 10), Some(kind));
        assert!(!game.feed(&player, &stream, true));
    }
    stream.build(IVec2::new(1, 10), Some(Structure::OpenDoor));
    assert!(game.feed(&player, &stream, true));
    game.bag.slots[0] = Some(Stack::new(Item::Shears, 1));
    press(&mut game, &mut stream, &player);
    press(&mut game, &mut stream, &player);
    assert_eq!(game.bag.count(Item::Cloth), 2);
    assert_eq!(game.bag.held().unwrap().uses, 31);
    game.farm.advance(180., false);
    press(&mut game, &mut stream, &player);
    assert_eq!(game.bag.count(Item::Cloth), 4);
    game.bag.slots[0] = Some(Stack::new(Item::Wheat, 2));
    player.feet.x = -48.;
    advance(&mut game, &mut stream, &mut player, 60);
    assert!(game.wild.mobs[0].pos.x < 34.);
}

#[test]
fn piglets_need_a_free_cell_and_cannot_be_bred_across_a_fence() {
    let (mut stream, mut p) = field();
    let mut game = encounter(Pig, 24);
    game.wild
        .mobs
        .push(Mob::new(Pig, 0, IVec2::ZERO, IVec2::new(56, 168), 9));
    game.bag.slots[0] = Some(Stack::new(Item::Potato, 4));
    stream.build(IVec2::new(2, 10), Some(Structure::Fence));
    assert!(game.feed(&p, &stream, true));
    p.feet.x = 72.;
    p.facing = IVec2::NEG_X;
    assert!(game.feed(&p, &stream, true));
    assert_eq!(game.wild.mobs.len(), 2);
    game.farm.advance(61., false);
    stream.build(IVec2::new(2, 10), Some(Structure::Floor));
    game.feed(&p, &stream, true);
    p.feet.x = 8.;
    p.facing = IVec2::X;
    for d in [IVec2::X, IVec2::Y, IVec2::NEG_Y] {
        stream.build(IVec2::new(1, 10) + d, Some(Structure::Fence));
    }
    game.wild.mobs[1].pos.x = 31.;
    game.feed(&p, &stream, true);
    assert_eq!(game.notice, "NEED ROOM FOR YOUNG");
    assert_eq!(game.bag.count(Item::Potato), 1);
    stream.build(IVec2::new(1, 11), None);
    game.feed(&p, &stream, true);
    assert_eq!(game.wild.mobs.len(), 3);
    assert_eq!(game.bag.count(Item::Potato), 0);
}

#[test]
#[ignore = "release simulation benchmark"]
fn pasture_cpu() {
    let (mut stream, mut player) = field();
    let mut game = Game::default();
    for side in [-1, 1] {
        for y in 6..=14 {
            for x in 2..=7 {
                let cell = IVec2::new(side * x, y);
                if x == 2 || x == 7 || y == 6 || y == 14 {
                    stream.build(cell, Some(Structure::Fence));
                } else if y % 2 == 0 {
                    let mut cow = Mob::new(Cow, 0, cell, cell * TILE + 8, y as u32);
                    cow.care.id = game.wild.mobs.len() as u64 + 1;
                    cow.care.anchor = cow.pixel();
                    game.wild.mobs.push(cow);
                }
            }
        }
    }
    assert_eq!(game.wild.mobs.len(), 24);
    game.wild.scan = 1000.;
    for food in [Item::Axe, Item::Wheat] {
        game.bag.slots[0] = Some(Stack::new(food, 1));
        let mut samples = [0.; 31];
        for t in &mut samples {
            let start = std::time::Instant::now();
            advance(&mut game, &mut stream, &mut player, 180);
            *t = start.elapsed().as_secs_f64() * 1e6 / 180.;
            for m in &game.wild.mobs {
                let cell = m.pixel().div_euclid(IVec2::splat(TILE));
                assert!(
                    (3..=6).contains(&cell.x.abs()) && (7..=13).contains(&cell.y),
                    "{cell:?}"
                );
            }
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "pasture_cpu,{food:?},{:.3},{:.3},mob_bytes={}",
            samples[15],
            samples[29],
            size_of::<Mob>()
        );
    }
}

#[test]
fn wandering_flight_pursuit_and_contact_across_signed_border() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Cow, 24);
    game.wild.mobs[0].roll = 3;
    game.wild.mobs[0].think = 0.;
    advance(&mut game, &mut stream, &mut player, 120);
    assert_ne!(game.wild.mobs[0].pixel(), IVec2::new(24, 168));
    game.wild.mobs[0].pos = DVec2::new(24., 168.);
    game.wild.mobs[0].hit(&stream, 1, DVec2::X);
    advance(&mut game, &mut stream, &mut player, 40);
    assert!(game.wild.mobs[0].pos.x > 44.);
    let mut game = encounter(Zombie, -44);
    advance(&mut game, &mut stream, &mut player, 110);
    assert!(game.wild.mobs[0].pos.x > -10.);
    assert_eq!(game.stats.health, HEARTS - 2);
    assert!(player.feet.x > 8.);
    advance(&mut game, &mut stream, &mut player, 10);
    assert_eq!(game.stats.health, HEARTS - 2);
    player.feet.x = 266.;
    advance(&mut game, &mut stream, &mut player, 160);
    assert!(game.wild.mobs[0].pursuit <= 0.);
}

#[test]
fn distant_visible_animals_wake_to_exposed_threats_during_rest() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Cow, 344);
    game.wild.view.center = player.feet.as_ivec2();
    game.wild.view.half = IVec2::new(400, 225);
    game.wild.mobs[0].think = 7.;
    game.wild.mobs.push(Mob::new(
        Zombie,
        0,
        IVec2::new(3, 1),
        IVec2::new(376, 168),
        1,
    ));
    let wall = IVec2::new(22, 10);
    stream.build(wall, Some(Structure::Wall));
    advance(&mut game, &mut stream, &mut player, 18);
    assert!(game.wild.mobs[0].think > 6.);
    assert_eq!(game.wild.mobs[0].direction, DVec2::ZERO);
    stream.build(wall, None);
    advance(&mut game, &mut stream, &mut player, 16);
    assert!(game.wild.mobs[0].pos.x < 344.);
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
    advance(&mut game, &mut stream, &mut player, 30);
    assert!(game.wild.mobs[0].pos.x < 32.);
    assert!(!game.valid(&player, &stream, Structure::Wall));
    let mut keys = ButtonInput::default();
    keys.press(Action::Interact);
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
    advance(&mut game, &mut stream, &mut player, 8);
    assert!(game.wild.mobs[0].pursuit > 0.);
    stream.build(IVec2::new(1, 10), Some(Structure::Wall));
    advance(&mut game, &mut stream, &mut player, 200);
    assert!(game.stats.health < HEARTS);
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
    advance(&mut game, &mut stream, &mut player, 240);
    assert_eq!(game.stats.health, HEARTS);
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
fn wooden_hoe_and_shovel_can_attack() {
    for item in [
        Item::Hoe,
        Item::StoneHoe,
        Item::IronHoe,
        Item::GoldHoe,
        Item::GemHoe,
        Item::WoodShovel,
        Item::StoneShovel,
        Item::IronShovel,
        Item::GoldShovel,
        Item::GemShovel,
    ] {
        let (mut stream, player) = field();
        let mut game = encounter(Zombie, 20);
        game.bag.slots[0] = Some(Stack::new(item, 1));
        press(&mut game, &mut stream, &player);
        assert_eq!(game.wild.mobs[0].hp, 9 - (item.power() + 1));
        assert_eq!(game.bag.held().unwrap().uses, item.durability() - 1);
    }
}

#[test]
fn gold_sword_axe_and_pick_use_existing_melee_rules() {
    for item in [Item::GoldSword, Item::GoldAxe, Item::GoldPick] {
        let (mut stream, player) = field();
        let mut game = encounter(Zombie, 20);
        game.bag.slots[0] = Some(Stack::new(item, 1));
        press(&mut game, &mut stream, &player);
        let damage = if item.sword() {
            item.power()
        } else {
            item.power() + 1
        };
        assert_eq!(game.wild.mobs[0].hp, 9 - damage);
        assert_eq!(game.bag.held().unwrap().uses, item.durability() - 1);
    }
}

#[test]
fn enemy_arrows_fuse_escape_and_blast() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Skeleton, 90);
    advance(&mut game, &mut stream, &mut player, 54);
    assert_eq!(game.wild.shots.len(), 1);
    advance(&mut game, &mut stream, &mut player, 47);
    assert_eq!(game.stats.health, HEARTS - 2);
    let mut game = encounter(Creeper, 26);
    advance(&mut game, &mut stream, &mut player, 50);
    assert!(game.wild.mobs[0].fuse > 0.);
    let fuse_position = game.wild.mobs[0].pixel();
    assert!(game.active_fuse(fuse_position));
    assert!(
        game.audio
            .iter()
            .any(|event| matches!(event.sound, crate::audio::Sound::Fuse))
    );
    let before = player.feet;
    player.feet.x -= 70.;
    advance(&mut game, &mut stream, &mut player, 3);
    assert_eq!(game.wild.mobs[0].fuse, 0.);
    assert!(!game.active_fuse(fuse_position));
    player.feet = before;
    advance(&mut game, &mut stream, &mut player, 135);
    assert!(game.wild.mobs.is_empty() && game.drops.is_empty());
    assert_eq!(game.stats.health, HEARTS - 4);
}

#[test]
fn direction_stamina_wear_cooldown_and_loot_are_atomic() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Cow, 24);
    game.bag.slots[0] = Some(Stack::new(Item::GemSword, 1));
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
    assert_eq!(game.wild.mobs[0].hp, 8);
    assert_eq!(game.bag.held(), Some(fresh));
    game.drops.clear();
    press(&mut game, &mut stream, &player);
    assert_eq!(game.stats.stamina, STAMINA - 16.);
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
    game.bag.slots[0] = Some(Stack::new(Item::GemBow, 1));
    press(&mut game, &mut stream, &player);
    assert_eq!(game.notice, "NEED ARROWS");
    assert_eq!(game.stats.stamina, STAMINA);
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
    assert_eq!(game.stats.health, HEARTS - 3);
    assert_eq!(game.armor.unwrap().uses, Item::IronArmor.durability() - 1);
    game.stats.injury = 0.;
    game.armor.as_mut().unwrap().uses = 1;
    game.incoming(&mut player, &stream, HEARTS + 2, DVec2::X);
    assert!(game.armor.is_none());
    assert_eq!(game.broken.unwrap().0, Item::IronArmor);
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
    keys.press(Action::Unequip);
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
    wild.populate(&stream, feet, 42, 0.);
    assert!(!wild.mobs.is_empty() && wild.mobs.iter().all(|m| m.kind.passive()));
    let home = wild.mobs[0].home;
    wild.retire(0, Layer::Surface);
    wild.leave(stream.layer);
    wild.populate(&stream, feet, 42, 1.);
    assert!(wild.mobs.iter().any(|m| !m.kind.passive()));
    assert!(wild.spent.iter().any(|&(_, _, h)| h == home));
    for (i, mob) in wild.mobs.iter().enumerate() {
        assert!(mob.pos.distance(player.feet) >= if mob.kind.passive() { 72. } else { 136. });
        for neighbor in &wild.mobs[..i] {
            assert!(mob.pos.distance(neighbor.pos) >= 25.);
            if neighbor.home == mob.home {
                assert!(mob.kind.passive() && mob.kind == neighbor.kind);
            }
        }
    }
    stream.build(IVec2::new(-1, 10), Some(Structure::Floor));
    let mut wild = Wildlife::default();
    wild.populate(&stream, feet, 42, 1.);
    assert!(
        wild.mobs
            .iter()
            .all(|m| !stream.near_construction(m.pixel().div_euclid(IVec2::splat(TILE))))
    );
    for layer in Layer::ALL {
        let (kind, rank) = Kind::habitat(layer, 0, true).unwrap();
        if layer != Layer::Surface {
            assert!(!kind.passive());
        }
        assert!(rank <= 3);
    }
    let mut tile = stream.tile(IVec2::new(0, 10)).unwrap();
    tile.terrain = Terrain::ShallowWater;
    assert!(Snake.walks(tile) && Slime.walks(tile) && Cow.walks(tile));
    tile.terrain = Terrain::DeepWater;
    assert!(Snake.walks(tile) && !Knight.walks(tile));
    for terrain in [Terrain::Lava, Terrain::Void] {
        tile.terrain = terrain;
        assert!(!Snake.walks(tile) && !Knight.walks(tile));
    }
}

#[test]
fn eviction_revisit_preserves_site_identity_and_suppression() {
    let (mut stream, player) = field();
    let mut game = Game::default();
    let feet = player.feet.as_ivec2();
    game.wild.populate(&stream, feet, 42, 1.);
    let old = game
        .wild
        .mobs
        .iter()
        .map(|m| (m.home, m.pixel(), m.kind))
        .collect::<Vec<_>>();
    let dead = old[0].0;
    game.wild.retire(0, Layer::Surface);
    let survivors = game.wild.mobs.iter().filter(|m| m.home == dead).count();
    let chunks = std::mem::take(&mut stream.loaded);
    game.wild.populate(&stream, feet, 42, 1.);
    assert!(game.wild.mobs.is_empty());
    game.enter(Layer::Iron);
    game.enter(Layer::Surface);
    stream.loaded.extend(chunks);
    game.wild.next = [10.; 2];
    game.wild.populate(&stream, feet, 42, 1.);
    assert_eq!(
        game.wild.mobs.iter().filter(|m| m.home == dead).count(),
        survivors
    );
    assert!(
        game.wild
            .mobs
            .iter()
            .all(|m| old.contains(&(m.home, m.pixel(), m.kind)))
    );
    let count = game.wild.mobs.len();
    game.wild.populate(&stream, feet, 42, 1.);
    assert_eq!(count, game.wild.mobs.len());
    game.wild.populate(&stream, feet, 42, 0.);
    assert!(game.wild.mobs.len() + 1 >= count);
}

#[test]
fn light_buffers_cross_chunk_boundaries() {
    let (mut stream, _) = field();
    let cell = IVec2::new(-1, 10);
    for (kind, radius) in [
        (Structure::Wall, 4),
        (Structure::Torch, 5),
        (Structure::Lantern, 7),
    ] {
        stream.build(cell, Some(kind));
        assert!(stream.near_construction(cell + IVec2::X * radius));
        assert!(!stream.near_construction(cell + IVec2::X * (radius + 1)));
    }
}

#[test]
fn dormant_memory_evicts_oldest() {
    let mut wild = Wildlife::default();
    for i in 0..=96 {
        wild.sleep(
            Layer::Surface,
            Mob::new(Pig, 0, IVec2::ZERO, IVec2::ZERO, i),
        );
    }
    assert_eq!(wild.sleeping.len(), 96);
    assert_eq!(wild.sleeping.front().unwrap().1.roll, 1);
}

#[test]
fn long_exploration_bounds_residents_and_expires_kills() {
    let (mut stream, mut player) = field();
    let mut game = Game::default();
    for i in 0..1500 {
        player.feet.x = f64::from(i % 120 - 60) * 16.;
        game.wild.scan = 0.;
        advance(&mut game, &mut stream, &mut player, 1);
        assert!(game.wild.mobs.len() <= LIMIT);
        if !game.wild.mobs.is_empty() && i % 10 == 0 {
            game.wild.retire(0, Layer::Surface);
        }
        game.wild.elapsed += 0.5;
        assert!(game.wild.spent.len() <= 25);
    }
    game.wild.elapsed += 121.;
    advance(&mut game, &mut stream, &mut player, 1);
    assert!(game.wild.spent.is_empty());
}

#[test]
fn offscreen_recruitment_and_twilight_are_independent_of_view_shape() {
    let (stream, player) = field();
    let feet = player.feet.as_ivec2();
    for half in [
        IVec2::new(320, 180),
        IVec2::new(640, 360),
        IVec2::new(90, 280),
    ] {
        let mut wild = Wildlife::default();
        wild.view.center = feet + IVec2::new(40, -12);
        wild.view.half = half;
        wild.populate(&stream, feet, 42, 0.);
        assert!(wild.mobs.len() <= 6);
        let initial = wild.mobs.len();
        for step in 1..=120 {
            wild.elapsed += 0.5;
            let count = || wild.mobs.iter().filter(|m| !m.kind.passive()).count();
            let before = count();
            wild.populate(&stream, feet, 42, (f64::from(step) / 60.).min(1.));
            let after = wild.mobs.iter().filter(|m| !m.kind.passive()).count();
            assert!(after <= before + 1 && after <= wild.budgets[1]);
            assert!(
                wild.mobs[initial..]
                    .iter()
                    .all(|m| !wild.view.excludes(m.pixel()))
            );
        }
        assert!(wild.mobs.iter().any(|m| !m.kind.passive()));
        assert!(wild.mobs.len() <= 15);
        let count = wild.mobs.len();
        wild.elapsed += 30.;
        wild.populate(&stream, feet, 42, 0.);
        assert!(wild.mobs.len() >= count - 1);
    }
}

#[test]
fn a_slime_faces_right_across_a_pause_and_swims_without_hopping() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Slime, -64);
    let mut poses = [false; 2];
    for _ in 0..60 {
        advance(&mut game, &mut stream, &mut player, 1);
        let m = &game.wild.mobs[0];
        if m.pursuit > 0. {
            assert_ne!(m.frame() & 16, 0);
            poses[(m.frame() & 3) as usize] = true;
        }
    }
    assert_eq!(poses, [true, true]);
    let m = &mut game.wild.mobs[0];
    m.wet = true;
    m.hop = 0.;
    assert_eq!(m.frame() & 7, 4);
}

#[test]
fn shoreline_contacts_slow_swimmers_and_arrow_landings_make_wakes() {
    let (mut stream, mut player) = field();
    let settings = world::Settings {
        frequency: 0.,
        vegetation: 0.,
        thresholds: [0.7, 0.8, 0.9, 0.98],
        ..default()
    };
    let water_chunk = world::generate(&settings, 0, 0).unwrap();
    stream
        .loaded
        .insert(IVec2::ZERO, (Entity::PLACEHOLDER, water_chunk));
    assert!(water(stream.tile(IVec2::new(0, 10)).unwrap()));
    let mut game = encounter(Cow, -6);
    let m = &mut game.wild.mobs[0];
    m.direction = DVec2::X;
    m.think = 5.;
    player.feet.x = -64.;
    advance(&mut game, &mut stream, &mut player, 30);
    let m = &game.wild.mobs[0];
    assert!(m.wet && m.shore.x < 0 && m.frame() & 4 != 0);
    assert!(game.fx.water(IVec2::ZERO)[0].w > 0.);
    let start = m.pos;
    advance(&mut game, &mut stream, &mut player, 30);
    let m = &mut game.wild.mobs[0];
    assert!((m.pos.x - start.x - 5.4).abs() < 0.1);
    m.direction = DVec2::NEG_X;
    advance(&mut game, &mut stream, &mut player, 55);
    assert!(!game.wild.mobs[0].wet);
    game.fx = default();
    game.wild
        .shots
        .push(Arrow::new(DVec2::new(8., 168.), DVec2::X, 3, true));
    game.projectiles(&mut player, &stream, 1.);
    let wake = game.fx.water(IVec2::ZERO)[0];
    assert!(wake.w > 0. && wake.x == 176.);
}

#[test]
fn trees_break_but_stairs_and_full_drop_budgets_survive_blasts() {
    let (mut stream, mut player) = field();
    let chunk = world::generate(&world::Settings::default(), 0, 0).unwrap();
    stream
        .loaded
        .insert(IVec2::ZERO, (Entity::PLACEHOLDER, chunk));
    let mut game = Game::default();
    let tree = (1..63)
        .flat_map(|y| (1..63).map(move |x| IVec2::new(x, y)))
        .find(|&p| {
            stream.tile(p).unwrap().plant().is_some()
                && stream.tile(p - IVec2::X).is_some_and(passable)
        })
        .unwrap();
    let soil = stream.tile(tree).unwrap();
    game.explode(&mut player, &mut stream, (tree - IVec2::X) * TILE + 8, 4);
    let cleared = stream.tile(tree).unwrap();
    assert_eq!(
        cleared,
        Tile {
            feature: None,
            ..soil
        }
    );
    let stairs = stream
        .nearest_stair(IVec2::ZERO, Feature::StairsDown)
        .unwrap();
    game.explode(&mut player, &mut stream, stairs * TILE + 8, 4);
    assert_eq!(
        stream.tile(stairs).unwrap().feature,
        Some(Feature::StairsDown)
    );
    let wall = IVec2::new(-1, 10);
    stream.build(wall, Some(Structure::Wall));
    game.drops.resize_with(MAX_DROPS, || Drop {
        stack: Stack::new(Item::Wood, 1),
        pos: IVec2::ZERO,
        age: 0.,
        manual: false,
    });
    game.explode(&mut player, &mut stream, (wall - IVec2::X) * TILE + 8, 4);
    assert_eq!(
        stream.tile(wall).unwrap().structure(),
        Some(Structure::Wall)
    );
    assert_eq!(game.drops.len(), MAX_DROPS);
}

#[cfg(feature = "debug-tools")]
#[test]
fn step_runs_once_and_pause_keeps_arrows_and_ai_still() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Slime, -64);
    game.wild.controls.paused = true;
    game.wild.controls.disable = true;
    game.wild.scan = 0.;
    game.wild
        .shots
        .push(Arrow::new(player.feet, DVec2::X, 3, true));
    advance(&mut game, &mut stream, &mut player, 15);
    assert_eq!(game.wild.elapsed, 0.);
    game.wild.controls.step = true;
    advance(&mut game, &mut stream, &mut player, 15);
    assert!((game.wild.elapsed - 1. / 60.).abs() < 0.00001);
    assert_eq!(game.wild.mobs.len(), 1);
    assert!((game.wild.shots[0].pos.x - player.feet.x - 2.8).abs() < 0.0001);
}

#[test]
fn arrow_arc_is_bounded_and_does_not_skip_diagonal_cover() {
    let (mut stream, mut player) = field();
    let mut game = Game::default();
    let arrow = Arrow::new(player.feet, DVec2::ONE, 5, true);
    assert_eq!(arrow.height(), 6.);
    game.wild.shots.push(arrow);
    game.projectiles(&mut player, &stream, 0.375);
    let shot = &game.wild.shots[0];
    assert!(shot.height() > 9. && shot.pos.distance(player.feet) < 70.);
    game.projectiles(&mut player, &stream, 0.55);
    assert!(game.wild.shots[0].height() < 3.);
    game.projectiles(&mut player, &stream, 0.1);
    assert!(game.wild.shots.is_empty());
    stream.build(IVec2::new(1, 10), Some(Structure::Wall));
    game.wild
        .shots
        .push(Arrow::new(player.feet, DVec2::ONE, 5, true));
    game.projectiles(&mut player, &stream, 0.25);
    assert!(game.wild.shots.is_empty());
}

#[test]
fn blast_respects_cover_salvage_floors_storage_and_signed_margins() {
    let (mut stream, mut player) = field();
    let mut game = encounter(Zombie, 24);
    let center = IVec2::new(-1, 10);
    let wall = center + IVec2::X;
    let behind = wall + IVec2::X;
    let stone = center + IVec2::Y;
    let chest = center - IVec2::Y;
    stream.build(wall, Some(Structure::Floor));
    stream.build(wall, Some(Structure::Wall));
    stream.build(behind, Some(Structure::Fence));
    stream.build(stone, Some(Structure::StoneWall));
    stream.build(chest, Some(Structure::Chest));
    let pos = center * TILE + 8;
    player.feet = (pos - IVec2::X * 16).as_dvec2();
    game.explode(&mut player, &mut stream, pos, 4);
    assert_eq!(game.stats.health, HEARTS - 4);
    assert_eq!(game.wild.mobs[0].hp, 9);
    assert_eq!(
        stream.tile(wall).unwrap().structure(),
        Some(Structure::Floor)
    );
    assert_eq!(
        stream.loaded[&IVec2::NEG_X]
            .1
            .tile(world::SIDE, 10)
            .structure(),
        Some(Structure::Floor)
    );
    assert_eq!(
        stream.tile(behind).unwrap().structure(),
        Some(Structure::Fence)
    );
    assert_eq!(
        stream.tile(stone).unwrap().structure(),
        Some(Structure::StoneWall)
    );
    assert_eq!(
        stream.tile(chest).unwrap().structure(),
        Some(Structure::Chest)
    );
    assert_eq!(game.drops.len(), 1);
    assert_eq!(game.drops[0].stack.item, Item::Wall);
    assert!(game.fx.blast.is_some());
    game.wild.mobs[0].pos = (pos + IVec2::Y * 2 + IVec2::X * 14).as_dvec2();
    game.explode(&mut player, &mut stream, pos, 4);
    assert!(game.wild.mobs[0].hp < 9);
    assert_eq!(stream.tile(wall).unwrap().structure(), None);
    assert_eq!(stream.tile(behind).unwrap().structure(), None);
    assert_eq!(game.drops.len(), 3);
}

#[test]
fn daylight_retires_sleeping_surface_enemies_and_keeps_cave_residents() {
    let (stream, player) = field();
    let mut game = encounter(Skeleton, 40);
    game.enter(Layer::Iron);
    game.wild.sleep(
        Layer::Iron,
        Mob::new(Knight, 1, IVec2::ZERO, IVec2::splat(8), 1),
    );
    game.enter(Layer::Surface);
    game.wild.populate(&stream, player.feet.as_ivec2(), 42, 0.);
    assert!(game.wild.mobs.iter().all(|m| m.kind.passive()));
    assert_eq!(game.wild.sleeping.len(), 1);
    assert_eq!(game.wild.sleeping[0].1.kind, Knight);
}

#[test]
fn recent_damaged_animals_survive_layer_return_without_cloning() {
    let (stream, player) = field();
    let mut game = encounter(Cow, 32);
    game.wild.mobs[0].hit(&stream, 2, DVec2::X);
    let old = &game.wild.mobs[0];
    let state = (old.pos, old.hp);
    game.enter(Layer::Iron);
    assert!(game.wild.mobs.is_empty());
    game.enter(Layer::Surface);
    game.wild.populate(&stream, player.feet.as_ivec2(), 42, 0.);
    assert_eq!(
        game.wild
            .mobs
            .iter()
            .filter(|m| (m.pos, m.hp) == state)
            .count(),
        1
    );
    assert!(game.wild.sleeping.is_empty());
}

#[test]
#[ignore = "release simulation benchmark"]
fn creature_cpu() {
    use std::{hint::black_box, time::Instant};
    let (mut stream, player) = field();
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
                advance(&mut game, &mut stream, &mut player, 180);
                elapsed += start.elapsed().as_secs_f64();
                black_box(&game);
            }
            println!("mob_cpu,{n},{:.3}", elapsed * 1e6 / (16. * 180.));
        }
    }
}

#[test]
#[ignore = "release simulation benchmark"]
fn obstacle_cpu() {
    let (mut stream, player) = field();
    for x in [-5, -2, 2, 5] {
        for y in 4..=16 {
            if (x + y) % 5 != 0 {
                stream.build(IVec2::new(x, y), Some(Structure::Wall));
            }
        }
    }
    for _ in 0..7 {
        let mut elapsed = 0.;
        for _ in 0..16 {
            let mut game = Game {
                grace: 10.,
                ..default()
            };
            game.wild.scan = 100.;
            for i in 0..LIMIT {
                let x = [-6, -4, 4, 6][i % 4];
                let p = IVec2::new(x, 4 + (i / 4) as i32) * TILE + 8;
                let mut mob = Mob::new(Zombie, 0, IVec2::ZERO, p, i as u32);
                mob.pursuit = 3.;
                game.wild.mobs.push(mob);
            }
            let mut player = Player {
                feet: player.feet,
                ..default()
            };
            let start = std::time::Instant::now();
            advance(&mut game, &mut stream, &mut player, 180);
            elapsed += start.elapsed().as_secs_f64();
            std::hint::black_box(game);
        }
        println!("obstacle_cpu,48,{:.3}", elapsed * 1e6 / (16. * 180.));
    }
}
