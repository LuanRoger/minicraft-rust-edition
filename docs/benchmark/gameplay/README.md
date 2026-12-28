# A first gathering trip

The default world starts on the north bank of a lake. Walk south to swim,
then turn back before the last bolt goes dark. A few steps northeast of
spawn, the tree at tile `(2, 1)` has a clear approach from the north.
Face south, select **1** and hold **Space** for three hits. Step toward the
wood and apple. The lone rock at `(3, 5)` takes three hits with **2**.
The cactus at `(18, 6)` takes two axe hits. **E** opens the bag. Pick an
apple and press **Space**, move a stack with **M**, and drop one with **Q**.

![Swimming south from spawn, with a wake, vitals and the quick belt](swim.png)

## What to look for

These are frames from the game. The detail strips crop the center of the
1280×720 captures and enlarge each pixel by an integer factor. The full
screens below retain their original dimensions.

**Tree:** mark the target, hit it, see the wood and apple, then pick them
up. The gap and the missing shadow persist after streaming the area out
and back in. In a [separate default-build run](native-harvest.png) I
walked from spawn, tried the pickaxe, then switched to the axe. The bag
shows 21/24 uses left, three wood and three apples.

![Gold corners, axe swing and progress, two drops, cleared ground](tree-strip.png)

**Other resources:** a flower, the pickaxe hitting a rock, cleared rock
and a cactus in the rain. The last frame uses the player's light at night.

![Gathering a daisy, mining, cleared stone and cutting a cactus](harvest-strip.png)

**Water:** compare the same paused view with and without player effects.
The last two frames show damage at zero energy and the return to shore.

![Wake, still water, damage flash, recovery on shore](water-strip.png)

**Inventory:** the top row doubles as the quick belt. The gold frame marks
the current slot. The pale frame keeps the source visible until the move
is confirmed. Counts sit at bottom right; tool wear uses the bar instead.

![Three apples, two after eating, moving a flower and the new slot](inventory.png)

| Field checks | |
|---|---|
| **Wrong tool** ![Pickaxe selected at a tree, NEED AXE](wrong-tool.png) | **Full bag** ![Pickup refused with BAG FULL](full.png) |
| **Storm at night** ![Working in the lantern light](rain.png) | **Revisit** ![Clearing after the tree chunk was evicted and reloaded](revisit.png) |
| **Exhausted** ![Empty energy and an injured swimmer](damage.png) | **On shore** ![Energy returning with two hearts missing](rest.png) |

Compare the inventory at [640×360](small.png), [1280×720](medium.png)
and [1920×1080](large.png), or open the [native debug window](inspector.png)
with the terrain inspector.

## Reproduce

Build with the locked dependencies and a desktop Vulkan session:

```sh
cargo build --locked --release --features debug-tools
out=$(mktemp -d)
MINICRAFT_CAPTURE="$out" MINICRAFT_PLAY=medium target/release/minicraft-rust-edition > "$out.log" 2>&1
```

`small`, `medium` and `large` render the screen camera into 640×360,
1280×720 and 1920×1080 targets. Each run writes 27 PNGs, logs `game`, `site`,
`resources`, `generation` and `sample` records, checks state transitions
and exits. Use an empty destination for each run.
Leave `MINICRAFT_PLAY` unset for the original 480×270 world-only comparison.

The [input replay](../../../src/debug/capture/play.rs) uses the normal
movement, collision, tool, pickup and bag systems. It positions the player
beside seed-42 resources between scenes, sets night and storm conditions,
fills spare slots with seeds for the overflow check and sends the scout
camera far enough away to evict the edited chunk. It checks the chunk is gone
before returning. The player swims until exhausted and takes damage, then
leaves the water and recovers. The final four windows freeze simulation time
for a matched rendering comparison.

## Validation

The debug build replays the same actions at all three sizes. The player-facing
HUD also runs in the default build. The checks below combine replay assertions,
capture inspection, native window input and Rust tests.

