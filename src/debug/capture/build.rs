//! Seed supplies and a waterside plot, then exercise the same controls as a player.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack},
    world::{Feature, Structure, Terrain},
};

pub(super) fn settings(
    mut frame: Local<u32>,
    mut commands: Commands,
    (screen, output): (
        Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
        Res<Capture>,
    ),
    mut keys: ResMut<ButtonInput<KeyCode>>,
    stream: Res<Stream>,
    mut settings: ResMut<crate::settings::Store>,
) {
    keys.reset_all();
    if stream.loaded.len() != CAPACITY {
        return;
    }
    *frame += 1;
    match *frame {
        1 => *settings = crate::settings::Store::open(Ok(output.0.join("settings.ron"))),
        8 => keys.press(KeyCode::Escape),
        16 => save_screen(&mut commands, &screen, output.0.join("pause.png"), false),
        18 | 21 => keys.press(KeyCode::ArrowDown),
        24 => keys.press(KeyCode::Enter),
        28 => keys.press(KeyCode::ArrowLeft),
        36 => save_screen(&mut commands, &screen, output.0.join("settings.png"), true),
        _ => {}
    }
}

pub(super) fn inventory(
    mut frame: Local<u32>,
    mut commands: Commands,
    (screen, output): (
        Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
        Res<Capture>,
    ),
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    mut stream: ResMut<Stream>,
    mut game: ResMut<Game>,
) {
    use KeyCode::*;
    keys.reset_all();
    if stream.loaded.len() != CAPACITY {
        return;
    }
    *frame += 1;
    let save = |commands: &mut Commands, name: &str| {
        save_screen(
            commands,
            &screen,
            output.0.join(format!("{name}.png")),
            name == "batch",
        )
    };
    match *frame {
        1 => {
            let at = plot(&mut stream);
            stream.build(at, Some(Structure::Chest));
            player.preview_at((at + IVec2::Y) * 16 + 8);
            game.bag.slots[0] = Some(Stack::new(Item::Axe, 1));
            game.bag.slots[1] = Some(Stack::new(Item::Pick, 1));
            for (i, slot) in game.bag.slots.iter_mut().enumerate().skip(2) {
                let (item, n) = [
                    (Item::Apple, 30),
                    (Item::Wood, 99),
                    (Item::Plank, 64),
                    (Item::Bench, 10),
                    (Item::Stone, 98),
                    (Item::Torch, 45),
                    (Item::Wall, 12),
                ][(i - 2) % 7];
                *slot = Some(Stack::new(item, n));
            }
        }
        24 => save(&mut commands, "belt"),
        30 | 45 => keys.press(KeyE),
        32 => keys.press(Digit4),
        40 => save(&mut commands, "pack"),
        50 => keys.press(KeyR),
        54 => keys.press(KeyV),
        58 => keys.press(Tab),
        60 => keys.press(KeyH),
        69 => save(&mut commands, "storage"),
        72 => keys.press(Enter),
        76 => keys.press(KeyG),
        80 => keys.press(Escape),
        83 => {
            game.bag.slots.fill(None);
            game.bag.slots[..4].fill(Some(Stack::new(Item::Wood, 99)));
            keys.press(KeyC);
        }
        86 => keys.press(KeyM),
        95 => save(&mut commands, "batch"),
        _ => {}
    }
}

#[derive(Resource, Default)]
pub(super) struct Run {
    frame: u32,
    plot: IVec2,
    stair: IVec2,
    wait: u32,
}

pub(super) fn plot(stream: &mut Stream) -> IVec2 {
    let area = || (-3..=3).flat_map(|y| (-6..=6).map(move |x| IVec2::new(x, y)));
    let center = (-55..55)
        .flat_map(|y| (-55..55).map(move |x| IVec2::new(x, y)))
        .filter(|&p| {
            stream
                .tile(p - IVec2::Y * 5)
                .is_some_and(|t| matches!(t.terrain, Terrain::ShallowWater | Terrain::DeepWater))
        })
        .filter(|&p| {
            area().all(|offset| {
                stream.tile(p + offset).is_some_and(|t| {
                    matches!(t.terrain, Terrain::Grass | Terrain::Sand)
                        && matches!(t.feature, None | Some(Feature::Plant(_)))
                })
            })
        })
        .min_by_key(|p| p.length_squared())
        .expect("seed 42 waterside plot");
    for p in area().map(|offset| center + offset) {
        if stream.tile(p).unwrap().feature.is_some() {
            assert!(stream.harvest(p));
        }
    }
    center
}

fn cottage(stream: &mut Stream, at: IVec2) {
    use Structure::*;
    for y in -2i32..=3 {
        for x in -5i32..=2 {
            let cell = at + IVec2::new(x, y);
            if (x, y) == (0, 0) {
                continue;
            }
            let kind = match (x, y) {
                (-1, -2) => Door,
                (2, _) | (-5, _) | (_, -2 | 3) => Wall,
                (-4, 2) => BlueBed,
                (-2, 2) => Lantern,
                (-3, 0) => Chest,
                (-4, -1) => Loom,
                (1, 2) => Anvil,
                (1, 0) => Furnace,
                (1, -1) => Oven,
                _ => Floor,
            };
            if kind != Floor && x != -5 && x != 2 && y != -2 && y != 3 {
                stream.build(cell, Some(Floor));
            }
            stream.build(cell, Some(kind));
        }
    }
    for y in -2..=2 {
        for x in 3..=6 {
            let kind = match (x, y) {
                (6, _) | (_, 2) | (3 | 5, -2) => Fence,
                (4, 1) => Torch,
                (5, 1) => DyeVat,
                _ => continue,
            };
            stream.build(at + IVec2::new(x, y), Some(kind));
        }
    }
    for x in -5..=-3 {
        stream.build(at + IVec2::new(x, -3), Some(StoneWall));
    }
}

