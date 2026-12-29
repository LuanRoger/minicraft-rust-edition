# Visual remaster: the same world under different light

The biggest change is visible at spawn. The sun reaches the grass and sand
between two banks of cloud, crowns cast shadows past their trunks, and the
water changes from turquoise to deep blue within one cove. At night the
player has a small pool of warm light. In the six paired trials below,
median GPU time for the daylight cameras changed from **0.286 to 0.288 ms**.

[Rendering design](../../remaster.md) · [Reference](../../reference.png) ·
[Run data](runs.csv) · [Reproduce the captures](#reproduce-the-captures)

## Gallery

These are in-game 480 × 270 PNGs from the first measured pair. Open an image
at native size or use an integer zoom. Both columns use world seed 42, the
same camera centers in global pixels, default zoom, the same skin and a
scripted weather replay. The capture reads the graded world canvas before
window scaling and egui. No artwork, map data or captured colors were edited.

| Original renderer (`8d7ab2f`) | Remastered renderer |
| --- | --- |
| **Spawn · noon · tick 60** ![Original spawn beach](before/start.png) | **Sun between clouds** ![Sunlit grass above dark blue water](after/start.png) |
| **Shore · noon · 360** ![Original sunny shore](before/shore.png) | **Warm sand and turquoise shallows** ![Cliff, trees and sunlit shore](after/shore.png) |
| **Clearing · noon · 6600** ![Original grove and rocks](before/clearing.png) | **Tree silhouettes and rock bevels** ![Sunlit grove with cool shade at the boulders](after/clearing-2026-remaster.png) |
| **Mountains · noon · 6800** ![Original cliffs](before/mountain.png) | **A cloud crosses the plateau** ![Cool shaded plateau with light along the ledges](after/mountain.png) |
| **Shore · 17:15 · 420** ![Original sunset](before/sunset.png) | **Long shadows and gold wave crests** ![Sunset at the same shoreline](after/sunset.png) |
| **Shore · midnight · 580** ![Original clear night](before/night.png) | **Moonlit trees and player light** ![Warm foreground on a blue night](after/night.png) |
| **Shore · overcast · 1500** ![Original cloud front](before/overcast.png) | **Diffuse light before the rain** ![Muted coast under cloud cover](after/overcast.png) |
| **Shore · rain · 2700** ![Original storm](before/rain.png) | **Wet stone, streaks and ripples** ![Rainstorm and reflective patches](after/rain.png) |
| **Shore · recovery · 5100** ![Original drying coast](before/recovery.png) | **Sun returns before pools dry** ![Cloud breaks over wet sand](after/recovery.png) |
| **Spawn · noon · 7140** ![Original return to spawn](before/spawn.png) | **Same cove, cloud over the player** ![A passing shadow moves across the beach](after/spawn.png) |

`start` and `spawn` are centered on (8, 8), `clearing` on (648, 1640)
and `mountain` on (2520, −328). All six shore views use (−1544, 1336).
Overcast through recovery are at noon. The last cove view shows how much
lighting can change at a fixed location. The separate frozen-time return
test below isolates the effect of camera movement.

## What changed during review

The original noon light summed to white on a flat receiver. Small shadows
sat close to the base of each sprite. Large, weak clouds left much of a
screen at a single brightness. Water had little separation between the
bottom and reflected sky. The player kept the same sprite colors at night
and cast no shadow. These observations guided ten rounds of captures.

![Intermediate shore captures, passes 1 and 4 above 6 and 7](iterations.png)

Intermediate renders, left to right, top to bottom. These show the tuning
process; only the paired gallery uses the final capture schedule.

| Passes | Observation and decision |
| --- | --- |
| 1–3 | Moving the sun off the vertical and strengthening the projected silhouettes gave trees weight. Cooler fill and smaller cloud features separated shaded ground from lit grass. Reduced the bright water border and the contribution of the floor; kept sparse flashes tied to world pixels. |
| 4 | A brighter landscape made the unlit player stand out as a separate layer. Shared the terrain lighting and projected an alpha-derived shadow. Inspected enlarged walking and swimming frames to check sprite placement and transparency. |
| 5 | Stronger directional light exposed abrupt, tile-sized changes in slope. Switched to shared corner gradients. Increased wet-surface contrast and foreground rain visibility. |
| 6 | Blue moonlight separated trees from the ground, but the player was difficult to locate. Added a small occluded light that fades at dawn. Tuned stone highlights and sunset reflections. |
| 7–8 | `SomewhatBoringDisplayTransform` dulled the sand and grass in daylight. Restored linear tonemapping and kept thresholded bloom. A new early capture exposed an absent water layer while pipelines were starting. Synchronous pipeline compilation **in capture mode** and paused warmup made that shot reliable. Kept landmark shading neutral. |
| 9–10 | Added a frozen camera crossing, moved the clear-night shot earlier in the replay and rounded the ends of exposed cliff shadows. The last changes affected small edge regions. Further global brightness or saturation changes would compromise the shaded and wet views. |

Two checks on the final PNGs help explain the choices. Using
`Y′ = 0.2126 R + 0.7152 G + 0.0722 B` on 8-bit sRGB, spawn's spatial
standard deviation rose from 27.6 to 40.5 while average brightness fell
from 144.2 to 134.2. Only 10 of 129,600 pixels reached white in all three
channels. At midnight the mean within the central 70 × 70 pixels rose
from 68.2 to 128.3, versus 60.3 to 71.2 across the whole image. The local
light concentrates the change around the player. These numbers describe
the images; they do not measure artistic quality.

## Reproduce the captures

Use a native graphics session, the repository's Git LFS assets and the
locked toolchain dependencies. Run from the repository root:

```sh
cargo build --locked --release --features debug-tools
out=$(mktemp -d)
MINICRAFT_CAPTURE="$out" target/release/minicraft-rust-edition > "$out.log" 2>&1
cargo run --locked --release --features debug-tools --example compare_visuals -- "$out"
```

The game opens a window, writes twelve PNGs, then exits. Leave the window
active. The directory must be empty; put logs alongside it. Without
`MINICRAFT_CAPTURE`, startup and time stepping use the normal interactive
path. The default game build excludes the capture code.

[`capture.rs`](../../../src/debug/capture.rs) uses manual 66,666,667 ns
frames (four 60 Hz weather ticks), particle seed 42, **Start storm** and a
paused solar clock. It seeks to 17:15 at tick 380, midnight at 440 and
noon at 600. It holds simulation time for 80 frames with all 25 chunks
resident after loading or moving the camera. It resets keyboard input and
fixes the canvas size independently of the display. These waits and clock
jumps are part of the test. They do not measure time to first playable frame.

The gallery preserves the historical clearing. The [current reference](after/clearing.png)
adds the sky staircase at image pixel (136, 15). All changes fit inside
that 16×16 tile. See [world layers](../layers/README.md).

[`compare_visuals`](../../../examples/compare_visuals.rs) checks the ten
reviewed images and two camera invariants. It fails on missing images,
incorrect dimensions, mean absolute RGB difference over 0.05 levels or a
pixel differing by more than two levels in any channel. Peak rain allows
up to 256 such pixels because overlapping GPU particles can draw in a
different order. The mean limit still applies. This is a same-backend
regression check. Inspect any failures on a different driver before
accepting new references.

For an independent **before** run, the following Linux commands reconstruct
the measured baseline in a separate directory. The patch only wires in the
capture startup and camera/player placement hooks. The shared presentation
file fixes the capture dimensions. Keep build outputs separate to prevent
reuse of one checkout's executable for the other.

```sh
base=$(mktemp -d)
git archive 8d7ab2fc31c62ebedd0de9d8196f7de23e515c7e Cargo.toml Cargo.lock benches src tests | tar -xC "$base"
cp -R resources "$base/"
cp --parents src/debug.rs src/debug/capture.rs src/rendering/presentation.rs "$base/"
patch -d "$base" -p1 < docs/benchmark/remaster/baseline.patch
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --locked --release --features debug-tools
MINICRAFT_CAPTURE="$base/before" "$base/target/release/minicraft-rust-edition" > "$base/before.log" 2>&1
```

## Performance

Ryzen 7 5700X (8 cores, 16 threads), 15.5 GiB system memory, RTX 5060
8 GB, NVIDIA 620.85.02 Vulkan, Linux 7.3.10, rustc 1.100.1, Bevy 0.20.1.
Isolated hardware-backed Sway output, 1920 × 1080 at 120 Hz, 480 × 270
world, 4× display scale. Release builds with `debug-tools`, environment
reflections, projected shadows, direct lighting, existing bloom, particle
compute and compacted indirect draw with 65,536 slots. Six pairs of fresh
processes; original first on odd pairs, remaster first on even pairs.

Each cell is **median / p95 in milliseconds**. Compute both for each run,
then take the median of each statistic across runs. [CSV](runs.csv)
contains each run's values, including outliers. The combined row weights
frames equally, so most of its samples come from rain.

| View | Version | Camera CPU | Camera GPU | Shadow GPU | Wall interval |
| --- | --- | ---: | ---: | ---: | ---: |
| Noon | Before | 0.232 / 0.277 | 0.286 / 0.298 | 0.0086 / 0.0091 | 8.225 / 8.487 |
| Noon | After | 0.227 / 0.271 | 0.288 / 0.295 | 0.0097 / 0.0102 | 8.240 / 8.424 |
| Night | Before | 0.233 / 0.274 | 0.289 / 0.295 | 0.0090 / 0.0092 | 8.237 / 8.447 |
| Night | After | 0.227 / 0.259 | 0.291 / 0.295 | 0.0097 / 0.0102 | 8.228 / 8.422 |
| Rain | Before | 0.231 / 0.280 | 0.322 / 0.740 | 0.0091 / 0.0219 | 8.254 / 8.508 |
| Rain | After | 0.228 / 0.272 | 0.321 / 0.516 | 0.0100 / 0.0165 | 8.244 / 8.497 |
| Combined | Before | 0.232 / 0.279 | 0.321 / 0.713 | 0.0090 / 0.0212 | 8.252 / 8.494 |
| Combined | After | 0.227 / 0.272 | 0.320 / 0.326 | 0.0100 / 0.0105 | 8.243 / 8.471 |

- Logs contain `capture,name,tick,x,y,hour` and
  `sample,tick,interval_ms,camera_cpu_ms,camera_gpu_ms,shadow_gpu_ms`.
  Day: ticks 128–336 (53 samples); night: 472–556 (22); rain: 2180–2676
  and 2724–3220 (250). The gaps avoid screenshots and camera jumps.
  The p95 is nearest rank. A missing timing is printed as `NaN`.
- A Bevy diagnostic span brackets the render graph's camera work before
  submission. CPU measures encoding and scheduling in that span. GPU uses
  timestamps on the command stream. The object-shadow pass submits
  separately. The interval measures successive `Last` systems and includes
  display pacing. Diagnostics arrive asynchronously; nearby ticks can share
  the latest reading. These measurements cannot establish uncapped FPS,
  whole-process CPU utilization or total GPU time.
- The headless compositor logged a missing wallpaper helper and DRM
  file-descriptor errors during client connections. Bevy reported the
  NVIDIA Vulkan adapter, returned GPU timestamps and completed every
  measured capture. Treat wall intervals as specific to this display setup.
- Daylight camera GPU medians ranged from 0.278–0.294 ms before and
  0.274–0.292 ms after. The ranges overlap. Shadow cost increased about
  one microsecond per frame. Rain GPU p95 fluctuated between 0.325–0.759 ms
  before and 0.324–0.746 ms after. The apparent improvement in the tails
  is unreliable. One original night run also reached a 0.616 ms median.
  The retained visual changes had little effect on paced frame intervals
  on this GPU.

### CPU work and memory

An independent release benchmark timed construction of the 64 × 64 tile
chunk at (0, 0), seed 42. Six alternating pairs, 10 warmups and 60 samples
per run. Median of run medians: **617.7 → 584.2 µs**; run medians ranged
613.4–631.4 and 580.7–586.5 µs. Median p95: 630.6 → 611.2 µs. Computing
slopes alongside mist reuses the same four elevations per corner. The
benchmark excludes generation, GPU upload and destruction of the result.

```sh
cargo test --locked --release --bin minicraft-rust-edition rendering_cpu_baseline \
  -- --ignored --nocapture --test-threads=1
cargo test --locked --release --bench rendering_memory rendering_heap_baseline \
  -- --ignored --nocapture --test-threads=1
```

The separate heap run recorded two allocations, 262,144 bytes peak,
131,072 retained and zero after drop for each tile image, unchanged.
Water and shore also stayed at 28,376 bytes peak and 17,424 retained.
The new shadow mask adds 24 × 24 × 2 = 1,152 GPU payload bytes, one
16-byte vertex instance and a larger uniform. The player has one small
mesh/material. No extra per-chunk texture or viewport-sized target was
added. These are payload estimates; driver overhead and total VRAM were
not measured.

Linux child-process peak RSS for the prebuilt games, including startup and
readbacks, had medians **475.3 → 470.0 MiB**. Ranges were 469.4–604.9 and
468.2–595.4 MiB. The first pair peaked much higher on both versions. The
spread is too large to claim a memory saving.

## Stability and gameplay checks

- All 12 runs logged identical scene metadata. Eleven frames per renderer
  were byte-identical across its six runs. Against the first remastered
  run, peak rain varied by at most 74 pixels above tolerance, with a maximum
  mean absolute channel error of 0.00579. All six remastered runs passed
  the checker; all six original runs triggered it.
- At tick 60 the camera alone moves from x=8 to −1 and back. Aligning the
  nine-pixel shift leaves 471 × 270 overlapping pixels. Only 24 differed,
  by at most two levels. The return matched exactly. Signed corner tests
  also check both axes independently of the GPU.
- A live pause held tick 229 for 0.9 seconds with zero changes in the
  sampled world outside the inspector. One step advanced to 230. Across
  16 resumed grabs approximately 83 ms apart, successive mean absolute
  differences in that region were 0.36–0.47 levels. No full-view flashes
  were observed. This samples motion at about 12 Hz; it cannot rule out
  artifacts on intervening frames.
- Both interactive release builds walked, swam and zoomed. In the 1080p
  screenshots all tested 4× and 5× logical pixel blocks had uniform color.
  In `debug-tools`, F6 pause/step/resume worked. F3 regeneration took the
  applied chunk count from 35 to 60. Free camera crossed into chunk (−2, 0)
  at (−1751, 63), with 25 loaded, zero pending, then returned to the player.
- A separate 1280 × 720 capture with the NVIDIA shader disk cache disabled
  passed all twelve checks. There were no shader compilation or validation
  errors in the measured or interactive runs. Normal play retains Bevy's
  asynchronous pipeline startup.
- Formatting, Clippy with warnings denied and locked tests passed for
  generator-only, default game and `debug-tools`. The nine native renderer
  tests and the Vulkan ray-query integration test also passed:

  ```sh
  cargo test --locked --features debug-tools -- --ignored --skip rendering_benchmarks --test-threads=1
  ```

The gallery covers one seed on one Vulkan device. Hardware reflections
and indirect lighting have native correctness tests, but the gallery and
performance figures use the defaults. Other GPUs, backends, long sessions
and every possible weather transition remain unverified. The shaded
mountain view is darker than the original, and the warm light makes
nighttime navigation deliberately easier. Those are the most useful
scenes to revisit when tuning for a different display.