| # | Scenario | Observation |
|---|---|---|
| 1 | Spawn and explore | Seed 42 starts at pixel `(8, 8)` with 10 hearts, full energy, an axe, a pickaxe and two apples. |
| 2 | Cross a boundary | Walking south crosses global Y=0. Five chunks enter; returning north loads five more. Collision and one-pixel movement tests cover negative coordinates and rebasing. |
| 3 | Swim and land | Speed falls from 64 to 36 pixels/s, feet submerge, ripples spread and energy falls. The player stands again on shore. |
| 4 | Gather plants | The flower at `(4, 1)` takes one action; a flower stack appears in slot four. Ferns yield seeds. Neither requires a tool. |
| 5 | Use the wrong tool | A pickaxe facing the tree shows `NEED AXE` and spends no energy. Attempting to cut a cactus without an axe also costs a heart. |
| 6 | Chop | Three axe hits yield three wood and one apple. Turning away or opening the inventory clears progress. A short pause between blows is allowed. |
| 7 | Mine | Three pickaxe hits yield three stone and remove the rock blocker. A separate test checks the tile image and shoreline obstacles after an edit. |
| 8 | Gather in rain at night | Two hits remove the cactus, bringing the bag to seven occupied slots. The player light, rain and HUD remain visible together. Later wet steps use blue splashes. |
| 9 | Organize the inventory | Move the flower from slot four to ten. Tests cover swaps, cancel, partial stacks and tool wear. Click selection and keyboard navigation were also exercised in a window. |
| 10 | Eat | Three apples become two. Energy rises from 41 to 76 and food from 87 to 100. At full vitals the apple stays in the bag. |
| 11 | Drop and pick up | `Q` removes one flower. A delay prevents instant pickup. Tests check that a dropped tool retains wear and an abandoned tool waits for space. |
| 12 | Run out of space | The second flower stays on the ground with `BAG FULL`. Releasing one fixture slot accepts exactly one flower. |
| 13 | Evict and return | Scouting to `(7500, 4000)` evicts the tree chunk. Its clearing survives reload. Tests cover signed margins, particle sites, preview invalidation and changing seeds. |
| 14 | Exhaustion and recovery | At zero energy, swimming costs health. The first hit flashes red. Back on land, eight hearts remain and energy recovers. Tests cover hunger, healing, fainting and respawn. |
| 15 | Scale and debug | All 81 PNGs had the requested dimensions. Integer UI scales 1, 2 and 4 preserve pixel edges. Zoom changed the world independently. F3 and F6 opened the developer panels. |

The native runs used Wayland virtual keyboard and pointer events in a
separate Sway session. With the inspector's seed field focused, `2`, `W`
and `E` went to the field: the camera stayed at `(8, 8)`, the axe remained
selected and the bag stayed closed. Regeneration changed seed 42 to 2
and the applied chunk count rose from 25 to 50.

## Design

- The local reference's player, tools, food, inventory, item entities and
  resource tiles informed facing, wear, energy costs and delayed pickups.
  A starter kit and a short repair action keep both tools available without
  crafting. A tree always yields an apple. The loop has no combat or enemies.
- The 12 slots hold nine units per stack or one tool with 24 uses. At zero
  durability a new press spends 30 energy on a repair. Opening the bag
  suspends movement, vital costs and pickup, while the environment continues.
  Food restores up to 28 hunger, 35 energy and one heart. Fainting returns
  the player to spawn with the bag intact.
- The existing player component owns position, facing, movement, swimming
  and animation. One `Game` resource owns the local player's vitals, bag,
  action, drops and transient effects. Input precedes movement. Streaming
  rebases coordinates and admits ready chunks before interactions. A hit
  checks reach, tool, energy and drop space before committing a removal.
  Progress expires after losing the target, opening the bag or a long pause
  between blows. Durability is charged per successful impact.
