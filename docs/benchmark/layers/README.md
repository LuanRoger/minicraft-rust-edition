# Six connected world layers

Start with `cargo run --locked --release`. On seed **42**, walk **6 tiles
east, 27 north, then 19 west** from spawn. At the rock face at **(−13, 27)**,
press **F** to descend. Press F again on the landing to return. This route
crosses the zero boundary and needs no tools.

| [Approach](layers-default-stairs.png) | [Descend](layers-default-iron.png) | [Return](layers-default-ascent.png) |
| --- | --- | --- |
| ![Stair prompt at the rock face](layers-default-stairs.png) | ![Light around the iron cave landing](layers-default-iron.png) | ![Back at the same rock face](layers-default-ascent.png) |

**E** shows [bearings](bearings.png) to the closest loaded stair of each
kind. North is up. Bearings point directly to the stair; walk around
obstacles and check again. The nearest sky entrance at spawn is **(−13, −33)**.
Select the starter pickaxe with **2**, face a deposit and hold **Space**.
Water takes stamina. Lava slows movement and costs one heart on contact,
with 1.25 seconds of protection between hits. Sky gaps block movement.

## Native gallery

These frames record the original six-layer experiment. See the
[Sky and Lava follow-up](../sky-lava/README.md) for the current materials
and a longer investigation of transition memory.

Seed 42, 1280×720, 16-pixel tiles at the existing integer scale. Open a
frame for the original PNG. The clock changes from noon to midnight.
Underground light stays local. The return route shows a different landing
in Iron, Gold and Lava. Lava and Dungeon use optional one-bounce lighting
in the right column.

| Layer | Noon · direct | Midnight |
| --- | --- | --- |
| Sky · cloud ore and narrow bridges | ![Daylit clouds over blue gaps](01-Sky-day.png) | ![Night sky and player light](01-Sky-night.png) |
| Surface · beach and forest | ![Seed 42 spawn in daylight](00-Surface-day.png) | ![Moonlit spawn](00-Surface-night.png) |
| Iron · shallow pools and cool rock | ![Water beside iron ore](03-Iron-day.png) | ![A second iron landing](09-Iron-night.png) |
| Gold · flooded passages and lapis | ![Gold veins in green rock](04-Gold-day.png) | ![Blue lapis and deeper water](08-Gold-night.png) |
| Lava · ash and gems | ![Glowing lava and exposed gems](05-Lava-day.png) | ![Light on the rim of a second pool](07-Lava-night.png) |
| Dungeon · obsidian and angular halls | ![Obsidian walls and floor](06-Dungeon-day.png) | ![Same hallway with one bounce](06-Dungeon-night.png) |

Early captures showed a repeating sky pattern, crowded deposits and
bright lava with little light on adjacent stone. The revised sky moves at
half camera speed with stepped wind-driven cloud bands. Smaller veins
leave more floor visible. Four shared corner samples soften the edge of
lava light and darken rock contacts. Cave water now derives depth from
its own elevation field. In the default build, the ladder remains usable
while the short arrival message is visible.

## Design

