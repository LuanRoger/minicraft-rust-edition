//! Real time, default world. Only keyboard input changes play state.
use super::*;
use crate::{
    player::gameplay::Game,
    rendering::presentation::{Grid, Screen},
};

pub(super) fn drive(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut second: Local<u64>,
    game: Res<Game>,
    player: Single<&Player>,
) {
    use KeyCode::*;
    keys.reset_all();
    let t = time.elapsed_secs_f64();
    let s = t as u64;
    if *second != s {
        *second = s;
        match s {
            30 | 230 => keys.press(Equal),
            60 | 260 => keys.press(Digit0),
            80 => keys.press(Minus),
            100 => keys.press(Digit0),
            _ if game.stats.hunger < 52. && game.bag.slots[2].is_some() => {
                keys.press(Digit3);
                keys.press(Space);
                return;
            }
            _ => keys.press(Digit1),
        }
    }
    if s < 15 || (125..185).contains(&s) || (360..390).contains(&s) {
        return;
    }
    let leg = (s / 45) as usize % 4;
    let directions = [KeyS, KeyD, KeyW, KeyA];
    keys.press(directions[leg]);
    if s % 5 < 2 {
        keys.press(directions[(leg + 1) % 4]);
    }
    if let Some(delta) = game.nearest_enemy(player.position())
        && delta.length_squared() < 22 * 22
    {
        keys.press(if delta.x.abs() > delta.y.abs() {
            if delta.x > 0 { ArrowRight } else { ArrowLeft }
        } else if delta.y > 0 {
            ArrowUp
        } else {
            ArrowDown
        });
        keys.press(Space);
    } else if t.fract() < 0.04 && s.is_multiple_of(3) {
        keys.press(Space);
    }
}

pub(super) fn record(
    screen: Single<&RenderTarget, With<Screen>>,
    (output, diagnostics, time): (Res<Capture>, Res<DiagnosticsStore>, Res<Time>),
    (game, player, stream): (Res<Game>, Single<&Player>, Res<Stream>),
    (clock, grid): (Res<WorldClock>, Grid),
    mut commands: Commands,
    mut previous: Local<u64>,
) {
    let s = time.elapsed_secs_f64() as u64;
    if *previous == s {
        return;
    }
    *previous = s;
    let p = player.position();
    let (passive, hostile, visible, resting) = game.census(p, grid.layout().1);
    let (_, alert, shots) = game.population();
    let (animals, grouped, wet, dormant) = game.activity(p);
    let rss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|line| {
                line.strip_prefix("VmRSS:")?
                    .split_whitespace()
                    .next()?
                    .parse::<usize>()
                    .ok()
            })
        })
        .unwrap_or_default();
    println!("activity,{s},{animals},{grouped},{wet},{dormant},{rss}");
    println!(
        "field,{s},{:.3},{},{},{},{},{},{passive},{hostile},{visible},{resting},{alert},{shots},{}",
        clock.fraction * 24.,
        p.x,
        p.y,
        game.stats.health,
        game.stats.hunger as i32,
        player.swimming,
        stream.generated
    );
    sample(&diagnostics, s, time.delta());
    if s % 15 == 5 || s >= 480 {
        save_screen(
            &mut commands,
            &screen,
            output.0.join(format!("field-{s}.png")),
            s >= 480,
        );
    }
}