- A signed cell has one owner and up to three copies in neighboring margins.
  The stream records cleared local cells, patches resident copies, cancels
  outdated pending work and passes edits to future generation jobs. Only
  affected chunks replace their packed tile image, shoreline proxies and
  particle pages. The material handles, water depth, mesh and other chunks
  stay intact. Rock becomes passable grass at the original elevation. Neither
  mining nor clearing vegetation changes which cells are wet.
- Persistence lasts for this session and these generator settings. The
  sparse journal grows with distinct cleared cells, including their margins.
  It stores eight bytes of coordinates per copy plus collection overhead.
  Changing generator settings or exiting discards it; a display-only
  elevation change keeps it. Loose items expire after 180 seconds of active
  play. The two starter tools return to a free slot instead.
- Replacing `Shore` invalidates the cached scene for shadow casters,
  reflections and indirect lighting. Local lights read the revised blockers.
  Rain impacts and future emissions use the refreshed surface and occlusion
  pages. Existing airborne particles finish their normal lifetimes.
- World-space footfalls drive colored debris, wet splashes and four short
  radial disturbances. The same slope contributes to the water normal,
  highlights and ray-query direction. Wind and player contact both move tree
  crowns. Impact chips and floating item sprites reuse a pool; gameplay never
  waits for cosmetic state.
- The screen camera draws four Bevy UI image nodes after world grading.
  Changed panels use the supplied 8×8 HUD and font cells, 5×7 counter digits,
  item art and spacebar from `osk.png` (the available keyboard sheet).
  The glyph tint keeps the grayscale highlights. Integral UI scaling is
  independent of terrain zoom. The three modified GUI PNGs remain as supplied.
  See the [asset credits and licensing](../../../README.md) for the bundled
  artwork. The local Minicraft+ checkout was at `65420db`; neither the build
  nor the replay needs that checkout.

### Iterations and limits

- Capturing a scaled window initially left black margins. The replay now
  targets a screen image of the requested size. The original capture path
  still reads the 480×270 terrain camera. Keeping the HUD on the final
  camera also keeps the font readable through darkness and cloud cover.
- In the first captures the swinging tool covered the player's face and
  the wake was hard to see. Moving the tool to the side and strengthening
  the crest improved both. In the pictured medium run, 1,328 pixels
  changed by more than two RGB levels between `wake` and `still`. The
  difference includes splash sprites. The surface shader uses four
  impulses with a 0.72 s lifetime; it needs no readback or extra water pass.
- Rebuilding all 25 chunks or keeping an entity per tile would duplicate
  work already handled by terrain data. The current edit path rebuilds
  one to four packed images synchronously on the finishing hit. A busy
  corner can still cause a frame spike. The timing below covers a single
  CPU rebuild. It excludes asset extraction, upload and GPU scene rebuild.
- The nearest-sampled HUD only repaints changed panels. It uses four
  RGBA8 buffers totaling 154,080 bytes of pixels per copy, excluding art,
  staging and allocator overhead. Small panels let movement and inventory
  share the same keys. egui stays confined to developer tools.

## Performance

Tested on Linux 7.3.10, Ryzen 7 5700X, 15.5 GiB RAM, RTX 5060 with NVIDIA
620.85.02 (Vulkan), Bevy 0.20.1, locked release builds. Seed 42, default
settings, environment reflections and the compute/indirect particle path
with 65,536 slots. Sway ran a 1920×1080 headless output at 120 Hz.
Sway logged missing DRM file descriptors on this virtual output; Bevy
reported the NVIDIA adapter and returned GPU timestamps. These results
describe this setup. They do not estimate uncapped FPS or total GPU time.

### Streaming and edits

Use the default release test target, one thread at a time:

```sh
cargo test --locked --release --bin minicraft-rust-edition streaming_crossings -- --ignored --nocapture --test-threads=1
cargo test --locked --release --bin minicraft-rust-edition rendering_cpu_baseline -- --ignored --nocapture --test-threads=1
```

