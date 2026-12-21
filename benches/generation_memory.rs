use minicraft_rust_edition::world::{Settings, generate};
use std::hint::black_box;

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

const REGION_SIDE: usize = 5;
const REGION_CHUNKS: usize = REGION_SIDE * REGION_SIDE;

fn measure<T>(name: &str, workload: impl FnOnce() -> T) {
    // This mode enables heap counters without writing a profile to disk.
    let profiler = dhat::Profiler::builder().testing().build();
    let retained = black_box(workload());
    let stats = dhat::HeapStats::get();
    drop(retained);
    let after_drop = dhat::HeapStats::get();
    drop(profiler);

    println!(
        "{name:<26} {:>6} {:>12} {:>12} {:>12} {:>12}",
        stats.total_blocks,
        stats.total_bytes,
        stats.max_bytes,
        stats.curr_bytes,
        after_drop.curr_bytes
    );
}

fn region_coordinates(index: usize) -> (i32, i32) {
    (
        (index % REGION_SIDE) as i32 - 2,
        (index / REGION_SIDE) as i32 - 2,
    )
}

fn main() {
    let settings = Settings::default();
    let bare = Settings {
        vegetation: 0.0,
        ..settings
    };
    println!("Generation heap payload (bytes, seed {}):", settings.seed);
    println!(
        "{:<26} {:>6} {:>12} {:>12} {:>12} {:>12}",
        "Workload", "Allocs", "Allocated", "Peak live", "Retained", "After drop"
    );
    measure("Origin (retained)", || generate(&settings, 0, 0).unwrap());
    measure("Region (one at a time)", || {
        for i in 0..REGION_CHUNKS {
            let (x, y) = region_coordinates(i);
            black_box(generate(&settings, x, y).unwrap());
        }
    });
    for (name, settings) in [
        ("Region (retained)", settings),
        ("Region (bare, retained)", bare),
    ] {
        measure(name, || {
            std::array::from_fn::<_, REGION_CHUNKS, _>(|i| {
                let (x, y) = region_coordinates(i);
                generate(&settings, x, y).unwrap()
            })
        });
    }
}
