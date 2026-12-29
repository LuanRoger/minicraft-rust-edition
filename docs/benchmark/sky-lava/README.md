# Looking down through clouds and into lava

Seed 42, native Vulkan, 1280×720. Left: `ce5ca41` with the capture
driver added. Right: the same camera, clock, simulation tick and zoom
with the new materials. Open the PNGs at native size to see the pixel grid.

| Scene | Before | After |
| --- | --- | --- |
| Sky · noon · 2× | ![Blue gaps](before-Sky-090.png) | ![Two cloud depths below the crossing](after-Sky-090.png) |
| Sky · 17:21 · 2× | ![Gray gaps at sunset](before-Sky-210.png) | ![Sunlit crowns and purple undersides](after-Sky-210.png) |
| Sky · midnight · 1× | ![Night at chunk 63](before-Sky-460.png) | ![Moonlit banks below the paths](after-Sky-460.png) |
| Lava · 2× | ![Bright flecks across a pool](before-Lava-090.png) | ![Cooling edges, hot seams and a nearby gem vein](after-Lava-090.png) |
| Lava · contact · 3× | ![Original contact](before-Lava-250.png) | ![Contact damage and the original HUD](after-Lava-250.png) |

## Sky

The original blue bands gave few depth cues. The supplied
[reference](https://github.com/MinicraftPlus/minicraft-plus-revived/tree/65420db46b8a32fdc81182d1eb7468e959051671)
separates `CloudTile` from `InfiniteFallTile` and scrolls a cloud
background below them. The 16×16 cloud swatch, 24×24 border, inside
corners and ore remain the solid layer. The renderer extends the southern
border's alpha mask by 5–7 logical pixels with cool shaded bands. Three
bits in each void tile describe its northern neighbors, including across
chunk seams. The extension is visual; movement still stops at the tile edge.

![Overlapping lobes, single density surface, six samples, final three samples](sky-studies.png)

From left: overlapping round lobes looked evenly spaced; their first
undersides also detached at cutouts. A single density threshold with
directional relief gave sharper, flatter sheets. Six front-to-back samples
gave depth but softened the outlines. Three samples retained lit tops
and shaded bases while leaving more clear air. This is an oblique
integration through a shaped 2D density field, with a second tap toward
the light at each height. A distant two-octave haze layer moves separately.
Only exposed sky pixels do this work. Color comes from the existing
sun, moon, horizon and zenith, with quantized transmission and lighting.

![Same Sky opening, half a second between crops](Sky-motion.png)

The [plane offsets](../../../src/lighting/clouds.rs) use 1/2 and 3/16 of
camera travel and 3/4 and 1/4 of the integrated wind displacement.
Compute projected global camera positions in f64, reduce modulo the
4096-cell noise period, then subtract the local camera before conversion
to f32. Shapes use integer frequency ratios. A single extra RGBA32F
texel in the shared light map carries both offsets, cleared on other layers.

## Lava

The reference uses connected fluid borders, a two-color 16×128 strip,
local emission and contact damage. The prior shader pushed every animated
fleck toward white. The [material](../../../src/shaders/environments.wesl)
retains all eight frames and the ash border. Slow independent phase
offsets warp a 32-pixel field; finer eddies and grain split the cooler
skin along bright contours. Small bubbles swell and collapse on hot
patches. The 128-second loop contains whole cycles of all phases, bubble
rates and the 6 fps artwork. The existing soil offset keeps the field
continuous through rebases. The Dungeon branch keeps its original shader,
clock and source strength.

![First cooling curve, adjusted channels, final crust](lava-studies.png)

The first version cooled some isolated pools to a flat dark red. Reducing
the boundary penalty preserved the hazard cue. The final mix restores
some dark plates, with grain inside them and brighter fractures.

![Same pool, half a second between crops](Lava-motion.png)

![Narrow channels before and after](channel.png)

The existing two bits per corner measure neighboring lava coverage.
Interpolated coverage controls cooling and contact light on the banks;
the same moving coarse field modulates nearby stone and minerals. Each
existing shore light stores one extra byte: the sum of its four counts.
This adjusts both shadowed local lights and the optional radiance-cascade
source strength. Their steady gain lets the GI scene stay cached while
the surface moves. This separates fast local variation from slow indirect
fill. The GI image below uses one bounce in both builds.

![One-bounce illumination near gems before and after](gi.png)

Existing GPU ember sites, object occlusion, bloom and the player light
remain active. No new full-screen pass, target, compute pipeline, history,
texture sheet or dependency. Water's reflected scene and wave normals
would couple the material to a separate surface pass; the molten emissive
palette already provides the highlights. I left reflections and distortion
out to preserve the character and wall silhouettes. Neither was timed.
Generation, hazards, drops, input and the reference checkout are unchanged.

## Motion, isolation and verification

The [materials replay](../../../src/debug/capture/materials.rs) records
15 frames per environment, including a stationary second, movement into
lava, zoom changes and a frozen pan. At 60 Hz, mean absolute RGB changes
from frame 90 to 91 / 96 / 120 / 150 were **0.075 / 0.433 / 2.011 / 3.807**
for Sky and **0.052 / 0.314 / 2.030 / 3.033** for Lava, on an 8-bit scale.
The crops above show the same view at 90, 120 and 150.

- The camera moves one logical pixel per frame through x = 64512, chunk
  +63. The replay asserts the origin changes at frame 376. Shift the
  earlier image left two display pixels and compare the overlapping
  region inside `[100,1180) × [96,595)`. Mean absolute channel difference
  at 375→376 / 376→377: Sky **0.420 / 0.433**, Lava **0.002 / 0.003**.
  The lower clouds continue moving relative to the aligned foreground.
  No discontinuity stood out at the crossing.
- Across 360→392 the expected screen shifts are 12, 32 and 64 pixels.
  In 480 non-overlapping 32×32 blocks starting at (90,100), minimum RGB
  error picked those shifts in 36, 189 and 255 Sky blocks respectively;
  476 Lava blocks picked 64. Uniform and mixed blocks are ambiguous.
  At frames 90 and 250 all horizontal and vertical color changes between
  display rows 90 and 599 fell on a single grid phase per axis at 2×
  and 3× respectively. The HUD has its own scale.
- The existing Surface comparator passed, including rain, crossing and
  return. On the stair route, asynchronous loads change animation times.
  Against the first baseline run, max frame mean absolute channel error
  over three final runs was 0.441 Surface, 0.034 Iron, 0.040 Gold and
  0.004 Dungeon; repeat baselines reached 0.372, 0.034, 0.035 and 0.004.
  Inspected the returning Surface and cave frames; no material carryover
  was visible. All 30 material frames matched pixel-for-pixel on a second
  run. Frame 90 also matched in both layers with ray queries disabled
  on the same adapter.
- Formatting, all-target Clippy with warnings denied and locked tests
  passed in all three feature sets. The 13 opt-in release tests passed,
  including Vulkan GI, particle readback, ray queries, shadows and streaming
  crossings. Ran the default release with inventory input, the debug
  release with F3/F6, gameplay replays and actual stair input through all
  six layers. Tests cover signed rebases, border neighbors, light gains,
  resource reclamation, regeneration, persistence and hazard cooldown.
  The contact replay also checks the damage notice and health loss.

## Release measurements

Ryzen 7 5700X, 16 GiB RAM, GeForce RTX 5060 8 GiB, driver 620.85.02,
Vulkan, Linux 7.3.10, Rust 1.100.1, Bevy 0.20.1. `--release --features
debug-tools`, seed 42, 640×360 logical canvas, 1280×720 presentation,
25 resident chunks, environment water reflections and 65,536 particle
slots. No allocation instrumentation in the timing runs.

Three baseline and three final processes, alternating, six round trips
each. Pooled median / p95 in ms. Each environment has 3,600 samples per
build: Sky visits 01 (both windows), Lava 05 and 07 (day, GI off).
Wall is the frame interval; CPU and GPU cover the camera command buffers
using the existing diagnostic spans. The material shares the terrain draw,
so none of these is a standalone shader timer.

| Measurement | Before | After |
| --- | ---: | ---: |
| Sky wall | 1.236 / 1.664 | 1.396 / 1.750 |
| Sky camera CPU | 0.211 / 0.250 | 0.208 / 0.248 |
| Sky camera GPU | 0.240 / 0.281 | 0.287 / 0.296 |
| Lava wall | 1.188 / 1.455 | 1.201 / 1.486 |
| Lava camera CPU | 0.209 / 0.245 | 0.209 / 0.246 |
| Lava camera GPU | 0.257 / 0.263 | 0.254 / 0.268 |
| Lava GI emitted pass, 36 rebuilds | 0.296 / 0.300 | 0.296 / 0.298 |
| Lava GI bounce pass, 36 rebuilds | 0.300 / 0.302 | 0.300 / 0.305 |
| Stair input to paired tile, 180 trips | 4.093 / 4.990 | 4.181 / 5.433 |
| Stair input to all 25 chunks | 18.197 / 22.203 | 18.311 / 22.601 |

Median GPU particle simulation / compaction / draw in µs: Sky
8.7 / 8.2 / 1.0 → 9.0 / 8.4 / 1.0; Lava 8.7 / 8.2 / 1.8 in both.
Sky camera GPU run medians ranged 0.239–0.277 before and 0.287–0.289
after. Surface visit 02 also moved from 0.303 to 0.334 pooled median.
GPU clocks were uncontrolled. The observed Sky increase of 0.047 ms
includes that variability. Lava shows no clear practical speed change.
Single exploratory runs of the lobe, threshold and six-sample Sky
prototypes measured 0.282, 0.284 and 0.264 ms respectively. A separate
verification run after consolidating screenshot saving measured 0.250 ms
Sky and 0.301 ms Surface. These runs cannot resolve the cost of each
sample. Three samples gave the preferred
contours with fewer density evaluations. Test more GPU classes and large
openings at 1× before adding quality controls.

## Repeated-transition memory

`soak` follows the [stair route](../../../src/debug/capture/layers.rs)
50 times (500 transitions), with no screenshots, mining, drops or GI
toggles. Each visit waits for all chunks, then dwells for about 60 frames.
Sample the last Surface stop of each lap. Treat the first ten laps as
warm-up. RSS from Linux `/proc/self/status`, MiB:

| Process | Lap 1 | 10 | 20 | 30 | 40 | 50 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original renderer | 631 | 744 | 747 | 748 | 810 | 811 |
| Revised | 489 | 691 | 693 | 777 | 784 | 785 |
| Revised, repeat | 513 | 655 | 678 | 680 | 684 | 685 |
| Revised, WebGPU feature priority | 287 | 388 | 398 | 401 | 473 | 475 |
| Original, jemalloc probe | 546 | 700 | 701 | 701 | 701 | 703 |
| Revised, jemalloc probe | 542 | 700 | 701 | 701 | 702 | 703 |

All sampled stops held 377 entities, 82 images, 25 each of terrain,
floor and water materials and zero pending jobs. The revised default
wgpu allocator reported 206–219 allocations, 47.2–49.2 MiB allocated
and 256 MiB reserved from lap 10 on across both runs. The restricted feature run reserved
192 MiB. These figures cover wgpu's reported suballocations; total VRAM,
driver caches and in-flight peaks remain unknown.

In the revised run, between laps 25 and 30, the number of mappings in
`/proc/PID/smaps` went from 412 to 429. RSS summed over NVIDIA-named
mappings rose 34 MiB and anonymous mappings rose 11.5 MiB. This accounts
for part of the jump. Linux's coarse process RSS counter and the sampled
mapping totals differ. The jump also occurred without ray queries.

Separate Linux probes preloaded jemalloc and sampled `stats.allocated`,
`stats.active` and `stats.resident` after refreshing `epoch` every 100 ms.
Nearest preceding samples at laps 10→50: live allocated 177.0→180.9 MiB
before, 178.0→180.7 MiB after. Revised allocator resident 210.2→213.7 MiB.
A separate baseline sampled heap profile (`lg_prof_sample:16`, dumps
about 8 s apart) attributed about 4.6 MB of a net 4.3 MB increase between
the second and last dumps to NVIDIA `_nv019glcore`. The dumps are
asynchronous, sampled and include the driver. Switching allocators also
changes retention. These observations leave some sustained growth
unexplained; no specific game-owned resource leak was established.
Keep the lifetime model unchanged. A longer fixed-stop trace across a
second driver, with synchronized heap and driver allocation snapshots,
would help separate cache growth from unreleased allocations.

## Reproduce

```sh
cargo build --locked --release --features debug-tools
out=$(mktemp -d)
for mode in materials layers soak medium small; do
    MINICRAFT_PLAY="$mode" MINICRAFT_CAPTURE="$out/$mode" \
        target/release/minicraft-rust-edition > "$out/$mode.log" 2>&1
done
WGPU_SETTINGS_PRIO=webgpu MINICRAFT_PLAY=materials MINICRAFT_CAPTURE="$out/portable" \
    target/release/minicraft-rust-edition > "$out/portable.log" 2>&1
MINICRAFT_CAPTURE="$out/world" target/release/minicraft-rust-edition > "$out/world.log" 2>&1
cargo run --locked --release --features debug-tools --example compare_visuals -- "$out/world"
cargo test --locked --release --features debug-tools -- --ignored --test-threads=1
```

For paired baselines, use a separate checkout of `ce5ca41` with just
`src/debug/capture.rs` and `src/debug/capture/` copied from this revision.
Use fresh output directories. `materials` starts on the walkable bank at
world pixel (216,888) in Sky, (72,200) in Lava. `layers` writes `sample`
records with ID `lap * 100000 + visit * 1000 + frame`, then wall, CPU,
GPU and shadow ms. Use frames 50–149 and 210–309; the second Lava window
switches on GI. `arrival` and `resident` use µs. `soak` prints counts and
`gpu=Some((allocations, allocated_bytes, reserved_bytes))` where available.
Check logs for shader errors. `WGPU_SETTINGS_PRIO=webgpu` disabled ray
queries and bindless egui here; it still used native Vulkan compute.
Other vendors, true compute-less devices and browser execution remain untested.