| Workload | `dd9228e` median / p95, µs | Gameplay median / p95, µs |
|---|---:|---:|
| Five incoming chunks, headless | 4,568 / 4,647 | 4,626 / 4,800 |
| Pack one 64×64 chunk, 131,072 B | 582.38 / 605.55 | 586.95 / 735.94 |
| Water and shore, 17,424 B | 93.68 / 96.52 | 94.36 / 97.00 |
| Repack edited tiles, shore and emission/occlusion sites | — | 690.78 / 845.62 |

The crossing test starts full and moves east 20 chunks, then west 20.
Each crossing asserts five completed chunks and checks the 25-chunk and
four-pending-task limits. The original build ran the same test in a temporary
checkout. Its 1 ms polling interval limits the precision of this comparison.
The CPU workloads use ten warmups and 60 samples on chunk `(0, 0)`. The
edit removes tree `(2, 1)` before timing. Single runs show considerable
tail variance, especially for tile packing.

The medium replay went from 25 to 105 generated chunks. At spawn it
reported 377 main-world entities, one sprite and 76 image assets. Swimming
raised the counts to 391 entities and 15 sprites. The tree drops brought
them to 406 and 30, respectively. The final inventory frame still had 406
entities, 30 sprites and 76 images. The replay peaked at two drops. A
separate stress test fills 128 drop slots, triggers 100 impacts, expires
them and repeats ten times. Each cycle reused 321 effect sprites (two per
drop, 64 chips and the tool) with a stable image count. Target corners and
progress indicators can add sprites in other scenes. This bounds transient
effects; the session journal grows independently.

### Camera timings and memory

[Per-run measurements](timings.csv) include camera timings, shadow GPU
timestamps, end-to-end frame intervals, peak resident memory and process
CPU seconds. Build `dd9228e` and the gameplay version separately with
`cargo build --locked --release --features debug-tools`. Keep the same
art and display settings. Capture into fresh directories using the command
above. In each of the first three rounds run gameplay's original capture
path (`after`), the original binary (`before`), then the gameplay replay
(`play`, medium). Reverse that order for the next three. Only `play`
sets `MINICRAFT_PLAY`. The other two follow the existing remaster route.

`sample` columns are tick or replay frame, wall interval, camera CPU,
camera GPU and object-shadow GPU, all times in milliseconds. Camera CPU
measures command encoding. GPU timestamps cover the camera span.
Diagnostics can arrive a few frames late. Each table entry is the median
of six per-run medians or six nearest-rank p95s. Repeated RSS and CPU
values in the CSV describe the whole process (`wait4`, maximum RSS
converted from KiB to MiB and user plus system seconds). They include
startup, synchronous pipeline compilation and saving the PNGs.

The original capture advances simulated time by 1/15 s per frame and
keeps gameplay inactive. Day uses ticks 128–336 (53 samples per trial),
night 472–556 (22), and rain 2180–2676 plus 2724–3220 (250). The combined
row is weighted toward rain. The same 12 world-only screenshots passed
the repository's `compare_visuals` check in each trial. In the rain image
11–32 pixels differed from the reference by more than two levels. The
remaining images had zero pixels over that threshold. To repeat the check,
capture without `MINICRAFT_PLAY`:

```sh
original_route_output=$(mktemp -d)
MINICRAFT_CAPTURE="$original_route_output" target/release/minicraft-rust-edition
cargo run --locked --release --features debug-tools --example compare_visuals -- "$original_route_output"
```

The gameplay replay advances at 1/60 s until it pauses at frame 2016.
Four windows of 100 frames each follow settling gaps. They hold the
player, rain, clock and view fixed: wake and belt (2040–2139), belt with
effects cleared (2160–2259), gameplay and HUD off (2280–2379), inventory
open (2400–2499). These windows include the cost of displaying static
panels. Opening a panel, repacking one after a pickup and simulating an
active harvest occur outside the windows. This offscreen target has
different pacing from the original window route; compare within each
route.

