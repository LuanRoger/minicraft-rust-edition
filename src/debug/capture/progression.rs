//! Walk from spawn through the first pick, then skip distances and supply a duel kit.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack},
    rendering::presentation::Screen,
    world::{Feature, Layer},
};

#[derive(Default)]
pub(super) struct Run {
    tick: u32,
    wait: u32,
    visit: usize,
    previous: Option<Instant>,
    victory: Option<u32>,
    journey: super::early_journey::Run,
}

pub(super) fn drive(
    mut run: Local<Run>,
    mut commands: Commands,
    (screen, output): (Single<&RenderTarget, With<Screen>>, Res<Capture>),
    (mut keys, mut pads): (ResMut<ButtonInput<KeyCode>>, Query<(&Name, &mut Gamepad)>),
    (mut player, stream): (Single<&mut Player>, Res<Stream>),
    mut game: ResMut<Game>,
    (diagnostics, sprites, images): (Res<DiagnosticsStore>, Query<&Sprite>, Res<Assets<Image>>),
) {
    use KeyCode::*;
    use Layer::*;
    const PAD: &str = "Replay DualSense";
    const ROUTE: [Layer; 14] = [
        Surface, Sky, Surface, Sky, Surface, Iron, Gold, Lava, Dungeon, Lava, Gold, Iron, Surface,
        Sky,
    ];
    keys.reset_all();
    let mode = std::env::var("MINICRAFT_PLAY");
    let gold = mode.as_deref() == Ok("progression-gold");
    let full = matches!(mode.as_deref(), Ok("progression-iron" | "progression-gold"));
    let early = matches!(
        mode.as_deref(),
        Ok("progression-early" | "progression-iron" | "progression-gold")
    );
    run.wait += 1;
    assert!(run.wait < 2400, "progression replay stalled");
    if stream.loaded.len() != CAPACITY
        || (!full || run.tick <= 1734) && stream.layer != ROUTE[run.visit]
    {
        return;
    }
    run.wait = 0;
    run.tick += 1;
    let tick = run.tick;
    if run.visit == 0 && tick == 1 {
        commands.spawn((Name::new(PAD), Gamepad::default()));
    }
    let mut save = |name: &str| {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{name}.png")),
            name == "victory"
                || (name == "wood-dig" && !full)
                || (name == "iron-complete" && !gold)
                || name == "gold-complete",
        );
    };
    if early && tick > 460 {
        if full && tick > 1734 {
            let finished = run.journey.drive(&game, &player, &stream, &mut keys, gold);
            if gold && run.journey.gold_recipe_visible() {
                save("gold-recipe");
            }
            if finished {
                save(if gold {
                    "gold-complete"
                } else {
                    "iron-complete"
                });
            }
            return;
        }
        match tick {
            465 => keys.press(Escape),
            470..=499 | 670..=684 => keys.press(KeyD),
            510..=660 => {
                keys.press(ArrowDown);
                keys.press(Space);
            }
            695..=845 => {
                keys.press(ArrowRight);
                keys.press(Space);
            }
            860 => {
                let wood: u16 = game
                    .bag
                    .slots
                    .iter()
                    .flatten()
                    .filter(|s| s.item == Item::Wood)
                    .map(|s| u16::from(s.count))
                    .sum();
                assert!(wood >= 7, "expected seven wood, found {wood}");
            }
            865 => keys.press(KeyC),
            870 | 880 => keys.press(Enter),
            875 => keys.press(KeyS),
            885 | 1033 => keys.press(Escape),
            890..=950 if tick.is_multiple_of(4) => select_item(&game, &mut keys, Item::Bench),
            955 => {
                keys.press(ArrowRight);
                keys.press(Space);
            }
            965 => keys.press(KeyR),
            970..=1018 if (tick - 970).is_multiple_of(4) => keys.press(KeyS),
            1023 => save("workbench-recipes"),
            1028 => keys.press(Enter),
            1040..=1100 if tick.is_multiple_of(4) => select_item(&game, &mut keys, Item::WoodAxe),
            1110..=1139 => keys.press(KeyS),
            1150..=1250 => {
                keys.press(ArrowRight);
                keys.press(Space);
                if tick == 1170 {
                    save("wood-axe");
                }
            }
            1260 => {
                assert!(
                    game.bag
                        .slots
                        .iter()
                        .flatten()
                        .any(|s| s.item == Item::WoodAxe)
                );
                assert!(
                    stream
                        .tile(IVec2::new(7, 2))
                        .is_some_and(|tile| tile.feature.is_none())
                );
                save("wood-use");
            }
            1270..=1314 => keys.press(KeyD),
            1325..=1475 => {
                keys.press(ArrowUp);
                keys.press(Space);
            }
            1490..=1534 => keys.press(KeyA),
            1540..=1569 => keys.press(KeyW),
            1575 => keys.press(ArrowRight),
            1580 => keys.press(KeyR),
            1585..=1641 if (tick - 1585).is_multiple_of(4) => keys.press(KeyS),
            1646 => save("shovel-recipe"),
            1651 => keys.press(Enter),
            1656 => keys.press(Escape),
            1660..=1720 if tick.is_multiple_of(4) => {
                select_item(&game, &mut keys, Item::WoodShovel)
            }
            1725 => keys.press(ArrowDown),
            1730 => keys.press(Space),
            1734 => {
                assert!(
                    stream
                        .tile(IVec2::new(6, 3))
                        .is_some_and(|t| t.terrain == crate::world::Terrain::Dirt)
                );
                assert!(
                    game.bag
                        .slots
                        .iter()
                        .flatten()
                        .any(|s| s.item == Item::WoodShovel)
                );
                save("wood-dig");
            }
            _ => (),
        }
        return;
    }
    if run.visit == 0 && tick <= 490 {
        // Seed 42: walk from spawn to (2, 0), then to (3, 4). No site skips
        // or supplied items before the first pickaxe.
        match tick {
            1 => assert!(game.bag.slots.iter().all(Option::is_none)),
            2 | 5 if output.1.is_some_and(|size| size.y >= 720) => keys.press(Equal),
            10 => save("empty"),
            12..=41 | 211..=225 => keys.press(KeyD),
            42..=140 | 226..=324 => {
                keys.press(ArrowUp);
                keys.press(Space);
                if tick == 83 {
                    save("hands");
                }
            }
            150 => assert_eq!(game.bag.slots[0], Some(Stack::new(Item::Wood, 3))),
            151..=210 => keys.press(KeyW),
            345 => {
                assert_eq!(game.bag.slots[3], Some(Stack::new(Item::Stone, 3)));
                keys.press(KeyE);
            }
            350 => save("harvest"),
            356 => keys.press(Escape),
            370 => keys.press(Digit2),
            373 => keys.press(Space),
            380 => keys.press(KeyC),
            384 | 388 | 392 | 396 => keys.press(KeyS),
            402 => save("craft"),
            405 if !full => keys.press(Enter),
            411 => {
                if !full {
                    assert!(
                        game.bag
                            .slots
                            .iter()
                            .flatten()
                            .any(|s| s.item == Item::Pick)
                    );
                }
                keys.press(Escape);
            }
            420 if early => keys.press(KeyC),
            425 | 429 | 433 | 437 | 441 if early => keys.press(Tab),
            445 | 449 | 453 if early => keys.press(KeyS),
            460 if early => save("wood-recipes"),
            450 if !early => {
                for (i, item) in [
                    Item::GemSword,
                    Item::GemArmor,
                    Item::GemBow,
                    Item::Arrow,
                    Item::Steak,
                ]
                .into_iter()
                .enumerate()
                {
                    game.bag.slots[i] = Some(Stack::new(
                        item,
                        match item {
                            Item::Arrow => 90,
                            Item::Steak => 4,
                            _ => 1,
                        },
                    ));
                }
                keys.press(Digit2);
            }
            455 => keys.press(Space),
            _ => (),
        }
        return;
    }
    let local = if run.visit == 0 { tick - 490 } else { tick };

    let stair = if (4..8).contains(&run.visit) {
        Feature::StairsDown
    } else {
        Feature::StairsUp
    };
    if local == 1 && stream.layer != Sky {
        let landing = stream.nearest_stair(player.position(), stair).unwrap();
        player.preview_at(landing * 16 + 8);
    }
    if stream.layer != Sky {
        assert!(game.duel().is_none());
        if stream.layer == Dungeon && local == 11 {
            save("dungeon");
        }
        if run.visit == 5 {
            match local {
                6 => game.bag.slots[6] = Some(Stack::new(Item::Torch, 1)),
                30 => save("iron"),
                35 => game.bag.selected = 6,
                40 => keys.press(Space),
                65 => {
                    assert_eq!(game.bag.slots[6], None);
                    save("torch");
                }
                _ => (),
            }
        }
        if local == if run.visit == 5 { 72 } else { 14 } {
            keys.press(KeyF);
            run.visit += 1;
            run.tick = 0;
        }
        return;
    }
    assert!(local < 2400, "Sky replay stalled");
    if run.visit == 3 && game.dead() {
        assert!(game.duel().is_none() && !game.sky_defeated);
        run.visit += 1;
        run.tick = 0;
        return;
    }
    assert!(!game.dead(), "defeat on {:?}", stream.layer);
    let now = Instant::now();
    if let Some(prev) = run.previous.replace(now) {
        sample(&diagnostics, u64::from(local), now - prev);
        println!(
            "simulation_us,{:?},{local},{}",
            stream.layer,
            game.simulation_us()
        );
    }
    if let Some((pos, engaged, hp)) = game.duel() {
        let delta = pos - player.position();
        if local.is_multiple_of(60) {
            println!(
                "sky,{local},{hp},{},{delta:?},{},{}",
                game.stats.health,
                sprites.iter().len(),
                images.len()
            );
        }
        if local == 30 {
            assert!(!engaged && hp == 144);
            if run.visit == 1 {
                save("sky");
            }
        }
        if local == 40 {
            keys.press(Digit3);
        }
        let aim = if delta.x.abs() > delta.y.abs() {
            if delta.x > 0 { ArrowRight } else { ArrowLeft }
        } else if delta.y > 0 {
            ArrowUp
        } else {
            ArrowDown
        };
        if run.visit == 1 {
            let (_, mut pad) = pads
                .iter_mut()
                .find(|(name, _)| name.as_str() == PAD)
                .unwrap();
            let direction = delta.as_vec2().normalize_or_zero();
            pad.analog_mut().set(GamepadAxis::RightStickX, direction.x);
            pad.analog_mut().set(GamepadAxis::RightStickY, direction.y);
            if local == 50 {
                pad.digital_mut().press(GamepadButton::RightTrigger2);
            }
            if local == 51 {
                pad.digital_mut().release(GamepadButton::RightTrigger2);
            }
            if local == 88 {
                save("pad-travel");
            }
            if local == 95 {
                assert!(engaged && hp < 144);
                pad.digital_mut().press(GamepadButton::DPadUp);
                pad.digital_mut().release(GamepadButton::DPadUp);
                run.visit += 1;
                run.tick = 0;
            }
            return;
        }
        keys.press(aim);
        if run.visit == 3 {
            if local == 40 {
                game.stats.health = 1;
            }
            if !engaged && local > 50 {
                keys.press(Space);
            }
            return;
        }
        if local >= 55 && !engaged {
            keys.press(match aim {
                ArrowRight => KeyD,
                ArrowLeft => KeyA,
                ArrowUp => KeyW,
                _ => KeyS,
            });
        }
        if local == 102 {
            save("wizard");
        }
        if local == 166 {
            save("combat");
        }
        if local == 342 {
            save("melee");
        }
        if matches!(local, 245 | 280) {
            keys.press(F9);
        }
        if local == 265 {
            save("inspector");
        }
        if local == 300 {
            keys.press(Digit1);
        }
        if local >= 105 && (local < 300 || delta.length_squared() < 24 * 24) {
            keys.press(Space);
        }
    } else if game.sky_defeated && local - *run.victory.get_or_insert(local) == 18 {
        save("victory");
    }
}

fn select_item(game: &Game, keys: &mut ButtonInput<KeyCode>, item: Item) {
    use KeyCode::*;
    let target = game
        .bag
        .slots
        .iter()
        .position(|s| s.is_some_and(|s| s.item == item))
        .unwrap_or_else(|| panic!("missing {item:?}: {:?}", game.bag));
    let selected = game.bag.selected;
    if selected == target && !game.bag.open {
        return;
    }
    if !game.bag.open {
        keys.press(KeyE);
    } else if selected == target {
        keys.press(Enter);
    } else if selected % 6 != target % 6 {
        keys.press(if selected % 6 < target % 6 {
            KeyD
        } else {
            KeyA
        });
    } else {
        keys.press(if selected / 6 < target / 6 {
            KeyS
        } else {
            KeyW
        });
    }
}
