// Compile the game workloads with DHAT only in this harness. Timing uses
// the regular game test binary and its uninstrumented allocator.
include!("../src/main.rs");

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

fn measure<T>(label: &str, workload: impl FnOnce() -> T) {
    let profiler = dhat::Profiler::builder().testing().build();
    let result = std::hint::black_box(workload());
    let stats = dhat::HeapStats::get();
    drop(result);
    let after_drop = dhat::HeapStats::get().curr_bytes;
    drop(profiler);
    println!(
        "{label:<32} {:>6} {:>12} {:>12} {:>12} {:>12}",
        stats.total_blocks, stats.total_bytes, stats.max_bytes, stats.curr_bytes, after_drop
    );
}

#[test]
#[ignore = "opt-in release heap benchmark; run alone"]
fn rendering_heap_baseline() {
    use lighting::gi::benchmark::*;
    let settings = world::Settings::default();
    let (tiles, water) = rendering_benchmarks::chunk_fixture(&settings);
    println!(
        "{:<32} {:>6} {:>12} {:>12} {:>12} {:>12}",
        "Workload", "Allocs", "Allocated", "Peak live", "Retained", "After drop"
    );
    measure("chunk tiles", tiles);
    measure("chunk water + shore", water);
    let mut snapshot = snapshot_fixture();
    for size in DOMAINS {
        let scene = snapshot(size);
        measure(&format!("GI snapshot {size}"), || snapshot(size));
        measure(&format!("GI serialization {size}"), || scene_bytes(&scene));
    }
}
