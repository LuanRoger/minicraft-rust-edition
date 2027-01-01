//! Script encounters on a dry generated clearing. All attacks use the live controls.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack, creatures::Kind::*},
    rendering::presentation::{Screen, Zoom},
};

pub(super) fn drive(
    mut frame: Local<u32>,
    mut commands: Commands,
    (screen, output): (Single<&RenderTarget, With<Screen>>, Res<Capture>),
    mut keys: ResMut<ButtonInput<KeyCode>>,
    (mut player, mut stream): (Single<&mut Player>, ResMut<Stream>),
    mut game: ResMut<Game>,
    (mut clock, mut zoom): (ResMut<WorldClock>, ResMut<Zoom>),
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
            name == "swimming",
        );
    };
    let p = player.position();
    match *frame {
        1 => {
            clock.seek(9.);
            zoom.0 = 2;
            let center = build::plot(&mut stream) * 16 + 8;
            player.preview_at(center);
            for (i, item) in [Item::IronSword, Item::IronBow, Item::IronArmor, Item::Arrow]
                .into_iter()
                .enumerate()
            {
                game.bag.slots[i] = Some(Stack::new(item, if i == 3 { 8 } else { 1 }));
            }
            game.stage(&[
                (Cow, center + IVec2::new(42, 22)),
                (Pig, center - IVec2::new(46, 16)),
                (Sheep, center + IVec2::new(62, -24)),
            ]);
        }
        12 => {
            keys.press(Digit3);
            keys.press(Space);
        }
        14 => keys.press(Digit1),
        32 => save(&mut commands, "pasture"),
        45 => {
            game.stage(&[
                (Zombie, p + IVec2::X * 20),
                (Slime, p + IVec2::new(55, 25)),
                (Knight, p + IVec2::new(68, -22)),
            ]);
            keys.press(Digit1);
            keys.press(ArrowRight);
            keys.press(Space);
        }
        49 => save(&mut commands, "sword"),
        76 => {
            clock.seek(19.);
            game.stage(&[
                (Skeleton, p - IVec2::X * 84),
                (Zombie, p + IVec2::new(-60, 32)),
            ]);
            keys.press(Digit2);
            keys.press(ArrowLeft);
            keys.press(Space);
        }
        87 => {
            assert_eq!(game.population().2, 1);
            save(&mut commands, "bow");
        }
        125 => save(&mut commands, "return-fire"),
        130 | 155 => keys.press(F9),
        145 => save(&mut commands, "inspector"),
        190 => {
            assert!(game.stats.health < crate::player::gameplay::HEARTS);
            game.stage(&[
                (Creeper, p + IVec2::Y * 16),
                (Sheep, p + IVec2::new(67, 12)),
            ]);
            let cell = p.div_euclid(IVec2::splat(16)) + IVec2::Y;
            stream.build(cell + IVec2::X, Some(crate::world::Structure::Fence));
            stream.build(
                cell + IVec2::NEG_X,
                Some(crate::world::Structure::StoneWall),
            );
            game.stats.health = 1;
        }
        250 => save(&mut commands, "fuse"),
        292 => {
            assert_eq!(game.population().0, 1);
            assert!(game.drops.iter().any(|d| d.stack.item == Item::Fence));
            save(&mut commands, "blast");
        }
        310 => {
            assert!(game.dead());
            save(&mut commands, "knockout");
        }
        420 => {
            assert!(!game.dead() && game.stats.health == crate::player::gameplay::HEARTS);
            assert_eq!(game.population().0, 1);
            assert_eq!(game.bag.slots[3].unwrap().count, 7);
            save(&mut commands, "respawn");
        }
        426 => {
            keys.press(Digit1);
            keys.press(ArrowLeft);
            keys.press(Space);
        }
        432 => save(&mut commands, "miss"),
        453 => {
            clock.seek(10.);
            game.bag.slots[0] = Some(Stack::new(Item::GemSword, 1));
            game.stage(&[(Cow, p + IVec2::X * 18)]);
            keys.press(Digit1);
            keys.press(ArrowRight);
            keys.press(Space);
        }
        468 => {
            assert_eq!(
                game.drops
                    .iter()
                    .filter(|d| d.stack.item != Item::Fence)
                    .count(),
                2
            );
            save(&mut commands, "loot");
        }
        483 => {
            assert!(game.drops.iter().all(|d| d.stack.item == Item::Fence));
            assert!(
                game.bag
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.item == Item::Hide)
            );
            save(&mut commands, "collected");
        }
        500 => {
            game.stage(&[
                (Slime, p - IVec2::X * 48),
                (Zombie, p + IVec2::new(30, -16)),
            ]);
        }
        501..=572 => {
            keys.press(KeyS);
            if *frame == 536 {
                save(&mut commands, "hop");
            }
        }
        620 => {
            assert!(game.activity(p).2 >= 1);
            save(&mut commands, "swimming");
        }
        _ => {}
    }
}