| Original route | Wall ms, median / p95 | Camera CPU ms, median / p95 | Camera GPU ms, median / p95 |
|---|---:|---:|---:|
| Day, before | 8.312 / 8.574 | 0.222 / 0.270 | 0.283 / 0.301 |
| Day, after | 8.261 / 8.518 | 0.258 / 0.330 | 0.291 / 0.305 |
| Night, before | 8.323 / 8.539 | 0.220 / 0.272 | 0.298 / 0.300 |
| Night, after | 8.293 / 8.703 | 0.266 / 0.334 | 0.307 / 0.309 |
| Rain, before | 8.312 / 8.575 | 0.222 / 0.271 | 0.325 / 0.329 |
| Rain, after | 8.295 / 8.719 | 0.267 / 0.336 | 0.335 / 0.339 |
| Combined, before | 8.313 / 8.570 | 0.221 / 0.274 | 0.324 / 0.328 |
| Combined, after | 8.282 / 8.677 | 0.266 / 0.330 | 0.334 / 0.339 |

| Paused rainy shore | Wall ms, median / p95 | Camera CPU ms, median / p95 | Camera GPU ms, median / p95 |
|---|---:|---:|---:|
| Player effects and belt | 1.239 / 1.493 | 0.233 / 0.280 | 0.315 / 0.346 |
| Belt, effects cleared | 1.246 / 1.507 | 0.232 / 0.270 | 0.316 / 0.345 |
| Gameplay and HUD off | 1.166 / 1.405 | 0.221 / 0.269 | 0.291 / 0.318 |
| Inventory open | 1.217 / 1.436 | 0.230 / 0.271 | 0.315 / 0.342 |

**Interpretation.** For each pair, subtract that round's medians, then
take the median of the six differences:

- The original route added **0.045 ms** of camera CPU time (range
  0.035–0.097) and **0.011 ms** of GPU time (−0.006 to +0.012).
  Object-shadow GPU medians stayed at 0.010 ms. The wall median tracked
  display refresh; wall p95 rose by about 0.11 ms. This comparison
  includes enabling Bevy UI rendering and the shader changes together.
- With the belt visible, camera CPU increased **0.012 ms** and GPU
  **0.025 ms** (0.022–0.026) over gameplay off. With the bag open the
  differences were **0.011 ms** and **0.023 ms** (0.022–0.024). The
  additional GPU difference for the wake and splash sprites ranged from
  −0.004 to +0.001 ms. This experiment could not resolve a separate wake
  cost. Both paths still run the water shader.
- Generation and replaying edits on workers took **803 / 984 µs**
  (median / p95 across the six 105-chunk runs). This timer ends before
  image packing. It excludes the wait for workers to become available.
- Whole-process peak RSS medians were **467.3 MiB** before, **480.3 MiB**
  after and **549.1 MiB** during the replay. Median process CPU seconds
  were 9.005, 9.925 and 9.985. The first round reached 614.6 MiB on the
  new original route and 650.0 MiB during gameplay. All rounds are
  included. The larger render target and image readbacks contribute to
  replay memory. RSS cannot isolate the live bag, journal or GPU memory.

### Verification

`cargo fmt --check`, locked all-target Clippy with `-D warnings`, and the
locked test suites passed with no defaults (14 tests), defaults (93) and
`debug-tools` (99). The following also passed nine native rendering checks
and one Vulkan ray-query integration check:

```sh
cargo test --locked --features debug-tools -- --ignored --skip rendering_benchmarks --skip streaming_crossings --test-threads=1
```

The measurements use one machine and six rounds. No direct VRAM measurement,
other GPU vendor, fractional desktop scale or extended play session was
tested. Hardware ray queries have native test coverage; gameplay screenshots
and the timing comparison use the default environment reflections.