- **Reference.** The supplied [Minicraft+ revision](https://github.com/MinicraftPlus/minicraft-plus-revived/tree/65420db46b8a32fdc81182d1eb7468e959051671)
  informed the level order, ore progression, stairs, hazards and light
  sources. Its gem level corresponds to Lava. The Rust generator and
  travel rules are independent. The existing [bundled art and credits](../../../README.md)
  cover tiles, items and player sprites. Builds require no reference checkout.
- **Geometry.** [`generate_layer`](../../../src/world/generation.rs)
  preserves the surface entry points. [Other layers](../../../src/world/layers.rs)
  use signed 16×16 cells with jittered centers. Shared edge coordinates
  join east–west passages; one cell per group of three connects successive
  rows. A dry corridor links each stair to its chamber. Noise varies
  widths, pools and deposits outside protected routes. Sky opens into
  cloud fields; the Dungeon uses rectangular rooms and elbow turns.
  Both ends of a flight derive the same global tile. Surface entrances
  require suitable land and avoid village footprints. Extreme settings
  such as an all-water surface can leave an area without an entrance.
- **Lifetime.** [Streaming](../../../src/streaming.rs) keeps a single
  5×5 window and at most four pending jobs. Switching layers drops old
  task handles, increments the revision and schedules nearby chunks first.
  The player waits for valid terrain. Cleared resources are keyed by layer
  and signed chunk, including copies in adjacent margins. Each layer can
  retain up to 128 drops; inactive drops stop aging. Inventory, tool wear
  and vitals travel with the player. Changing generation settings starts
  a fresh world. Edits grow with the number of harvested cells and expire
  on exit. No disk saves or changes to crafting, building or combat.
- **Rendering.** The shared color and relief arrays use 253 of 256
  portable texture layers. Animated lava samples eight bundled frames;
  its shoreline contributes at most one source per 4×4 tile group to the
  existing eight-light selection. The player light reaches 126 logical
  pixels underground. A coarse heat field supplies contact light even
  when nearby sources exceed the budget. The particle system reuses its
  dust and additive slots for ash and rising sparks. A stream revision
  clears particles, ripples and temporary effects. The outdoor clock and
  weather continue advancing while underground rendering suppresses sun,
  moon, rain, wind, cloud shadows, wet soil and mist. Direct lighting
  stays the default. The existing optional radiance cascades handle bounce;
  there is no new tracing backend, task pool or per-tile entity.

## Verification

The opening trip used Wayland keyboard input in the default release build.
The debug release used F3, a pointer and normal tool input: select Lava,
mine a gem, switch to Iron and back, then regenerate unchanged settings.
The player landed on dry ash, and the clearing, three gems and 21/24
pickaxe uses survived. The preview showed 25 loaded, zero pending. The
inventory also fit the 640×360 replay.

| [Mined](layers-debug-mined.png) | [Regenerated](layers-debug-regenerate.png) | [Inventory](layers-debug-restored.png) |
| --- | --- | --- |
| ![Three gems collected](layers-debug-mined.png) | ![Lava preview and mined floor](layers-debug-regenerate.png) | ![Gems, pick wear and bearings](layers-debug-restored.png) |

The [world tests](../../../src/world/tests.rs) compare overlapping margins,
repeated generation, reciprocal landings and coordinates near the world
limit. Four-neighbor flood fills on 192×192 tiles around zero, seeds
42, 0 and −9401, reached every stair and over 95% of unblocked dry floor
in each non-surface layer. Isolated pockets remain possible. Other tests
cover cancellation, signed water seams, edits, mining, drop ownership,
lava damage and the return of outdoor lighting after a storm.

All 12 existing surface visual checks passed. The clearing reference
changed only in the new stair's 16×16 footprint; the [historical image](../remaster/after/clearing-2026-remaster.png)
and tolerances are preserved. In rain, 15 pixels differed by over two
levels. Formatting, locked tests and all-target Clippy with warnings
denied passed for generator-only, default and `debug-tools`. Nine native
renderer tests and the Vulkan ray-query integration test passed.

## Release measurements

2026-12-29 · Ryzen 7 5700X (8C/16T), 15.5 GiB RAM, RTX 5060 (8151 MiB),
NVIDIA 620.85.02, Vulkan, Linux 7.3.10, Rust 1.100.1, Bevy 0.20.1.
Seed 42, default terrain, environment reflections, 65,536 particle slots.
Timings below are median / p95 unless marked otherwise. The capture path
uses a fixed simulation step, synchronous pipeline compilation and a
1280×720 image target. Wall intervals include CPU work and scheduling;
camera CPU and GPU spans overlap. These are offscreen measurements on
one system, unsuitable as estimates of displayed frame rate.

### Surface comparison

Same `medium` replay on baseline `d0000b2` and this build, one run each.
Four paused windows of 100 frames cover wake, still water, hidden HUD
and open inventory. See the [workload](../gameplay/README.md).

| Measure | Before | Six layers |
| --- | ---: | ---: |
| Wall interval, ms | 1.213 / 1.467 | 1.116 / 1.313 |
| Camera CPU, ms | 0.227 / 0.268 | 0.215 / 0.253 |
| Camera GPU, ms | 0.313 / 0.332 | 0.310 / 0.330 |
| Generator on workers, 105 chunks, µs | 856 / 1152 | 802 / 925 |
| Final entities / image handles | 406 / 76 | 406 / 82 |
| Peak sprites / drops | 30 / 2 | 30 / 2 |

The six extra handles are inventory icons. The camera GPU median changed
by about 1%; the wall and worker differences need repeated paired trials
before claiming a speedup. A separate release streaming test crossed
40 surface chunk boundaries, loading five chunks per step in **4.573 /
4.634 ms** without a renderer.

Generator-only Criterion, 100 samples, estimates with 95% intervals:

| Workload | Baseline | Six layers |
| --- | ---: | ---: |
| Origin, µs | 626.20 [625.69, 626.86] | 629.01 [627.35, 630.59] |
| 25 chunks, ms | 17.483 [17.451, 17.515] | 17.550 [17.522, 17.581] |
| 25 without vegetation, ms | 16.464 [16.449, 16.481] | 16.570 [16.546, 16.596] |

Both region estimates increased by less than 1%. These exclude atlas,
shore, particle and GPU preparation.

### Layer replay

The [replay](../../../src/debug/capture/layers.rs) seeks to an actual
stair and presses F. It traverses Surface → Sky → Surface → Iron → Gold →
Lava → Dungeon → Lava → Gold → Iron → Surface six times. All **60**
transitions matched the expected layer, position and inverse stair.
From key injection to the first observed destination tile took **3.61 /
4.59 ms**; all 25 chunks were resident in **17.41 / 20.85 ms**. Maxima
were 5.29 and 22.23 ms. These are CPU-side readiness checks sampled at
frame boundaries, excluding the walk and display latency.

Direct noon samples, laps 2–6, frames 50–149 at each stop. Generation
is the median of visit medians over all six laps (µs per 64×64 chunk).
Each GPU particle column entry lists median simulation / compaction /
draw times in **µs**. Camera and wall times are **ms**.

| Layer | Frames | Wall | Camera CPU | Camera GPU | Particles | Generation |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Sky | 500 | 1.112 / 1.328 | .215 / .255 | .237 / .250 | 8.7 / 8.2 / 1.0 | 232 |
| Surface | 1500 | 1.134 / 1.371 | .227 / .270 | .301 / .336 | 9.7 / 8.7 / 3.1 | 802 |
| Iron | 1000 | 1.149 / 1.409 | .226 / .266 | .273 / .305 | 8.7 / 8.2 / 1.0 | 268 |
| Gold | 1000 | 1.134 / 1.383 | .225 / .266 | .263 / .299 | 8.4 / 8.2 / 1.0 | 267 |
| Lava | 1000 | 1.110 / 1.338 | .214 / .250 | .255 / .279 | 8.7 / 8.2 / 1.8 | 276 |
| Dungeon | 500 | 1.108 / 1.294 | .212 / .238 | .250 / .263 | 8.7 / 8.2 / 1.0 | 266 |

At midnight the one-bounce pass used a 320×256 grid with eight directions.
The combined emission and bounce rebuild cost **0.592 / 0.606 ms GPU**
for 15 fresh timestamp pairs; three visits lacked a fresh pair. Stationary
views reuse the texture. Camera GPU medians were 0.280 ms in Lava and
0.274 ms in Dungeon. Keep this option off by default and measure a moving
camera on a second GPU before changing that choice.

**Memory.** At settled stops Surface, Iron and Gold had 377 entities and
82 image handles; dry layers had 327 and 57, plus one image with GI.
Linux `VmRSS` on each surface return was **580.6, 708.7, 711.8, 711.9,
714.0, 715.7 MiB**. Growth slowed after warm-up but continued by 7 MiB
over the last four laps. RSS includes the capture process, driver and
allocator; these samples cannot establish leak freedom. A longer run
without screenshots is the next memory check.

Calculated payloads: 25 × 66² × 10 bytes ≈ 1.04 MiB in tile rows,
25 × 128² × 8 bytes = 3.125 MiB in packed terrain, up to 25 × 66² × 4
bytes ≈ 0.42 MiB in water fields. The shared color and relief arrays
total 126.5 KiB. Optional GI adds about 23.1 MiB of buffers and output
at this size. These estimates exclude allocation overhead and staging.
Actual VRAM usage and other backends were not measured.

## Reproduce

Use a fresh output directory for each mode. Run the native tests and
benchmarks separately to avoid resource contention.

```sh
cargo build --locked --release --features debug-tools
out=$(mktemp -d)
for mode in layers medium small; do
    MINICRAFT_PLAY="$mode" MINICRAFT_CAPTURE="$out/$mode" \
        target/release/minicraft-rust-edition > "$out/$mode.log" 2>&1
done
MINICRAFT_CAPTURE="$out/world" target/release/minicraft-rust-edition > "$out/world.log" 2>&1
cargo run --locked --release --features debug-tools --example compare_visuals -- "$out/world"
cargo test --locked --features debug-tools -- --ignored --skip rendering_benchmarks --skip streaming_crossings --test-threads=1
cargo test --locked --release --bin minicraft-rust-edition streaming_crossings -- --ignored --nocapture --test-threads=1
cargo bench --locked --no-default-features --bench generation
```

For paired measurements use a separate checkout of `d0000b2`, the same
target directory and `-- --save-baseline before_layers` on the baseline
benchmark, then `-- --baseline before_layers` here. Run `medium` in each
checkout with a fresh output path. The layer log's `sample` columns are
ID, wall, camera CPU, camera GPU and shadow GPU in ms. `particles` uses
the same ID and ms. ID = `lap * 100000 + visit * 1000 + frame`, zero-based
lap and visit. Midnight windows use frames 210–309. `arrival` and
`resident` are in µs. `scene` includes asset counts, generation and RSS;
`gi` records only timestamps newer than the mode switch, with `NaN` for
missing samples. Check logs for shader errors as well as the exit status.