pub(super) fn drive(
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    mut stream: ResMut<Stream>,
    mut game: ResMut<Game>,
    (mut clock, mut weather): (ResMut<WorldClock>, ResMut<Weather>),
) {
    use KeyCode::*;
    keys.reset_all();
    if stream.loaded.len() != CAPACITY {
        run.wait += 1;
        assert!(run.wait < 1800, "construction replay stalled");
        return;
    }
    run.wait = 0;
    run.frame += 1;
    let at = run.plot;
    match run.frame {
        1 => {
            clock.seek(11.);
            run.plot = plot(&mut stream);
            player.preview_at((run.plot + IVec2::Y) * 16 + 8);
            println!("plot,{}", run.plot);
            game.bag.slots[0] = Some(Stack::new(Item::Axe, 1));
            game.bag.slots[1] = Some(Stack::new(Item::Pick, 1));
            game.bag.slots[2] = Some(Stack::new(Item::Apple, 2));
            game.bag.slots[3] = Some(Stack::new(Item::Wood, 5));
            game.bag.slots[4] = Some(Stack::new(Item::Stone, 7));
        }
        35 => keys.press(KeyC),
        55 => keys.press(Enter),
        60 | 109 | 115 | 120 | 125 | 130 | 135 | 140 | 145 => keys.press(ArrowDown),
        65 => keys.press(Enter),
        70 | 160 | 195 | 360 => keys.press(Escape),
        71 => stream.build(at, Some(Structure::Floor)),
        73 => keys.press(Digit6),
        86 | 90 => keys.press(Space),
        89 => game.bag.slots[5] = Some(Stack::new(Item::Fence, 3)),
        96 | 175 | 315 | 390 => keys.press(KeyR),
        163 => {
            assert_eq!(stream.tile(at).unwrap().structure(), Some(Structure::Bench));
            cottage(&mut stream, at);
            game.bag.slots[5] = Some(Stack::new(Item::Iron, 3));
            player.preview_at((at + IVec2::new(-3, 1)) * 16 + 8);
            keys.press(Digit4);
        }
        179 => keys.press(Space),
        182 => keys.press(Tab),
        200 => player.preview_at((at + IVec2::new(-1, 0)) * 16 + 8),
        250 => clock.seek(0.),
        300 => {
            clock.seek(18.);
            player.preview_at((at + IVec2::new(1, 1)) * 16 + 8);
        }
        353 => keys.press(Enter),
        380 => player.preview_at((at + IVec2::new(-1, -1)) * 16 + 8),
        405 => {
            assert_eq!(
                stream.tile(at + IVec2::new(-1, -2)).unwrap().feature,
                Some(Feature::Built(Structure::OpenDoor))
            );
            let mut rain = weather.current;
            rain.rain = 1.;
            rain.coverage = 0.95;
            weather.current = rain;
            weather.set_target(rain);
        }
        491 => player.preview_camera(IVec2::new(-7500, 4000)),
        497 => {
            assert!(stream.tile(at).is_none());
            player.preview_at(at * 16 + IVec2::splat(24));
        }
        503 => {
            assert_eq!(stream.tile(at).unwrap().structure(), Some(Structure::Bench));
            run.stair = stream
                .nearest_stair(player.position(), Feature::StairsDown)
                .unwrap();
            player.preview_at(run.stair * 16 + 8);
        }
        506 | 514 => keys.press(KeyF),
        512 => {
            assert_eq!(stream.layer, crate::world::Layer::Iron);
            assert_ne!(stream.tile(at).unwrap().structure(), Some(Structure::Bench));
        }
        520 => {
            assert_eq!(stream.layer, crate::world::Layer::Surface);
            assert_eq!(
                stream.tile(at + IVec2::new(-1, -2)).unwrap().structure(),
                Some(Structure::OpenDoor)
            );
            player.preview_at((at + IVec2::new(-3, 1)) * 16 + 8);
        }
        527 => keys.press(KeyR),
        529 => keys.press(Tab),
        531 => keys.press(Enter),
        533 => keys.press(Escape),
        534 => keys.press(KeyX),
        _ => (),
    }
}

pub(super) fn record(
    screen: Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
    run: Res<Run>,
    output: Res<Capture>,
    mut commands: Commands,
    game: Res<Game>,
    (diagnostics, mut last): (Res<DiagnosticsStore>, Local<Option<Instant>>),
    (entities, images): (Query<Entity>, Res<Assets<Image>>),
) {
    let now = Instant::now();
    if let Some(prev) = last.replace(now)
        && matches!(run.frame, 203..=232 | 255..=284 | 319..=348 | 443..=472)
    {
        sample(&diagnostics, u64::from(run.frame), now - prev);
    }
    let name = match run.frame {
        45 => "hand",
        80 => "aim",
        92 => "blocked",
        106 => "bench",
        132 => "missing",
        153 => "locked",
        190 => "chest",
        235 => "day",
        292 => "night",
        330 => "furnace",
        362 => {
            assert!(
                game.bag
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.item == Item::Ingot)
            );
            "sparks"
        }
        480 => "rain",
        540 => {
            assert_eq!(
                game.bag
                    .slots
                    .iter()
                    .flatten()
                    .filter(|s| s.item == Item::Wood)
                    .map(|s| u16::from(s.count))
                    .sum::<u16>(),
                2
            );
            assert!(
                game.bag
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.item == Item::Chest)
            );
            "return"
        }
        _ => return,
    };
    println!(
        "build,{name},entities={},images={}",
        entities.iter().len(),
        images.len()
    );
    save_screen(
        &mut commands,
        &screen,
        output.0.join(format!("{name}.png")),
        name == "return",
    );
}
