# Chunk image and GI snapshot baseline

Measured on AMD Ryzen 7 5700X (8 cores / 16 threads), 15 GiB RAM, NVIDIA
GeForce RTX 5060 (driver 620.85.02, Vulkan), Linux 7.3.8-4-omarchy, Rust
1.100.1. Default game features, Cargo release profile. Baseline from
`d1b6d3e` plus the benchmark harness and extraction of the unchanged GI
serialization code.

## Reproduce

```sh
cargo test --locked --release --bin minicraft-rust-edition rendering_benchmarks \
    -- --ignored --nocapture --test-threads=1
cargo test --locked --release --bench rendering_memory rendering_heap_baseline \
    -- --ignored --nocapture --test-threads=1
```

Filter by `rendering_cpu_baseline` to run timings without Vulkan. Run the
heap command by itself: DHAT measures allocations process-wide.

- **Chunk images:** seed 42, chunk `(0, 0)`, normal terrain view. Tiles and
  wet water/shore use the same generated 64×64 chunk and neighbor sampler
  as streaming. Terrain generation and fixture setup are outside the timer.
- **GI snapshots:** seed 42, 25 resident chunks from `(-2, -2)` to `(2, 2)`,
  domain centered at world origin, four world pixels per cell and three
  synthetic emissive sources. The workload rebuilds the RGBA32F snapshot
  and wraps it in `Arc`. Serialization runs separately from a fixed
  snapshot. No invalidation checks, compute dispatches or compositing.
- **Uploads:** chunk timings include fresh texture creation and data
  upload through Bevy's `RenderDevice`, without view or sampler creation.
  GI writes already serialized data to a reused GPU buffer. Each sample
  submits and waits for completion. Empty submit/wait provides context;
  the measurements are end-to-end latency, including host and driver work,
  not GPU timestamps or frame-time attribution. Game uploads can overlap
  with other work.

## Timing

Ten warmups and 60 samples per workload, repeated in three processes.
Ranges are the lowest and highest per-run medians and p95s, rounded to
whole microseconds. No allocator instrumentation. Host activity and
cache effects can change the tail; the ranges are not confidence intervals.

| Workload | Payload (bytes) | Median (µs) | p95 (µs) |
| --- | ---: | ---: | ---: |
| Chunk tile image | 131,072 | 432–435 | 436–563 |
| Chunk water + shore image | 17,424 | 93 | 95–124 |
| GI snapshot 288×256 | 1,179,648 | 75 | 83–102 |
| GI serialization 288×256 | 1,179,648 | 57–58 | 62–64 |
| GI snapshot 688×528 | 5,812,224 | 132–135 | 146–184 |
| GI serialization 688×528 | 5,812,224 | 282–285 | 288–362 |
| Chunk tile texture create + upload | 131,072 | 45–47 | 49–53 |
| Chunk water texture create + upload | 17,424 | 31–36 | 35–44 |
| Empty submit + wait | 0 | 22–24 | 24–29 |
| GI buffer upload 288×256 | 1,179,648 | 139–140 | 146–150 |
| GI buffer upload 688×528 | 5,812,224 | 571–572 | 576–641 |

## CPU heap

One isolated operation per row. Counts start after fixture setup. Retained
means live at return; all measured bytes were freed when the output was
dropped. This excludes fixture memory, other resident chunks or snapshots,
driver staging, GPU memory and process RSS.

| Workload | Allocations | Total / peak live (bytes) | Retained (bytes) |
| --- | ---: | ---: | ---: |
| Chunk tile image | 2 | 262,144 | 131,072 |
| Chunk water + shore image | 3 | 28,376 | 17,424 |
| GI snapshot 288×256 | 2 | 1,179,688 | 1,179,688 |
| GI serialization 288×256 | 1 | 1,179,648 | 1,179,648 |
| GI snapshot 688×528 | 2 | 5,812,264 | 5,812,264 |
| GI serialization 688×528 | 1 | 5,812,224 | 5,812,224 |

## Follow-up priorities

These are proposed experiments; the baseline contains no optimization.
Change one factor at a time, rerun the commands above with the same
fixtures, and compare heap and timing results separately.

1. **GI:** test a checked byte view of the existing snapshot for upload.
   At 688×528, this could remove a 5.5 MiB temporary allocation and the
   measured serialization work each time the snapshot changes. Keep the
   Vulkan CPU-reference comparison as the correctness gate.
2. **Chunk tiles:** profile `visit_tiles` versus packing and copying. The
   temporary packed array costs 128 KiB per image, but the timings do not
   establish how much of the 0.43 ms is spent on the copy. Measure before
   replacing Bevy's image helper.
3. **Frame impact:** measure rebuild counts, upload bytes and frame p95
   along the same camera path before changing upload scheduling. The
   synchronized microbenchmarks cannot predict the benefit of batching.
   Use F2 for frame and chunk history, F4 for render pass timings and
   logical target size, and F6/F7 to reproduce lighting and water settings.
