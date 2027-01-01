//! Walk from spawn through the first pick, then skip distances and supply a duel kit.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Progress, Stack},
    rendering::presentation::Screen,
    world::{Feature, Layer},
};

#[derive(Default)]
pub(super) struct Run {
    tick: u32,
    wait: u32,
    visit: usize,
    anchor: IVec2,
    previous: Option<Instant>,
    captured: Vec<&'static str>,
    dodge: Option<KeyCode>,
}

pub(super) fn drive(
    mut run: Local<Run>,
    mut commands: Commands,
    (screen, output): (Single<&RenderTarget, With<Screen>>, Res<Capture>),
    mut keys: ResMut<ButtonInput<KeyCode>>,
    (mut player, stream): (Single<&mut Player>, Res<Stream>),
    mut game: ResMut<Game>,
    (diagnostics, sprites, images): (Res<DiagnosticsStore>, Query<&Sprite>, Res<Assets<Image>>),
) {
    use KeyCode::*;
    use Layer::*;
    const ROUTE: [Layer; 10] = [
        Surface, Iron, Gold, Lava, Dungeon, Lava, Gold, Iron, Surface, Sky,
    ];
    keys.reset_all();
    run.wait += 1;
    assert!(run.wait < 2400, "progression replay stalled");
    if stream.loaded.len() != CAPACITY || stream.layer != ROUTE[run.visit] {
        return;
    }
    run.wait = 0;
    run.tick += 1;
    let tick = run.tick;
    let mut save = |name: &str| {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{name}.png")),
            name == "victory",
        );
    };
    if run.visit == 0 && tick <= 490 {
        // Seed 42: walk from spawn to (2, 0), then to (3, 4). No site skips
        // or supplied items before the first pickaxe.
        match tick {
            1 => {
                assert!(game.bag.slots.iter().all(Option::is_none));
                keys.press(Equal);
            }
            5 => keys.press(Equal),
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
            405 => keys.press(Enter),
            411 => {
                assert!(
                    game.bag
                        .slots
                        .iter()
                        .flatten()
                        .any(|s| s.item == Item::Pick)
                );
                keys.press(Escape);
            }
            420 => {
                let up = stream
                    .nearest_stair(player.position(), Feature::StairsUp)
                    .unwrap();
                player.preview_at(up * 16 + 8);
            }
            432 => keys.press(KeyF),
            440 => {
                assert_eq!(game.notice, "SKY SEALED  DEFEAT KILNBACK");
                save("sealed");
            }
            450 => {
                for (i, item) in [
                    Item::Ember,
                    Item::Prism,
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
                keys.press(Digit3);
            }
            455 => keys.press(Space),
            _ => (),
        }
        return;
    }
    let local = if run.visit == 0 { tick - 490 } else { tick };
    let duel = matches!(stream.layer, Dungeon | Sky);
    let stair = if run.visit < 4 || stream.layer == Sky {
        Feature::StairsDown
    } else {
        Feature::StairsUp
    };
    if local == 1 {
        let landing = stream.nearest_stair(player.position(), stair).unwrap();
        run.anchor = landing * 16 + 8;
        player.preview_at(run.anchor);
    }
    if !duel {
        if run.visit == 1 {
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
        if local == if run.visit == 1 { 72 } else { 14 } {
            keys.press(KeyF);
            run.visit += 1;
            run.tick = 0;
        }
        return;
    }
    assert!(!game.dead(), "defeat on {:?}", stream.layer);
    let sky = stream.layer == Sky;
    let now = Instant::now();
    if let Some(prev) = run.previous.replace(now) {
        sample(&diagnostics, u64::from(local), now - prev);
        println!(
            "simulation_us,{:?},{local},{}",
            stream.layer,
            game.simulation_us()
        );
    }
    if local < 125 {
        match local {
            3 if sky => keys.press(Digit6),
            6 | 56 | 106 if sky => keys.press(Space),
            90 if !sky => save("dungeon"),
            112 => keys.press(if sky { Digit2 } else { Digit1 }),
            116 => keys.press(KeyR),
            120 => keys.press(Digit4),
            _ => (),
        }
        return;
    }
    if let Some((pos, hint, hp, age)) = game.duel() {
        assert!(age < 60., "duel stalled on {:?}", stream.layer);
        if !run.captured.contains(&hint) {
            run.captured.push(hint);
            save(hint.split_whitespace().next().unwrap());
        }
        if local.is_multiple_of(60) {
            println!(
                "duel,{:?},{local},{hp},{},{},{},{}",
                stream.layer,
                game.stats.health,
                sprites.iter().len(),
                images.len(),
                stream.loaded.len()
            );
        }
        let delta = pos - player.position();
        let aim = if delta.x.abs() > delta.y.abs() {
            if delta.x > 0 { ArrowRight } else { ArrowLeft }
        } else if delta.y > 0 {
            ArrowUp
        } else {
            ArrowDown
        };
        keys.press(aim);
        if hint.starts_with("LIGHTNING") {
            let side = if player.position().x >= run.anchor.x {
                KeyA
            } else {
                KeyD
            };
            keys.press(*run.dodge.get_or_insert(side));
        } else {
            run.dodge = None;
        }
        if age > 5. {
            keys.press(Space);
        }
        assert!(age < 45., "duel did not resolve");
    } else if sky {
        assert_eq!(game.progress, Progress::Dawn);
        if !run.captured.contains(&"victory") {
            run.captured.push("victory");
            save("victory");
        }
    } else {
        assert_eq!(game.progress, Progress::SkyOpen);
        if !run.captured.contains(&"sky-open") {
            save("sky-open");
            run.captured.push("sky-open");
            player.preview_at(run.anchor);
        } else if local.is_multiple_of(15) {
            keys.press(KeyF);
            run.visit += 1;
            run.tick = 0;
            run.previous = None;
        }
    }
}
