# Terrain generation benchmarks

## Overworld landmarks

Ryzen 7 5700X, Linux 7.3.10-6-omarchy, Rust 1.100.1, optimized `bench`
profile. Criterion compared the default seed at the origin and across the same
signed 5 × 5 chunk region (`-2..=2` on both axes), with 30 samples, a one-second
warmup and a three-second measurement target. Threads were not pinned.

| Workload | Before, time estimate | With landmarks | Criterion time change (95% CI) |
| --- | ---: | ---: | ---: |
| Origin | 632.04 µs | 625.62 µs | −0.47% to +0.36% |
| 25 chunks | 17.015 ms | 17.447 ms | +1.85% to +3.13% |
| 25 chunks, vegetation off | 16.025 ms | 16.386 ms | +1.79% to +2.73% |

Vegetation off still generates landmarks. The chunk allocation is unchanged:
43,560 bytes for 66 × 66 cells at ten bytes each, confirmed with the separate
`generation_memory` benchmark. The timing run measures generator
throughput for one seed and does not measure renderer or frame time.

## Generator benchmarks

For the latest generator results see [the optimization comparison](#optimization-comparison).
The original Phase 1.4 measurements below are retained for reference.

The Criterion benchmark calls the same `world::generate` function as the game.
Run it with default features disabled to build only the generator:

```sh
CRITERION_HOME=target/criterion cargo bench --locked --no-default-features --bench generation -- --save-baseline phase-1-4
```

To compare a change on the same machine, use `--baseline phase-1-4` instead
of `--save-baseline phase-1-4`. The named baseline is stored locally under
`target/criterion/`.

## Workload

- Seed `42`, OpenSimplex2 fBm (frequency `0.021`, 4 octaves, lacunarity `2.0`,
  gain `0.5`) and OpenSimplex2 domain warp (frequency `0.012`, amplitude `12`).
- Terrain thresholds `[0.28, 0.40, 0.46, 0.80]`. Vegetation density is `1.0`
  unless explicitly disabled (`0.0`).
- In the original baseline each 64 × 64 chunk sampled 68 × 68 elevation values including padding.
  The 25-chunk case traverses `[-2, 2] × [-2, 2]` in row order, with 102,400
  interior tiles and 115,600 elevation samples per iteration.
- Timings include generator setup, allocation, terrain and plant placement,
  and dropping each chunk. The benchmark calls the generator serially;
  it excludes Bevy's worker pool, tile selection, rendering, GPU upload and egui.

## Baseline results

Measured December 21, 2026 on Linux `7.3.8-4-omarchy`, AMD Ryzen 7 5700X
(8 cores / 16 threads), 15.5 GiB RAM, governor `performance`. The process
was pinned to logical CPU 2 with `taskset -c 2`. Rust `1.100.1` on
`x86_64-unknown-linux-gnu`, Criterion `0.8.2`, optimized Cargo `bench`
profile with no custom `RUSTFLAGS`. Criterion used a 3-second warmup,
100 samples per case and a 95% confidence interval.

| Workload | Time per iteration (95% CI) | Estimated throughput |
|---|---:|---:|
| Origin chunk `(0, 0)` | 390.56 µs (390.00–391.11 µs) | 2,560 chunks/s |
| 25-chunk region, default | 11.007 ms (10.987–11.033 ms) | 2,271 chunks/s |
| Same region, vegetation disabled | 9.671 ms (9.605–9.755 ms) | 2,585 chunks/s |

The default region averaged about 440 µs per chunk across the traversal.
A repeat with unchanged generator code measured 392.91 µs, 10.961 ms,
and 10.124 ms respectively. The default cases were within 1% of the first
run; the case without vegetation varied by about 4.7%, so small differences
for that workload should be checked across multiple runs. These numbers do not
predict frame time or the latency of the parallel streamer.

## Generation heap usage

Run the allocator-instrumented benchmark separately from the timing benchmark:

```sh
cargo bench --locked --no-default-features --bench generation_memory
```

Dhat records allocation counts and requested heap bytes during each workload.
The inputs match the timing baseline; the retained region stores its 25 chunk
handles in a fixed-size array on the stack. Peak live bytes include temporary
allocations if present. Retained bytes are measured after generation but
before dropping the workload result. These figures exclude allocator metadata,
stack use, profiler overhead, Bevy, and GPU memory.

Measured on the same Linux x86-64 system and optimized Cargo `bench` profile:

| Workload | Allocations | Allocated bytes | Peak live bytes | Retained bytes | Live bytes after drop |
|---|---:|---:|---:|---:|---:|
| Origin, keep the chunk | 1 | 36,992 | 36,992 | 36,992 | 0 |
| 25 chunks, drop each before the next | 25 | 924,800 | 36,992 | 0 | 0 |
| 25 chunks, keep all | 25 | 924,800 | 924,800 | 924,800 | 0 |
| 25 chunks, keep all, vegetation disabled | 25 | 924,800 | 924,800 | 924,800 | 0 |

On this build each tile uses 8 bytes, including layout padding. A chunk
reserves 32 KiB for interior tiles and about 4.1 KiB for its two padding
rings. Vegetation state is stored inline, so disabling placement changes
generation time without shrinking the buffers.

## Original in-game memory

F2 reports Bevy's sampled process RSS and the highest RSS in its recent
history. The CPU buffer breakdown uses reserved capacity for currently loaded
world tiles, Bevy tile records, CPU copies of the packed per-chunk textures,
and the shared atlas and water frames. The breakdown is a subset of process
memory; it excludes pending tasks, allocator overhead, and GPU allocations.

At 25 loaded chunks the running debug build reported about **13.44 MiB**
of tracked CPU buffers: **0.88 MiB** world tiles, **9.38 MiB** render tile
records, **3.13 MiB** chunk texture backing, and **60 KiB** shared pixels.

## Optimization comparison

December 21, 2026, same hardware, toolchain, CPU affinity, settings and
Criterion sampling as above. The **before** measurements were taken after
splitting the modules, with the generation algorithm from `afb5718`.
The following commands save a local baseline on the old code and then
compare the changed code against it. Run the heap benchmark on both revisions.

```sh
# Before changes
CRITERION_HOME=target/criterion taskset -c 2 cargo bench --locked --no-default-features --bench generation -- --save-baseline refactor
# After changes
CRITERION_HOME=target/criterion taskset -c 2 cargo bench --locked --no-default-features --bench generation -- --baseline refactor
```

| Serial generation | Before (95% CI) | After (95% CI) | Time reduction¹ |
|---|---:|---:|---:|
| Origin | 392.32 µs (391.20–393.85) | 355.09 µs (354.52–355.76) | 9.5% |
| 25 chunks | 10.823 ms (10.813–10.836) | 10.051 ms (10.045–10.061) | 7.1% |
| 25 chunks, bare | 9.499 ms (9.482–9.521) | 9.062 ms (9.042–9.090) | 4.6% |

¹ Ratios of displayed time estimates. A second full run measured 361.93 µs,
10.136 ms and 9.047 ms respectively. Criterion reported an improvement in
all three cases on both runs. These measurements cover the CPU generator only.

The generator initially sampled 4,624 cells per chunk. It now stores 4,356
and samples additional neighbors only for plant candidates along the margin.
Forest noise is skipped for sand and for grass cells that fail the spacing
test. A short intermediate run with compact rows and lazy border sampling
measured 10.397 ms for the default region before moving the spacing test
ahead of the forest sample. The existing Bevy task pool already runs
independent chunks, so this change adds no second worker pool.

A temporary release comparison against `afb5718` checked every exposed
tile including the margin in the 25-chunk region for seeds `42`, `-73`, `0`
and `1024`, at vegetation densities `0`, `1` and `2`. All 1,306,800 samples
matched for elevation bits, terrain and vegetation.

### Heap and live buffers

| Dhat workload | Allocations | Allocated bytes | Peak live bytes | Retained bytes | After drop |
|---|---:|---:|---:|---:|---:|
| Origin | 1 | 26,136 | 26,136 | 26,136 | 0 |
| Region, one at a time | 25 | 653,400 | 26,136 | 0 | 0 |
| Region, retained | 25 | 653,400 | 653,400 | 653,400 | 0 |
| Bare region, retained | 25 | 653,400 | 653,400 | 653,400 | 0 |

The pre-change heap run reproduced the Phase 1.4 figures. Separating the
fields within each row removes the alignment gaps between tiles (8 to 6
bytes per stored cell). Together with the smaller margin this reduces
retained world heap by **29.3%** with one allocation per chunk.

| F2 tracked CPU buffers, 25 settled chunks | Phase 1.4 | After |
|---|---:|---:|
| World tiles | 903.1 KiB | 638.1 KiB |
| Editable tile records | 9,600 KiB | 0 KiB |
| Packed chunk pixels retained after extraction | 3,200 KiB | 0 KiB |
| Shared atlas and water frames | 60 KiB | 36 KiB |
| Total | 13,763.1 KiB | 674.1 KiB |

The running debug build showed a **95.1% reduction in tracked CPU buffers**
after extraction. Workers pack static chunk images directly for Bevy's
tilemap material, avoiding persistent editable records. The renderer takes
ownership of the chunk pixels. The atlas reserves its final size up front.
These changes leave GPU texture storage in use. The table excludes transient
worker allocations, engine overhead and other process memory; it does not
establish an equivalent reduction in RSS, VRAM or frame time.

### Build scope

Replacing Bevy's `2d` feature bundle with the required window, task, logging
and sprite rendering features reduced distinct normal dependency names on
Linux from 350 to 282 (`cargo tree --locked -e normal --prefix none | cut -d' ' -f1 | sort -u | wc -l`).
Gizmos and system diagnostics are enabled by `debug-tools`. No clean build
time comparison was made.
