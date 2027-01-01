//! Seek the next stair, then exercise normal input, streaming and arrival.
use super::*;
use crate::{
    lighting::{Sky, gi},
    player::gameplay::Game,
    world::{Feature, Layer},
};
use Layer::*;

const ROUTE: [Layer; 11] = [
    Surface, Sky, Surface, Iron, Gold, Lava, Dungeon, Lava, Gold, Iron, Surface,
];

#[derive(Resource, Default)]
pub(super) struct Run {
    visit: usize,
    frame: u32,
    wait: u32,
    start: Option<Instant>,
    gi_start: Option<Instant>,
    arrival: Option<IVec2>,
    ready: bool,
    lap: u32,
    soak: bool,
}

impl Run {
    pub(super) fn new(soak: bool) -> Self {
        Self { soak, ..default() }
    }
}

pub(super) fn drive(
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut player: Single<&mut Player>,
    stream: Res<Stream>,
    mut clock: ResMut<WorldClock>,
    mut gi: ResMut<gi::Settings>,
    mut game: ResMut<Game>,
) {
    // Keep the benchmark's stationary camera and full-health travel assertions.
    game.grace = 2.;
    game.progress = crate::player::gameplay::Progress::SkyOpen;
    keys.reset_all();
    run.wait += 1;
    assert!(run.wait < 1800, "layer replay stalled");
    if let Some(start) = run.start {
        let feet = run.arrival.unwrap();
        if !run.ready
            && let Some(tile) = stream.tile(feet.div_euclid(IVec2::splat(16)))
        {
            assert_eq!(player.position(), feet);
            assert_eq!(
                stream.layer.travel(tile.feature.unwrap()),
                Some(ROUTE[run.visit - 1])
            );
            println!("arrival,{:?},{}", stream.layer, start.elapsed().as_micros());
            run.ready = true;
        }
    }
    if stream.loaded.len() != CAPACITY {
        return;
    }
    run.wait = 0;
    if let Some(start) = run.start.take() {
        assert_eq!(stream.layer, ROUTE[run.visit]);
        assert_eq!(player.position(), run.arrival.unwrap());
        println!(
            "resident,{:?},{}",
            stream.layer,
            start.elapsed().as_micros()
        );
    }
    run.frame += 1;
    let depart = if run.soak { 58 } else { 325 };
    match run.frame {
        1 => {
            run.gi_start = None;
            gi.mode = 0;
            clock.seek(12.);
        }
        161 => {
            clock.seek(0.);
            if matches!(stream.layer, Lava | Dungeon) {
                run.gi_start = Some(Instant::now());
                gi.mode = 2;
            }
        }
        f if f == depart && run.visit + 1 < ROUTE.len() => {
            let next = ROUTE[run.visit + 1];
            let stairs = if next as u8 > stream.layer as u8 {
                Feature::StairsDown
            } else {
                Feature::StairsUp
            };
            let feet = player.position();
            let cell = stream.nearest_stair(feet, stairs).expect("missing stair");
            run.arrival = Some(cell * 16 + 8);
            player.preview_at(cell * 16 + 8);
        }
        f if f == depart + 3 && run.visit + 1 < ROUTE.len() => {
            run.visit += 1;
            run.frame = 0;
            run.ready = false;
            run.start = Some(Instant::now());
            keys.press(KeyCode::KeyF);
        }
        f if f == depart + 3 => {
            run.lap += 1;
            run.visit = 0;
            run.frame = 0;
        }
        _ => (),
    }
}

