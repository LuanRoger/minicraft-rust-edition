//! Fixed input replay. Travel between sites is accelerated with the existing scout controls.
use super::*;
use crate::{
    player::gameplay::{Game, Item, Stack},
    world::{Feature, Plant, SIDE, Terrain},
};

#[derive(Resource, Default)]
pub(super) struct Run {
    frame: u32,
    waiting: u32,
    tree: IVec2,
    harvest: IVec2,
    before: u8,
    hurt: bool,
    peaks: (usize, usize),
}

fn approach(player: &mut Player, stream: &Stream, item: Item) -> IVec2 {
    let cell = (-98..=98)
        .flat_map(|y| (-98..=98).map(move |x| IVec2::new(x, y)))
        .filter(|&p| {
            let Some(t) = stream.tile(p) else {
                return false;
            };
            let found = match item {
                Item::Cactus => t.feature == Some(Feature::Plant(Plant::Cactus)),
                Item::Wood => matches!(
                    t.feature,
                    Some(Feature::Plant(Plant::Oak | Plant::Birch | Plant::Spruce))
                ),
                Item::Stone => t.feature.is_none() && t.terrain == Terrain::Rock,
                _ => matches!(t.feature, Some(Feature::Plant(Plant::Poppy | Plant::Daisy))),
            };
            found
                && stream.tile(p + IVec2::Y).is_some_and(|t| {
                    t.feature.is_none() && matches!(t.terrain, Terrain::Sand | Terrain::Grass)
                })
        })
        .min_by_key(|p| p.length_squared())
        .expect("missing seed 42 resource");
    player.preview_at((cell + IVec2::Y) * 16 + 8);
    println!("site,{item:?},{cell}");
    cell
}

pub(super) fn drive(
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    stream: Res<Stream>,
    mut game: ResMut<Game>,
    (mut clock, mut time): (ResMut<WorldClock>, ResMut<Time<Virtual>>),
    mut weather: ResMut<Weather>,
) {
    use KeyCode::*;
    keys.reset_all();
    if stream.loaded.len() != CAPACITY {
        run.waiting += 1;
        assert!(run.waiting < 2400, "streaming stalled");
        return;
    }
    run.waiting = 0;
    run.frame += 1;
    match run.frame {
        90..=160 => keys.press(KeyS),
        165..=245 => keys.press(KeyW),
        252 => {
            approach(&mut player, &stream, Item::Flower);
        }
        263 => keys.press(Space),
        306 => {
            run.tree = approach(&mut player, &stream, Item::Wood);
            keys.press(Digit2);
        }
        315 => keys.press(Space),
        325 => keys.press(Digit1),
        340..=377 => keys.press(Space),
        425 => {
            run.harvest = approach(&mut player, &stream, Item::Stone);
            keys.press(Digit2);
        }
        443..=479 => keys.press(Space),
        525 => {
            clock.seek(0.);
            let mut rain = weather.current;
            rain.rain = 1.;
            rain.coverage = 0.95;
            weather.current = rain;
            weather.set_target(rain);
            approach(&mut player, &stream, Item::Cactus);
            keys.press(Digit1);
        }
        572..=593 => keys.press(Space),
        642 | 728 => keys.press(KeyE),
        646 => keys.press(Digit3),
        657 => keys.press(Space),
        662 => keys.press(Digit4),
        665 | 677 => keys.press(KeyM),
        670 => keys.press(ArrowDown),
        696 => keys.press(KeyQ),
        702 => keys.press(Digit1),
        730 => {
            clock.seek(12.);
            for slot in &mut game.bag.slots {
                if slot.is_none() {
                    *slot = Some(Stack::new(Item::Seeds, 9));
                }
            }
            run.harvest = approach(&mut player, &stream, Item::Flower);
        }
        745 => keys.press(Space),
        786 => game.bag.slots[11] = None,
        795 => player.preview_camera(IVec2::new(7500, 4000)),
        816 => {
            assert!(
                !stream
                    .loaded
                    .contains_key(&run.tree.div_euclid(IVec2::splat(SIDE)))
            );
            player.toggle_scout();
            player.preview_camera((run.tree + IVec2::Y) * 16 + 8);
        }
        829 => {
            player.toggle_scout();
            player.preview_at((run.tree + IVec2::Y) * 16 + 8);
        }
        865 => {
            player.preview_at(IVec2::new(8, 8));
            run.before = game.stats.health;
        }
        875..=922 => keys.press(KeyS),
        1700..=1770 => keys.press(KeyW),
        1965..=2015 => keys.press(KeyS),
        // Keep camera, weather, simulation and avatar fixed for matched samples.
        2016 => time.pause(),
        2140 => game.fx = default(),
        2260 => game.enabled = false,
        2380 => {
            game.enabled = true;
            game.bag.open = true;
        }
        _ => (),
    }
}

