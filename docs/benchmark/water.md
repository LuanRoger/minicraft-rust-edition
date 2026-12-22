# Water rendering benchmarks

These are historical measurements. Direct presentation, the launch flags,
full and quarter reflection resolution, and glint glow are no longer available
in the current build. See the [water plan](../water.md#stage-6--presentation-and-quality-controls)
for the retained controls.

For the release frame timings and screenshots before the water changes,
see the [Water Stage 0 baseline](../experiments/water-baseline.md).

## Water presentation

Stage 6 compared the optional glint glow at strength 0.65 against the
default (off). Both used half-resolution hardware reflections, seed 42,
the [baseline routes and hardware](../experiments/water-baseline.md#captures-and-timing-protocol),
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

The [glow crop](../experiments/water-glint-glow.png) compares off and on at
the same fixed phase. The shader clips land before applying glow. In the
full wet image 221,793 pixels changed, by at most 16 levels per 8-bit
channel. The [inspection views](../experiments/water-inspection.png) show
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

Stage 5 used the [baseline hardware and two camera routes](../experiments/water-baseline.md#captures-and-timing-protocol):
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
| Half | [Wet](../experiments/water-ray-wet.png) | 8.334 / 8.461 | 8.332 / 8.493 |
| Half | [Dry](../experiments/water-ray-dry.png) | 8.331 / 8.467 | 8.332 / 8.471 |
| Quarter | Wet | 8.328 / 8.509 | 8.334 / 8.476 |
| Quarter | Dry | 8.333 / 8.498 | 8.336 / 8.734 |

Each row had 930 updates per build except quarter dry with diagnostics (929).

The [mode comparison](../experiments/water-ray-modes.png) shows off,
environment and hardware across the top. Below are the hit mask, raw
reflection colors and hardware with azimuth changed from 90° to 15°.
The [resolution comparison](../experiments/water-ray-resolution.png) shows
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

The original test traced a 16 × 16 patch below an asymmetric
tree centered at Y = 40. Moving the tree from X = 8 to 24 moved the
hit silhouette, changing the incident direction changed the mask, and
removing the tree produced 256 misses. The test now uses the same
16 × 16 world-pixel patch at half resolution and checks 64 misses.

Both release builds also ran with `--no-reflections` on the grid and
`--ray-query` in grid and direct presentation. `WGPU_SETTINGS_PRIO=webgpu` on the
same Vulkan adapter disabled the logical device's ray-query feature.
With `--ray-query`, both builds then reported effective environment mode.
The debug build also logged an egui texture-binding-array warning under
this restricted feature set. Other GPU vendors and backends remain untested.

## Water refraction

Stage 4 used the [same hardware and routes](../experiments/water-baseline.md#captures-and-timing-protocol)
as Phase 3.5. Seed 42, FIFO, 1050 × 730 window, 526 × 366 grid, five
seconds stationary, 7.75 seconds sampled per release run. One run per row,
refraction and procedural caustics enabled, panels closed. Median / p95:

| Build | Start | Updates | Phase 3.5 frame (ms) | Stage 4 frame (ms) |
|---|---|---:|---:|---:|
| Default | [Wet](../experiments/water-refraction-wet.png) | 930 | 8.328 / 8.532 | 8.333 / 8.491 |
| Default | [Dry](../experiments/water-refraction-dry.png) | 930 | 8.334 / 8.448 | 8.334 / 8.464 |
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

[Frozen crops](../experiments/water-floor-comparison.png), left to right:
original floor, refraction alone, refraction with procedural caustics.
At the wet start, zero displacement with caustics off matched the atlas
path exactly. Refraction changed 8,128 physical pixels; enabling caustics
as well changed 101,521 relative to the atlas. Moving 53 world pixels
west yielded zero differences across the aligned 944 × 730 overlap.
The full frame matched after traveling to X = −5000 and returning.

## Water visual refinement

Phase 3.5 used the [Stage 0 hardware and protocol](../experiments/water-baseline.md#captures-and-timing-protocol).
Seed 42, 1050 × 730 surface, 526 × 366 target, FIFO, release builds,
five seconds stationary, 7.75 seconds sampled moving west. One run per
row with default water settings for each version. Times are median / p95.

| Build | Start | Updates | Stage 3 frame (ms) | Phase 3.5 frame (ms) |
|---|---|---:|---:|---:|
| Default | [Wet](../experiments/water-refined-wet.png) | 930 | 8.335 / 8.467 | 8.328 / 8.532 |
| Default | [Dry](../experiments/water-refined-dry.png) | 929 | 8.333 / 8.456 | 8.334 / 8.448 |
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

The [original shader crops](../experiments/water-oval-source.png) show the
atlas on the banded base, then wave shading added (top row), the isolated
specular mask and the combined surface (bottom row). The oval shapes
match the specular mask. The atlas contributes small flecks.

The [comparison crops](../experiments/water-refined-controls.png) hold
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

Stage 3 used the [baseline hardware and routes](../experiments/water-baseline.md#captures-and-timing-protocol),
seed 42, 1050 × 730 window, 526 × 366 target and FIFO. One release run
per row, default water settings, panels closed, five seconds stationary,
7.75 seconds sampled. Timings show median / p95.

| Build | Start | Updates | Frame (ms) | Wet chunk field (µs) |
|---|---|---:|---:|---:|
| Default | [Wet](../experiments/water-shore-wet.png) | 929 | 8.335 / 8.467 | 130.34 / 186.70 |
| Default | [Dry](../experiments/water-shore-dry.png) | 930 | 8.333 / 8.456 | 130.68 / 184.71 |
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

Stage 2 used the [Stage 0 protocol and hardware](../experiments/water-baseline.md#captures-and-timing-protocol)
with smooth motion and default wave and light settings. Seed 42, 1050 × 730
physical pixels, 526 × 366 target, five seconds warmup and 7.75 seconds
sampled per westward traversal. One release run per row.

| Build | Start | Updates | Median / p95 frame time (ms) |
|---|---|---:|---:|
| Default | [Wet](../experiments/water-motion-wet.png) | 930 | 8.332 / 8.441 |
| Default | [Dry](../experiments/water-motion-dry.png) | 925 | 8.338 / 12.523 |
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

Stage 1 used the [same protocol and hardware](../experiments/water-baseline.md#captures-and-timing-protocol):
seed 42, 1050 × 730 physical pixels, 526 × 366 target, five seconds warmup,
then 7.75 seconds sampled while travelling west. One release run per row.

| Build | Start | Updates | Median / p95 frame time (ms) |
|---|---|---:|---:|
| Default | [Wet](../experiments/water-depth-wet.png) | 900 | 8.319 / 17.691 |
| Default | [Dry](../experiments/water-depth-dry.png) | 568 | 16.537 / 16.899 |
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
