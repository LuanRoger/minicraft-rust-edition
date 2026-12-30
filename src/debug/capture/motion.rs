//! Seed 42: live strikes, a walk across x=0, and matching pose samples.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack},
    rendering::{presentation::Zoom, reflection::shadows},
    world::{Structure, Terrain},
};

#[derive(Resource, Default)]
pub(super) struct Run {
    tick: u32,
    plot: IVec2,
}

pub(super) fn drive(
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    mut stream: ResMut<Stream>,
    mut game: ResMut<Game>,
    (mut clock, mut weather, mut zoom, mut shadows): (
        ResMut<WorldClock>,
        ResMut<Weather>,
        ResMut<Zoom>,
        ResMut<shadows::Settings>,
    ),
) {
    use KeyCode::*;
    keys.reset_all();
    if stream.loaded.len() != CAPACITY {
        return;
    }
    run.tick += 1;
    let t = run.tick;
    let start = run.plot * 16 + 8;
    match t {
        1 => {
            clock.seek(8.);
            weather.paused = true;
            zoom.0 = 2;
            for (i, item) in [
                Item::Axe,
                Item::IronAxe,
                Item::Pick,
                Item::IronPick,
                Item::GemPick,
            ]
            .into_iter()
            .enumerate()
            {
                game.bag.slots[i] = Some(Stack::new(item, 1));
            }
        }
        20 | 80 => {
            play::approach(
                &mut player,
                &stream,
                if t == 20 { Item::Wood } else { Item::Stone },
            );
        }
        26 | 53 | 86 | 113 | 142 => {
            keys.press(match t {
                26 => Digit1,
                53 => Digit2,
                86 => Digit3,
                113 => Digit4,
                _ => Digit5,
            });
            keys.press(Space);
        }
        132 => {
            play::approach(&mut player, &stream, Item::Stone);
        }
        175 => {
            run.plot = build::plot(&mut stream);
            player.preview_at(run.plot * 16 + 8);
        }
        180 | 310 | 440 => {
            if t != 180 {
                for x in -5..=6 {
                    stream.build(
                        run.plot + IVec2::X * x,
                        (t == 310).then_some(Structure::Floor),
                    );
                }
            }
            player.preview_at(start);
        }
        185..=263 | 315..=393 | 445..=523 => keys.press(KeyD),
        550 | 600 | 650 | 700 | 750 | 800 => {
            clock.seek(if t < 700 { 8. } else { 17. });
            shadows.view = if t >= 750 { 7 } else { 0 };
            player.preview_at(start);
        }
        555..=574 | 605..=624 | 655..=674 | 705..=724 | 755..=774 | 805..=824 => {
            keys.press(match t / 50 {
                12 | 16 => KeyA,
                13 => KeyW,
                14 => KeyS,
                _ => KeyD,
            });
        }
        850 => {
            shadows.view = 0;
            zoom.0 = 0;
            clock.seek(8.);
            for x in 0..=3 {
                stream.build(run.plot + IVec2::X * x, Some(Structure::Floor));
            }
            player.preview_at(start - IVec2::X * 64);
        }
        855..=1214 => {
            keys.press(ShiftLeft);
            keys.press(if ((t - 855) / 80).is_multiple_of(2) {
                KeyD
            } else {
                KeyA
            });
        }
        1230 => player.preview_at(IVec2::splat(8)),
        1235..=1305 => keys.press(KeyS),
        1306..=1380 => keys.press(KeyW),
        1400 | 1440 | 1480 | 1520 => {
            let dir = [IVec2::NEG_X, IVec2::X, IVec2::Y, IVec2::NEG_Y][((t - 1400) / 40) as usize];
            let cell = (-48..48)
                .flat_map(|x| (-48..48).map(move |y| IVec2::new(x, y)))
                .filter(|&p| {
                    stream
                        .tile(p)
                        .is_some_and(|v| v.feature.is_none() && v.terrain == Terrain::Rock)
                        && stream.tile(p - dir).is_some_and(|v| {
                            v.feature.is_none()
                                && matches!(v.terrain, Terrain::Grass | Terrain::Sand)
                        })
                })
                .min_by_key(|p| p.length_squared())
                .unwrap();
            player.preview_at((cell - dir) * 16 + 8);
        }
        1410 | 1450 | 1490 | 1530 => {
            keys.press([ArrowLeft, ArrowRight, ArrowUp, ArrowDown][((t - 1410) / 40) as usize]);
            keys.press(Digit4);
            keys.press(Space);
        }
        1560 | 1630 => {
            player.preview_at(start - IVec2::X * 16);
            if t == 1560 {
                stream.build(run.plot, None);
                game.bag.slots[5] = Some(Stack::new(Item::Plank, 1));
            }
        }
        1565 | 1635 => {
            keys.press(ArrowRight);
            keys.press(Digit6);
            keys.press(if t == 1565 { Space } else { KeyX });
        }
        1590 | 1660 => {
            assert_eq!(
                stream.tile(run.plot).unwrap().structure(),
                (t == 1590).then_some(Structure::Floor)
            );
            keys.press(Digit1);
        }
        1591..=1613 | 1661..=1683 => keys.press(KeyD),
        _ => {}
    }
}

pub(super) fn record(
    run: Res<Run>,
    player: Single<(&Player, &bevy::mesh::MeshTag)>,
    screen: Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
    output: Res<Capture>,
    mut commands: Commands,
    diagnostics: Res<DiagnosticsStore>,
    mut last: Local<Option<Instant>>,
) {
    let now = Instant::now();
    let t = run.tick;
    if let Some(prev) = last.replace(now)
        && (970..=1199).contains(&t)
    {
        sample(&diagnostics, t.into(), now - prev);
    }
    if matches!(
        t,
        27 | 54
            | 87
            | 114
            | 143
            | 241
            | 371
            | 501
            | 559
            | 565
            | 580
            | 609
            | 615
            | 659
            | 665
            | 709
            | 715
            | 759
            | 765
            | 809
            | 815
            | 870
            | 900
            | 916
            | 932
            | 1290
            | 1385
            | 1413
            | 1453
            | 1493
            | 1533
            | 1608
            | 1678
    ) {
        println!(
            "pose,{t},{},{},{}",
            player.0.position(),
            player.1.value,
            player.0.swimming
        );
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{t}.png")),
            t == 1678,
        );
    }
}