// Sample the same resident Surface, with no screenshot allocations or game actions.
pub(super) fn soak(
    (run, stream, game): (Res<Run>, Res<Stream>, Res<Game>),
    (entities, images): (Query<Entity>, Res<Assets<Image>>),
    terrain: Res<Assets<crate::lighting::TerrainMaterial>>,
    water: Res<Assets<crate::rendering::WaterMaterial>>,
    floors: Res<Assets<crate::rendering::FloorMaterial>>,
    device: Res<RenderDevice>,
    mut exit: MessageWriter<AppExit>,
) {
    if run.frame != 53 || run.visit + 1 != ROUTE.len() {
        return;
    }
    assert_eq!(stream.layer, Surface);
    assert_eq!(stream.loaded.len(), CAPACITY);
    assert!(stream.loaded.keys().all(|&pos| stream.edits(pos) == 0));
    assert!(game.drops.is_empty());
    let rss = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let gpu = device.wgpu_device().generate_allocator_report().map(|r| {
        (
            r.allocations.len(),
            r.total_allocated_bytes,
            r.total_reserved_bytes,
        )
    });
    println!(
        "soak,{},entities={},images={},materials={}/{}/{},pending={},gpu={gpu:?},{}",
        run.lap + 1,
        entities.iter().len(),
        images.len(),
        terrain.len(),
        water.len(),
        floors.len(),
        stream.pending_count(),
        rss.lines()
            .find(|s| s.starts_with("VmRSS:"))
            .unwrap_or("n/a")
    );
    if run.lap == 49 {
        exit.write(AppExit::Success);
    }
}

pub(super) fn record(
    screen: Single<&RenderTarget, With<crate::rendering::presentation::Screen>>,
    (run, stream, game): (Res<Run>, Res<Stream>, Res<Game>),
    (sky, gi): (Res<Sky>, Res<gi::Frame>),
    (output, diagnostics): (Res<Capture>, Res<DiagnosticsStore>),
    (entities, images): (Query<Entity>, Res<Assets<Image>>),
    mut commands: Commands,
    mut last: Local<Option<Instant>>,
) {
    let now = Instant::now();
    if let Some(prev) = last.replace(now)
        && matches!(run.frame, 50..=149 | 210..=309)
    {
        let id = u64::from(run.lap) * 100000 + run.visit as u64 * 1000 + u64::from(run.frame);
        sample(&diagnostics, id, now - prev);
        let gpu = |name: &str| {
            diagnostics
                .iter()
                .find(|d| d.path().as_str() == name)
                .and_then(|d| d.value())
                .unwrap_or(f64::NAN)
        };
        println!(
            "particles,{id},{},{},{}",
            gpu("render/particle_simulation/elapsed_gpu"),
            gpu("render/particle_compact/elapsed_gpu"),
            gpu("render/particle_draw/elapsed_gpu")
        );
    }
    if !matches!(run.frame, 150 | 310) {
        return;
    }
    assert_eq!(stream.layer, ROUTE[run.visit]);
    assert_eq!(stream.layer, sky.layer);
    assert_eq!(stream.loaded.len(), CAPACITY);
    if stream.layer.underground() {
        assert_eq!(sky.sun.intensity + sky.moon.intensity, 0.);
    }
    assert_eq!(game.stats.health, crate::player::gameplay::HEARTS);
    println!("population,{:?},{:?}", stream.layer, game.population());
    let name = format!(
        "{:02}-{:?}-{}",
        run.visit,
        stream.layer,
        if run.frame == 150 { "day" } else { "night" }
    );
    if let Some(start) = run.gi_start {
        // A stationary scene reuses its GI texture. Report just the rebuild.
        let gpu = |path: &str| {
            diagnostics
                .iter()
                .find(|d| d.path().as_str() == path)
                .and_then(|d| d.measurement())
                .filter(|m| m.time >= start)
                .map_or(f64::NAN, |m| m.value)
        };
        println!(
            "gi,{name},{},{},{}",
            run.lap,
            gpu("render/gi_emitted/elapsed_gpu"),
            gpu("render/gi_bounce/elapsed_gpu")
        );
    }
    let mut us: Vec<_> = stream
        .chunk_timings
        .0
        .iter()
        .map(Duration::as_micros)
        .collect();
    us.sort_unstable();
    let rss = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    println!(
        "scene,{name},lap={},entities={},images={},gi={}x{},gen_us={},{}",
        run.lap,
        entities.iter().len(),
        images.len(),
        gi.size.x,
        gi.size.y,
        us[us.len() / 2],
        rss.lines()
            .find(|s| s.starts_with("VmRSS:"))
            .unwrap_or("n/a")
    );
    let end = run.lap == 5 && run.visit + 1 == ROUTE.len() && run.frame == 310;
    if run.lap > 0 && !end {
        return;
    }
    let path = output.0.join(if end {
        "return.png".to_string()
    } else {
        format!("{name}.png")
    });
    save_screen(&mut commands, &screen, path, end);
}
