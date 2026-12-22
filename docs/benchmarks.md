# Terrain generation benchmarks

For the release frame timings and screenshots before the water changes,
see the [Water Stage 0 baseline](experiments/water-baseline.md).

## Water presentation

Stage 6 compared the optional glint glow at strength 0.65 against the
default (off). Both used half-resolution hardware reflections, seed 42,
the [baseline routes and hardware](experiments/water-baseline.md#captures-and-timing-protocol),
and `--release --features debug-tools` with panels closed. The 1050 × 730
window uses a 526 × 366 target. Each route ran once per setting with five
seconds stationary, then 930 updates sampled over 7.75 seconds.

| Route | Glow | Frame (ms) | Opaque CPU (µs) | Opaque GPU (µs) |
|---|---|---:|---:|---:|
| Wet | Off | 8.331 / 8.544 | 12.34 / 18.04 | 26.88 / 37.89 |
| Wet | On | 8.325 / 8.604 | 12.34 / 21.17 | 41.98 / 66.56 |
| Dry | Off | 8.330 / 8.549 | 12.33 / 17.96 | 29.44 / 38.66 |
| Dry | On | 8.337 / 8.502 | 12.43 / 19.38 | 46.34 / 68.35 |

Median / p95. Opaque timings sum the three cameras and exclude the
reflection compute pass. The effect added 15–17 µs to the median opaque
GPU time. Frame time remained FIFO-limited. This is a single-run estimate;
the glow adds no render targets or textures. The cost and brighter glints
favor leaving it off by default.

The [glow crop](experiments/water-glint-glow.png) compares off and on at
the same fixed phase. The shader clips land before applying glow. In the
full wet image 221,793 pixels changed, by at most 16 levels per 8-bit
channel. The [inspection views](experiments/water-inspection.png) show
the wet mask, depth, shore distance and normals. Turning off refraction
kept undisplaced caustics visible. Disabling foam kept the coastal crests,
and disabling coastal crests kept the foam. [Stage 5](#water-reflections)
records the reflection resolution comparison; those settings still operate
independently of the presentation scale.

With waves paused and the atlas fixed, moving 53 world pixels west across
X = 0 produced zero differences in the aligned overlap at 1050 × 730
(2× grid) and 803 × 467 (1× grid and direct). Returning from X = −5000
matched the full original frame in all three cases. Presentation tests
also exercise 4× scaling, odd sizes and fractional DPI.

## Water reflections

Stage 5 used the [baseline hardware and two camera routes](experiments/water-baseline.md#captures-and-timing-protocol):
Ryzen 7 5700X, RTX 5060, NVIDIA 620.85.02, native Vulkan, seed 42,
1050 × 730 window, 526 × 366 target, FIFO. One release traversal per
route, build and resolution. Five seconds stationary, 7.75 seconds
sampled moving west. Hardware mode, northward rays, 20° elevation,
16-tile maximum, one ray per wet reflection texel, one bounce.

Frame median / p95 in ms. The default build here has `--ray-query`
enabled explicitly. See [Stage 4](#water-refraction) for the baseline.

| Dimensions | Start | Default | `debug-tools` |
|---|---|---:|---:|
| Full | Wet | 8.327 / 8.494 | 8.333 / 8.512 |
| Full | Dry | 8.335 / 8.493 | 8.335 / 8.511 |
| Half | [Wet](experiments/water-ray-wet.png) | 8.334 / 8.461 | 8.332 / 8.493 |
| Half | [Dry](experiments/water-ray-dry.png) | 8.331 / 8.467 | 8.332 / 8.471 |
| Quarter | Wet | 8.328 / 8.509 | 8.334 / 8.476 |
| Quarter | Dry | 8.333 / 8.498 | 8.336 / 8.734 |

Each row had 930 updates per build except quarter dry with diagnostics (929).

The [mode comparison](experiments/water-ray-modes.png) shows off,
environment and hardware across the top. Below are the hit mask, raw
reflection colors and hardware with azimuth changed from 90° to 15°.
The [resolution comparison](experiments/water-ray-resolution.png) shows
full, half and quarter dimensions with the same frozen surface. Half
retains more silhouette detail than quarter and is the hardware preset.
Environment remains the default. Frozen half-resolution captures matched
across all 944 × 730 overlapping pixels after moving 53 world pixels west
across X = 0. After eviction at X = −5000 and return, all pixels matched.

Separate `debug-tools` measurements with panels closed. CPU and GPU
durations in µs, median / p95. `water_trace` includes binding and dispatch;
opaque GPU totals sum all three cameras and exclude tracing.

| Resolution | Route | Batches | Trace CPU | Trace GPU | Opaque GPU |
|---|---|---:|---:|---:|---:|
| Full | Wet | 892 | 16.91 / 21.71 | 24.32 / 41.22 | 26.62 / 38.14 |
| Full | Dry | 902 | 16.21 / 22.20 | 26.88 / 41.47 | 28.67 / 38.14 |
| Half | Wet | 906 | 16.15 / 21.93 | 17.15 / 25.86 | 26.88 / 38.14 |
| Half | Dry | 912 | 16.75 / 21.57 | 17.92 / 25.60 | 28.42 / 37.63 |
| Quarter | Wet | 908 | 16.78 / 22.50 | 15.62 / 21.50 | 26.37 / 37.63 |
| Quarter | Dry | 903 | 17.11 / 25.85 | 14.85 / 21.25 | 28.67 / 38.40 |

The active 3 × 3 region contained 3,784–3,924 proxies on the wet route
and 3,876–4,023 on the dry route. Three TLAS builds per timed traversal
gave 18 samples: CPU 316.71 / 499.48 µs and GPU 122.37 / 127.74 µs.
The five available startup BLAS measurements ranged from 98.30 to 99.84 µs
on GPU. CPU startup includes shader and pipeline creation: 63.83 ms on
the first run and 1.26–1.38 ms on four subsequent runs. Switching back
to hardware recreates these resources and may hitch.

The RGBA8 storage image uses 770,064 bytes at full (526 × 366), 194,304
at half (264 × 184) and 49,476 at quarter (133 × 93), including space
for partial edge cells. The packed scene mask uses 12,800 bytes.
Driver allocations, acceleration structure memory, peak memory, worker
derivation and upload times were not separately measured. Timing spans
exclude queue submission. FIFO pacing, logging and one run per setting
limit comparisons.

Run the fixed-patch GPU check explicitly on a supported device:

```sh
cargo test --locked --bin minicraft-rust-edition offscreen_tree -- --ignored
```

The actual compute shader traced a 16 × 16 patch below an asymmetric
tree centered at Y = 40. Moving the tree from X = 8 to 24 moved the
hit silhouette, changing the incident direction changed the mask, and
removing the tree produced 256 misses.

Both release builds also ran with `--no-reflections` on the grid and
`--ray-query` in grid and direct presentation. `WGPU_SETTINGS_PRIO=webgpu` on the
same Vulkan adapter disabled the logical device's ray-query feature.
With `--ray-query`, both builds then reported effective environment mode.
The debug build also logged an egui texture-binding-array warning under
this restricted feature set. Other GPU vendors and backends remain untested.

## Water refraction

Stage 4 used the [same hardware and routes](experiments/water-baseline.md#captures-and-timing-protocol)
as Phase 3.5. Seed 42, FIFO, 1050 × 730 window, 526 × 366 grid, five
seconds stationary, 7.75 seconds sampled per release run. One run per row,
refraction and procedural caustics enabled, panels closed. Median / p95:

| Build | Start | Updates | Phase 3.5 frame (ms) | Stage 4 frame (ms) |
|---|---|---:|---:|---:|
| Default | [Wet](experiments/water-refraction-wet.png) | 930 | 8.328 / 8.532 | 8.333 / 8.491 |
| Default | [Dry](experiments/water-refraction-dry.png) | 930 | 8.334 / 8.448 | 8.334 / 8.464 |
| `debug-tools` | Wet | 929 | 8.323 / 8.552 | 8.333 / 8.515 |
| `debug-tools` | Dry | 930 | 8.325 / 8.584 | 8.331 / 8.629 |

Opaque 2D timings in µs summed by timestamp across all three cameras:

| Start | Batches | CPU | GPU | Phase 3.5 GPU (two cameras) |
|---|---:|---:|---:|---:|
| Wet | 915 | 12.06 / 17.51 | 23.55 / 34.30 | 14.59 / 23.81 |
| Dry | 899 | 13.56 / 23.17 | 25.86 / 34.56 | 15.87 / 32.00 |

The median GPU sum increased by 9–10 µs. These totals include the new
camera and surface changes. FIFO pacing and single runs limit frame-time
comparisons. The 534 × 374 floor target adds 798,864 bytes of color
texels, excluding intermediate attachments, alignment and driver overhead.
The chunk textures are shared. Peak GPU memory was not measured.

[Frozen crops](experiments/water-floor-comparison.png), left to right:
original floor, refraction alone, refraction with procedural caustics.
At the wet start, zero displacement with caustics off matched the atlas
path exactly. Refraction changed 8,128 physical pixels; enabling caustics
as well changed 101,521 relative to the atlas. Moving 53 world pixels
west yielded zero differences across the aligned 944 × 730 overlap.
The full frame matched after traveling to X = −5000 and returning.

## Water visual refinement

Phase 3.5 used the [Stage 0 hardware and protocol](experiments/water-baseline.md#captures-and-timing-protocol).
Seed 42, 1050 × 730 surface, 526 × 366 target, FIFO, release builds,
five seconds stationary, 7.75 seconds sampled moving west. One run per
row with default water settings for each version. Times are median / p95.

| Build | Start | Updates | Stage 3 frame (ms) | Phase 3.5 frame (ms) |
|---|---|---:|---:|---:|
| Default | [Wet](experiments/water-refined-wet.png) | 930 | 8.335 / 8.467 | 8.328 / 8.532 |
| Default | [Dry](experiments/water-refined-dry.png) | 929 | 8.333 / 8.456 | 8.334 / 8.448 |
| `debug-tools` | Wet | 929 | 8.331 / 8.464 | 8.323 / 8.552 |
| `debug-tools` | Dry | 930 | 8.332 / 8.558 | 8.325 / 8.584 |

Opaque 2D pass in µs, summed across cameras, panels closed:

| Start | Batches | CPU | GPU | Stage 3 GPU |
|---|---:|---:|---:|---:|
| Wet | 915 | 7.80 / 12.32 | 14.59 / 23.81 | 11.52 / 14.34 |
| Dry | 916 | 7.94 / 13.66 | 15.87 / 32.00 | 11.78 / 15.87 |

GPU medians rose 3–4 µs for the whole pass. FIFO frame medians stayed
near 8.33 ms. Logging, single samples and the previous dry run's concurrent
work limit attribution. Chunk field storage and upload sizes are unchanged.

The [original shader crops](experiments/water-oval-source.png) show the
atlas on the banded base, then wave shading added (top row), the isolated
specular mask and the combined surface (bottom row). The oval shapes
match the specular mask. The atlas contributes small flecks.

The [comparison crops](experiments/water-refined-controls.png) hold
camera, lighting, atlas frame and procedural phase fixed. Top: original
bands and continuous absorption. Middle: sine waves alone at amplitudes
1.0 and 0.42. Bottom: normal preview and absorption disabled. Compare
the middle right to the top right for the contribution of surface noise.

With procedural time paused and the atlas fixed, moving 53 world pixels
west across X = 0 produced zero differences over 944 × 730 aligned pixels.
After moving to X = −5000 and returning, all 1050 × 730 pixels matched.
Additional seed 42 views at X = −520, 0 and 520 and Y = 50, 410 and
770 covered narrow channels, ponds, diagonal banks and open water.

## Water shoreline

Stage 3 used the [baseline hardware and routes](experiments/water-baseline.md#captures-and-timing-protocol),
seed 42, 1050 × 730 window, 526 × 366 target and FIFO. One release run
per row, default water settings, panels closed, five seconds stationary,
7.75 seconds sampled. Timings show median / p95.

| Build | Start | Updates | Frame (ms) | Wet chunk field (µs) |
|---|---|---:|---:|---:|
| Default | [Wet](experiments/water-shore-wet.png) | 929 | 8.335 / 8.467 | 130.34 / 186.70 |
| Default | [Dry](experiments/water-shore-dry.png) | 930 | 8.333 / 8.456 | 130.68 / 184.71 |
| `debug-tools` | Wet | 930 | 8.331 / 8.464 | 128.98 / 147.59 |
| `debug-tools` | Dry | 930 | 8.332 / 8.558 | 130.13 / 139.20 |

Field timings cover 45 worker calls per run, including initial loading,
extra terrain samples, distance transform and image construction. GPU upload
time and peak allocation were not isolated. Each 66 × 66 field now holds
17,424 bytes of texels (+8,712), at most 435,600 bytes across 25 resident
wet chunks, excluding alignment, transient images and driver overhead.

Separate `debug-tools` runs summed opaque 2D timings across cameras by
timestamp, discarding the first 60 batches to exclude retained history.
Median / p95 in µs:

| Start | Batches | CPU | GPU | Stage 2 GPU |
|---|---:|---:|---:|---:|
| Wet | 923 | 7.71 / 12.62 | 11.52 / 14.34 | 9.73 / 22.27 |
| Dry | 580 | 16.72 / 41.16 | 11.78 / 15.87 | 9.47 / 28.67 |

Whole-pass GPU medians rose roughly 2 µs. FIFO frame medians stayed near
8.33 ms. Single runs, diagnostic logging and concurrent verification work
during the dry pass limit comparisons, particularly for CPU timings.

With speed zero, moving from (0, −300) to (−53, −300) produced zero
differences across 944 × 730 aligned pixels. After moving to (−5000, −300)
and returning to the start, all 1050 × 730 pixels matched the original.

## Water motion

Stage 2 used the [Stage 0 protocol and hardware](experiments/water-baseline.md#captures-and-timing-protocol)
with smooth motion and default wave and light settings. Seed 42, 1050 × 730
physical pixels, 526 × 366 target, five seconds warmup and 7.75 seconds
sampled per westward traversal. One release run per row.

| Build | Start | Updates | Median / p95 frame time (ms) |
|---|---|---:|---:|
| Default | [Wet](experiments/water-motion-wet.png) | 930 | 8.332 / 8.441 |
| Default | [Dry](experiments/water-motion-dry.png) | 925 | 8.338 / 12.523 |
| `debug-tools` | Wet | 930 | 8.332 / 8.492 |
| `debug-tools` | Dry | 930 | 8.335 / 8.777 |

Opaque 2D pass, median / p95 in µs, summed across cameras with debug panels closed:

| Start | Diagnostic batches | CPU | GPU | Stage 1 GPU |
|---|---:|---:|---:|---:|
| Wet | 909 | 7.89 / 13.63 | 9.73 / 22.27 | 9.98 / 34.05 |
| Dry | 891 | 8.93 / 22.60 | 9.47 / 28.67 | 9.73 / 16.38 |

These are whole-pass measurements. The small median differences, variable
p95s and differing FIFO cadences do not establish a speedup. Packing the
seven extra frames added 7,168 bytes of atlas texels (130 layers total).
The atlas is uploaded once. Its former 26,112-byte CPU image and 8,192
bytes of separate frame payloads no longer need to be retained after upload.

In a separate visual check with the shader clock paused, the camera moved
from (0, −300) to (−53, −300), crossing the chunk boundary at X = 0.
After shifting the captures by 106 physical pixels, all 944 × 730 overlapping
pixels matched. At a fixed camera position with the clock running, 261,726
pixels changed between captures approximately half a second apart.

## Water depth shading

Stage 1 used the [same protocol and hardware](experiments/water-baseline.md#captures-and-timing-protocol):
seed 42, 1050 × 730 physical pixels, 526 × 366 target, five seconds warmup,
then 7.75 seconds sampled while travelling west. One release run per row.

| Build | Start | Updates | Median / p95 frame time (ms) |
|---|---|---:|---:|
| Default | [Wet](experiments/water-depth-wet.png) | 900 | 8.319 / 17.691 |
| Default | [Dry](experiments/water-depth-dry.png) | 568 | 16.537 / 16.899 |
| `debug-tools` | Wet | 465 | 16.665 / 16.994 |
| `debug-tools` | Dry | 640 | 8.491 / 16.932 |

The opaque 2D pass now includes the water material. Median / p95 in µs,
aggregating both cameras as in Stage 0, with debug panels closed:

| Start | Diagnostic batches | CPU | GPU | Stage 0 GPU |
|---|---:|---:|---:|---:|
| Wet | 464 | 8.05 / 12.02 | 9.98 / 34.05 | 6.40 / 16.38 |
| Dry | 629 | 8.37 / 14.21 | 9.73 / 16.38 | 5.89 / 22.02 |

FIFO pacing varied across runs. These measurements do not isolate shader
cost or establish a change in overall throughput. The new field uses 8,712
bytes per wet chunk (66 × 66 × 2), at most 217,800 bytes for the 25 resident
chunks, excluding pending uploads, deferred frees and driver overhead.

Start captures occurred on the first update after five seconds. Matching
the two captures to Stage 0 required horizontal offsets of +6 physical
pixels (wet) and −2 (dry) from old to new. In both overlapping areas, only
pixels with the original water palette changed.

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

## Terrain presentation

These measurements describe the original fixed-size, letterboxed prototype.
The adaptive, full-window target subsequently replaced it; its rendering
cost has not yet been measured.

Measured on Linux, Ryzen 7 5700X, GeForce RTX 5060, NVIDIA 620.85.02
(Vulkan), `--release --features debug-tools`, seed 42 and default settings.
A temporary camera driver held the origin for 120 updates, then moved west
8 world pixels per update for 240 updates to (−1920, 0). Both runs used
a 1050 × 730 physical window, debug panels closed. The 480 × 270 target
occupied 960 × 540 at 2×. The camera path matches; visible area differs.

Bevy render diagnostics in microseconds, median [25th, 75th percentile]:

| Selected passes | Direct | Pixel grid |
|---|---:|---:|
| GPU opaque 2D | 12.03 [10.50, 12.29] | 5.89 [5.12, 5.89] |
| GPU transparent 2D (canvas) | — | 11.52 [10.50, 11.52] |
| GPU upscaling | 11.78 [11.52, 11.78] | 16.13 [15.87, 16.38] |
| GPU sum per update | 23.55 [22.27, 24.06] | 33.54 [33.02, 33.79] |
| CPU sum per update | 10.16 [9.12, 10.82] | 15.86 [14.27, 17.85] |

One run per mode. The probe summed both cameras' latest opaque and
upscaling entries under their shared diagnostic paths, plus the canvas
pass when present. Asynchronous readings may repeat. These are selected
pass durations, excluding presentation waits and unrelated work. The extra
target has 518,400 bytes of BGRA8 texels before driver overhead. At the time
direct rendering was the default. Captures at the start and end showed uniform
2 × 2 pixel blocks and matching static terrain in the central direct crop.
The same checks passed with a 2× window scale override.

The packed atlas went from 112 to 102 layers (28,672 to 26,112 RGBA
bytes), saving 2,560 bytes by replacing two nine-cell sand border sheets
with four cells each. The center cells were unused. On a 941 × 1030
surface, comparing baked and oriented captures at both endpoints after
pixel alignment showed differences only in animated water. The rock mask
uses 64 bytes of temporary row storage per worker and no new atlas layers.
The 256 possible neighborhoods match the previous quadrant rules. No
standalone speed improvement is claimed for tile selection.

F3 preview: 192 × 192 × 4 = 147,456 bytes (144 KiB) per pixel buffer,
excluding egui copies and GPU storage. A temporary release test drew the
nine loaded chunks centered at (−1, 0) 200 times per mode, including
allocation and drop, excluding egui submission. Median [quartiles] in µs:
terrain 19.89 [19.83, 20.00], elevation 91.22 [90.86, 92.01].
An unchanged view issues no preview texture update.