pub(super) fn record(
    screen: Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
    (mut run, game, weather): (ResMut<Run>, Res<Game>, Res<Weather>),
    (player, stream): (Single<&Player>, Res<Stream>),
    (output, diagnostics): (Res<Capture>, Res<DiagnosticsStore>),
    (entities, sprites, images): (Query<Entity>, Query<&Sprite>, Res<Assets<Image>>),
    mut commands: Commands,
    (mut previous, mut last): (Local<u32>, Local<Option<Instant>>),
) {
    if *previous == run.frame {
        return;
    }
    *previous = run.frame;
    run.peaks.0 = run.peaks.0.max(sprites.iter().len());
    run.peaks.1 = run.peaks.1.max(game.drops.len());
    let now = Instant::now();
    if let Some(prev) = last.replace(now)
        && matches!(run.frame, 2040..=2139 | 2160..=2259 | 2280..=2379 | 2400..=2499)
    {
        sample(&diagnostics, run.frame.into(), now - prev);
    }
    let count = |item| {
        game.bag
            .slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum::<u8>()
    };
    let name = match run.frame {
        79 => "explore",
        142 => {
            assert!(player.swimming && game.fx.water(IVec2::ZERO)[0].w > 0.);
            "swim"
        }
        248 => {
            assert!(!player.swimming);
            "land"
        }
        269 => "flower",
        320 => {
            assert_eq!(game.notice, "NEED AXE");
            "wrong-tool"
        }
        333 => "tree",
        344 => "chop",
        380 => {
            assert!(stream.tile(run.tree).unwrap().feature.is_none());
            assert_eq!(game.drops.len(), 2);
            "timber"
        }
        416 => {
            assert_eq!(count(Item::Wood), 3);
            assert_eq!(count(Item::Flower), 1);
            "pickup"
        }
        452 => "mine",
        519 => {
            assert_eq!(count(Item::Stone), 3);
            assert_eq!(stream.tile(run.harvest).unwrap().terrain, Terrain::Grass);
            "rock"
        }
        578 => "rain",
        639 => {
            assert_eq!(count(Item::Cactus), 2);
            "cactus"
        }
        651 => {
            assert!(game.bag.open && game.stats.hunger < 90.);
            assert_eq!(count(Item::Apple), 3);
            "bag"
        }
        661 => {
            assert!(game.stats.hunger >= 99.);
            assert_eq!(count(Item::Apple), 2);
            "food"
        }
        675 => "move",
        690 => {
            assert_eq!(game.bag.slots[9], Some(Stack::new(Item::Flower, 1)));
            assert!(game.bag.slots[3].is_none());
            "sorted"
        }
        701 => {
            assert_eq!(count(Item::Flower), 0);
            assert_eq!(game.drops.len(), 1);
            "drop"
        }
        779 => {
            assert_eq!(game.notice, "BAG FULL");
            assert_eq!(count(Item::Flower), 0);
            assert_eq!(game.drops.len(), 2);
            "full"
        }
        850 => {
            assert!(stream.tile(run.tree).unwrap().feature.is_none());
            assert_eq!(count(Item::Flower), 1);
            "revisit"
        }
        890 => {
            let terrain = stream
                .tile(player.position().div_euclid(IVec2::splat(16)))
                .unwrap()
                .terrain;
            assert!(!player.swimming && weather.wet_ground(terrain == Terrain::Sand));
            "wet-step"
        }
        900..1696 if game.stats.health < run.before && !run.hurt => {
            run.hurt = true;
            "damage"
        }
        1696 => {
            assert!(run.hurt && game.stats.exhausted);
            "tired"
        }
        1960 => {
            assert!(!player.swimming && !game.stats.exhausted && game.stats.health < run.before);
            "rest"
        }
        2039 => {
            assert!(player.swimming && game.fx.water(IVec2::ZERO)[0].w > 0.);
            "wake"
        }
        2159 => "still",
        2500 => {
            let durations = &stream.chunk_timings.0;
            let mut us: Vec<_> = durations.iter().map(Duration::as_micros).collect();
            us.sort_unstable();
            println!(
                "generation,{},median_us={},p95_us={}",
                us.len(),
                us[us.len() / 2],
                us[us.len() * 95 / 100]
            );
            "paused"
        }
        _ => return,
    };
    println!(
        "game,{name},{},{},{:?},drops={},chunks={},generated={}",
        run.frame,
        player.position(),
        game.stats,
        game.drops.len(),
        stream.loaded.len(),
        stream.generated
    );
    println!(
        "resources,{name},entities={},sprites={},peak_sprites={},peak_drops={},image_handles={}",
        entities.iter().len(),
        sprites.iter().len(),
        run.peaks.0,
        run.peaks.1,
        images.len()
    );
    let path = output.0.join(format!("{name}.png"));
    commands.spawn(Screenshot((*screen).clone())).observe(
        move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            shot.image
                .clone()
                .try_into_dynamic()
                .unwrap()
                .into_rgb8()
                .save(&path)
                .unwrap();
            if name == "paused" {
                exit.write(AppExit::Success);
            }
        },
    );
}
