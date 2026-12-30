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
            name == "collected",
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
        190 => {
            assert!(game.stats.health < 10);
            game.stage(&[(Creeper, p + IVec2::Y * 16)]);
            game.stats.health = 1;
        }
        250 => save(&mut commands, "fuse"),
        310 => {
            assert!(game.dead());
            save(&mut commands, "knockout");
        }
        420 => {
            assert!(!game.dead() && game.stats.health == 10);
            assert_eq!(game.bag.slots[3].unwrap().count, 7);
            save(&mut commands, "respawn");
        }
        430 => {
            clock.seek(10.);
            game.stage(&[(Cow, p + IVec2::X * 18)]);
            keys.press(Digit1);
            keys.press(ArrowRight);
            keys.press(Space);
        }
        445 => {
            assert_eq!(game.drops.len(), 2);
            save(&mut commands, "loot");
        }
        460 => {
            assert!(game.drops.is_empty());
            assert!(
                game.bag
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.item == Item::Hide)
            );
            save(&mut commands, "collected");
        }
        _ => {}
    }
}
