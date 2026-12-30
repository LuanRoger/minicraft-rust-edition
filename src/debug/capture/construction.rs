//! Fixed-camera comparison across x=0. Capture the same ground with and without sprites.
use super::*;
use crate::{
    lighting::local,
    rendering::{
        WaterSettings,
        reflection::{self, shadows},
    },
    world::Structure::{self, *},
};

#[derive(Resource, Default)]
pub(super) struct Run(u32, IVec2);

const OBJECTS: [Structure; 13] = [
    Fence, Torch, Lantern, Bed, BlueBed, Chest, Bench, Furnace, Anvil, Oven, Loom, DyeVat, OpenDoor,
];

pub(super) fn drive(
    mut run: ResMut<Run>,
    mut stream: ResMut<Stream>,
    mut player: Single<&mut Player>,
    (mut clock, mut time): (ResMut<WorldClock>, ResMut<Time<Virtual>>),
    (mut lights, mut shadow): (ResMut<local::Settings>, ResMut<shadows::Settings>),
    (mut water, mut fx): (ResMut<WaterSettings>, ResMut<particles::Settings>),
) {
    if stream.loaded.len() != CAPACITY {
        return;
    }
    run.0 += 1;
    let pos = |x: i32, y: i32| run.1 + IVec2::new(x - 6, 3 - y);
    match run.0 {
        1 => {
            run.1 = build::plot(&mut stream);
            player.preview_at((run.1 + IVec2::Y * 4) * 16 + 8);
            player.preview_camera(run.1 * 16 + 8);
            clock.seek(12.);
            time.pause();
            fx.enabled = false;
            lights.enabled = false;
            lights.emit = false;
            shadow.mode = shadows::Mode::Off;
            println!("plot,{}", run.1);
        }
        5 => {
            for y in 4..7 {
                for x in 0..13 {
                    stream.build(pos(x, y), Some(Floor));
                }
            }
        }
        60 | 80 => {
            for y in [1, 5] {
                for (x, kind) in OBJECTS.into_iter().enumerate() {
                    stream.build(pos(x as i32, y), (run.0 == 60).then_some(kind));
                }
            }
        }
        74 => {
            shadow.mode = shadows::Mode::Projected;
            clock.seek(8.);
        }
        79 => {
            shadow.mode = shadows::Mode::Off;
            clock.seek(12.);
        }
        100 => {
            for y in 4..7 {
                for x in 0..13 {
                    stream.build(pos(x, y), None);
                }
            }
            for (y, row) in [
                "www.wwwww.sss",
                "w.w...w...s.s",
                "www.w...w.sss",
                ".w..wwdww..s.",
                "...f..w..ff.f",
                "fffff...ff..f",
                "...f..f.ffdff",
            ]
            .iter()
            .enumerate()
            {
                for (x, c) in row.chars().enumerate() {
                    let kind = match c {
                        'w' => Wall,
                        's' => StoneWall,
                        'f' => Fence,
                        'd' => Door,
                        _ => continue,
                    };
                    stream.build(pos(x as i32, y as i32), Some(kind));
                }
            }
        }
        130 => {
            shadow.mode = shadows::Mode::Projected;
            lights.enabled = true;
            lights.emit = true;
            clock.seek(8.);
        }
        220 => clock.seek(12.),
        250 => clock.seek(17.),
        280 => {
            clock.seek(0.);
            stream.build(pos(5, 2), Some(Lantern));
        }
        310 => stream.build(pos(6, 3), Some(OpenDoor)),
        340 => {
            clock.seek(9.);
            water.reflections.mode = reflection::Mode::Hardware;
        }
        380 => {
            let mut added = 0;
            for y in -14..=14 {
                for x in -24..=24 {
                    let cell = pos(x + 6, y + 3);
                    let Some(tile) = stream.tile(cell) else {
                        continue;
                    };
                    if tile.feature.is_none()
                        && matches!(
                            tile.terrain,
                            crate::world::Terrain::Grass | crate::world::Terrain::Sand
                        )
                    {
                        let kind = match (x + 31 * y).rem_euclid(23) {
                            0 => Lantern,
                            1..=4 => Chest,
                            5..=12 => Fence,
                            _ => Wall,
                        };
                        stream.build(cell, Some(kind));
                        added += 1;
                    }
                }
            }
            println!("dense additions,{added}");
        }
        _ => {}
    }
}

pub(super) fn record(
    run: Res<Run>,
    screen: Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
    output: Res<Capture>,
    mut commands: Commands,
    diagnostics: Res<DiagnosticsStore>,
    mut last: Local<Option<Instant>>,
) {
    let now = Instant::now();
    if let Some(prev) = last.replace(now)
        && matches!(run.0,160..=209|410..=459)
    {
        sample(&diagnostics, run.0.into(), now - prev);
    }
    let name = match run.0 {
        50 => "ground",
        70 => "objects",
        78 => "furniture",
        90 => "removed",
        120 => "joins",
        150 => "morning",
        240 => "noon",
        270 => "sunset",
        300 => "closed",
        330 => "open",
        370 => "hardware",
        470 => "dense",
        _ => return,
    };
    save_screen(
        &mut commands,
        &screen,
        output.0.join(format!("{name}.png")),
        name == "dense",
    );
}
