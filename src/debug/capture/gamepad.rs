//! Inject Bevy component state after InputSystems; exercise the real bindings and HUD.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack},
    world::{Feature, Layer, Structure},
};

pub(super) fn drive(
    (mut frame, mut start): (Local<u32>, Local<IVec2>),
    mut commands: Commands,
    (screen, output): (
        Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
        Res<Capture>,
    ),
    (mut keys, mut pads): (ResMut<ButtonInput<KeyCode>>, Query<(&Name, &mut Gamepad)>),
    mut player: Single<&mut Player>,
    mut stream: ResMut<Stream>,
    mut game: ResMut<Game>,
) {
    use GamepadButton::*;
    keys.reset_all();
    if stream.loaded.len() != CAPACITY {
        return;
    }
    *frame += 1;
    let mut press = |name, button| {
        let (_, mut pad) = pads.iter_mut().find(|(n, _)| n.as_str() == name).unwrap();
        pad.digital_mut().reset_all();
        pad.digital_mut().press(button);
        pad.digital_mut().release(button);
    };
    let mut save = |file: &str| {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("{file}.png")),
            file == "iron",
        )
    };
    const XBOX: &str = "Replay Xbox";
    const PS: &str = "Replay DualSense";
    match *frame {
        1 => {
            commands.spawn((Name::new(XBOX), Gamepad::default()));
            commands.spawn((Name::new(PS), Gamepad::default()));
            let cell = build::plot(&mut stream);
            stream.build(cell, Some(Structure::Chest));
            player.preview_at((cell + IVec2::Y) * 16 + 8);
            *start = player.position();
            game.bag.slots[0] = Some(Stack::new(Item::Axe, 1));
            game.bag.slots[1] = Some(Stack::new(Item::Pick, 1));
            game.bag.slots[2] = Some(Stack::new(Item::Wood, 24));
            game.bag.slots[3] = Some(Stack::new(Item::Carrot, 8));
            game.bag.slots[6] = Some(Stack::new(Item::Stone, 12));
        }
        24 => save("keyboard"),
        27 => press(XBOX, RightTrigger),
        32 => save("xbox"),
        35 => press(PS, RightTrigger),
        40 => save("playstation"),
        43 => press(PS, North),
        46 => press(PS, DPadRight),
        50 => save("playstation-pack"),
        52 => keys.press(KeyCode::ArrowLeft),
        56 => save("keyboard-pack"),
        58 => press(XBOX, DPadRight),
        62 => save("xbox-pack"),
        64 => press(XBOX, West),
        66 => press(XBOX, DPadLeft),
        68 => press(XBOX, South),
        70 => {
            assert_eq!(game.bag.slots[2], Some(Stack::new(Item::Carrot, 8)));
            press(XBOX, East);
        }
        72 => press(XBOX, South),
        74 => press(XBOX, West),
        76 => {
            assert_eq!(game.bag.slots[2], Some(Stack::new(Item::Carrot, 7)));
            press(XBOX, South);
        }
        78 => {
            assert!(game.bag.slots[2].is_none());
            press(XBOX, RightTrigger);
        }
        82 => save("xbox-storage"),
        84 => press(PS, South),
        88 => {
            assert_eq!(game.bag.slots[2], Some(Stack::new(Item::Carrot, 8)));
            save("playstation-storage");
        }
        90 => press(PS, East),
        92 => press(PS, West),
        94 => press(PS, North),
        98 => save("playstation-craft"),
        100 => press(XBOX, North),
        104 => save("xbox-craft"),
        106 => press(XBOX, South),
        108 => {
            assert_eq!(game.notice, "CRAFTED");
            press(XBOX, East);
        }
        111 => press(PS, Start),
        116 => save("pause"),
        119 => press(PS, Start),
        122 => press(PS, RightThumb),
        124 => {
            assert_eq!(game.notice, "RECOVERED");
            game.bag.slots[2] = Some(Stack::new(Item::Door, 1));
            press(PS, RightTrigger2);
        }
        127 => press(PS, South),
        130 => {
            assert_eq!(
                stream
                    .tile(start.div_euclid(IVec2::splat(16)) - IVec2::Y)
                    .unwrap()
                    .feature,
                Some(Feature::Built(Structure::OpenDoor))
            );
            press(PS, RightThumb);
        }
        132 => {
            game.bag.slots[2] = Some(Stack::new(Item::Hoe, 1));
            press(XBOX, RightTrigger2);
        }
        135 => {
            assert!(game.notice.starts_with("TILLED"), "{}", game.notice);
            game.bag.slots[2] = Some(Stack::new(Item::Carrot, 2));
            press(XBOX, South);
        }
        138 => {
            assert_eq!(game.bag.slots[2], Some(Stack::new(Item::Carrot, 1)));
            game.bag.slots[2] = Some(Stack::new(Item::Can, 1));
            press(XBOX, RightTrigger2);
        }
        141 => {
            assert_eq!(game.notice, "WATERED");
            let (_, mut pad) = pads.iter_mut().find(|(n, _)| n.as_str() == XBOX).unwrap();
            pad.analog_mut().set(GamepadAxis::LeftStickX, 1.);
            pad.analog_mut().set(GamepadAxis::RightStickY, 1.);
            pad.digital_mut().press(LeftTrigger2);
        }
        152 => {
            assert!(player.position().x > start.x + 10);
            let (_, mut pad) = pads.iter_mut().find(|(n, _)| n.as_str() == XBOX).unwrap();
            pad.analog_mut().set(GamepadAxis::LeftStickX, 0.);
            pad.analog_mut().set(GamepadAxis::RightStickY, 0.);
            pad.digital_mut().release(LeftTrigger2);
        }
        170 => {
            game.bag.slots[2] = Some(Stack::new(Item::Bow, 1));
            game.bag.slots[5] = Some(Stack::new(Item::Arrow, 2));
            press(XBOX, RightTrigger2);
        }
        174 => {
            assert_eq!(game.bag.slots[5], Some(Stack::new(Item::Arrow, 1)));
            let stair = stream
                .nearest_stair(player.position(), Feature::StairsDown)
                .unwrap();
            player.preview_at(stair * 16 + 8);
        }
        180 => press(PS, DPadUp),
        195 => {
            assert_eq!(stream.layer, Layer::Iron);
            save("iron");
        }
        _ => (),
    }
}
