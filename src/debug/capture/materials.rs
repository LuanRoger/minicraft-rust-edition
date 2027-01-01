//! Matched animation phases and a frozen camera sweep across the +63 chunk rebase.
use super::*;
use crate::{WorldConfig, world::Layer};
use bevy::diagnostic::FrameCount;

pub(super) fn drive(
    frame: Res<FrameCount>,
    mut config: ResMut<WorldConfig>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    mut clock: ResMut<WorldClock>,
    mut time: ResMut<Time<Virtual>>,
) {
    keys.reset_all();
    let lava = frame.0 >= 480;
    let tick = frame.0 % 480;
    let pan = IVec2::new(64496, if lava { 1096 } else { 600 });
    match tick {
        1 => {
            config.layer = if lava { Layer::Lava } else { Layer::Sky };
            player.preview_at(if lava {
                IVec2::new(72, 200)
            } else {
                IVec2::new(216, 888)
            });
            clock.seek(12.);
        }
        180 if !lava => clock.seek(17.35),
        180..=202 if lava => keys.press(KeyCode::KeyD),
        220 => keys.press(KeyCode::Equal),
        260 => keys.press(KeyCode::Digit0),
        280 => {
            time.pause();
            player.preview_camera(pan);
        }
        361..=392 => player.preview_camera(pan + IVec2::X * (tick as i32 - 360)),
        420 => {
            time.unpause();
            keys.press(KeyCode::Minus);
            clock.seek(0.);
        }
        470 => keys.press(KeyCode::Digit0),
        _ => (),
    }
}

pub(super) fn record(
    frame: Res<FrameCount>,
    screen: Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
    stream: Res<Stream>,
    game: Res<crate::player::gameplay::Game>,
    output: Res<Capture>,
    mut commands: Commands,
) {
    let tick = frame.0 % 480;
    if !matches!(
        tick,
        90 | 91 | 96 | 120 | 150 | 210 | 250 | 360 | 368 | 375 | 376 | 377 | 384 | 392 | 460
    ) {
        return;
    }
    let layer = if frame.0 >= 480 {
        Layer::Lava
    } else {
        Layer::Sky
    };
    assert_eq!(stream.layer, layer);
    if layer == Layer::Lava && tick == 210 {
        assert_eq!(game.notice, "LAVA");
        assert!(game.stats.health < crate::player::gameplay::HEARTS);
    }
    if matches!(tick, 360..=392) {
        assert_eq!(stream.origin_pixels().x != 0, tick >= 376);
    }
    let path = output.0.join(format!("{layer:?}-{tick:03}.png"));
    let end = layer == Layer::Lava && tick == 460;
    save_screen(&mut commands, &screen, path, end);
}
