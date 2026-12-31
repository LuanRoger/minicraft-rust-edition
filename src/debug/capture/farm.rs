//! Generated meadow, prepared supplies and pen. Farm actions use game input.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack},
    rendering::presentation::{Screen, Zoom},
    world::{Feature, Field, Structure, Terrain},
};

#[derive(Resource, Default)]
pub(super) struct Run {
    frame: u32,
    center: IVec2,
    wait: u32,
}

fn meadow(stream: &mut Stream) -> IVec2 {
    let area = || (-4..=4).flat_map(|y| (-7..=7).map(move |x| IVec2::new(x, y)));
    let center = (-55..=55)
        .flat_map(|y| (-55..=55).map(move |x| IVec2::new(x, y)))
        .filter(|&p| {
            area().all(|d| {
                stream.tile(p + d).is_some_and(|t| {
                    t.terrain == Terrain::Grass
                        && matches!(t.feature, None | Some(Feature::Plant(_)))
                })
            })
        })
        .min_by_key(|p| p.length_squared())
        .expect("default meadow");
    for offset in area() {
        let p = center + offset;
        if stream.tile(p).unwrap().feature.is_some() {
            assert!(stream.harvest(p));
        }
        if (2..=7).contains(&offset.x)
            && (-2..=3).contains(&offset.y)
            && (matches!(offset.x, 2 | 7) || matches!(offset.y, -2 | 3))
        {
            stream.build(
                p,
                Some(if offset == IVec2::new(4, -2) {
                    Structure::Door
                } else {
                    Structure::Fence
                }),
            );
        }
    }
    for (x, y, kind) in [
        (-2, 3, Structure::Composter),
        (-4, 3, Structure::Oven),
        (0, 3, Structure::Bench),
        (-6, 3, Structure::Lantern),
        (1, -2, Structure::Lantern),
        (7, -3, Structure::Torch),
    ] {
        stream.build(center + IVec2::new(x, y), Some(kind));
    }
    center
}

pub(super) fn drive(
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    mut stream: ResMut<Stream>,
    mut game: ResMut<Game>,
    (mut clock, mut weather, mut zoom): (ResMut<WorldClock>, ResMut<Weather>, ResMut<Zoom>),
) {
    use KeyCode::*;
    keys.reset_all();
    if stream.loaded.len() != CAPACITY {
        run.wait += 1;
        assert!(run.wait < 1800);
        return;
    }
    run.wait = 0;
    run.frame += 1;
    let n = run.frame;
    let p = run.center;
    let face = |x, y| (p + IVec2::new(x, y + 1)) * 16 + 8;
    match n {
        1 => {
            run.center = meadow(&mut stream);
            game.pasture(&[]);
            player.preview_at(run.center * 16 + 8);
            clock.paused = false;
            clock.seek(9.);
            zoom.0 = 1;
            for (slot, item) in [
                Item::IronHoe,
                Item::Seeds,
                Item::Carrot,
                Item::Potato,
                Item::Tomato,
                Item::Can,
                Item::Acorn,
                Item::Wheat,
            ]
            .into_iter()
            .enumerate()
            {
                game.bag.slots[slot] =
                    Some(Stack::new(item, if slot == 0 || slot == 5 { 1 } else { 9 }));
            }
        }
        10..=81 => {
            let i = (n - 10) as i32 / 3;
            let row = i / 6;
            player.preview_at(face(i % 6 - 6, row - 2));
            match (n - 10) % 3 {
                0 => {
                    game.bag.selected = 0;
                    keys.press(Space);
                }
                1 => {
                    game.bag.selected = 1 + row as usize;
                    keys.press(KeyR);
                }
                _ if i % 6 == 0 => {
                    game.bag.selected = 5;
                    keys.press(Space);
                }
                _ => {}
            }
        }
        82 => {
            player.preview_at(face(0, -3));
            game.bag.selected = 6;
            keys.press(KeyR);
        }
        84 => player.preview_at(p * 16 + 8),
        115 => {
            clock.speed = 60.;
            let mut rain = weather.current;
            rain.rain = 0.95;
            rain.coverage = 0.8;
            weather.set_target(rain);
        }
        170 => {
            clock.speed = 1.;
            clock.seek(16.);
        }
        213 => {
            let mut clear = weather.current;
            clear.rain = 0.;
            clear.coverage = 0.14;
            weather.set_target(clear);
            game.pasture(&[face(4, -1), face(5, -1)]);
            player.preview_at(face(4, 0));
            game.bag.selected = 7;
            keys.press(KeyR);
        }
        216 => {
            player.preview_at(face(5, 0));
            keys.press(KeyR);
        }
        225 => {
            game.bag.selected = 0;
            player.preview_at(p * 16 + 8);
        }
        251 => {
            player.preview_at((p + IVec2::X * 640) * 16 + 8);
            clock.speed = 120.;
        }
        414 => {
            player.preview_at(p * 16 + 8);
            clock.speed = 1.;
            clock.seek(10.);
        }
        470 => clock.seek(23.),
        510 => {
            clock.seek(11.);
            player.preview_at(face(-3, -2));
            keys.press(KeyR);
        }
        545 => {
            game.bag.selected = 1;
            keys.press(KeyR);
        }
        _ => {}
    }
}

pub(super) fn record(
    mut commands: Commands,
    screen: Single<&RenderTarget, With<Screen>>,
    (run, game, stream): (Res<Run>, Res<Game>, Res<Stream>),
    (output, diagnostics): (Res<Capture>, Res<DiagnosticsStore>),
    (mut previous, mut last): (Local<u32>, Local<Option<Instant>>),
) {
    if *previous == run.frame {
        return;
    }
    *previous = run.frame;
    let n = run.frame;
    let now = Instant::now();
    if let Some(start) = last.replace(now) {
        sample(&diagnostics, n.into(), now - start);
    }
    let at = |x, y| stream.tile(run.center + IVec2::new(x, y)).unwrap().feature;
    let name = match n {
        103 => {
            assert!(matches!(at(-6, -2), Some(Feature::Wet(_))));
            assert!(matches!(at(-1, 1), Some(Feature::Dry(_))));
            assert_eq!(at(0, -3), Some(Feature::Sapling));
            "planting"
        }
        196 => {
            assert!(matches!(at(-1, 1), Some(Feature::Wet(_))));
            "rain"
        }
        220 => {
            assert_eq!(game.livestock(), (3, 0));
            "birth"
        }
        310 => {
            assert!(stream.tile(run.center).is_none());
            assert_eq!(game.livestock(), (0, 3));
            "away"
        }
        458 => {
            assert_eq!(game.livestock(), (3, 0));
            assert!(
                matches!(
                    at(-3, -2),
                    Some(Feature::Dry(Field::Wheat) | Feature::Wet(Field::Wheat))
                ),
                "{:?}",
                at(-3, -2)
            );
            assert!(matches!(at(0, -3), Some(Feature::Plant(_))));
            "return"
        }
        498 => "night",
        518 => {
            assert!(matches!(
                at(-3, -2),
                Some(Feature::Dry(Field::Empty) | Feature::Wet(Field::Empty))
            ));
            "harvest"
        }
        562 => {
            assert!(matches!(
                at(-3, -2),
                Some(Feature::Dry(Field::WheatSprout) | Feature::Wet(Field::WheatSprout))
            ));
            "replant"
        }
        _ => return,
    };
    println!("farm,{n},{name},{:?},{}", game.livestock(), game.notice);
    save_screen(
        &mut commands,
        &screen,
        output.0.join(format!("{name}.png")),
        n == 562,
    );
}
